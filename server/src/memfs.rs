//! The static files, held in memory: the document root is fixed for the life of the
//! process (a deploy is a new container), so it is read once at startup. The map is then
//! the document root for everything outside dev mode: page rendering reads hashes, image
//! sizes and snippets from it (`render.rs`), and it is the whitelist of static URLs, so
//! a path that isn't a key gets the 404 page without touching the disk. ServeDir does each file operation (open, metadata, each 64 KiB
//! read) on tokio's blocking thread pool, as Linux has no async file I/O outside
//! io_uring; those hops held a small file to ~6k req/s and a 430 KB photo to ~2.4k,
//! against ~65k and ~49k from memory.
//!
//! Each file's responses are captured at startup by asking ServeDir itself (plain, and
//! br when there is a .br copy), so the headers (Content-Type, ETag, Last-Modified,
//! Content-Encoding) are ServeDir's own. Only the plain cases are answered here: GET or
//! HEAD, a 304 on a matching If-None-Match or If-Modified-Since. Anything less common
//! for a listed file (Range, If-Match, q-values or `*` in Accept-Encoding, ...) returns
//! None and goes to ServeDir. Not used in dev mode, where files change under the server.
//!
//! Memory is what the files take (about 28 MiB with the .br copies), up to a cap: a site
//! over it stops the server at startup, failing CI and the deploy's health gate, rather
//! than quietly serving from disk.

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
    /// why not if together they come to more than `cap_mb` MiB.
    pub async fn load(root: &Path, cap_mb: u64) -> Result<Cache, String> {
        let mut found = Vec::new();
        walk(root, root, &mut found);
        let total: u64 = found.iter().map(|(_, size)| size).sum();
        if total > cap_mb << 20 {
            found.sort_by(|a, b| b.1.cmp(&a.1));
            let largest: Vec<String> = (found.iter().take(5))
                .map(|(url, size)| format!("{url} {:.1} MiB", *size as f64 / 1048576.0))
                .collect();
            return Err(format!(
                "static files total {:.1} MiB, over the {cap_mb} MiB cap (raise it with \
                 SITE_MEMORY_MB); largest: {}",
                total as f64 / 1048576.0,
                largest.join(", ")
            ));
        }
        let mut files = HashMap::new();
        for (url, _) in found {
            let plain = capture(root, &url, false).await;
            let br = capture(root, &url, true).await;
            let Some(plain) = plain else { continue };
            // ServeDir falls back to the plain file when there is no .br copy.
            let br = br.filter(|v| v.headers.contains_key(header::CONTENT_ENCODING));
            let md5 = crate::render::md5_hex(&plain.body);
            let size = (imagesize::blob_size(&plain.body).ok()).map(|s| (s.width, s.height));
            files.insert(
                url,
                Entry {
                    plain,
                    br,
                    md5,
                    size,
                },
            );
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
/// header has something this doesn't model (`*`, identity, a q-value on br): ServeDir
/// answers those, including its 406. Browsers and Cloudflare send plain lists.
fn accepts_br(accept: &str) -> Option<bool> {
    let mut br = false;
    for item in accept.split(',') {
        let (coding, params) = item.split_once(';').unwrap_or((item, ""));
        let coding = coding.trim();
        if coding == "*" || coding.eq_ignore_ascii_case("identity") {
            return None;
        }
        if coding.eq_ignore_ascii_case("br") {
            if !params.is_empty() {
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

/// URL path and size (with its .br copy) of each file to hold: not a dotfile or a .br
/// copy itself, and spelled with characters a URL carries unescaped (others would
/// arrive percent-encoded, and go to ServeDir).
fn walk(root: &Path, dir: &Path, out: &mut Vec<(String, u64)>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some(name) = name.to_str() else { continue };
        if name.starts_with('.') {
            continue;
        }
        let Ok(meta) = entry.metadata() else { continue };
        let path = entry.path();
        if meta.is_dir() {
            walk(root, &path, out);
        } else if meta.is_file() && !name.ends_with(".br") {
            let Ok(rel) = path.strip_prefix(root) else {
                continue;
            };
            let url = format!("/{}", rel.to_string_lossy());
            if url
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"/-_.~".contains(&b))
            {
                let br = std::fs::metadata(dir.join(format!("{name}.br")));
                out.push((url, meta.len() + br.map_or(0, |m| m.len())));
            }
        }
    }
}

/// ServeDir's 200 response for `url`, kept as headers and body.
async fn capture(root: &Path, url: &str, br: bool) -> Option<Variant> {
    let mut req = Request::builder().uri(url);
    if br {
        req = req.header(header::ACCEPT_ENCODING, "br");
    }
    let resp = ServeDir::new(root)
        .precompressed_br()
        .append_index_html_on_directories(false)
        .oneshot(req.body(Body::empty()).ok()?)
        .await
        .ok()?;
    if resp.status() != StatusCode::OK {
        return None;
    }
    let (parts, body) = resp.into_parts();
    // An exact-size copy: to_bytes grows its buffer by doubling, and would keep the slack.
    let body = Bytes::copy_from_slice(&to_bytes(Body::new(body), usize::MAX).await.ok()?);
    let etag = parts.headers.get(header::ETAG)?.clone();
    let last_modified = (parts.headers.get(header::LAST_MODIFIED)?.to_str().ok())?
        .parse()
        .ok()?;
    Some(Variant {
        headers: parts.headers,
        body,
        etag,
        last_modified,
    })
}
