//! johnhringiv.com web server: renders the pages (askama templates + compiled-in data)
//! and serves the static files under the document root, using the build's Brotli copies.
//!
//! Environment: SITE_ROOT (default /var/www/html), PORT (default 8080), SITE_DEV=1 for
//! local development (re-reads changed files, no immutable caching), SITE_MEMORY_MB to
//! raise the cap on static files held in memory (default 128).
//! `site --healthcheck` probes /health on localhost (the container HEALTHCHECK);
//! `site --version` prints the build version (generated/version.txt); `--build-info` adds
//! the compiler version; `site --manifest` prints, as JSON, the icons, images, OG images
//! and pages the site uses (the build scripts' input; needs no document root).

mod data;
mod feed;
mod html;
mod log;
mod memfs;
mod pages;
mod prerender;
mod radar;
mod render;

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::path::PathBuf;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};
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
/// Set on SIGTERM: /health answers 503 so HAProxy fails over before the server stops.
static DRAINING: AtomicBool = AtomicBool::new(false);

// musl's allocator serialises threads on a global lock: with it, pages rendered 4-14x
// slower under 10 concurrent requests (/blog 1.6k vs 24k req/s). jemalloc matched
// mimalloc's speed and held 15 MiB after a load test where mimalloc kept 87 MiB.
#[global_allocator]
static GLOBAL: tikv_jemallocator::Jemalloc = tikv_jemallocator::Jemalloc;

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
    if std::env::args().any(|a| a == "--manifest") {
        render::set_root(root);
        print!("{}", manifest());
        return;
    }
    VERSION.set(version.trim().to_string()).unwrap();
    render::set_root(root);
    render::set_dev(std::env::var("SITE_DEV").is_ok_and(|v| v == "1"));
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .unwrap();
    // The files go into memory first: the startup check renders against that copy.
    let mode = if render::dev() {
        ", dev mode".to_string()
    } else {
        let files = runtime
            .block_on(memfs::Cache::load(render::root(), memory_cap()))
            .unwrap_or_else(|e| {
                eprintln!("startup check failed: {e}");
                std::process::exit(1);
            });
        let mode = format!(
            ", {} files in memory or mapped, {} KiB",
            files.len(),
            files.bytes() >> 10
        );
        memfs::install(files);
        mode
    };
    if let Err(problems) = check_pages() {
        eprintln!("startup check failed:\n  {}", problems.join("\n  "));
        std::process::exit(1);
    }
    // Production renders each page once, here; dev mode renders per request.
    if !render::dev() {
        prerender::install(year(), &nonce());
    }
    let port: u16 = std::env::var("PORT")
        .ok()
        .and_then(|p| p.parse().ok())
        .unwrap_or(8080);

    runtime.block_on(async move {
        let listener = tokio::net::TcpListener::bind(SocketAddr::from(([0, 0, 0, 0], port)))
            .await
            .unwrap();
        eprintln!(
            "listening on :{port} (version {}{mode})",
            VERSION.get().unwrap()
        );
        log::init();
        serve(listener, app().layer(middleware::from_fn(access_log))).await;
    });
    // Connections still open after the shutdown deadline end here, so no request logs
    // after the flush.
    runtime.shutdown_timeout(Duration::from_millis(100));
    log::flush();
}

/// SITE_MEMORY_MB, the cap on the static files held in memory (memfs::DEFAULT_CAP_MB if
/// unset). Anything but a whole number stops the server.
fn memory_cap() -> u64 {
    match std::env::var("SITE_MEMORY_MB") {
        Err(_) => memfs::DEFAULT_CAP_MB,
        Ok(v) => v.parse().unwrap_or_else(|_| {
            eprintln!("SITE_MEMORY_MB={v:?} is not a whole number of MiB");
            std::process::exit(1);
        }),
    }
}

