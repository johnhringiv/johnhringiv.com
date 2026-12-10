//! johnhringiv.com web server. Replaces nginx + PHP-FPM (#19): routes and headers follow
//! the old config/nginx.conf, pages render from askama templates, and static files
//! (with their build-time .br copies) are served from the document root.
//!
//! Environment: SITE_ROOT (default /var/www/html), PORT (default 8080), SITE_DEV=1 for
//! local development (re-reads changed files, no immutable caching).
//! `site --healthcheck` probes /health on localhost (for the container HEALTHCHECK);
//! `site --version` prints the build version (generated/version.txt); `--build-info` adds
//! the compiler version.

mod data;
mod feed;
mod pages;
mod php;
mod radar;
mod render;

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use axum::Router;
use axum::body::Body;
use axum::http::{HeaderMap, HeaderValue, Method, Request, StatusCode, header};
use axum::response::Response;
use base64::Engine;

const SECURITY_HEADERS: [(&str, &str); 5] = [
    ("x-frame-options", "SAMEORIGIN"),
    ("x-content-type-options", "nosniff"),
    ("referrer-policy", "strict-origin-when-cross-origin"),
    (
        "permissions-policy",
        "geolocation=(), microphone=(), camera=()",
    ),
    (
        "strict-transport-security",
        "max-age=31536000; includeSubDomains; preload",
    ),
];
/// CSP nginx sent for static files (pages send their own, with a nonce).
const STATIC_CSP: &str = "default-src 'none'; script-src 'self' https://static.cloudflareinsights.com; style-src 'self'; img-src 'self' data:; font-src 'self'; connect-src 'self'; frame-ancestors 'self'; base-uri 'self'; form-action 'self';";
const NO_CACHE: &str = "no-cache, no-store, must-revalidate";
const IMMUTABLE: &str = "public, max-age=31536000, immutable";
/// Extensions of the long-cached static location (`location ~* \.(jpg|...)$`).
const STATIC_EXTS: [&str; 14] = [
    "jpg", "jpeg", "gif", "png", "svg", "avif", "woff", "woff2", "ttf", "mp4", "webp", "ico",
    "css", "js",
];

static VERSION: OnceLock<String> = OnceLock::new();

/// Which nginx location handled a request; decides the added headers.
#[derive(Clone, Copy, PartialEq)]
enum Loc {
    Root,
    Php,
    Static,
    Bare,
}

fn main() {
    if std::env::args().any(|a| a == "--healthcheck") {
        std::process::exit(healthcheck());
    }
    let root = PathBuf::from(std::env::var("SITE_ROOT").unwrap_or_else(|_| "/var/www/html".into()));
    let version = std::fs::read_to_string(root.join("generated/version.txt")).unwrap_or_default();
    if std::env::args().any(|a| a == "--build-info") {
        // CI's run summary: what the runtime image ships (it is just this binary).
        println!("site {} ({})", version.trim(), env!("SITE_RUSTC_VERSION"));
        println!("target {}-{}", std::env::consts::ARCH, std::env::consts::OS);
        return;
    }
    if std::env::args().any(|a| a == "--version") {
        // deploy/deploy.sh reads the image's version this way (the image has no shell or cat).
        println!("{}", version.trim());
        return;
    }
    VERSION.set(version.trim().to_string()).unwrap();
    render::set_root(root);
    render::set_dev(std::env::var("SITE_DEV").is_ok_and(|v| v == "1"));
    let port: u16 = std::env::var("PORT")
        .ok()
        .and_then(|p| p.parse().ok())
        .unwrap_or(8080);

    tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(async move {
            let app = Router::new().fallback(handle);
            let listener = tokio::net::TcpListener::bind(SocketAddr::from(([0, 0, 0, 0], port)))
                .await
                .unwrap();
            let mode = if render::dev() { ", dev mode" } else { "" };
            eprintln!(
                "listening on :{port} (version {}{mode})",
                VERSION.get().unwrap()
            );
            axum::serve(listener, app)
                .with_graceful_shutdown(shutdown())
                .await
                .unwrap();
        });
}

async fn shutdown() {
    use tokio::signal::unix::{SignalKind, signal};
    let mut term = signal(SignalKind::terminate()).unwrap();
    let mut int = signal(SignalKind::interrupt()).unwrap();
    tokio::select! { _ = term.recv() => {}, _ = int.recv() => {} }
}

