//! Page rendering helpers: meta tags, post header and listing entries, responsive images,
//! versioned asset URLs and sprite icons.

use std::borrow::Cow;
use std::collections::{BTreeSet, HashSet};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

use md5::{Digest, Md5};

use crate::data::{BlogPost, Link, Press, Research};
use crate::html::{h, long_date, strip_tags};

/// Document root (the old nginx root): static files, generated assets, snippet HTML.
static ROOT: OnceLock<PathBuf> = OnceLock::new();

/// Dev mode (SITE_DEV=1): files change under a running server (npm run watch,
/// generate:shiki), so nothing is memoized and asset hashes follow the files on disk.
static DEV: OnceLock<bool> = OnceLock::new();

pub fn set_dev(dev: bool) {
    DEV.set(dev).expect("dev set twice");
}

pub fn dev() -> bool {
    *DEV.get().unwrap_or(&false)
}

pub fn set_root(root: PathBuf) {
    ROOT.set(root).expect("root set twice");
}

pub fn root() -> &'static Path {
    ROOT.get().expect("root not set")
}

/// Files a render needed but didn't find (includes, versioned assets, og:images), for
/// the startup check. Not recorded in dev mode, where files come and go.
pub static MISSING: Mutex<Vec<String>> = Mutex::new(Vec::new());

fn missing(what: String) {
    if !dev() {
        MISSING.lock().unwrap().push(what);
    }
}

/// What rendering used, collected while the startup check (or `site --manifest`) renders
/// every page: the build scripts' source of truth (`--manifest`), and the exact set of
/// versioned URLs the server marks immutable.
#[derive(Default)]
pub struct Usage {
    /// `path?v=<hash>` URLs emitted into pages
    pub versioned: BTreeSet<String>,
    pub icons: BTreeSet<String>,
    /// (source image, width preset) of every responsive image
    pub images: BTreeSet<(String, String)>,
    /// og_image sources (as configured, before the .svg → .png rewrite)
    pub og_images: BTreeSet<String>,
}

static RECORDING: Mutex<Option<Usage>> = Mutex::new(None);
static IMMUTABLE_URLS: OnceLock<HashSet<String>> = OnceLock::new();

pub fn start_recording() {
    *RECORDING.lock().unwrap() = Some(Usage::default());
}

pub fn finish_recording() -> Usage {
    RECORDING.lock().unwrap().take().unwrap_or_default()
}

fn record(f: impl FnOnce(&mut Usage)) {
    if let Some(u) = RECORDING.lock().unwrap().as_mut() {
        f(u);
    }
}

/// Freeze the versioned URLs the pages emit; only these are served `immutable`.
pub fn set_immutable(urls: impl IntoIterator<Item = String>) {
    let _ = IMMUTABLE_URLS.set(urls.into_iter().collect());
}

/// Whether `path?v=<v>` is a URL the pages emit (so its bytes can never change).
pub fn is_immutable(path: &str, v: &str) -> bool {
    IMMUTABLE_URLS
        .get()
        .is_some_and(|set| set.contains(&format!("{path}?v={v}")))
}

fn abs(rel: &str) -> PathBuf {
    root().join(rel.trim_start_matches('/'))
}

// The files: from memory (`memfs`) in production, where they were loaded, hashed and
// sized once at startup; from disk in dev mode, where they change under the server (and
// for `--manifest`, which renders before any are built).

/// Lowercase hex MD5, the `?v=` version of a file.
pub fn md5_hex(bytes: &[u8]) -> String {
    Md5::digest(bytes)
        .iter()
        .fold(String::with_capacity(32), |mut s, b| {
            let _ = write!(s, "{b:02x}");
            s
        })
}

/// `md5_file($DOCUMENT_ROOT . $rel)`, or None if the file doesn't exist.
pub fn md5_file(rel: &str) -> Option<String> {
    match crate::memfs::get() {
        Some(files) => files.md5(rel).map(str::to_string),
        None => std::fs::read(abs(rel)).ok().map(|bytes| md5_hex(&bytes)),
    }
}

/// A text file from the document root (borrowed from memory in production), or None if
/// it doesn't exist or isn't UTF-8.
pub fn read_text(rel: &str) -> Option<Cow<'static, str>> {
    match crate::memfs::get() {
        Some(files) => files.text(rel).map(Cow::Borrowed),
        None => std::fs::read_to_string(abs(rel)).ok().map(Cow::Owned),
    }
}

