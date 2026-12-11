//! johnhringiv.com web server: renders the pages (askama templates + compiled-in data)
//! and serves the static files under the document root, using the build's Brotli copies.
//!
//! Environment: SITE_ROOT (default /var/www/html), PORT (default 8080), SITE_DEV=1 for
//! local development (re-reads changed files, no immutable caching).
//! `site --healthcheck` probes /health on localhost (the container HEALTHCHECK);
//! `site --version` prints the build version (generated/version.txt); `--build-info` adds
//! the compiler version.

mod data;
mod feed;
mod html;
mod pages;
mod radar;
mod render;

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::path::PathBuf;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use axum::Router;
use axum::body::Body;
use axum::extract::Request;
use axum::http::{HeaderMap, HeaderValue, Method, StatusCode, header};
use axum::middleware::{self, Next};
use axum::response::Response;
use base64::Engine;
use tower::ServiceExt;
use tower_http::services::ServeDir;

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
/// CSP for static files (pages send their own, with a nonce for the inline theme script).
const STATIC_CSP: &str = "default-src 'none'; script-src 'self' https://static.cloudflareinsights.com; style-src 'self'; img-src 'self' data:; font-src 'self'; connect-src 'self'; frame-ancestors 'self'; base-uri 'self'; form-action 'self';";
const NO_CACHE: &str = "no-cache, no-store, must-revalidate";
/// Static files whose URL carries the file's own hash (`?v=<md5>`) never change.
const IMMUTABLE: &str = "public, max-age=31536000, immutable";
/// Static files without a matching `?v=`: cache, but revalidate (Last-Modified).
const REVALIDATE: &str = "no-cache";

static VERSION: OnceLock<String> = OnceLock::new();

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
    if let Err(problems) = check_pages() {
        eprintln!("startup check failed:\n  {}", problems.join("\n  "));
        std::process::exit(1);
    }
    let port: u16 = std::env::var("PORT")
        .ok()
        .and_then(|p| p.parse().ok())
        .unwrap_or(8080);

    tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(async move {
            let listener = tokio::net::TcpListener::bind(SocketAddr::from(([0, 0, 0, 0], port)))
                .await
                .unwrap();
            let mode = if render::dev() { ", dev mode" } else { "" };
            eprintln!(
                "listening on :{port} (version {}{mode})",
                VERSION.get().unwrap()
            );
            let app = app().layer(middleware::from_fn(access_log));
            axum::serve(listener, app)
                .with_graceful_shutdown(shutdown())
                .await
                .unwrap();
        });
}

/// Render every page and the feed once: a missing snippet include (or any rendering
/// panic) stops the server at startup, so a broken image never passes the deploy's
/// health gate. Also warms the asset-hash caches.
fn check_pages() -> Result<(), Vec<String>> {
    let rendered = std::panic::catch_unwind(|| {
        for &name in data::PAGES {
            pages::render_page(name, String::new(), year());
        }
        feed::render(year());
    });
    let mut problems: Vec<String> = render::MISSING.lock().unwrap().drain(..).collect();
    if rendered.is_err() {
        problems.push("a page panicked while rendering (see above)".into());
    }
    if problems.is_empty() {
        Ok(())
    } else {
        Err(problems)
    }
}

fn app() -> Router {
    Router::new().fallback(handle)
}

async fn shutdown() {
    use tokio::signal::unix::{SignalKind, signal};
    let mut term = signal(SignalKind::terminate()).unwrap();
    let mut int = signal(SignalKind::interrupt()).unwrap();
    tokio::select! { _ = term.recv() => {}, _ = int.recv() => {} }
}

/// One line per request on stderr (`docker logs`). Health probes are skipped.
async fn access_log(req: Request, next: Next) -> Response {
    let start = Instant::now();
    let method = req.method().clone();
    let uri = req.uri().clone();
    let client = req
        .headers()
        .get("cf-connecting-ip")
        .or_else(|| req.headers().get("x-forwarded-for"))
        .and_then(|v| v.to_str().ok())
        .unwrap_or("-")
        .to_string();
    let resp = next.run(req).await;
    if !is_health(uri.path()) {
        eprintln!(
            "{client} {method} {uri} {} {}ms",
            resp.status().as_u16(),
            start.elapsed().as_millis()
        );
    }
    resp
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

/// /health answers "healthy <version>" (HAProxy, deploy.sh, the container HEALTHCHECK).
/// /nginx-health is the pre-Rust path, kept for one release so the live HAProxy check
/// and the NAS's deploy scripts work through the first Rust deploy; remove it once both
/// use /health (deploy/README.md).
fn is_health(path: &str) -> bool {
    path == "/health" || path == "/nginx-health"
}

fn security_headers(h: &mut HeaderMap) {
    for (k, v) in SECURITY_HEADERS {
        h.insert(k, HeaderValue::from_static(v));
    }
}

fn text(status: StatusCode, body: &str) -> Response {
    let mut r = Response::new(Body::from(body.to_string()));
    *r.status_mut() = status;
    r.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("text/plain; charset=utf-8"),
    );
    security_headers(r.headers_mut());
    r
}

