//! The access log: one line per request on stderr (`docker logs`), written by a thread
//! of its own. Formatting with `eprintln!` in the handlers made one write syscall per
//! piece of the line (6 for ours), each into Docker's log pipe and all under the
//! process-wide stderr lock, so every request queued behind it: ~48k req/s whatever the
//! response, where nginx (one write per line, no shared lock) did 130k+. Here handlers
//! hand the line over a bounded queue and the thread writes whatever has queued up in
//! one write (one line at a time when idle, so nothing waits to appear).
//!
//! If stderr can't keep up and the queue fills, lines are dropped, not waited for: a
//! stalled log reader must not stall requests. The next write says how many were lost.

use std::io::Write;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, SyncSender, TrySendError, sync_channel};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

/// Lines waiting to be written (a few MiB at most).
const QUEUE: usize = 16 * 1024;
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

    /// Queue a line (without its newline), or drop it if the queue is full.
    pub fn line(&self, line: String) {
        if let Err(TrySendError::Full(_)) = self.tx.try_send(Msg::Line(line)) {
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
    use std::sync::{Mutex, mpsc};

    /// A writer the test can read back, and hold up by locking `gate`.
    #[derive(Clone, Default)]
    struct Shared {
        out: Arc<Mutex<Vec<u8>>>,
        gate: Arc<Mutex<()>>,
    }
    impl Write for Shared {
        fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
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
        let (tx, rx) = mpsc::channel();
        let logger = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(100));
            let start = Instant::now();
            for i in 0..100 {
                log.line(format!("more {i}"));
            }
            tx.send(start.elapsed()).unwrap();
            log
        });
        // Queueing never waits on the writer.
        let took = rx
            .recv_timeout(Duration::from_secs(5))
            .expect("line() blocked");
        assert!(took < Duration::from_secs(1), "{took:?}");
        drop(held);
        let log = logger.join().unwrap();
        log.flush(Duration::from_secs(5));
        let text = out.text();
        let written = text.lines().filter(|l| l.starts_with("more ")).count();
        assert!(written <= 4, "{text}");
        let lost = 100 - written;
        assert!(text.contains(&format!("{lost} lines dropped")), "{text}");
        assert!(text.starts_with("first\n"), "{text}");
    }
}