/// `rel`'s cache-busting version (its MD5), recorded as an emitted URL.
fn version(rel: &str) -> String {
    match md5_file(rel) {
        Some(v) => {
            record(|u| {
                u.versioned.insert(format!("{rel}?v={v}"));
            });
            v
        }
        None => {
            missing(format!("{rel}: versioned asset not found"));
            "missing".into()
        }
    }
}

fn exists(rel: &str) -> bool {
    match crate::memfs::get() {
        Some(files) => files.contains(rel),
        None => abs(rel).is_file(),
    }
}

/// Raster image width/height (None for SVG and unreadable files).
fn image_size(rel: &str) -> Option<(usize, usize)> {
    if rel.ends_with(".svg") {
        return None;
    }
    match crate::memfs::get() {
        Some(files) => files.image_size(rel),
        None => imagesize::size(abs(rel)).ok().map(|s| (s.width, s.height)),
    }
}

/// A generated HTML fragment from the document root (Shiki code snippets). A missing
/// file renders an HTML comment and is reported: the startup check (`check_pages`)
/// renders every page, so a missing snippet fails the deploy's health gate.
pub fn include(rel: &str) -> Cow<'static, str> {
    read_text(rel).unwrap_or_else(|| {
        let why = if exists(rel) {
            "not UTF-8"
        } else {
            "not found"
        };
        missing(format!("{rel}: include {why}"));
        Cow::Owned(format!("<!-- missing include: {} -->", crate::html::h(rel)))
    })
}

/// A site path with `?v=<md5>` cache busting (`missing` if the file doesn't exist).
pub fn versioned_url(rel: &str) -> String {
    h(&versioned_path(rel))
}

/// `versioned_url`, not HTML-escaped (for a caller that escapes the whole URL itself).
pub fn versioned_path(rel: &str) -> String {
    format!("{rel}?v={}", version(rel))
}

/// A link URL from the data files, not HTML-escaped. A file on this site ("PDF/x.pdf" or
/// "/PDF/x.pdf", with or without a "#fragment") becomes its versioned path, so it is
/// cached immutable like every other file the pages link (a bare URL is `no-cache`:
/// Cloudflare revalidates it with the origin on every request). Anything with a scheme
/// or a host ("https:", "mailto:", "//host/x"), page links ("/blog") and URLs that
/// already carry a query are left as written.
pub fn link_url(url: &str) -> String {
    let (path, fragment) = match url.split_once('#') {
        Some((path, fragment)) => (path, Some(fragment)),
        None => (url, None),
    };
    let first = path.split('/').next().unwrap_or_default();
    let off_site = first.contains(':') || path.starts_with("//");
    let file = (path.rsplit('/').next()).is_some_and(|last| last.contains('.'));
    if off_site || !file || path.contains('?') {
        return url.to_string();
    }
    let versioned = versioned_path(&format!("/{}", path.trim_start_matches('/')));
    match fragment {
        Some(fragment) => format!("{versioned}#{fragment}"),
        None => versioned,
    }
}

/// A `<link>` or `<script>` tag for a versioned stylesheet or script.
pub fn versioned_asset(rel: &str) -> String {
    let url = versioned_url(rel);
    if rel.ends_with(".css") {
        format!("<link href=\"{url}\" rel=\"stylesheet\">\n")
    } else if rel.ends_with(".js") {
        format!("<script src=\"{url}\" defer></script>\n")
    } else {
        format!("<!-- ERROR: Unsupported asset type: {rel} -->\n")
    }
}

/// A sprite icon (`icons/<name>.svg`, built into /generated/sprite.svg).
pub fn icon(name: &str) -> String {
    record(|u| {
        u.icons.insert(name.to_string());
    });
    format!(
        "<svg class=\"bi\" aria-hidden=\"true\" focusable=\"false\">\n  <use xlink:href=\"/generated/sprite.svg?v={}#{name}\"></use>\n</svg>",
        version("/generated/sprite.svg")
    )
}

// ── Responsive images ───────────────────────────────────────────────────────

