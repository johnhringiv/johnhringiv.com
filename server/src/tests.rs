//! Routing and header tests against a small fixture document root.

use std::path::PathBuf;
use std::sync::Once;

use axum::body::{Body, to_bytes};
use axum::http::{Method, Request, StatusCode};
use tower::ServiceExt;

use super::*;

static INIT: Once = Once::new();

/// A temp document root with a few static files, loaded into memory as at startup (so
/// the tests run as production does); pages render from the compiled-in templates (their
/// assets resolve as `?v=missing`, which is fine here).
fn init() {
    INIT.call_once(|| {
        let root = std::env::temp_dir().join(format!("site-test-root-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("generated")).unwrap();
        std::fs::create_dir_all(root.join("img")).unwrap();
        std::fs::write(
            root.join("generated/bundle.css"),
            "body{color:red}\n".repeat(100),
        )
        .unwrap();
        std::fs::write(root.join("generated/bundle.css.br"), b"BROTLI").unwrap();
        std::fs::write(root.join("img/logo.png"), b"\x89PNG fake").unwrap();
        std::fs::write(root.join("robots.txt"), "User-agent: *\n").unwrap();
        std::fs::create_dir_all(root.join("PDF")).unwrap();
        std::fs::write(root.join("PDF/paper.pdf"), "%PDF fake").unwrap();
        // 1 MiB each, for the memory cap
        let big = vec![b'x'; 1 << 20];
        std::fs::write(root.join("img/big.png"), &big).unwrap();
        std::fs::write(root.join("generated/big.js"), &big).unwrap();
        std::fs::write(root.join("generated/big.js.br"), b"BROTLI").unwrap();
        std::fs::write(root.join(".env"), "SECRET=1").unwrap();
        render::set_root(PathBuf::from(&root));
        // What startup does: load the files (on a thread with its own runtime, as this
        // runs inside a test's), render everything, freeze the emitted versioned URLs.
        let files = std::thread::spawn(|| {
            tokio::runtime::Runtime::new()
                .unwrap()
                .block_on(memfs::Cache::load(render::root(), 128))
                .unwrap()
        })
        .join()
        .unwrap();
        memfs::install(files);
        // A file that appears after loading: not served, not seen by rendering.
        std::fs::write(root.join("late.txt"), "late\n").unwrap();
        // (The fixture lacks most assets, so MISSING fills up; that's fine here.)
        let (usage, _) = render_all();
        render::set_immutable(usage.versioned);
        prerender::install(year(), &nonce());
    });
}

async fn send(method: Method, uri: &str, headers: &[(&str, &str)]) -> Response {
    init();
    let mut req = Request::builder().method(method).uri(uri);
    for (k, v) in headers {
        req = req.header(*k, *v);
    }
    app()
        .oneshot(req.body(Body::empty()).unwrap())
        .await
        .unwrap()
}

async fn get(uri: &str) -> Response {
    send(Method::GET, uri, &[]).await
}

fn header_str<'a>(r: &'a Response, name: &str) -> &'a str {
    r.headers()
        .get(name)
        .map(|v| v.to_str().unwrap())
        .unwrap_or("")
}

async fn body(r: Response) -> String {
    String::from_utf8(to_bytes(r.into_body(), usize::MAX).await.unwrap().to_vec()).unwrap()
}

#[tokio::test]
async fn pages_render_with_security_headers_and_a_nonce() {
    let r = get("/blog").await;
    assert_eq!(r.status(), StatusCode::OK);
    assert_eq!(header_str(&r, "content-type"), "text/html; charset=utf-8");
    assert_eq!(header_str(&r, "cache-control"), NO_CACHE);
    assert_eq!(header_str(&r, "x-frame-options"), "SAMEORIGIN");
    let csp = header_str(&r, "content-security-policy").to_string();
    assert!(csp.contains("style-src 'self';"), "{csp}");
    assert!(!csp.contains("unsafe-inline"), "{csp}");
    let nonce = csp
        .split("'nonce-")
        .nth(1)
        .unwrap()
        .split('\'')
        .next()
        .unwrap()
        .to_string();
    let html = body(r).await;
    assert!(html.contains(&format!("nonce=\"{nonce}\"")));
    assert!(html.contains("<link rel=\"canonical\" href=\"https://johnhringiv.com/blog\">"));
}

#[tokio::test]
async fn home_page_and_canonical() {
    let html = body(get("/").await).await;
    assert!(html.contains("<link rel=\"canonical\" href=\"https://johnhringiv.com/\">"));
}

#[tokio::test]
async fn canonical_url_never_echoes_the_request() {
    // `//blog` and `/%62log` are not the blog page, so they 404 rather than
    // self-canonicalizing a duplicate URL.
    assert_eq!(get("//blog").await.status(), StatusCode::NOT_FOUND);
    assert_eq!(get("/%62log").await.status(), StatusCode::NOT_FOUND);
    let html = body(get("/blog?utm_source=x").await).await;
    assert!(html.contains("href=\"https://johnhringiv.com/blog\""));
}

