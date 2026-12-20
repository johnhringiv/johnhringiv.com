//! The static files, held in memory: the document root is fixed for the life of the
//! process (a deploy is a new container), so it is read once at startup. The map is then
//! the document root for everything outside dev mode: page rendering reads hashes, image
//! sizes and snippets from it (`render.rs`), and it is the whitelist of static URLs, so
//! a path that isn't a key gets the 404 page without touching the disk. ServeDir does
//! each file operation (open, metadata, each 64 KiB read) on tokio's blocking thread
//! pool, as Linux has no async file I/O outside io_uring; those hops held a small file
//! to ~6k req/s and a 430 KB photo to ~2.4k, against ~65k and ~49k from memory.
//!
//! Each file's responses are captured at startup by asking ServeDir itself (plain, and
//! br when there is a .br copy), so the headers (Content-Type, ETag, Last-Modified,
//! Content-Encoding) are ServeDir's own, and so are the rules for answering a request
//! (encoding choice, conditional GETs, ranges; see `serve`), so production never needs
//! ServeDir after startup. Not used in dev mode, where files change under the server.
//!
//! Files of MAP_MIN bytes and up (most of the bytes: the images and PDFs, the bundles)
//! are not kept on the heap but memory-mapped (`map`; .br copies, all small, stay on the
//! heap): the kernel pages them in from disk on first use and can drop them again when
//! memory is short, so only what is requested stays resident, and a container's heap is
//! the small files. A cold page costs a disk read on the worker thread serving it (as
//! in nginx without `aio threads`), and a disk error on that read kills the process
//! (SIGBUS; Docker restarts it). The root must not change under a running server.
//!
//! The cap is on the files' total size, heap and mapped alike (about 28 MiB with the .br
//! copies). A site
//! over it, or a file that can't be held (a symlink, an unreadable file, a name a URL
//! would percent-encode), stops the server at startup, failing CI and the deploy's
//! health gate, rather than quietly serving from disk or 404ing in production only.
//! Dotfiles are never served.

use std::borrow::Cow;
use std::collections::HashMap;
use std::ops::RangeInclusive;
use std::path::Path;
use std::sync::OnceLock;

use axum::body::{Body, Bytes, to_bytes};
use axum::extract::Request;
use axum::http::{HeaderMap, HeaderValue, Method, StatusCode, header};
use axum::response::Response;
use httpdate::HttpDate;
use tower::ServiceExt;
use tower_http::services::ServeDir;

/// The cap on the files held in memory, in MiB, unless SITE_MEMORY_MB sets another.
pub const DEFAULT_CAP_MB: u64 = 128;

/// Files this size and up are memory-mapped; smaller ones are held on the heap (a map
/// takes whole 4 KiB pages and a kernel mapping each).
const MAP_MIN: usize = 16 << 10;

/// One encoding of a file: ServeDir's 200 response, taken apart.
struct Variant {
    headers: HeaderMap,
    body: Bytes,
    etag: HeaderValue,
    last_modified: HttpDate,
}

struct Entry {
    plain: Variant,
    br: Option<Variant>,
    /// MD5 of the plain file: its `?v=` version.
    md5: String,
    /// Width and height, for a raster image.
    size: Option<(usize, usize)>,
}

/// The in-memory files, keyed by URL path.
pub struct Cache {
    files: HashMap<String, Entry>,
}

static CACHE: OnceLock<Cache> = OnceLock::new();

/// Make `cache` the document root (once, at startup, before the startup check renders).
pub fn install(cache: Cache) {
    if CACHE.set(cache).is_err() {
        panic!("memfs installed twice");
    }
}

/// The installed files: None in dev mode (and for `--manifest`), which read the disk.
pub fn get() -> Option<&'static Cache> {
    CACHE.get()
}