/// Open Graph image size. `site --manifest` reports these constants to
/// scripts/generate_images_build.py, so it pre-generates exactly the files looked up here.
pub const OG_WIDTH: u32 = 1200;
pub const OG_HEIGHT: u32 = 630;
pub const IMAGE_CACHE_DIR: &str = "/generated/";
/// Responsive width presets; the first is the fallback for an unknown name.
pub const RESPONSIVE_WIDTHS: [(&str, &[u32]); 4] = [
    ("standard", &[400, 600, 800, 1200, 1600, 2400]),
    ("hero", &[576, 768, 1200, 1920, 2880, 3840]),
    ("column", &[400, 600, 800, 1200]),
    ("thumbnail", &[200, 400, 600]),
];

fn widths(preset: &str) -> &'static [u32] {
    RESPONSIVE_WIDTHS
        .iter()
        .find(|(name, _)| *name == preset)
        .unwrap_or(&RESPONSIVE_WIDTHS[0])
        .1
}

/// `pathinfo()` pieces: (dirname without leading '/', filename, extension).
fn path_parts(path: &str) -> (&str, &str, Option<&str>) {
    let (dir, base) = path.rsplit_once('/').unwrap_or(("", path));
    let dir = dir.trim_start_matches('/');
    match base.rsplit_once('.') {
        Some((stem, ext)) if !stem.is_empty() => (dir, stem, Some(ext)),
        _ => (dir, base, None),
    }
}

/// `ogImage()`: the pre-generated 1200x630 copy's URL path.
pub fn og_image_path(source: &str) -> String {
    let (_, stem, ext) = path_parts(source);
    // The build renders an SVG source to PNG.
    let ext = match ext {
        Some("svg") => "png",
        None => "jpg",
        Some(e) => e,
    };
    format!("{IMAGE_CACHE_DIR}og_images/{stem}_{OG_WIDTH}x{OG_HEIGHT}.{ext}")
}

/// The absolute, versioned URL of an og_image (`.png` for an SVG source), recorded so the
/// server serves it immutable. None if the build didn't generate it.
pub fn og_image_url(og_image: &str) -> Option<String> {
    let path = og_image_path(og_image);
    let v = md5_file(&path)?;
    record(|u| {
        u.versioned.insert(format!("{path}?v={v}"));
    });
    Some(format!("https://johnhringiv.com{path}?v={v}"))
}

/// An `<img>` with a srcset of the build's pre-generated AVIF widths.
pub fn responsive_image(
    source: &str,
    preset: &str,
    alt: &str,
    class: &str,
    sizes: &[&str],
    data: &[(&str, &str)],
    style: &str,
) -> String {
    let (dir, stem, _) = path_parts(source);
    let subdir = if dir.is_empty() {
        String::new()
    } else {
        format!("{dir}/")
    };
    record(|u| {
        u.images.insert((source.to_string(), preset.to_string()));
    });
    let version = version(source);
    let orig_width = if exists(source) {
        image_size(source).map(|s| s.0).unwrap_or(0)
    } else {
        0
    };

    let mut srcset = Vec::new();
    let mut last = 0;
    for &w in widths(preset) {
        let url = format!("{IMAGE_CACHE_DIR}{subdir}{stem}_{w}w.avif");
        if exists(&url) {
            // Versioned by the SOURCE's hash (see CLAUDE.md, "Asset Versioning")
            record(|u| {
                u.versioned.insert(format!("{url}?v={version}"));
            });
            srcset.push(format!("{url}?v={version} {w}w"));
            last = w as usize;
        } else if orig_width > 0 && orig_width > last && orig_width < w as usize {
            // The original sits between two generated sizes: list it at its real width.
            srcset.push(format!("{source}?v={version} {orig_width}w"));
            last = orig_width;
        }
    }

    let mut attrs = vec![format!("src=\"{}\"", h(&format!("{source}?v={version}")))];
    if !srcset.is_empty() {
        attrs.push(format!("srcset=\"{}\"", h(&srcset.join(", "))));
    }
    attrs.push(format!("alt=\"{}\"", h(alt)));
    attrs.push(format!("class=\"{}\"", h(class)));
    if !srcset.is_empty() {
        let sizes = if sizes.is_empty() {
            "100vw".to_string()
        } else {
            sizes.join(", ")
        };
        attrs.push(format!("sizes=\"{}\"", h(&sizes)));
    }
    attrs.extend(
        data.iter()
            .map(|(k, v)| format!("data-{}=\"{}\"", h(k), h(v))),
    );
    if !style.is_empty() {
        attrs.push(format!("style=\"{}\"", h(style)));
    }
    attrs.push("loading=\"lazy\"".into());
    format!("<img {}>", attrs.join(" "))
}

