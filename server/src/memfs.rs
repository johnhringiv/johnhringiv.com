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
//! Content-Encoding) are ServeDir's own. Only the plain cases are answered here: GET or
//! HEAD, a 304 on a matching If-None-Match or If-Modified-Since. Anything less common
//! for a listed file (Range, If-Match, q-values or `*` in Accept-Encoding, ...) returns
//! None and goes to ServeDir. Not used in dev mode, where files change under the server.
//!
//! Memory is what the files take (about 28 MiB with the .br copies), up to a cap. A site
//! over it, or a file that can't be held (a symlink, an unreadable file, a name a URL
//! would percent-encode), stops the server at startup, failing CI and the deploy's
//! health gate, rather than quietly serving from disk or 404ing in production only.
//! Dotfiles are never served.

use std::collections::HashMap;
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
            found.sort_by(|a, b| b.size.cmp(&a.size));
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
            let plain = match capture(root, &f.url, false).await {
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

    /// Bytes held, both encodings.
    pub fn bytes(&self) -> usize {
        (self.files.values())
            .map(|e| e.plain.body.len() + e.br.as_ref().map_or(0, |v| v.body.len()))
            .sum()
    }

    /// The file at a site path (`/img/x.png`; render helpers may leave off the slash).
    fn entry(&self, rel: &str) -> Option<&Entry> {
        match rel.strip_prefix('/') {
            Some(_) => self.files.get(rel),
            None => self.files.get(&format!("/{rel}")),
        }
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

    /// The response for `req` from memory, or None to let ServeDir answer it. Only for a
    /// listed path (`contains`), matched exactly: the caller sends anything else, like
    /// `//x` or a percent-escape, to the 404 page.
    pub fn serve(&self, req: &Request) -> Option<Response> {
        let entry = self.files.get(req.uri().path())?;
        let h = req.headers();
        let rare = [
            header::RANGE,
            header::IF_RANGE,
            header::IF_MATCH,
            header::IF_UNMODIFIED_SINCE,
        ];
        if rare.iter().any(|k| h.contains_key(k)) {
            return None;
        }
        let mut accept = h.get_all(header::ACCEPT_ENCODING).iter();
        let br = match (accept.next(), accept.next()) {
            (None, _) => false,
            (Some(v), None) => accepts_br(v.to_str().ok()?)?,
            (Some(_), Some(_)) => return None,
        };
        let v = match (br, &entry.br) {
            (true, Some(br)) => br,
            _ => &entry.plain,
        };
        // ServeDir's order (RFC 9110 §13.2.2): If-None-Match, else If-Modified-Since.
        let not_modified = if let Some(inm) = h.get(header::IF_NONE_MATCH) {
            let inm = inm.as_bytes();
            if inm.is_empty() || inm.contains(&b',') || inm.trim_ascii() == b"*" {
                return None;
            }
            weak(inm.trim_ascii()) == weak(v.etag.as_bytes())
        } else if let Some(ims) = h.get(header::IF_MODIFIED_SINCE) {
            // An unparseable date is ignored, as ServeDir does.
            (ims.to_str().ok())
                .and_then(|s| s.parse::<HttpDate>().ok())
                .is_some_and(|since| since >= v.last_modified)
        } else {
            false
        };

        if not_modified {
            let mut r = Response::new(Body::empty());
            *r.status_mut() = StatusCode::NOT_MODIFIED;
            for k in [header::ETAG, header::LAST_MODIFIED] {
                if let Some(value) = v.headers.get(&k) {
                    r.headers_mut().insert(k, value.clone());
                }
            }
            return Some(r);
        }
        let body = if req.method() == Method::HEAD {
            Body::empty()
        } else {
            Body::from(v.body.clone())
        };
        let mut resp = Response::new(body);
        *resp.headers_mut() = v.headers.clone();
        Some(resp)
    }
}

/// Whether ServeDir would pick the .br copy for this Accept-Encoding, or None when the
/// header has something this doesn't model (`*`, identity, any parameter on br, even an
/// empty `br;`): ServeDir answers those. Browsers and Cloudflare send plain lists.
fn accepts_br(accept: &str) -> Option<bool> {
    let mut br = false;
    for item in accept.split(',') {
        let coding = item.split(';').next().unwrap_or("");
        let coding = coding.trim();
        if coding == "*" || coding.eq_ignore_ascii_case("identity") {
            return None;
        }
        if coding.eq_ignore_ascii_case("br") {
            if item.contains(';') {
                return None;
            }
            br = true;
        }
    }
    Some(br)
}

/// An entity tag without its weak marker (If-None-Match compares weakly).
fn weak(tag: &[u8]) -> &[u8] {
    tag.strip_prefix(b"W/").unwrap_or(tag)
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
        if name.ends_with(".br") {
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
            let br = std::fs::metadata(dir.join(format!("{name}.br")));
            out.push(Found {
                url,
                size: meta.len() + br.as_ref().map_or(0, |m| m.len()),
                has_br: br.is_ok(),
            });
        }
    }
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