/// Exit status for `--healthcheck`: 0 if /health answers 200.
fn healthcheck() -> i32 {
    let port = std::env::var("PORT").unwrap_or_else(|_| "8080".into());
    let Ok(mut s) = TcpStream::connect(format!("127.0.0.1:{port}")) else {
        return 1;
    };
    let _ = s.set_read_timeout(Some(Duration::from_secs(5)));
    let _ = s.write_all(b"GET /health HTTP/1.0\r\nHost: localhost\r\n\r\n");
    let mut buf = [0u8; 32];
    let n = s.read(&mut buf).unwrap_or(0);
    if buf[..n].starts_with(b"HTTP/1.1 200") || buf[..n].starts_with(b"HTTP/1.0 200") {
        0
    } else {
        1
    }
}

fn year() -> i32 {
    time::OffsetDateTime::now_utc().year()
}

fn nonce() -> String {
    let mut bytes = [0u8; 16];
    getrandom::fill(&mut bytes).expect("getrandom");
    base64::engine::general_purpose::STANDARD.encode(bytes)
}

fn page_csp(nonce: &str) -> String {
    format!(
        "default-src 'none'; script-src 'self' https://static.cloudflareinsights.com 'nonce-{nonce}'; style-src 'self' 'unsafe-inline'; img-src 'self' data:; font-src 'self'; connect-src 'self'; manifest-src 'self'; frame-ancestors 'self'; base-uri 'self'; form-action 'self';"
    )
}

/// Builds a response with the headers nginx's `add_header` would have added in `loc`.
/// Like nginx, headers without `always` (Cache-Control) only go on 2xx/3xx responses.
fn respond(status: StatusCode, loc: Loc, content_type: &str, body: Body) -> Response {
    let mut r = Response::new(body);
    *r.status_mut() = status;
    let h = r.headers_mut();
    if !content_type.is_empty() {
        h.insert(
            header::CONTENT_TYPE,
            HeaderValue::from_str(content_type).unwrap(),
        );
    }
    let cache_ok = matches!(
        status.as_u16(),
        200 | 201 | 204 | 206 | 301 | 302 | 303 | 304 | 307 | 308
    );
    match loc {
        Loc::Bare => {}
        Loc::Root | Loc::Php | Loc::Static => {
            if cache_ok {
                // Dev mode: the browser must revalidate, or edited CSS stays cached.
                let cc = if loc == Loc::Static && !render::dev() {
                    IMMUTABLE
                } else {
                    NO_CACHE
                };
                h.insert(header::CACHE_CONTROL, HeaderValue::from_static(cc));
            }
            for (k, v) in SECURITY_HEADERS {
                h.insert(k, HeaderValue::from_static(v));
            }
            if loc != Loc::Php {
                h.insert(
                    header::CONTENT_SECURITY_POLICY,
                    HeaderValue::from_static(STATIC_CSP),
                );
            }
        }
    }
    r
}

/// nginx's built-in error/redirect page body.
fn nginx_page(status: StatusCode) -> String {
    let line = format!(
        "{} {}",
        status.as_u16(),
        status.canonical_reason().unwrap_or("")
    );
    format!(
        "<html>\r\n<head><title>{line}</title></head>\r\n<body>\r\n<center><h1>{line}</h1></center>\r\n<hr><center>nginx</center>\r\n</body>\r\n</html>\r\n"
    )
}

fn redirect(loc: Loc, to: &str) -> Response {
    let mut r = respond(
        StatusCode::MOVED_PERMANENTLY,
        loc,
        "text/html",
        Body::from(nginx_page(StatusCode::MOVED_PERMANENTLY)),
    );
    r.headers_mut()
        .insert(header::LOCATION, HeaderValue::from_str(to).unwrap());
    r
}

fn forbidden(loc: Loc) -> Response {
    respond(
        StatusCode::FORBIDDEN,
        loc,
        "text/html",
        Body::from(nginx_page(StatusCode::FORBIDDEN)),
    )
}

/// A rendered page (the old PHP location): PHP's CSP with a fresh nonce.
fn page(fname: &'static str, uri_path: &str, status: StatusCode) -> Response {
    let nonce = nonce();
    let html = pages::render_page(fname, uri_path, nonce.clone(), year());
    let mut r = respond(
        status,
        Loc::Php,
        "text/html; charset=UTF-8",
        Body::from(html),
    );
    r.headers_mut().insert(
        header::CONTENT_SECURITY_POLICY,
        HeaderValue::from_str(&page_csp(&nonce)).unwrap(),
    );
    r
}

/// `error_page 404 /includes/404.php`.
fn not_found(uri_path: &str) -> Response {
    page("404", uri_path, StatusCode::NOT_FOUND)
}