/// How long a client may take to send a request's headers before the connection is
/// closed. hyper also runs this timer while a keep-alive connection sits idle, so it is
/// the idle timeout too: keep it above HAProxy's idle reuse window (nginx's
/// keepalive_timeout was 65 s), or a reused connection can be closed under a request.
const HEADER_READ_TIMEOUT: Duration = Duration::from_secs(60);
/// After SIGTERM the server keeps serving this long with /health failing, so HAProxy
/// (a check every second, down after 3 failures) moves traffic to the other container
/// before this one stops accepting connections (about 3 s; the rest is margin).
const DRAIN: Duration = Duration::from_secs(5);
/// Then in-flight requests get this long to finish before the process exits anyway, so
/// a stuck client can't turn a clean stop into a SIGKILL (which Synology reports as
/// "stopped unexpectedly"). DRAIN + this stays under deploy.sh's `--stop-timeout`.
const SHUTDOWN_DEADLINE: Duration = Duration::from_secs(5);

/// HTTP/1.1 server loop (hyper) with a header-read timeout and a bounded graceful
/// shutdown. HTTP/2 isn't needed: HAProxy speaks HTTP/1.1 to the backends.
async fn serve(listener: tokio::net::TcpListener, app: Router) {
    use hyper_util::rt::{TokioIo, TokioTimer};
    use hyper_util::server::graceful::GracefulShutdown;
    use hyper_util::service::TowerToHyperService;

    let mut http = hyper::server::conn::http1::Builder::new();
    http.timer(TokioTimer::new())
        .header_read_timeout(HEADER_READ_TIMEOUT);
    let graceful = GracefulShutdown::new();
    let mut stop = std::pin::pin!(shutdown());
    loop {
        tokio::select! {
            accepted = listener.accept() => {
                // An accept error (fd exhaustion, say) would repeat at once: back off
                // as axum::serve does instead of spinning.
                let Ok((stream, _)) = accepted else {
                    tokio::time::sleep(Duration::from_millis(100)).await;
                    continue;
                };
                // Without TCP_NODELAY a response written in two parts (headers, then a
                // small file body) waits ~40 ms on the client's delayed ACK (Nagle).
                // axum::serve sets it too.
                let _ = stream.set_nodelay(true);
                let conn = http.serve_connection(TokioIo::new(stream), TowerToHyperService::new(app.clone()));
                let conn = graceful.watch(conn);
                tokio::spawn(async move {
                    let _ = conn.await;
                });
            }
            _ = &mut stop => break,
        }
    }
    drop(listener);
    tokio::select! {
        _ = graceful.shutdown() => {}
        _ = tokio::time::sleep(SHUTDOWN_DEADLINE) => log::line(format!("shutdown: connections still open after {SHUTDOWN_DEADLINE:?}; exiting")),
    }
}

/// Render every page and the feed once, recording what they use. A missing include,
/// versioned asset or og:image, an icon absent from the sprite, or any rendering panic
/// stops the server at startup, so a broken image never passes the deploy's health gate.
/// The versioned URLs the pages emit become the only URLs served `immutable`.
fn check_pages() -> Result<(), Vec<String>> {
    let (usage, rendered) = render_all();
    let mut problems: Vec<String> = render::MISSING.lock().unwrap().drain(..).collect();
    if rendered.is_err() {
        problems.push("a page panicked while rendering (see above)".into());
    }
    if !render::dev() {
        let sprite = render::read_text("/generated/sprite.svg").unwrap_or_default();
        for icon in &usage.icons {
            if !sprite.contains(&format!("id=\"{icon}\"")) {
                problems.push(format!("icon {icon:?} is not in generated/sprite.svg"));
            }
        }
    }
    render::set_immutable(usage.versioned);
    if problems.is_empty() {
        Ok(())
    } else {
        Err(problems)
    }
}

/// Render every page and the feed with usage recording on.
fn render_all() -> (render::Usage, std::thread::Result<()>) {
    render::start_recording();
    let rendered = std::panic::catch_unwind(|| {
        for &name in data::PAGES {
            pages::render_page(name, String::new(), year());
        }
        feed::render(year());
    });
    (render::finish_recording(), rendered)
}