impl Cache {
    /// Load every file under `root` (each .br copy with its file; no dotfiles), or say
    /// why not: a file that can't be held, or more than `cap_mb` MiB in all.
    pub async fn load(root: &Path, cap_mb: u64) -> Result<Cache, String> {
        let mut found = Vec::new();
        let mut problems = Vec::new();
        walk(root, root, &mut found, &mut problems);
        let total: u64 = found.iter().map(|f| f.size).sum();
        if total > cap_mb.saturating_mul(1 << 20) {
            found.sort_by_key(|a| std::cmp::Reverse(a.size));
            let largest: Vec<String> = (found.iter().take(5))
                .map(|f| format!("{} {:.1} MiB", f.url, f.size as f64 / 1048576.0))
                .collect();
            return Err(format!(
                "static files total {:.1} MiB, over the {cap_mb} MiB cap (raise it with \
                 SITE_MEMORY_MB); largest: {}",
                total as f64 / 1048576.0,
                largest.join(", ")
            ));
        }
        let mut files = HashMap::new();
        for f in found {
            let mut plain = match capture(root, &f.url, false).await {
                Ok(v) => v,
                Err(e) => {
                    problems.push(format!("{}: {e}", f.url));
                    continue;
                }
            };
            let br = if f.has_br {
                match capture(root, &f.url, true).await {
                    Ok(v) if v.headers.contains_key(header::CONTENT_ENCODING) => Some(v),
                    Ok(_) => None,
                    Err(e) => {
                        problems.push(format!("{}.br: {e}", f.url));
                        continue;
                    }
                }
            } else {
                None
            };
            let md5 = crate::render::md5_hex(&plain.body);
            let size = (imagesize::blob_size(&plain.body).ok()).map(|s| (s.width, s.height));
            // Hashed and measured from the copy just read, so the map starts with no
            // pages resident.
            if plain.body.len() >= MAP_MIN {
                match map(&root.join(f.url.trim_start_matches('/')), plain.body.len()) {
                    Ok(mapped) => plain.body = mapped,
                    Err(e) => {
                        problems.push(format!("{}: {e}", f.url));
                        continue;
                    }
                }
            }
            files.insert(
                f.url,
                Entry {
                    plain,
                    br,
                    md5,
                    size,
                },
            );
        }
        if !problems.is_empty() {
            return Err(format!(
                "static files that can't be served from memory:\n  {}",
                problems.join("\n  ")
            ));
        }
        Ok(Cache { files })
    }

    pub fn len(&self) -> usize {
        self.files.len()
    }

    /// Bytes held, both encodings, heap and mapped.
    pub fn bytes(&self) -> usize {
        (self.files.values())
            .map(|e| e.plain.body.len() + e.br.as_ref().map_or(0, |v| v.body.len()))
            .sum()
    }

    /// The file at a site path (`/img/x.png`; render helpers may leave off the slash).
    fn entry(&self, rel: &str) -> Option<&Entry> {
        self.files.get(&format!("/{}", rel.trim_start_matches('/')))
    }

    pub fn contains(&self, rel: &str) -> bool {
        self.entry(rel).is_some()
    }

    pub fn md5(&self, rel: &str) -> Option<&str> {
        self.entry(rel).map(|e| e.md5.as_str())
    }

    /// Width and height of a raster image (None for SVG, text and missing files).
    pub fn image_size(&self, rel: &str) -> Option<(usize, usize)> {
        self.entry(rel)?.size
    }

    /// A file's contents as text (None if missing or not UTF-8).
    pub fn text(&self, rel: &str) -> Option<&str> {
        std::str::from_utf8(&self.entry(rel)?.plain.body).ok()
    }

