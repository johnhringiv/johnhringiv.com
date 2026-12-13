//! The access log: one line per request on stderr (`docker logs`), written by a thread
//! of its own. Formatting with `eprintln!` in the handlers made one write syscall per
//! piece of the line (6 for ours), each into Docker's log pipe and all under the
//! process-wide stderr lock, so every request queued behind it: ~48k req/s whatever the
//! response, where nginx (one write per line, no shared lock) did 130k+. Here handlers
//! hand the line over a bounded queue and the thread writes whatever has queued up in
//! one write (one line at a time when idle, so nothing waits to appear).
//!
//! If stderr can't keep up and the queue fills, lines are dropped, not waited for: a
//! stalled log reader must not stall requests. The next write says how many were lost
//! (after what was already queued). Lines are cut at LINE_MAX, so a full queue holds
//! 8 MiB at most, however long the URLs a client sends; the access log `clip`s its long
//! fields first, so the status and time at the end of the line survive.

use std::io::Write;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, SyncSender, TrySendError, sync_channel};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

/// Lines waiting to be written.
const QUEUE: usize = 8 * 1024;
/// Longer lines are cut here (a normal one is about 100 bytes).
const LINE_MAX: usize = 1024;
/// A write is at most about this many bytes.
const BATCH: usize = 64 * 1024;

enum Msg {
    Line(String),
    /// Write what came before, then answer.
    Flush(SyncSender<()>),
}

pub struct Log {
    tx: SyncSender<Msg>,
    dropped: Arc<AtomicU64>,
}

impl Log {
    /// A log writing to `out` on a new thread, holding up to `queue` lines.
    pub fn new(out: impl Write + Send + 'static, queue: usize) -> Log {
        let (tx, rx) = sync_channel(queue);
        let dropped = Arc::new(AtomicU64::new(0));
        let counter = dropped.clone();
        std::thread::Builder::new()
            .name("access-log".into())
            .spawn(move || write_lines(rx, out, counter))
            .expect("spawning the log thread");
        Log { tx, dropped }
    }

    /// Queue a line (without its newline; cut at LINE_MAX), or drop it if the queue is
    /// full.
    pub fn line(&self, mut line: String) {
        if line.len() > LINE_MAX {
            // a new String: truncate() would keep the long one's allocation
            line = clip(&line, LINE_MAX);
        }
        if self.tx.try_send(Msg::Line(line)).is_err() {
            self.dropped.fetch_add(1, Ordering::Relaxed);
        }
    }

    /// Wait, up to `timeout`, until every line queued so far is written.
    pub fn flush(&self, timeout: Duration) {
        let deadline = Instant::now() + timeout;
        let (ack, done) = sync_channel(1);
        let mut msg = Msg::Flush(ack);
        loop {
            match self.tx.try_send(msg) {
                Ok(()) => break,
                Err(TrySendError::Full(m)) if Instant::now() < deadline => {
                    msg = m;
                    std::thread::sleep(Duration::from_millis(1));
                }
                Err(_) => return,
            }
        }
        let _ = done.recv_timeout(deadline.saturating_duration_since(Instant::now()));
    }
}

fn write_lines(rx: Receiver<Msg>, mut out: impl Write, dropped: Arc<AtomicU64>) {
    let mut buf = Vec::with_capacity(BATCH);
    let mut acks = Vec::new();
    while let Ok(first) = rx.recv() {
        let mut next = Some(first);
        while let Some(msg) = next.take() {
            match msg {
                Msg::Line(line) => {
                    buf.extend_from_slice(line.as_bytes());
                    buf.push(b'\n');
                }
                Msg::Flush(ack) => acks.push(ack),
            }
            if buf.len() < BATCH {
                next = rx.try_recv().ok();
            }
        }
        let lost = dropped.swap(0, Ordering::Relaxed);
        if lost > 0 {
            let _ = writeln!(buf, "access log: {lost} lines dropped (stderr too slow)");
        }
        let _ = out.write_all(&buf);
        let _ = out.flush();
        buf.clear();
        for ack in acks.drain(..) {
            let _ = ack.send(());
        }
    }
}