/// `site --manifest`: what the pages use, for scripts/generate_sprite.py (icons),
/// scripts/generate_images_build.py (images, OG images, sizes) and scripts/sitemap.py
/// (pages). Rendering needs no assets, so this runs before any are built.
fn manifest() -> String {
    use serde_json::json;
    let (usage, rendered) = render_all();
    if rendered.is_err() {
        eprintln!("a page panicked while rendering");
        std::process::exit(1);
    }
    let images: Vec<_> = (usage.images.iter())
        .map(|(src, preset)| json!({ "src": src, "preset": preset }))
        .collect();
    let presets: Vec<_> = (render::RESPONSIVE_WIDTHS.iter())
        .map(|(name, widths)| json!({ "name": name, "widths": widths }))
        .collect();
    let pages: Vec<_> = (data::PAGES.iter().filter(|p| **p != "404"))
        .map(|&name| {
            json!({
                "name": name,
                "path": if name == "index" { "/".into() } else { format!("/{name}") },
                "post_modified": data::post(name).map(|p| p.modified),
            })
        })
        .collect();
    let manifest = json!({
        "icons": usage.icons,
        "images": images,
        "og_images": usage.og_images,
        "image_presets": presets,
        "og_size": [render::OG_WIDTH, render::OG_HEIGHT],
        "image_cache_dir": render::IMAGE_CACHE_DIR,
        "pages": pages,
    });
    serde_json::to_string_pretty(&manifest).expect("manifest serializes") + "\n"
}

fn app() -> Router {
    Router::new().fallback(handle)
}

async fn shutdown() {
    use tokio::signal::unix::{SignalKind, signal};
    let mut term = signal(SignalKind::terminate()).unwrap();
    let mut int = signal(SignalKind::interrupt()).unwrap();
    tokio::select! {
        // docker stop: fail /health, keep serving until HAProxy has moved traffic away.
        _ = term.recv() => {
            DRAINING.store(true, Ordering::Relaxed);
            log::line(format!("SIGTERM: draining for {DRAIN:?}"));
            tokio::time::sleep(DRAIN).await;
        }
        // Ctrl-C (local runs): stop now.
        _ = int.recv() => {}
    }
}

/// One line per request on stderr (`docker logs`, through `log`). Health probes are
/// skipped.
async fn access_log(req: Request, next: Next) -> Response {
    let start = Instant::now();
    let method = req.method().clone();
    let uri = req.uri().clone();
    // cut here, so a long method, URI or header still leaves the status and time on the line
    let client = req
        .headers()
        .get("cf-connecting-ip")
        .or_else(|| req.headers().get("x-forwarded-for"))
        .and_then(|v| v.to_str().ok())
        .map_or("-".into(), |c| log::clip(c, 200));
    let resp = next.run(req).await;
    if !is_health(uri.path()) {
        let uri = log::clip(&uri.to_string(), 600);
        let method = log::clip(method.as_str(), 32);
        log::line(format!(
            "{client} {method} {uri} {} {}ms",
            resp.status().as_u16(),
            start.elapsed().as_millis()
        ));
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
        "default-src 'none'; script-src 'self' https://static.cloudflareinsights.com 'nonce-{nonce}'; style-src 'self'; img-src 'self' data:; font-src 'self'; connect-src 'self'; manifest-src 'self'; frame-ancestors 'self'; base-uri 'self'; form-action 'self';"
    )
}