#[tokio::test]
async fn redirects_go_only_to_pages() {
    for (from, to) in [
        ("/blog.php", "/blog"),
        ("/blog.html", "/blog"),
        ("/blog.php?x=1", "/blog?x=1"),
        ("/blog/", "/blog"),
        ("/blog/?x=1", "/blog?x=1"),
        ("/feed/", "/feed"),
        ("/index/", "/"),
        ("/index", "/"),
        ("/index.php", "/"),
        ("/index.html", "/"),
        ("/feed.php", "/feed"),
    ] {
        let r = get(from).await;
        assert_eq!(r.status(), StatusCode::MOVED_PERMANENTLY, "{from}");
        assert_eq!(header_str(&r, "location"), to, "{from}");
    }
    // Not pages: no redirect anywhere, and never off-site.
    for uri in [
        "//evil.example/a.html",
        "//evil.example/a.php",
        "//evil.example/",
        "//blog/",
        "/blog//",
        "/nope/",
        "/img/",
        "//",
        "/",
        "/nope.php",
        "/blog?x=.html",
    ] {
        let r = get(uri).await;
        assert_ne!(r.status(), StatusCode::MOVED_PERMANENTLY, "{uri}");
    }
    assert_eq!(get("/blog?x=.html").await.status(), StatusCode::OK);
}