/// A rendered page: fresh CSP nonce, never cached.
fn page(name: &'static str, status: StatusCode) -> Response {
    let nonce = nonce();
    let html = pages::render_page(name, nonce.clone(), year());
    let mut r = Response::new(Body::from(html));
    *r.status_mut() = status;
    let h = r.headers_mut();
    h.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("text/html; charset=utf-8"),
    );
    h.insert(header::CACHE_CONTROL, HeaderValue::from_static(NO_CACHE));
    h.insert(
        header::CONTENT_SECURITY_POLICY,
        HeaderValue::from_str(&page_csp(&nonce)).unwrap(),
    );
    security_headers(h);
    r
}

fn not_found() -> Response {
    page("404", StatusCode::NOT_FOUND)
}

/// 301 to a page, keeping the query string. Targets are always our own page paths.
fn redirect(to: &str, query: Option<&str>) -> Response {
    let location = match query {
        Some(q) => format!("{to}?{q}"),
        None => to.to_string(),
    };
    let mut r = text(StatusCode::MOVED_PERMANENTLY, "Moved Permanently\n");
    let h = r.headers_mut();
    // `to` is a page path ("/" or "/<ascii name>"); the query came from a valid URI.
    h.insert(
        header::LOCATION,
        HeaderValue::from_str(&location).unwrap_or(HeaderValue::from_static("/")),
    );
    h.insert(header::CACHE_CONTROL, HeaderValue::from_static(NO_CACHE));
    r
}

async fn handle(req: Request) -> Response {
    let path = req.uri().path().to_string();
    let query = req.uri().query().map(str::to_string);
    let method = req.method().clone();

    if is_health(&path) {
        return match method {
            // HAProxy's check sends OPTIONS
            Method::GET | Method::HEAD | Method::OPTIONS => {
                let mut r = text(
                    StatusCode::OK,
                    &format!("healthy {}\n", VERSION.get().map_or("", |v| v)),
                );
                r.headers_mut()
                    .insert(header::CACHE_CONTROL, HeaderValue::from_static(NO_CACHE));
                r
            }
            _ => method_not_allowed(),
        };
    }
    if method != Method::GET && method != Method::HEAD {
        return method_not_allowed();
    }

    // Old and alternate URLs of pages: /blog.php, /blog.html, /index, /index.php → clean URL.
    // Only real pages are redirect targets, so no request can redirect off-site.
    let stem = path
        .strip_suffix(".php")
        .or_else(|| path.strip_suffix(".html"))
        .unwrap_or(&path);
    if stem != path || stem == "/index" {
        let target = if stem == "/index" { "/" } else { stem };
        if pages::page_for(target).is_some() || target == "/feed" {
            return redirect(target, query.as_deref());
        }
    }

    if path == "/feed" {
        let mut r = Response::new(Body::from(feed::render(year())));
        let h = r.headers_mut();
        h.insert(
            header::CONTENT_TYPE,
            HeaderValue::from_static("application/atom+xml; charset=utf-8"),
        );
        h.insert(header::CACHE_CONTROL, HeaderValue::from_static(NO_CACHE));
        security_headers(h);
        return r;
    }
    if let Some(name) = pages::page_for(&path) {
        return page(name, StatusCode::OK);
    }
    static_file(req, &path, query.as_deref()).await
}

fn method_not_allowed() -> Response {
    let mut r = text(StatusCode::METHOD_NOT_ALLOWED, "Method Not Allowed\n");
    r.headers_mut()
        .insert(header::ALLOW, HeaderValue::from_static("GET, HEAD"));
    r
}

/// A file under the document root (ServeDir: path-safe, Range, conditional GETs, and the
/// build's .br copy when the client accepts br). Dotfiles and anything missing get the
/// 404 page.
async fn static_file(req: Request, path: &str, query: Option<&str>) -> Response {
    if path.split('/').any(|seg| seg.starts_with('.')) {
        return not_found();
    }
    let served = ServeDir::new(render::root())
        .precompressed_br()
        .append_index_html_on_directories(false)
        .oneshot(req)
        .await;
    let Ok(resp) = served;
    if !resp.status().is_success() && resp.status() != StatusCode::NOT_MODIFIED {
        if resp.status() == StatusCode::NOT_FOUND {
            return not_found();
        }
        return resp.map(Body::new);
    }
    let mut resp = resp.map(Body::new);
    let h = resp.headers_mut();
    let versioned = query
        .and_then(|q| q.split('&').find_map(|kv| kv.strip_prefix("v=")))
        .is_some_and(|v| render::md5_file(path).as_deref() == Some(v));
    let cache = if versioned && !render::dev() {
        IMMUTABLE
    } else {
        REVALIDATE
    };
    h.insert(header::CACHE_CONTROL, HeaderValue::from_static(cache));
    h.insert(header::VARY, HeaderValue::from_static("Accept-Encoding"));
    h.insert(
        header::CONTENT_SECURITY_POLICY,
        HeaderValue::from_static(STATIC_CSP),
    );
    security_headers(h);
    resp
}

#[cfg(test)]
mod tests;