    /// The response for `req`, or None if its path isn't a listed file (matched exactly:
    /// the caller sends anything else, like `//x` or a percent-escape, to the 404 page).
    /// ServeDir's semantics, as RFC 9110 has them: the .br copy as its Accept-Encoding
    /// rules pick it; If-Match, else If-Unmodified-Since (412); If-None-Match, else
    /// If-Modified-Since (304); then one byte range (206, or 416), several ranges getting
    /// the whole file. Where ServeDir departs from the RFC, the RFC: If-Range is honoured
    /// (ServeDir ignores it, so a resumed download of a changed file could splice two
    /// versions), a HEAD ignores Range (defined for GET only), and see `byte_range`.
    pub fn serve(&self, req: &Request) -> Option<Response> {
        let entry = self.files.get(req.uri().path())?;
        let h = req.headers();
        let v = match (prefers_br(h), &entry.br) {
            (true, Some(br)) => br,
            _ => &entry.plain,
        };
        let tag = v.etag.as_bytes();
        // An entity-tag list sent as several header lines is one list (RFC 9110 §5.3;
        // ServeDir reads the first line only). Empty counts as absent, as in ServeDir; an
        // unparseable date is ignored.
        let value = |name| {
            let mut lines = (h.get_all(name).iter())
                .map(HeaderValue::as_bytes)
                .filter(|b| !b.is_empty());
            let first = lines.next()?;
            let rest: Vec<&[u8]> = lines.collect();
            Some(match rest.is_empty() {
                true => Cow::Borrowed(first),
                false => Cow::Owned([&[first][..], &rest].concat().join(&b", "[..])),
            })
        };
        let date = |name| {
            (h.get(name).and_then(|d| d.to_str().ok())).and_then(|d| d.parse::<HttpDate>().ok())
        };

        let failed = match value(header::IF_MATCH) {
            // strong comparison: a weak tag never matches
            Some(im) => *im != *b"*" && !any_etag(&im, |t| !t.starts_with(b"W/") && t == tag),
            None => date(header::IF_UNMODIFIED_SINCE).is_some_and(|d| d < v.last_modified),
        };
        if failed {
            return Some(status(StatusCode::PRECONDITION_FAILED));
        }
        let not_modified = match value(header::IF_NONE_MATCH) {
            Some(inm) => *inm == *b"*" || any_etag(&inm, |t| weak(t) == weak(tag)),
            None => date(header::IF_MODIFIED_SINCE).is_some_and(|d| d >= v.last_modified),
        };
        if not_modified {
            let mut r = status(StatusCode::NOT_MODIFIED);
            for k in [header::ETAG, header::LAST_MODIFIED] {
                if let Some(value) = v.headers.get(&k) {
                    r.headers_mut().insert(k, value.clone());
                }
            }
            return Some(r);
        }

        let head = req.method() == Method::HEAD;
        let range = (h.get(header::RANGE))
            .filter(|_| !head && if_range_holds(h, v))
            .and_then(|r| r.to_str().ok())
            .and_then(|r| byte_range(r, v.body.len()));
        let len = v.body.len();
        let mut resp = match range {
            None => Response::new(if head {
                Body::empty()
            } else {
                Body::from(v.body.clone())
            }),
            Some(Ok(r)) => {
                let mut resp = Response::new(Body::from(v.body.slice(r.clone())));
                *resp.status_mut() = StatusCode::PARTIAL_CONTENT;
                let mut headers = v.headers.clone();
                headers.insert(header::CONTENT_LENGTH, (r.end() - r.start() + 1).into());
                let range = format!("bytes {}-{}/{len}", r.start(), r.end());
                headers.insert(header::CONTENT_RANGE, range.parse().unwrap());
                *resp.headers_mut() = headers;
                return Some(resp);
            }
            Some(Err(())) => {
                let mut resp = status(StatusCode::RANGE_NOT_SATISFIABLE);
                let mut headers = v.headers.clone();
                for k in [
                    header::CONTENT_TYPE,
                    header::CONTENT_ENCODING,
                    header::CONTENT_LENGTH,
                ] {
                    headers.remove(k);
                }
                let range = format!("bytes */{len}");
                headers.insert(header::CONTENT_RANGE, range.parse().unwrap());
                *resp.headers_mut() = headers;
                return Some(resp);
            }
        };
        *resp.headers_mut() = v.headers.clone();
        Some(resp)
    }
}

fn status(code: StatusCode) -> Response {
    let mut r = Response::new(Body::empty());
    *r.status_mut() = code;
    r
}

/// Whether ServeDir would send the .br copy: of the codings it knows (br, identity; the
/// rest, `*` included, it ignores), the one with the highest q-value above 0, br winning
/// a tie. An item whose parameter isn't a valid q-value is dropped, so `br;` means plain.
fn prefers_br(h: &HeaderMap) -> bool {
    let mut best: Option<(u16, bool)> = None;
    let items = (h.get_all(header::ACCEPT_ENCODING).iter())
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(','));
    for item in items {
        let mut item = item.splitn(2, ';');
        let coding = item.next().unwrap_or("").trim();
        let br = if coding.eq_ignore_ascii_case("br") {
            true
        } else if coding.eq_ignore_ascii_case("identity") {
            false
        } else {
            continue;
        };
        let q = match item.next() {
            None => 1000,
            Some(q) => match qvalue(q.trim()) {
                Some(q) => q,
                None => continue,
            },
        };
        if q > 0 && best.is_none_or(|b| (q, br) > b) {
            best = Some((q, br));
        }
    }
    best.is_some_and(|(_, br)| br)
}

/// `q=0.5` as 500 (0 to 1000; at most three decimals, as RFC 9110 allows).
fn qvalue(s: &str) -> Option<u16> {
    let rest = s.strip_prefix(['q', 'Q'])?.strip_prefix('=')?;
    let (int, frac) = rest.split_once('.').unwrap_or((rest, ""));
    let mut q = match int {
        "0" => 0,
        "1" => 1000,
        _ => return None,
    };
    if frac.len() > 3 || !frac.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    for (b, scale) in frac.bytes().zip([100, 10, 1]) {
        q += scale * u16::from(b - b'0');
    }
    (q <= 1000).then_some(q)
}