// ── Page metadata ───────────────────────────────────────────────────────────

pub struct PageInfo {
    pub title: String,
    pub subtitle: Option<String>,
    pub description: String,
    pub html_description: Option<String>,
    pub published: Option<String>,
    pub modified: Option<String>,
    pub tags: Vec<String>,
    /// The served og:image path (an .svg source is served as its generated .png)
    pub og_image: String,
    /// og_image as configured (the image build's input)
    pub og_source: String,
    pub section: Option<String>,
    pub og_type: &'static str,
    pub canonical_url: String,
    pub blog_image: Option<String>,
    pub extra_css: Vec<String>,
    pub extra_js: Vec<String>,
}

impl PageInfo {
    /// A non-article page. `canonical_path` is the page's clean URL path ("/" for home).
    pub fn website(title: &str, description: &str, og_image: &str, canonical_path: &str) -> Self {
        let mut info = Self::base(title, description, og_image, None, canonical_path);
        info.og_type = "website";
        info
    }

    /// A blog post.
    pub fn post(p: &BlogPost, canonical_path: &str) -> Self {
        let mut info = Self::base(
            p.title,
            p.description,
            p.og_image,
            p.blog_image,
            canonical_path,
        );
        info.subtitle = p.subtitle.map(str::to_string);
        info.html_description = p.html_description.map(str::to_string);
        info.published = Some(p.published.to_string());
        info.modified = Some(p.modified.to_string());
        info.tags = p.tags.iter().map(|t| t.to_string()).collect();
        info.section = Some(p.section.to_string());
        info.extra_css = p.extra_css.iter().map(|t| t.to_string()).collect();
        info.extra_js = p.extra_js.iter().map(|t| t.to_string()).collect();
        info
    }

    fn base(
        title: &str,
        description: &str,
        og_image: &str,
        blog_image: Option<&str>,
        path: &str,
    ) -> Self {
        let blog_image = match blog_image {
            None if og_image.ends_with(".svg") => Some(og_image.to_string()),
            b => b.map(str::to_string),
        };
        let og_source = og_image.to_string();
        let og_image = match og_image.strip_suffix(".svg") {
            Some(stem) => format!("{stem}.png"),
            None => og_image.to_string(),
        };
        Self {
            title: title.into(),
            subtitle: None,
            description: description.into(),
            html_description: None,
            published: None,
            modified: None,
            tags: vec![],
            og_image,
            og_source,
            section: None,
            og_type: "article",
            canonical_url: format!("https://johnhringiv.com{path}"),
            blog_image,
            extra_css: vec![],
            extra_js: vec![],
        }
    }

    pub fn was_modified(&self) -> bool {
        matches!((&self.published, &self.modified), (Some(p), Some(m)) if p != m)
    }

    fn full_title(&self) -> String {
        match &self.subtitle {
            Some(s) => format!("{}: {s}", self.title),
            None => self.title.clone(),
        }
    }

