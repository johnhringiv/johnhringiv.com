//! Small static files held in memory, so the common requests (CSS, JS, the sprite, icons,
//! thumbnails) skip the disk. ServeDir does each file operation (open, metadata, read)
//! on tokio's blocking thread pool, as Linux has no async file I/O outside io_uring;
//! those hops capped a small file at ~4.5k req/s, where a response from memory runs at
//! the pages' speed.
//!
//! Each file's responses are captured at startup by asking ServeDir itself (plain, and
//! br when there is a .br copy), so the headers (Content-Type, ETag, Last-Modified,
//! Content-Encoding) are ServeDir's own. Only the plain cases are answered here: GET or
//! HEAD, a 304 on a matching If-None-Match or If-Modified-Since. Anything less common
//! (Range, If-Match, q-values or `*` in Accept-Encoding, ...) returns None and
//! goes to ServeDir as before. Not used in dev mode, where files change under the server.

use std::collections::HashMap;
use std::path::Path;

use axum::body::{Body, Bytes, to_bytes};
use axum::extract::Request;
use axum::http::{HeaderMap, HeaderValue, Method, StatusCode, header};
use axum::response::Response;
use httpdate::HttpDate;
use tower::ServiceExt;
use tower_http::services::ServeDir;

/// Files up to this size are held in memory, and every text asset (anything with a .br
/// copy, like the sprite): about 195 files and 5 MB of the site's 29 MB. The larger
/// images and the PDFs stay on disk.
pub const MAX_SIZE: u64 = 64 * 1024;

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
}

/// The in-memory files, keyed by URL path.
pub struct Cache {
    files: HashMap<String, Entry>,
}

impl Cache {
    /// Load every file under `root` up to MAX_SIZE or with a .br copy, skipping dotfiles
    /// and the .br copies themselves (each is loaded with its file).
    pub async fn load(root: &Path) -> Cache {
        let mut files = HashMap::new();
        let mut paths = Vec::new();
        walk(root, root, &mut paths);
        for url in paths {
            let plain = capture(root, &url, false).await;
            let br = capture(root, &url, true).await;
            let Some(plain) = plain else { continue };
            // ServeDir falls back to the plain file when there is no .br copy.
            let br = br.filter(|v| v.headers.contains_key(header::CONTENT_ENCODING));
            files.insert(url, Entry { plain, br });
        }
        Cache { files }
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

    /// The response for `req` from memory, or None to let ServeDir answer it. The path
    /// must match exactly: percent-escapes and aliases like `//x` go to ServeDir.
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

/// URL paths of the files to hold: small or with a .br copy, not a dotfile, not a .br
/// copy itself, and spelled
/// with characters a URL carries unescaped (others would arrive percent-encoded).
fn walk(root: &Path, dir: &Path, out: &mut Vec<String>) {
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
        } else if meta.is_file()
            && !name.ends_with(".br")
            && (meta.len() <= MAX_SIZE || dir.join(format!("{name}.br")).is_file())
        {
            let Ok(rel) = path.strip_prefix(root) else {
                continue;
            };
            let url = format!("/{}", rel.to_string_lossy());
            if url
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"/-_.~".contains(&b))
            {
                out.push(url);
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
    let body = to_bytes(Body::new(body), usize::MAX).await.ok()?;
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