/// Whether any entity tag in a list (`"a", W/"b"`) satisfies `f`. Commas inside quotes
/// don't split.
fn any_etag(list: &[u8], mut f: impl FnMut(&[u8]) -> bool) -> bool {
    let mut quoted = false;
    let mut start = 0;
    for (i, &b) in list.iter().enumerate() {
        match b {
            b'"' => quoted = !quoted,
            b',' if !quoted => {
                let tag = list[start..i].trim_ascii();
                if !tag.is_empty() && f(tag) {
                    return true;
                }
                start = i + 1;
            }
            _ => {}
        }
    }
    let tag = list[start..].trim_ascii();
    !tag.is_empty() && f(tag)
}

/// An entity tag without its weak marker (If-None-Match compares weakly).
fn weak(tag: &[u8]) -> &[u8] {
    tag.strip_prefix(b"W/").unwrap_or(tag)
}

/// Whether a Range may apply: no If-Range, or one naming this version (an ETag compared
/// strongly, or exactly the Last-Modified date). Otherwise the whole file is sent.
fn if_range_holds(h: &HeaderMap, v: &Variant) -> bool {
    let Some(cond) = h.get(header::IF_RANGE) else {
        return true;
    };
    let cond = cond.as_bytes().trim_ascii();
    if cond.starts_with(b"\"") || cond.starts_with(b"W/") {
        return cond == v.etag.as_bytes();
    }
    (std::str::from_utf8(cond).ok()).and_then(|d| d.parse::<HttpDate>().ok())
        == Some(v.last_modified)
}

/// The byte range a Range header asks for, None for the whole file, Err for a 416.
/// RFC 9110 decides wherever it says something, not ServeDir (which still uses the 0.4
/// line of the parser, http-range-header; ours is 1.x):
/// - units are case-insensitive (14.1), leading zeros (14.1.1) and empty list members
///   (5.6.1.2) are allowed, as is a space after `=` (the example in 14.1.2), a suffix
///   longer than the file is all of it, and an end or suffix too big for 64 bits means
///   "to the end" (both 14.1.2). ServeDir: 416 for each;
/// - a unit other than bytes is ignored (14.2, a MUST; ServeDir: 416);
/// - in a list, members that can't be satisfied (past the end, or `-0`) are dropped
///   (14.1.1, 14.2). One member left is served as a plain 206; several get the whole
///   file, since a server may ignore Range and multipart is not worth having here; none
///   left is a 416, as for a single range (14.2, a SHOULD);
/// - a header that is not a ranges-specifier (malformed or reversed members, `bytes =`)
///   is a 416: 14.2 lets a server ignore or reject it, and we reject;
/// - a header the parser turns away for its size is ignored (14.2, always allowed),
///   since it may be valid and a 416 would say it can't be satisfied: a number (any
///   token) over 30 characters, 16 or more empty or malformed members, over 100 members,
///   ranges overlapping more than once. Size is checked as the parser goes, so a header
///   that is both oversized and malformed or out of reach can get either answer;
/// - on an empty file a range naming a position, or `-0`, is a 416 (ServeDir:
///   `206 bytes 0-0/0`), and a non-zero suffix, the one form 14.1.2 calls satisfiable
///   there, selects no bytes, so the whole (empty) file is sent (14.2 lets a server
///   ignore Range when there is no content).
///
/// Anything else the parser might report one day is ignored: that is always allowed,
/// where a 416 for a header that could be served is not.
fn byte_range(spec: &str, len: usize) -> Option<Result<RangeInclusive<usize>, ()>> {
    use http_range_header::RangeUnsatisfiableError::{Invalid, Unsatisfiable};
    let unit = spec.trim_start().split('=').next().unwrap_or("").trim();
    if !unit.eq_ignore_ascii_case("bytes") {
        return None;
    }
    let ranges =
        http_range_header::parse_range_header(spec).and_then(|parsed| parsed.validate(len as u64));
    match ranges.as_deref() {
        Ok([r]) => Some(Ok(*r.start() as usize..=*r.end() as usize)),
        Err(Invalid(_) | Unsatisfiable) => Some(Err(())),
        // several ranges, none to slice (the empty file's suffix), or turned away for size
        Ok(_) | Err(_) => None,
    }
}

/// A file to hold.
struct Found {
    url: String,
    /// with its .br copy
    size: u64,
    has_br: bool,
}