    /// `<title>`, description, canonical, Open Graph and Twitter tags.
    pub fn meta_tags(&self) -> String {
        let mut o = String::new();
        let t = self.full_title();
        let _ = writeln!(o, "<title>{}</title>", h(&t));
        let _ = writeln!(
            o,
            "    <meta name=\"description\" content=\"{}\">",
            h(&self.description)
        );
        let _ = writeln!(
            o,
            "    <link rel=\"canonical\" href=\"{}\">",
            h(&self.canonical_url)
        );
        let _ = writeln!(
            o,
            "    <meta property=\"og:type\" content=\"{}\">",
            h(self.og_type)
        );
        let _ = writeln!(o, "    <meta property=\"og:title\" content=\"{}\">", h(&t));
        let _ = writeln!(
            o,
            "    <meta property=\"og:description\" content=\"{}\">",
            h(&self.description)
        );
        let _ = writeln!(
            o,
            "    <meta property=\"og:url\" content=\"{}\">",
            h(&self.canonical_url)
        );
        o.push_str("    <meta property=\"og:site_name\" content=\"John H. Ring IV\">\n");
        o.push_str("    <meta property=\"og:locale\" content=\"en_US\">\n");
        o.push_str("    <meta name=\"twitter:card\" content=\"summary_large_image\">\n");
        o.push_str("    <meta name=\"twitter:site\" content=\"@johnhringiv\">\n");
        o.push_str("    <meta name=\"twitter:creator\" content=\"@johnhringiv\">\n");
        let _ = writeln!(o, "    <meta name=\"twitter:title\" content=\"{}\">", h(&t));
        let _ = writeln!(
            o,
            "    <meta name=\"twitter:description\" content=\"{}\">",
            h(&self.description)
        );
        if !self.og_image.is_empty() {
            let path = og_image_path(&self.og_image);
            record(|u| {
                u.og_images.insert(self.og_source.clone());
            });
            if let Some(url) = og_image_url(&self.og_image) {
                let url = h(&url);
                let _ = writeln!(o, "    <meta property=\"og:image\" content=\"{url}\">");
                let _ = writeln!(o, "    <meta name=\"twitter:image\" content=\"{url}\">");
                if let Some((w, hgt)) = image_size(&path) {
                    let _ = writeln!(o, "    <meta property=\"og:image:width\" content=\"{w}\">");
                    let _ = writeln!(
                        o,
                        "    <meta property=\"og:image:height\" content=\"{hgt}\">"
                    );
                }
            } else {
                missing(format!("{path}: og:image not found"));
            }
        }
        if self.og_type == "article" {
            let published = self.published.as_deref().unwrap_or_default();
            let _ = writeln!(
                o,
                "    <meta property=\"article:published_time\" content=\"{published}\">"
            );
            if self.was_modified() {
                let modified = self.modified.as_deref().unwrap_or_default();
                let _ = writeln!(
                    o,
                    "    <meta property=\"article:modified_time\" content=\"{modified}\">"
                );
            }
            o.push_str("    <meta property=\"article:author\" content=\"John H. Ring IV\">\n");
            let section = self.section.as_deref().unwrap_or("Technology");
            let _ = writeln!(
                o,
                "    <meta property=\"article:section\" content=\"{}\">",
                h(section)
            );
            for tag in &self.tags {
                let _ = writeln!(
                    o,
                    "    <meta property=\"article:tag\" content=\"{}\">",
                    h(tag)
                );
            }
        }
        o.trim_end().to_string()
    }

    /// The "Posted on … • Last modified …" line shared by the post header and blog list.
    fn dates(&self) -> String {
        let p = self.published.as_deref().unwrap_or_default();
        let mut o = format!(
            "Posted on <time datetime=\"{p}\">{}</time> by John",
            long_date(p)
        );
        if self.was_modified() {
            let m = self.modified.as_deref().unwrap_or_default();
            let _ = write!(
                o,
                " • Last modified <time datetime=\"{m}\">{}</time>",
                long_date(m)
            );
        }
        o
    }

    /// A blog post's header: title, dates, tag badges.
    pub fn full_header(&self) -> String {
        let mut title = h(&self.title);
        if let Some(s) = &self.subtitle {
            let _ = write!(title, ": <small class=\"text-muted\">{}</small>", h(s));
        }
        let badges: Vec<String> = self.tags.iter().map(|t| badge(t)).collect();
        format!(
            "<header class=\"mb-4\">
            <div class=\"mb-3\">
                <h1 class=\"fw-bolder bg-parchment mt-2\">{title}</h1>
            </div>
            <div class=\"text-muted fst-italic mb-2\">{}</div>
            {}
        </header>",
            self.dates(),
            badges.join("\n            ")
        )
    }