/// `s`, cut to about `max` bytes (on a character boundary, marked with `...`).
pub fn clip(s: &str, max: usize) -> String {
    match s.len() > max {
        true => format!("{}...", &s[..s.floor_char_boundary(max)]),
        false => s.to_string(),
    }
}

static LOG: OnceLock<Log> = OnceLock::new();

/// Start the stderr log (before serving).
pub fn init() {
    let _ = LOG.set(Log::new(std::io::stderr(), QUEUE));
}

/// Log a line: through the log thread once `init` has run, else straight to stderr.
pub fn line(line: String) {
    match LOG.get() {
        Some(log) => log.line(line),
        None => eprintln!("{line}"),
    }
}

/// Write out what is queued (at exit).
pub fn flush() {
    if let Some(log) = LOG.get() {
        log.flush(Duration::from_secs(2));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;
    use std::sync::atomic::AtomicBool;

    /// A writer the test can read back, and hold up by locking `gate` (`entered` says a
    /// write has started).
    #[derive(Clone, Default)]
    struct Shared {
        out: Arc<Mutex<Vec<u8>>>,
        gate: Arc<Mutex<()>>,
        entered: Arc<AtomicBool>,
    }
    impl Write for Shared {
        fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
            self.entered.store(true, Ordering::SeqCst);
            let _held = self.gate.lock().unwrap();
            self.out.lock().unwrap().extend_from_slice(b);
            Ok(b.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    impl Shared {
        fn text(&self) -> String {
            String::from_utf8(self.out.lock().unwrap().clone()).unwrap()
        }
    }

    #[test]
    fn writes_every_line_in_order_and_flush_waits_for_them() {
        let out = Shared::default();
        let log = Log::new(out.clone(), 1024);
        for i in 0..500 {
            log.line(format!("line {i}"));
        }
        log.flush(Duration::from_secs(5));
        let want: String = (0..500).map(|i| format!("line {i}\n")).collect();
        assert_eq!(out.text(), want);
    }

    #[test]
    fn a_stalled_writer_drops_lines_and_says_so() {
        let out = Shared::default();
        let log = Log::new(out.clone(), 4);
        let held = out.gate.lock().unwrap();
        // The thread takes "first" and blocks writing it; the queue then holds 4 more.
        log.line("first".into());
        let start = Instant::now();
        while !out.entered.load(Ordering::SeqCst) {
            assert!(
                start.elapsed() < Duration::from_secs(5),
                "writer never started"
            );
            std::thread::yield_now();
        }
        // Queueing never waits on the writer (this would hang if it did).
        for i in 0..100 {
            log.line(format!("more {i}"));
        }
        drop(held);
        log.flush(Duration::from_secs(5));
        let text = out.text();
        assert!(
            text.starts_with("first\nmore 0\nmore 1\nmore 2\nmore 3\n"),
            "{text}"
        );
        assert!(text.contains("\naccess log: 96 lines dropped"), "{text}");
        assert!(!text.contains("more 4\n"), "{text}");
    }

    #[test]
    fn long_lines_are_cut() {
        let out = Shared::default();
        let log = Log::new(out.clone(), 4);
        log.line(format!("GET /{} 404", "é".repeat(2000)));
        log.flush(Duration::from_secs(5));
        let text = out.text();
        assert!(text.len() <= LINE_MAX + 4, "{}", text.len());
        assert!(text.ends_with("...\n"), "{text}");
    }

    #[test]
    fn clip_cuts_on_a_character_boundary() {
        assert_eq!(clip("short", 10), "short");
        assert_eq!(clip("abcdef", 3), "abc...");
        assert_eq!(clip("aé", 2), "a...");
    }
}