/// /health answers "healthy <version>" (HAProxy, deploy.sh, the container HEALTHCHECK).
fn is_health(path: &str) -> bool {
    path == "/health"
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
    let year = year();
    let html = prerender::page(name, &nonce, year)
        .unwrap_or_else(|| pages::render_page(name, nonce.clone(), year));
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
                let version = VERSION.get().map_or("", |v| v);
                let mut r = if DRAINING.load(Ordering::Relaxed) {
                    text(
                        StatusCode::SERVICE_UNAVAILABLE,
                        &format!("draining {version}\n"),
                    )
                } else {
                    text(StatusCode::OK, &format!("healthy {version}\n"))
                };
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

    // Old and alternate URLs of pages: /blog/, /blog.php, /blog.html, /index, /index.php
    // → clean URL.
    // Only real pages are redirect targets, so no request can redirect off-site.
    let stem = path
        .strip_suffix(".php")
        .or_else(|| path.strip_suffix(".html"))
        .or_else(|| path.strip_suffix('/'))
        .unwrap_or(&path);
    // (`/` and `/.php` have an empty name: the first is the home page itself, the second isn't it)
    if (stem != path && stem.len() > 1) || stem == "/index" {
        let target = if stem == "/index" { "/" } else { stem };
        if pages::page_for(target).is_some() || target == "/feed" {
            return redirect(target, query.as_deref());
        }
    }

    if path == "/feed" {
        let year = year();
        let body = match prerender::feed(year) {
            Some(xml) => Body::from(xml),
            None => Body::from(feed::render(year)),
        };
        let mut r = Response::new(body);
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
    static_file(memfs::get(), req, &path, query.as_deref()).await
}

fn method_not_allowed() -> Response {
    let mut r = text(StatusCode::METHOD_NOT_ALLOWED, "Method Not Allowed\n");
    r.headers_mut()
        .insert(header::ALLOW, HeaderValue::from_static("GET, HEAD"));
    r
}

/// A file under the document root. In production `files` (memfs) is the whitelist: a
/// path that isn't one of its keys, exactly, gets the 404 page (scanners' guesses, and
/// aliases like `//x` or `%2e`, as for pages), and a listed file is answered from memory,
/// with ServeDir's semantics (`memfs::Cache::serve`). In dev mode (`files` is None) every
/// file comes from disk through ServeDir (path-safe, Range, conditional GETs, the build's
/// .br copy when the client accepts br), refusing dotfiles (checked on the decoded path,
/// so `%2e` doesn't slip past). Anything unservable gets the 404 page.
async fn static_file(
    files: Option<&memfs::Cache>,
    req: Request,
    path: &str,
    query: Option<&str>,
) -> Response {
    let mut resp = match files {
        Some(files) => match files.serve(&req) {
            Some(resp) => resp,
            None => return not_found(),
        },
        None => {
            let dotfile = html::percent_decode(path)
                .split(|&b| b == b'/')
                .any(|seg| seg.first() == Some(&b'.'));
            if dotfile {
                return not_found();
            }
            // Several ranges get the whole file, as from memory.
            let served = ServeDir::new(render::root())
                .precompressed_br()
                .append_index_html_on_directories(false)
                .ignore_multi_range_requests(true)
                .oneshot(req)
                .await;
            let Ok(resp) = served;
            resp.map(Body::new)
        }
    };
    let status = resp.status();
    match status {
        s if s.is_success()
            || s == StatusCode::NOT_MODIFIED
            || s == StatusCode::RANGE_NOT_SATISFIABLE
            || s == StatusCode::PRECONDITION_FAILED => {}
        // 404, and errors like ENAMETOOLONG (which ServeDir reports as a bare 500)
        _ => return not_found(),
    }
    // A 416 or 412 gets the headers below too, but is never cached as immutable.
    let error_status = status.is_client_error();
    let h = resp.headers_mut();
    // Immutable only for a URL the pages actually emit (recorded at startup): no hashing
    // per request, and aliases like `//x` or `%2F` never qualify.
    let versioned = query
        .and_then(|q| q.split('&').find_map(|kv| kv.strip_prefix("v=")))
        .is_some_and(|v| render::is_immutable(path, v));
    let cache = if versioned && !error_status && !render::dev() {
        IMMUTABLE
    } else {
        REVALIDATE
    };
    h.insert(header::CACHE_CONTROL, HeaderValue::from_static(cache));
    h.insert(header::VARY, HeaderValue::from_static("Accept-Encoding"));
    // A PDF is a document search engines index, and the pages link it as `x.pdf?v=<md5>`
    // while older links use the bare URL: same bytes at two URLs, with no way to put a
    // `<link rel="canonical">` in a PDF. The header names the bare URL as the one to index
    // (Search Console: "Duplicate without user-selected canonical"). Images and bundles
    // need none: they aren't indexed as documents.
    if path.ends_with(".pdf")
        && !error_status
        && let Ok(link) = HeaderValue::from_str(&format!(
            "<https://johnhringiv.com{path}>; rel=\"canonical\""
        ))
    {
        h.insert(header::LINK, link);
    }
    h.insert(
        header::CONTENT_SECURITY_POLICY,
        HeaderValue::from_static(STATIC_CSP),
    );
    security_headers(h);
    resp
}

#[cfg(test)]
mod tests;