    /// A post's entry on the blog listing page.
    pub fn blog_entry(&self, url: &str) -> String {
        let mut o = String::from("<article class=\"mb-4\">\n");
        let _ = write!(
            o,
            "    <h2 class=\"fw-bolder mb-1 fs-4\"><a href=\"{}\" class=\"unlink\"><i>{}",
            h(url),
            h(&self.title)
        );
        if let Some(s) = &self.subtitle {
            let _ = write!(o, " <small class=\"text-muted\">{}</small>", h(s));
        }
        o.push_str("</i></a></h2>\n");
        let _ = writeln!(
            o,
            "    <div class=\"text-muted fst-italic mb-2\">{}</div>",
            self.dates()
        );
        o.push_str("    <div class=\"mb-3\">\n");
        for tag in &self.tags {
            let _ = writeln!(o, "        {}", badge(tag));
        }
        o.push_str("    </div>\n    <div class=\"row\">\n");
        let display = self.blog_image.as_deref().unwrap_or(&self.og_image);
        o.push_str(if display.is_empty() {
            "        <div class=\"col-12\">\n"
        } else {
            "        <div class=\"col-md-8\">\n"
        });
        match &self.html_description {
            Some(d) => {
                let _ = writeln!(o, "            {d}");
            }
            None => {
                let _ = write!(
                    o,
                    "            <p class=\"lead\">\n                {}\n            </p>\n",
                    h(&self.description)
                );
            }
        }
        o.push_str("        </div>\n");
        if !display.is_empty() {
            o.push_str("        <div class=\"col-md-4\">\n");
            let _ = writeln!(o, "            <a href=\"{}\">", h(url));
            let img = responsive_image(
                display,
                "column",
                &self.title,
                "img-fluid rounded",
                &["(min-width: 768px) 25vw", "100vw"],
                &[],
                "",
            );
            let _ = writeln!(o, "                {img}");
            o.push_str("            </a>\n        </div>\n");
        }
        o.push_str("    </div>\n</article>\n");
        o
    }
}

/// `BlogTags::renderBadge()`.
pub fn badge(tag: &str) -> String {
    let content = match tag {
        "C" => icon("c"),
        "Rust" => icon("rust") + "ust",
        "Python" => icon("python") + " Python",
        "Claude" => icon("claude-icon") + " Claude",
        "Qwen" => icon("qwen-icon") + " Qwen",
        "Ollama" => icon("ollama-icon") + " Ollama",
        "LM Studio" => icon("lm-studio-icon") + " LM Studio",
        "Computer Science" => {
            "<span class=\"tag-accent\" aria-hidden=\"true\">λ</span> Computer Science".into()
        }
        "Compilers" => icon("gear") + " Compilers",
        "Cybersecurity" => format!(
            "<span class=\"tag-accent\">{}</span> Cybersecurity",
            icon("shield-lock")
        ),
        "Cryptography" => icon("cipher-wheel") + " Cryptography",
        "LLMs" => icon("chat-square-text") + " LLMs",
        "Agentic Coding" => icon("robot") + " Agentic Coding",
        "Local Inference" => icon("gpu-card") + " Local Inference",
        "AI Risk" => icon("exclamation-triangle") + " AI Risk",
        "Systems Programming" => icon("cpu") + " Systems Programming",
        "Programming Languages" => icon("code-slash") + " Programming Languages",
        "Networking" => icon("hdd-network") + " Networking",
        "Web Development" => icon("globe2") + " Web Development",
        other => other.to_string(),
    };
    format!("<span class=\"badge bg-primary text-decoration-none\">{content}</span>")
}

// ── Research / press entries: data the templates need, pre-escaped ──────────

pub fn research_image(r: &Research) -> String {
    let data: Vec<(&str, String)> = r
        .caption
        .map(|c| ("description", strip_tags(c)))
        .into_iter()
        .collect();
    let data: Vec<(&str, &str)> = data.iter().map(|(k, v)| (*k, v.as_str())).collect();
    responsive_image(
        r.image.unwrap_or_default(),
        "column",
        r.image_alt.unwrap_or_default(),
        "img-fluid",
        &["(min-width: 768px) 33vw", "100vw"],
        &data,
        "",
    )
}

pub fn press_image(p: &Press) -> String {
    let data: Vec<(&str, String)> = p
        .caption
        .map(|c| ("description", strip_tags(c)))
        .into_iter()
        .collect();
    let data: Vec<(&str, &str)> = data.iter().map(|(k, v)| (*k, v.as_str())).collect();
    responsive_image(
        p.image,
        "column",
        p.image_alt,
        "img-fluid",
        &["(min-width: 768px) 42vw", "100vw"],
        &data,
        "",
    )
}

pub fn link_icon(l: &Link) -> String {
    icon(l.icon.unwrap_or_default())
}