/// Every file under `dir` to hold, skipping dotfiles and the .br copies themselves; a
/// file that can't be held goes in `problems` (startup stops on any).
fn walk(root: &Path, dir: &Path, out: &mut Vec<Found>, problems: &mut Vec<String>) {
    let entries = match std::fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(e) => return problems.push(format!("{}: {e}", dir.display())),
    };
    for entry in entries {
        let entry = match entry {
            Ok(entry) => entry,
            Err(e) => {
                problems.push(format!("{}: {e}", dir.display()));
                continue;
            }
        };
        let path = entry.path();
        let Some(name) = entry.file_name().to_str().map(str::to_string) else {
            problems.push(format!("{}: name is not UTF-8", path.display()));
            continue;
        };
        if name.starts_with('.') {
            continue;
        }
        // (not followed: a symlink is a problem, not its target)
        let meta = match entry.metadata() {
            Ok(meta) => meta,
            Err(e) => {
                problems.push(format!("{}: {e}", path.display()));
                continue;
            }
        };
        if meta.is_dir() {
            walk(root, &path, out, problems);
            continue;
        }
        if let Some(base) = name.strip_suffix(".br") {
            // served with its file; one with no file beside it is a mistake
            if !std::fs::symlink_metadata(dir.join(base)).is_ok_and(|m| m.is_file()) {
                problems.push(format!(
                    "{}: a .br copy with no file beside it",
                    path.display()
                ));
            }
            continue;
        }
        let url = match path.strip_prefix(root) {
            Ok(rel) => format!("/{}", rel.to_string_lossy()),
            Err(_) => continue,
        };
        if !meta.is_file() {
            problems.push(format!("{url}: not a regular file (a symlink?)"));
        } else if !(url.bytes()).all(|b| b.is_ascii_alphanumeric() || b"/-_.~".contains(&b)) {
            problems.push(format!(
                "{url}: a URL would percent-encode this name; use only A-Z a-z 0-9 - _ . ~"
            ));
        } else {
            let br = match std::fs::symlink_metadata(dir.join(format!("{name}.br"))) {
                Ok(m) if m.is_file() => Some(m.len()),
                Ok(_) => {
                    problems.push(format!("{url}.br: not a regular file (a symlink?)"));
                    continue;
                }
                Err(_) => None,
            };
            out.push(Found {
                url,
                size: meta.len() + br.unwrap_or(0),
                has_br: br.is_some(),
            });
        }
    }
}

/// The file at `path`, memory-mapped read-only (`len` is the size it was just read at).
fn map(path: &Path, len: usize) -> Result<Bytes, String> {
    let file = std::fs::File::open(path).map_err(|e| format!("opening to map: {e}"))?;
    // SAFETY: the map is sound only while nothing writes to or truncates the file (a
    // changed page would change bytes behind a `&[u8]`; a truncated one would SIGBUS).
    // Nothing Rust can check. It is this module's premise: a Cache is only loaded for a
    // document root that stays fixed while the process runs. In the image the files are
    // root's and the server is not, nothing else runs in a `FROM scratch` container, and
    // a deploy replaces the container. Outside it, running without SITE_DEV=1 against a
    // tree that build scripts are rewriting breaks the premise; use dev mode (which
    // loads no Cache) for that.
    let mapped = unsafe { memmap2::Mmap::map(&file) }.map_err(|e| format!("mapping: {e}"))?;
    if mapped.len() != len {
        return Err(format!(
            "changed size while loading ({len} to {})",
            mapped.len()
        ));
    }
    Ok(Bytes::from_owner(mapped))
}

/// ServeDir's 200 response for `url`, kept as headers and body.
async fn capture(root: &Path, url: &str, br: bool) -> Result<Variant, String> {
    let mut req = Request::builder().uri(url);
    if br {
        req = req.header(header::ACCEPT_ENCODING, "br");
    }
    let req = req.body(Body::empty()).map_err(|e| e.to_string())?;
    let Ok(resp) = ServeDir::new(root)
        .precompressed_br()
        .append_index_html_on_directories(false)
        .oneshot(req)
        .await;
    if resp.status() != StatusCode::OK {
        return Err(format!("ServeDir answered {}", resp.status()));
    }
    let (parts, body) = resp.into_parts();
    let body = to_bytes(Body::new(body), usize::MAX)
        .await
        .map_err(|e| format!("reading: {e}"))?;
    // An exact-size copy: to_bytes grows its buffer by doubling, and would keep the slack.
    let body = Bytes::copy_from_slice(&body);
    let header_value = |name| parts.headers.get(&name).ok_or(format!("no {name} header"));
    let etag = header_value(header::ETAG)?.clone();
    let last_modified = (header_value(header::LAST_MODIFIED)?.to_str().ok())
        .and_then(|v| v.parse().ok())
        .ok_or("unparseable Last-Modified")?;
    Ok(Variant {
        headers: parts.headers,
        body,
        etag,
        last_modified,
    })
}