#[tokio::test]
async fn non_ascii_php_path_does_not_panic() {
    let r = get("/caf%C3%A9.php").await;
    assert_eq!(r.status(), StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn head_reports_the_body_length() {
    let get_len = to_bytes(get("/blog").await.into_body(), usize::MAX)
        .await
        .unwrap()
        .len();
    let head = send(Method::HEAD, "/blog", &[]).await;
    assert_eq!(head.status(), StatusCode::OK);
    // axum answers HEAD with an empty body and the GET body's length
    assert_eq!(header_str(&head, "content-length"), get_len.to_string());
    assert_eq!(body(head).await, "");
}

#[tokio::test]
async fn only_get_and_head() {
    let r = send(Method::POST, "/blog", &[]).await;
    assert_eq!(r.status(), StatusCode::METHOD_NOT_ALLOWED);
    assert_eq!(header_str(&r, "allow"), "GET, HEAD");
    assert_eq!(
        send(Method::DELETE, "/generated/bundle.css", &[])
            .await
            .status(),
        StatusCode::METHOD_NOT_ALLOWED
    );
}

#[tokio::test]
async fn health() {
    for path in ["/health"] {
        for m in [Method::GET, Method::HEAD, Method::OPTIONS] {
            assert_eq!(
                send(m.clone(), path, &[]).await.status(),
                StatusCode::OK,
                "{m} {path}"
            );
        }
        assert!(body(get(path).await).await.starts_with("healthy"));
    }
    assert_eq!(
        send(Method::POST, "/health", &[]).await.status(),
        StatusCode::METHOD_NOT_ALLOWED
    );
    assert_eq!(get("/healthz").await.status(), StatusCode::NOT_FOUND);
    assert_eq!(get("/nginx-health").await.status(), StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn static_files_and_brotli() {
    let plain = get("/generated/bundle.css").await;
    assert_eq!(plain.status(), StatusCode::OK);
    assert_eq!(header_str(&plain, "content-encoding"), "");
    assert_eq!(header_str(&plain, "vary"), "Accept-Encoding");
    assert_eq!(header_str(&plain, "x-content-type-options"), "nosniff");
    assert!(header_str(&plain, "content-type").starts_with("text/css"));

    let br = send(
        Method::GET,
        "/generated/bundle.css",
        &[("accept-encoding", "gzip, br")],
    )
    .await;
    assert_eq!(header_str(&br, "content-encoding"), "br");
    assert_eq!(body(br).await, "BROTLI");
}

#[tokio::test]
async fn immutable_only_when_the_version_matches() {
    init();
    let v = render::md5_file("/generated/bundle.css").unwrap();
    let r = get(&format!("/generated/bundle.css?v={v}")).await;
    assert_eq!(header_str(&r, "cache-control"), IMMUTABLE);
    // A wrong version or an unversioned URL revalidates. (Aliases like `//` are 404s.)
    for uri in [
        "/generated/bundle.css",
        "/generated/bundle.css?v=deadbeef",
        "/img/logo.png",
    ] {
        assert_eq!(
            header_str(&get(uri).await, "cache-control"),
            REVALIDATE,
            "{uri}"
        );
    }
}

/// A PDF names its bare URL as canonical, at the versioned URL the pages link and at the
/// bare one (a 304 too); other static files send no Link header.
#[tokio::test]
async fn pdfs_name_their_canonical_url() {
    let canonical = "<https://johnhringiv.com/PDF/paper.pdf>; rel=\"canonical\"";
    for uri in ["/PDF/paper.pdf", "/PDF/paper.pdf?v=abc123"] {
        assert_eq!(header_str(&get(uri).await, "link"), canonical, "{uri}");
    }
    let etag = header_str(&get("/PDF/paper.pdf").await, "etag").to_string();
    let r = send(Method::GET, "/PDF/paper.pdf", &[("if-none-match", &etag)]).await;
    assert_eq!(r.status(), StatusCode::NOT_MODIFIED);
    assert_eq!(header_str(&r, "link"), canonical);
    for uri in ["/robots.txt", "/img/logo.png", "/generated/bundle.css"] {
        assert_eq!(header_str(&get(uri).await, "link"), "", "{uri}");
    }
    assert_eq!(header_str(&get("/PDF/nope.pdf").await, "link"), "");
}

#[tokio::test]
async fn ranges_are_supported() {
    let r = send(Method::GET, "/robots.txt", &[("range", "bytes=0-3")]).await;
    assert_eq!(r.status(), StatusCode::PARTIAL_CONTENT);
    assert_eq!(body(r).await, "User");
}

/// Paths that are not a listed file: missing, dotfiles, traversal, directories, aliases.
fn not_files() -> Vec<String> {
    let long = format!("/{}", "a".repeat(300)); // ENAMETOOLONG: ServeDir answers 500
    [
        "/nope",
        "/img/missing.png",
        "/.env",
        "/%2eenv",
        "/%2Eenv",
        "/img/../.env",
        "/%2e%2e/%2e%2e/etc/passwd",
        "/img/",
        "/img",
        long.as_str(),
    ]
    .map(String::from)
    .to_vec()
}

#[tokio::test]
async fn missing_files_dotfiles_and_traversal_get_the_404_page() {
    let aliases = [
        "//robots.txt",
        "/robots%2etxt",
        "/generated//bundle.css",
        "/generated/bundle.css.br",
    ];
    for uri in not_files().iter().map(String::as_str).chain(aliases) {
        let r = get(uri).await;
        assert_eq!(r.status(), StatusCode::NOT_FOUND, "{uri}");
        assert!(
            header_str(&r, "content-type").starts_with("text/html"),
            "{uri}"
        );
    }
}

/// Dev mode serves from disk (no memfs): the same paths are refused by the dotfile check
/// and ServeDir, and a file added while the server runs is served.
#[tokio::test]
async fn dev_mode_serves_from_disk() {
    init();
    let from_disk = |uri: &str| {
        let req = static_req(&Method::GET, uri, &[]);
        let path = req.uri().path().to_string();
        async move { static_file(None, req, &path, None).await }
    };
    for uri in not_files() {
        let r = from_disk(&uri).await;
        assert_eq!(r.status(), StatusCode::NOT_FOUND, "{uri}");
    }
    assert_eq!(from_disk("/late.txt").await.status(), StatusCode::OK);
    assert_eq!(from_disk("//robots.txt").await.status(), StatusCode::OK);
}

/// In production the map is the document root: a file that appeared on disk after
/// startup is neither served nor seen by rendering, and Range and If-Match requests on a
/// listed file are answered from memory.
#[tokio::test]
async fn production_reads_only_the_loaded_files() {
    init();
    assert_eq!(get("/late.txt").await.status(), StatusCode::NOT_FOUND);
    assert_eq!(render::md5_file("/late.txt"), None);
    assert_eq!(render::read_text("/late.txt"), None);
    assert_eq!(
        render::md5_file("/robots.txt").as_deref(),
        Some(render::md5_hex(b"User-agent: *\n").as_str())
    );
    assert_eq!(
        render::read_text("robots.txt").as_deref(),
        Some("User-agent: *\n")
    );
    let r = send(Method::GET, "/img/logo.png", &[("range", "bytes=1-3")]).await;
    assert_eq!(r.status(), StatusCode::PARTIAL_CONTENT);
    assert_eq!(body(r).await, "PNG");
    // A failed precondition is ServeDir's 412, not the 404 page.
    let r = send(Method::GET, "/robots.txt", &[("if-match", "\"other\"")]).await;
    assert_eq!(r.status(), StatusCode::PRECONDITION_FAILED);
}

/// A file memfs can't hold stops startup (rather than 404ing in production only).
#[tokio::test]
async fn memfs_refuses_files_it_cannot_hold() {
    let root = std::env::temp_dir().join(format!("site-test-bad-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("PDF")).unwrap();
    std::fs::write(root.join("ok.txt"), "ok").unwrap();
    std::fs::write(root.join("PDF/My Paper (2027).pdf"), "pdf").unwrap();
    std::os::unix::fs::symlink(root.join("ok.txt"), root.join("link.txt")).unwrap();
    std::fs::write(root.join(".hidden"), "not served, not a problem").unwrap();
    std::fs::write(root.join("sym.txt"), "sym").unwrap();
    std::os::unix::fs::symlink(root.join("ok.txt"), root.join("sym.txt.br")).unwrap();
    std::fs::write(root.join("orphan.css.br"), "BROTLI").unwrap();
    let Err(e) = memfs::Cache::load(&root, 128).await else {
        panic!("loaded files it can't hold");
    };
    assert!(
        e.contains("/PDF/My Paper (2027).pdf: a URL would percent-encode"),
        "{e}"
    );
    assert!(e.contains("/link.txt: not a regular file"), "{e}");
    assert!(e.contains("/sym.txt.br: not a regular file"), "{e}");
    assert!(
        e.contains("orphan.css.br: a .br copy with no file beside it"),
        "{e}"
    );
    assert!(!e.contains("ok.txt:") && !e.contains("hidden"), "{e}");
    std::fs::remove_dir_all(&root).unwrap();
}

/// An empty file is served, and a Range on it never panics: one naming a position is a
/// 416 (no byte to send), and a non-zero suffix (satisfiable, RFC 9110 14.1.2, but
/// selecting nothing) gets the whole empty file.
#[tokio::test]
async fn memfs_empty_file() {
    let root = std::env::temp_dir().join(format!("site-test-empty-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(root.join("empty.txt"), "").unwrap();
    let cache = memfs::Cache::load(&root, 128).await.unwrap();
    let serve = |headers: &[(&str, &str)]| {
        let resp = cache.serve(&static_req(&Method::GET, "/empty.txt", headers));
        resp.unwrap().status()
    };
    assert_eq!(serve(&[]), StatusCode::OK);
    for range in [
        "bytes=0-",
        "bytes=0-0",
        "bytes=-0",
        "bytes=5-2",
        "bytes=x",
        "bytes=0-0,3-",
    ] {
        assert_eq!(
            serve(&[("range", range)]),
            StatusCode::RANGE_NOT_SATISFIABLE,
            "{range}"
        );
    }
    for range in ["bytes=-1", "bytes=-99", "bytes=0-0,-1", "items=0-0"] {
        assert_eq!(serve(&[("range", range)]), StatusCode::OK, "{range}");
    }
    let resp = cache.serve(&static_req(
        &Method::GET,
        "/empty.txt",
        &[("range", "bytes=0-")],
    ));
    assert_eq!(header_str(&resp.unwrap(), "content-range"), "bytes */0");
    assert_eq!(cache.text("//empty.txt"), Some(""));
    std::fs::remove_dir_all(&root).unwrap();
}

#[tokio::test]
async fn feed() {
    let r = get("/feed").await;
    assert_eq!(
        header_str(&r, "content-type"),
        "application/atom+xml; charset=utf-8"
    );
    let xml = body(r).await;
    assert!(xml.starts_with("<?xml"));
    assert!(xml.contains("<entry>"));
    // The feed's <updated> is the newest of its entries' (the first one is the feed's).
    let dates: Vec<&str> = xml
        .split("<updated>")
        .skip(1)
        .map(|s| s.split('<').next().unwrap())
        .collect();
    assert_eq!(Some(&dates[0]), dates[1..].iter().max());
}

/// Local files linked from the data (a research PDF, the feed's thumbnails, icon and
/// logo) carry `?v=`, so they are cached immutable; other links are left as written.
/// (The test root has few files, so the version here is "missing"; a file that is really
/// missing fails the startup check, like any other versioned asset.)
#[tokio::test]
async fn data_links_to_local_files_are_versioned() {
    init();
    use crate::render::link_url;
    assert_eq!(
        link_url("https://example.com/a.pdf"),
        "https://example.com/a.pdf"
    );
    assert_eq!(link_url("/research"), "/research");
    for as_written in [
        "mailto:someone@example.com",
        "//cdn.example.com/a.pdf",
        "HTTPS://example.com/a.pdf",
        "ftp://example.com/a.pdf",
        "/PDF/CCM.pdf?download=1",
        "PDF/CCM.pdf#page=3",
    ] {
        assert_eq!(link_url(as_written), as_written);
    }
    let pdf = link_url("PDF/CCM.pdf");
    assert!(pdf.starts_with("/PDF/CCM.pdf?v="), "{pdf}");
    assert_eq!(link_url("/PDF/CCM.pdf"), pdf);

    let page = body(get("/research").await).await;
    assert!(
        page.contains(&format!("href=\"{pdf}\"")),
        "research links {pdf}"
    );
    let xml = body(get("/feed").await).await;
    for url in xml.split('"').chain(xml.split(['<', '>'])) {
        if let Some(path) = url.strip_prefix("https://johnhringiv.com/")
            && path
                .rsplit('/')
                .next()
                .is_some_and(|last| last.contains('.'))
        {
            assert!(path.contains("?v="), "feed links {url} without a version");
        }
    }
    assert!(xml.contains(&format!("https://johnhringiv.com{pdf}")));
}

/// Every page as served links local files only by versioned URL (`?v=`), so each is
/// cached immutable. This checks the output, so it also covers what the template test
/// can't see: an expression that skips the helpers (`href="{{ c.h(l.url) }}"`) and HTML
/// held in the data files.
#[tokio::test]
async fn pages_link_local_files_only_by_versioned_url() {
    init();
    const SITE: &str = "https://johnhringiv.com";
    let mut bare = Vec::new();
    for &name in data::PAGES {
        let path = match name {
            "index" => "/".to_string(),
            "404" => "/no-such-page".to_string(),
            _ => format!("/{name}"),
        };
        let html = body(get(&path).await).await;
        for attr in ["href=", "src=", "srcset=", "content=", "data-modal-src="] {
            for (i, _) in html.match_indices(attr) {
                let rest = &html[i + attr.len()..];
                let Some(quote) = rest.chars().next().filter(|c| matches!(c, '"' | '\'')) else {
                    continue;
                };
                let value = rest[1..].split(quote).next().unwrap_or_default();
                // a srcset is a list of "url width"; the others hold one URL
                let urls: Vec<&str> = if attr == "srcset=" {
                    value.split(',').collect()
                } else {
                    vec![value]
                };
                for url in urls {
                    let url = url.split_whitespace().next().unwrap_or_default();
                    let local = url.strip_prefix(SITE).unwrap_or(url);
                    // text in a content="" (a description), off-site, mailto:, data:, #
                    let is_path = local.starts_with('/')
                        || (attr != "content=" && !local.contains(':') && !local.starts_with('#'));
                    if !is_path || local.starts_with("//") {
                        continue;
                    }
                    let file = local.split(['?', '#']).next().unwrap_or_default();
                    let is_file = file
                        .rsplit('/')
                        .next()
                        .is_some_and(|last| last.contains('.'));
                    if is_file && !local.contains("?v=") {
                        bare.push(format!("{path}: {attr}\"{url}\""));
                    }
                }
            }
        }
    }
    assert!(
        bare.is_empty(),
        "local files linked without a version:\n{}",
        bare.join("\n")
    );
}

/// A prerendered page with the nonce filled in is byte for byte what rendering it for
/// that nonce gives, the nonce is everywhere the CSP expects it, and a response carries
/// one fresh nonce in both its header and its HTML.
#[tokio::test]
async fn prerendered_pages_match_rendering() {
    init();
    let (year, nonce) = (year(), "bm9uY2Vub25jZW5vbmNlIQ==");
    for &name in data::PAGES {
        assert_eq!(
            prerender::page(name, nonce, year).as_deref(),
            Some(pages::render_page(name, nonce.to_string(), year).as_str()),
            "{name}"
        );
    }
    assert_eq!(prerender::feed(year), Some(feed::render(year).as_str()));
    // After New Year the prerendered copies are out of date: render per request.
    assert_eq!(prerender::page("blog", nonce, year + 1), None);
    assert_eq!(prerender::feed(year + 1), None);

    let mut seen = Vec::new();
    for _ in 0..2 {
        let r = get("/blog").await;
        let csp = header_str(&r, "content-security-policy").to_string();
        let nonce = csp
            .split("'nonce-")
            .nth(1)
            .unwrap()
            .split('\'')
            .next()
            .unwrap();
        assert_eq!(nonce.len(), 24);
        let html = body(r).await;
        assert!(html.contains(&format!("<script nonce=\"{nonce}\">")));
        assert_eq!(
            html.matches("nonce=\"").count(),
            html.matches(nonce).count()
        );
        seen.push(nonce.to_string());
    }
    assert_ne!(seen[0], seen[1]);
}

#[test]
fn manifest_lists_what_pages_use() {
    init();
    let m = manifest();
    for needle in [
        "\"icons\"",
        "\"github-icon\"",
        "\"images\"",
        "\"preset\": \"column\"",
        "\"og_images\"",
        "\"name\": \"blog\"",
        "\"post_modified\"",
    ] {
        assert!(m.contains(needle), "{needle} missing from manifest");
    }
}

#[test]
fn every_page_renders() {
    init();
    for &name in data::PAGES {
        let html = pages::render_page(name, "n".into(), 2026);
        assert!(html.contains("</html>"), "{name}");
    }
}

/// The page CSP allows no inline styles, so the browser would drop a style attribute or
/// a <style> element: no page may have one (classes in main.css instead). Shiki snippets
/// aren't in this fixture; the e2e suite checks the built pages with them.
#[test]
fn pages_have_no_inline_styles() {
    init();
    let mut found = Vec::new();
    for &name in data::PAGES {
        let html = pages::render_page(name, "n".into(), 2026).to_ascii_lowercase();
        // An attribute: after whitespace, inside a tag (text that shows markup is escaped,
        // so "&lt;p style=" has no '<' of its own)
        let in_tag = |i: usize| html[..i].rfind('<') > html[..i].rfind('>');
        let attrs = html
            .match_indices("style=")
            .filter(|&(i, _)| i > 0 && html.as_bytes()[i - 1].is_ascii_whitespace() && in_tag(i));
        for (i, _) in attrs.chain(html.match_indices("<style")) {
            let snippet: String = html[i..].chars().take(60).collect();
            found.push(format!("{name}: {snippet}"));
        }
    }
    assert!(found.is_empty(), "inline styles:\n{}", found.join("\n"));
}

/// Every local file a template links (src, or an href to a file) must go through a
/// helper (`c.vurl`, `c.img`, ...): that versions it, so it can be served immutable,
/// and puts it under the startup check, so a typo'd path fails the deploy.
#[test]
fn templates_link_local_files_only_through_helpers() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("templates");
    let mut bare = Vec::new();
    let mut stack = vec![dir];
    while let Some(d) = stack.pop() {
        for entry in std::fs::read_dir(&d).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                stack.push(path);
                continue;
            }
            let text = std::fs::read_to_string(&path).unwrap();
            for attr in ["src=\"", "srcset=\"", "href=\""] {
                for (i, _) in text.match_indices(attr) {
                    let value: String = text[i + attr.len()..]
                        .chars()
                        .take_while(|&c| c != '"')
                        .collect();
                    let local = !(value.starts_with("{{")
                        || value.starts_with("http")
                        || value.starts_with("data:")
                        || value.starts_with("mailto:")
                        || value.starts_with('#'));
                    // hrefs to pages ("/blog") are fine; hrefs to files ("/x.pdf") are not
                    let file = attr != "href=\""
                        || value
                            .rsplit('/')
                            .next()
                            .is_some_and(|last| last.contains('.'));
                    if local && file {
                        bare.push(format!("{}: {attr}{value}\"", path.display()));
                    }
                }
            }
        }
    }
    assert!(
        bare.is_empty(),
        "local files linked without a helper:\n{}",
        bare.join("\n")
    );
}

/// What ServeDir answers, as comparable parts: status, sorted headers, body.
async fn parts(resp: Response) -> (StatusCode, Vec<(String, Vec<u8>)>, Vec<u8>) {
    let status = resp.status();
    let mut headers: Vec<_> = (resp.headers().iter())
        .map(|(k, v)| (k.to_string(), v.as_bytes().to_vec()))
        .collect();
    headers.sort();
    let body = to_bytes(resp.into_body(), usize::MAX)
        .await
        .unwrap()
        .to_vec();
    (status, headers, body)
}

fn static_req(method: &Method, uri: &str, headers: &[(&str, &str)]) -> Request<Body> {
    let mut req = Request::builder().method(method.clone()).uri(uri);
    for (k, v) in headers {
        req = req.header(*k, *v);
    }
    req.body(Body::empty()).unwrap()
}

#[tokio::test]
async fn memfs_matches_serve_dir() {
    init();
    let cache = memfs::Cache::load(render::root(), 128).await.unwrap();
    // every file but the dotfile (late.txt too: this loads after init() wrote it)
    assert_eq!(cache.len(), 7);
    let serve_dir = |req: Request<Body>| async {
        let resp = ServeDir::new(render::root())
            .precompressed_br()
            .append_index_html_on_directories(false)
            .ignore_multi_range_requests(true)
            .oneshot(req)
            .await
            .unwrap();
        parts(resp.map(Body::new)).await
    };
    for uri in [
        "/generated/bundle.css",
        "/img/logo.png",
        "/robots.txt",
        "/generated/big.js",
        "/img/big.png",
    ] {
        let first = serve_dir(static_req(&Method::GET, uri, &[])).await;
        let header = |name: &str| {
            let v = first.1.iter().find(|(k, _)| k == name).unwrap();
            String::from_utf8(v.1.clone()).unwrap()
        };
        let etag = header("etag");
        let weak_etag = format!("W/{etag}");
        let modified = header("last-modified");
        let br_first = serve_dir(static_req(&Method::GET, uri, &[("accept-encoding", "br")])).await;
        let br_etag = String::from_utf8(
            br_first
                .1
                .iter()
                .find(|(k, _)| k == "etag")
                .unwrap()
                .1
                .clone(),
        )
        .unwrap();
        let unmodified = "Thu, 01 Jan 1970 00:00:00 GMT";
        let cases: Vec<Vec<(&str, &str)>> = vec![
            vec![],
            vec![("accept-encoding", "br")],
            vec![("accept-encoding", "gzip, deflate, br, zstd")],
            vec![("accept-encoding", "BR")],
            vec![("accept-encoding", "gzip")],
            vec![("accept-encoding", "br;q=0")],
            vec![("accept-encoding", "br;")],
            vec![("accept-encoding", "gzip, br; ")],
            vec![("accept-encoding", "*")],
            vec![("accept-encoding", "identity;q=0")],
            vec![("accept-encoding", "br;q=0.5, identity")],
            vec![("accept-encoding", "br;q=0.5, identity;q=0.5")],
            vec![("accept-encoding", "br;q=1.001")],
            vec![("accept-encoding", "br; q=0.8")],
            vec![("accept-encoding", "gzip"), ("accept-encoding", "br")],
            vec![("if-none-match", &etag)],
            vec![("if-none-match", &weak_etag)],
            vec![("if-none-match", "\"other\"")],
            vec![("if-none-match", &br_etag), ("accept-encoding", "br")],
            vec![("if-none-match", "\"a\", \"b\"")],
            vec![("if-none-match", "*")],
            vec![("if-none-match", "")],
            vec![("if-modified-since", &modified)],
            vec![("if-modified-since", unmodified)],
            vec![("if-modified-since", "yesterday")],
            vec![
                ("if-modified-since", &modified),
                ("if-none-match", "\"other\""),
            ],
            vec![("if-match", &etag)],
            vec![("if-match", &weak_etag)],
            vec![("if-match", "*")],
            vec![("if-match", "\"other\"")],
            vec![("if-match", "")],
            vec![("if-unmodified-since", &modified)],
            vec![("if-unmodified-since", unmodified)],
            vec![("if-unmodified-since", unmodified), ("if-match", &etag)],
            vec![("if-match", "\"other\""), ("if-none-match", &etag)],
            vec![("range", "bytes=0-3")],
            vec![("range", "bytes=2-")],
            vec![("range", "bytes=-5")],
            vec![("range", "bytes=0-3"), ("accept-encoding", "br")],
            vec![("range", "bytes=0-1,4-5")],
            vec![("range", "bytes=99999999-")],
            vec![("range", "bytes=5-2")],
            vec![("range", "bytes=0-3"), ("if-none-match", &etag)],
            vec![("range", "bytes=0-3"), ("if-match", "\"other\"")],
        ];
        for method in [Method::GET, Method::HEAD] {
            for headers in &cases {
                // A HEAD ignores Range here (ServeDir answers it with a 206): below.
                if method == Method::HEAD && headers.iter().any(|(k, _)| *k == "range") {
                    continue;
                }
                let ours = cache.serve(&static_req(&method, uri, headers)).unwrap();
                let theirs = serve_dir(static_req(&method, uri, headers)).await;
                assert_eq!(parts(ours).await, theirs, "{method} {uri} {headers:?}");
            }
        }
        // HEAD ignores Range; If-Range sends the range only for this version
        let head = |headers: &[(&str, &str)]| cache.serve(&static_req(&Method::HEAD, uri, headers));
        assert_eq!(
            parts(head(&[("range", "bytes=0-3")]).unwrap()).await,
            parts(head(&[]).unwrap()).await
        );
        let get = |headers: &[(&str, &str)]| {
            let resp = cache
                .serve(&static_req(&Method::GET, uri, headers))
                .unwrap();
            resp.status()
        };
        let range = ("range", "bytes=0-3");
        assert_eq!(
            get(&[range, ("if-range", &etag)]),
            StatusCode::PARTIAL_CONTENT
        );
        assert_eq!(
            get(&[range, ("if-range", &modified)]),
            StatusCode::PARTIAL_CONTENT
        );
        // RFC 9110 where ServeDir sends 416: an unknown unit is ignored, a suffix longer
        // than the file is all of it
        let whole = |headers: &[(&str, &str)]| {
            parts(
                cache
                    .serve(&static_req(&Method::GET, uri, headers))
                    .unwrap(),
            )
        };
        assert_eq!(whole(&[("range", "items=0-3")]).await, whole(&[]).await);
        assert_eq!(get(&[("range", "BYTES=0-3")]), StatusCode::PARTIAL_CONTENT);
        // what the parser allows that ServeDir's older one refuses: leading zeros, an
        // empty list member, a space after `=`, and an end or suffix too big for 64 bits
        // (to the end)
        let len = first.2.len();
        let span = |spec: &str| {
            let resp = cache.serve(&static_req(&Method::GET, uri, &[("range", spec)]));
            let resp = resp.unwrap();
            assert_eq!(resp.status(), StatusCode::PARTIAL_CONTENT, "{spec}");
            header_str(&resp, "content-range").to_string()
        };
        for spec in ["bytes=00-03", "bytes=0-3,", "bytes= 0-3"] {
            assert_eq!(span(spec), format!("bytes 0-3/{len}"), "{spec}");
        }
        for spec in ["bytes=2-99999999999999999999", "bytes=2-"] {
            assert_eq!(span(spec), format!("bytes 2-{}/{len}", len - 1), "{spec}");
        }
        let all = format!("bytes 0-{}/{len}", len - 1);
        assert_eq!(span("bytes=-99999999999999999999"), all);
        // what stays a 416: a start past the end, however long, a zero suffix, and a
        // header that is not a ranges-specifier
        for bad in [
            "bytes=99999999999999999999-",
            "bytes=-0",
            "bytes=a-b",
            "bytes=",
            "bytes",
            "bytes =0-3",
            "bytes=0-3,5-2",
            "bytes=0-1,x",
        ] {
            let status = get(&[("range", bad)]);
            assert_eq!(status, StatusCode::RANGE_NOT_SATISFIABLE, "{bad}");
        }
        // a list: members past the end are dropped, then one left is served, several
        // get the whole file, none is a 416
        assert_eq!(span("bytes=0-3,99999999-"), format!("bytes 0-3/{len}"));
        assert_eq!(span("bytes=-0,0-3"), format!("bytes 0-3/{len}"));
        for list in ["bytes=0-1,4-5", "bytes=0-3 , 5-6", "bytes=0-3,2-5"] {
            assert_eq!(whole(&[("range", list)]).await, whole(&[]).await, "{list}");
        }
        for none in ["bytes=-0,-0", "bytes=99999999-,-0"] {
            let status = get(&[("range", none)]);
            assert_eq!(status, StatusCode::RANGE_NOT_SATISFIABLE, "{none}");
        }
        // the parser's size limits: at the limit the header is read, past it ignored
        let digits = |n: usize| format!("bytes=0-{}3", "0".repeat(n - 1));
        let commas = |n: usize| format!("bytes=0-3{}", ",".repeat(n));
        // `0-3` and n members past the end: n + 1 in all, one of them satisfiable
        let members = |n: usize| format!("bytes=0-3{}", ",99999999-".repeat(n));
        assert_eq!(span(&digits(30)), format!("bytes 0-3/{len}"));
        assert_eq!(span(&commas(15)), format!("bytes 0-3/{len}"));
        assert_eq!(span(&members(99)), format!("bytes 0-3/{len}"));
        for ignored in [
            digits(31),
            commas(16),
            members(100),
            format!("bytes=0-{}", "x".repeat(31)),
            "bytes=0-3,1-4,2-5".to_string(),
        ] {
            let got = whole(&[("range", &ignored)]).await;
            assert_eq!(got, whole(&[]).await, "{ignored}");
        }
        // a HEAD ignores a Range it could not satisfy too
        for bad in ["bytes=99999999-", "bytes=a-b"] {
            assert_eq!(head(&[("range", bad)]).unwrap().status(), StatusCode::OK);
        }
        // an entity-tag list over two header lines is one list
        let split = [("if-none-match", "\"x\""), ("if-none-match", &etag)];
        assert_eq!(get(&split), StatusCode::NOT_MODIFIED);
        let split = [("if-match", "\"x\""), ("if-match", &etag)];
        assert_eq!(get(&split), StatusCode::OK);
        let all = cache.serve(&static_req(
            &Method::GET,
            uri,
            &[("range", "bytes=-99999999")],
        ));
        let (status, headers, body) = parts(all.unwrap()).await;
        assert_eq!(status, StatusCode::PARTIAL_CONTENT);
        assert_eq!(body, first.2);
        let len = first.2.len();
        let content_range = format!("bytes 0-{}/{len}", len - 1).into_bytes();
        assert!(headers.contains(&("content-range".into(), content_range)));
        let br = ("accept-encoding", "br");
        assert_eq!(
            get(&[range, br, ("if-range", &br_etag)]),
            StatusCode::PARTIAL_CONTENT
        );
        if br_etag != etag {
            // the plain file's tag doesn't name the br copy
            assert_eq!(get(&[range, br, ("if-range", &etag)]), StatusCode::OK);
        }
        for stale in [weak_etag.as_str(), "\"other\"", unmodified, "nonsense"] {
            assert_eq!(
                get(&[range, ("if-range", stale)]),
                StatusCode::OK,
                "{stale}"
            );
        }
    }
    // only exact paths (static_file sends the rest to the 404 page)
    for uri in [
        "//robots.txt",
        "/robots%2etxt",
        "/.env",
        "/generated/bundle.css.br",
    ] {
        assert!(
            cache.serve(&static_req(&Method::GET, uri, &[])).is_none(),
            "{uri}"
        );
    }
}

#[tokio::test]
async fn memfs_over_cap_stops_startup() {
    init();
    // the fixture is just over 2 MiB (big.png, big.js)
    let Err(e) = memfs::Cache::load(render::root(), 1).await else {
        panic!("loaded over the cap");
    };
    assert!(e.contains("over the 1 MiB cap"), "{e}");
    assert!(e.contains("SITE_MEMORY_MB"), "{e}");
    assert!(e.contains("/img/big.png 1.0 MiB"), "{e}");
    assert!(memfs::Cache::load(render::root(), 3).await.is_ok());
}