/// Decode %XX, merge slashes and resolve dot segments, as nginx does to build `$uri`.
/// None if the path climbs above the root (nginx answers 400).
fn normalize(raw: &str) -> Option<String> {
    let bytes = raw.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && i + 2 < bytes.len()
            && let Some(b) = std::str::from_utf8(&bytes[i + 1..i + 3])
                .ok()
                .and_then(|hex| u8::from_str_radix(hex, 16).ok())
        {
            decoded.push(b);
            i += 3;
            continue;
        }
        decoded.push(bytes[i]);
        i += 1;
    }
    let path = String::from_utf8(decoded).ok()?;
    let mut parts: Vec<&str> = Vec::new();
    for seg in path.split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            s => parts.push(s),
        }
    }
    let trailing = path.ends_with('/') && !parts.is_empty();
    let mut out = format!("/{}", parts.join("/"));
    if trailing {
        out.push('/');
    }
    Some(out)
}

fn ext(path: &str) -> Option<&str> {
    let name = path.rsplit('/').next()?;
    name.rsplit_once('.').map(|(_, e)| e)
}

fn mime(path: &str) -> &'static str {
    match ext(path).map(str::to_ascii_lowercase).as_deref() {
        Some("html" | "htm") => "text/html",
        Some("css") => "text/css",
        Some("xml") => "text/xml",
        Some("gif") => "image/gif",
        Some("jpeg" | "jpg") => "image/jpeg",
        Some("js") => "application/javascript",
        Some("atom") => "application/atom+xml",
        Some("txt") => "text/plain",
        Some("avif") => "image/avif",
        Some("png") => "image/png",
        Some("svg" | "svgz") => "image/svg+xml",
        Some("webp") => "image/webp",
        Some("ico") => "image/x-icon",
        Some("woff") => "font/woff",
        Some("woff2") => "font/woff2",
        Some("json") => "application/json",
        Some("pdf") => "application/pdf",
        Some("mp4") => "video/mp4",
        _ => "application/octet-stream",
    }
}

fn http_date(t: SystemTime) -> String {
    httpdate::fmt_http_date(t)
}

/// nginx's ETag: `"<mtime hex>-<size hex>"`.
fn etag(meta: &std::fs::Metadata) -> String {
    let mtime = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0);
    format!("\"{mtime:x}-{:x}\"", meta.len())
}

/// Serve a file under the root, preferring its .br copy when the client accepts br
/// (nginx brotli_static).
async fn serve_file(
    path: &Path,
    req_headers: &HeaderMap,
    loc: Loc,
    head: bool,
) -> Option<Response> {
    let meta = tokio::fs::metadata(path)
        .await
        .ok()
        .filter(|m| m.is_file())?;
    let br_path = PathBuf::from(format!("{}.br", path.display()));
    let br_meta = tokio::fs::metadata(&br_path)
        .await
        .ok()
        .filter(|m| m.is_file());
    let accepts_br = req_headers
        .get_all(header::ACCEPT_ENCODING)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(','))
        .any(|t| {
            let mut it = t.split(';');
            let name = it.next().unwrap_or("").trim();
            let q0 = it.any(|p| {
                matches!(
                    p.trim().replace(' ', "").as_str(),
                    "q=0" | "q=0.0" | "q=0.00" | "q=0.000"
                )
            });
            name.eq_ignore_ascii_case("br") && !q0
        });
    let (file, meta, encoded) = match (&br_meta, accepts_br) {
        (Some(bm), true) => (br_path.as_path(), bm.clone(), true),
        _ => (path, meta, false),
    };
    let tag = etag(&meta);
    let modified = meta.modified().ok();
    let not_modified = match req_headers
        .get(header::IF_NONE_MATCH)
        .and_then(|v| v.to_str().ok())
    {
        Some(inm) => inm.split(',').any(|t| t.trim() == tag || t.trim() == "*"),
        None => match (
            req_headers
                .get(header::IF_MODIFIED_SINCE)
                .and_then(|v| v.to_str().ok()),
            modified,
        ) {
            (Some(ims), Some(m)) => httpdate::parse_http_date(ims)
                .map(|t| http_date(t) == http_date(m))
                .unwrap_or(false),
            _ => false,
        },
    };
    let (status, body) = if not_modified {
        (StatusCode::NOT_MODIFIED, Body::empty())
    } else if head {
        (StatusCode::OK, Body::empty())
    } else {
        (
            StatusCode::OK,
            Body::from(tokio::fs::read(file).await.ok()?),
        )
    };
    let mut r = respond(status, loc, mime(&path.display().to_string()), body);
    let h = r.headers_mut();
    if status == StatusCode::OK {
        h.insert(header::CONTENT_LENGTH, HeaderValue::from(meta.len()));
    }
    if let Some(m) = modified {
        h.insert(
            header::LAST_MODIFIED,
            HeaderValue::from_str(&http_date(m)).unwrap(),
        );
    }
    h.insert(header::ETAG, HeaderValue::from_str(&tag).unwrap());
    // brotli_static with gzip_vary sends Vary on every static file, .br copy or not.
    h.insert(header::VARY, HeaderValue::from_static("Accept-Encoding"));
    if encoded {
        h.insert(header::CONTENT_ENCODING, HeaderValue::from_static("br"));
    } else {
        h.insert(header::ACCEPT_RANGES, HeaderValue::from_static("bytes"));
    }
    Some(r)
}

/// Pages are the old PHP scripts: `/name` → name.php.
fn page_for(name: &str) -> Option<&'static str> {
    pages::PAGES
        .iter()
        .copied()
        .find(|p| *p == name && *p != "404")
}

async fn handle(req: Request<Body>) -> Response {
    let head = req.method() == Method::HEAD;
    let raw = req
        .uri()
        .path_and_query()
        .map(|p| p.as_str().to_string())
        .unwrap_or_else(|| "/".into());
    let raw_path = req.uri().path().to_string();
    let query = req.uri().query().map(str::to_string);
    let Some(uri) = normalize(&raw_path) else {
        return respond(
            StatusCode::BAD_REQUEST,
            Loc::Bare,
            "text/html",
            Body::from(nginx_page(StatusCode::BAD_REQUEST)),
        );
    };
    let headers = req.headers().clone();
    let mut resp = route(&uri, &raw, &raw_path, query.as_deref(), &headers, head).await;
    if head {
        *resp.body_mut() = Body::empty();
    }
    resp
}

async fn route(
    uri: &str,
    raw: &str,
    raw_path: &str,
    query: Option<&str>,
    headers: &HeaderMap,
    head: bool,
) -> Response {
    let root = render::root();
    let file = |p: &str| root.join(p.trim_start_matches('/'));
    let ext_lower = ext(uri).map(str::to_ascii_lowercase);

    // Regex locations, in config order: \.php$, static extensions, dotfiles, fpm status.
    if uri.ends_with(".php") {
        // if ($request_uri ~ ^/([^?]*)\.php($|\?)) { return 301 /$1$is_args$args; }
        if let Some(stripped) = raw_path.strip_suffix(".php") {
            let mut to = stripped.to_string();
            if let Some(q) = query {
                to.push('?');
                to.push_str(q);
            }
            return redirect(Loc::Php, &to);
        }
        return not_found(raw_path);
    }
    if ext_lower
        .as_deref()
        .is_some_and(|e| STATIC_EXTS.contains(&e))
    {
        return match serve_file(&file(uri), headers, Loc::Static, head).await {
            Some(r) => r,
            None => not_found(raw_path),
        };
    }
    if uri.contains("/.") {
        return forbidden(Loc::Bare);
    }
    if uri == "/fpm-status" || uri == "/fpm-ping" {
        return forbidden(Loc::Bare);
    }

    // Health check: "healthy <version>" for HAProxy, deploy.sh and the container
    // HEALTHCHECK. /nginx-health is the pre-Rust path, kept for one release so the live
    // HAProxy check and the NAS's deploy scripts keep working through the first Rust
    // deploy; remove it once both use /health.
    if uri == "/health" || uri.starts_with("/nginx-health") {
        let body = format!("healthy {}\n", VERSION.get().unwrap());
        return respond(StatusCode::OK, Loc::Bare, "text/plain", Body::from(body));
    }
    if uri.starts_with("/includes") {
        return not_found(raw_path);
    }

    // location / : the .html and /index redirects, then try_files $uri $uri/ $uri.html $uri.php
    if let Some(stripped) = raw.strip_suffix(".html") {
        return redirect(Loc::Root, stripped);
    }
    if raw == "/index" {
        return redirect(Loc::Root, "/");
    }
    let path = file(uri);
    if path.is_file()
        && let Some(r) = serve_file(&path, headers, Loc::Root, head).await
    {
        return r;
    }
    if path.is_dir() {
        // index index.php index.html
        if uri == "/" {
            return page("index", raw_path, StatusCode::OK);
        }
        return forbidden(Loc::Root);
    }
    let html = PathBuf::from(format!("{}.html", path.display()));
    if html.is_file()
        && let Some(r) = serve_file(&html, headers, Loc::Root, head).await
    {
        return r;
    }
    match uri.strip_prefix('/').and_then(page_for) {
        Some(name) => page(name, raw_path, StatusCode::OK),
        None if uri == "/feed" => {
            let body = feed::render(year());
            respond(
                StatusCode::OK,
                Loc::Php,
                "application/atom+xml; charset=utf-8",
                Body::from(body),
            )
        }
        None => not_found(raw_path),
    }
}
