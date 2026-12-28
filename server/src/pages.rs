//! Page templates (server/templates/) and the context
//! they render with.

use askama::Template;

use crate::data::{self, BLOG_POSTS, PRESS, Press, RESEARCH, Research};
use crate::html::{h, strip_tags};
use crate::radar;
use crate::render::{self, PageInfo};

/// Everything a template can reach as `c`.
pub struct Ctx {
    pub info: Option<PageInfo>,
    /// CSP nonce for this response.
    pub nonce: String,
    /// The page's template name (`<body id>`, nav highlighting, footer logos).
    pub fname: &'static str,
    pub year: i32,
}

/// The `sizes` argument of a template's image, as its parts.
fn split_sizes(sizes: &str) -> Vec<&str> {
    if sizes.is_empty() {
        vec![]
    } else {
        sizes.split(", ").collect()
    }
}

impl Ctx {
    fn info(&self) -> &PageInfo {
        self.info.as_ref().expect("page without PageInfo")
    }

    pub fn meta_tags(&self) -> String {
        self.info
            .as_ref()
            .map(PageInfo::meta_tags)
            .unwrap_or_default()
    }
    pub fn full_header(&self) -> String {
        self.info().full_header()
    }
    pub fn html_description(&self) -> &str {
        self.info().html_description.as_deref().unwrap_or_default()
    }
    pub fn vurl(&self, rel: &str) -> String {
        render::versioned_url(rel)
    }
    /// bundle.css plus the page's extra stylesheets, one per line.
    pub fn head_assets(&self) -> String {
        let extra = self.info.iter().flat_map(|i| &i.extra_css);
        std::iter::once("/generated/bundle.css")
            .chain(extra.map(String::as_str))
            .map(render::versioned_asset)
            .collect::<Vec<_>>()
            .join("\n    ")
    }
    /// The page's extra scripts, then bundle.js, one per line.
    pub fn body_assets(&self) -> String {
        let extra = self.info.iter().flat_map(|i| &i.extra_js);
        extra
            .map(String::as_str)
            .chain(std::iter::once("/generated/bundle.js"))
            .map(render::versioned_asset)
            .collect::<Vec<_>>()
            .join("\n")
    }
    pub fn icon(&self, name: &str) -> String {
        render::icon(name)
    }
    pub fn include(&self, rel: &str) -> std::borrow::Cow<'static, str> {
        render::include(rel)
    }
    pub fn img(&self, src: &str, preset: &str, alt: &str, class: &str, sizes: &str) -> String {
        render::responsive_image(src, preset, alt, class, &split_sizes(sizes), &[], false)
    }
    /// `img()` for a page's main image, visible without scrolling: fetched first, not lazily.
    pub fn img_priority(
        &self,
        src: &str,
        preset: &str,
        alt: &str,
        class: &str,
        sizes: &str,
    ) -> String {
        render::responsive_image(src, preset, alt, class, &split_sizes(sizes), &[], true)
    }
    /// The common case: "standard" widths, full-width (`img-fluid`, sizes 100vw).
    #[allow(dead_code)] // a template helper; unused until a template calls it
    pub fn image(&self, src: &str, alt: &str) -> String {
        render::responsive_image(src, "standard", alt, "img-fluid", &[], &[], false)
    }
    pub fn h(&self, s: &str) -> String {
        h(s)
    }
    pub fn h_strip(&self, s: &str) -> String {
        h(&strip_tags(s))
    }
    /// A data-file link's href: a local file gets its versioned URL.
    pub fn link_url(&self, url: &str) -> String {
        h(&render::link_url(url))
    }
    pub fn link_icon(&self, l: &data::Link) -> String {
        render::link_icon(l)
    }
    pub fn research_image(&self, r: &Research) -> String {
        render::research_image(r)
    }
    pub fn press_image(&self, p: &Press) -> String {
        render::press_image(p)
    }

    /// top.php's nav loop.
    pub fn nav(&self) -> String {
        ["index", "research", "press", "blog"]
            .iter()
            .map(|&page| {
                let name = match page {
                    "index" => "Home".to_string(),
                    p => p[..1].to_uppercase() + &p[1..],
                };
                let active = if self.fname == page { " active" } else { "" };
                let href = if page == "index" { "" } else { page };
                format!("<li><a class=\"nav-link{active}\" href=\"/{href}\">{name}</a></li>")
            })
            .collect::<Vec<_>>()
            .join("\n                ")
    }

    /// The home page's "Recent Posts" list.
    pub fn recent_posts(&self) -> String {
        let items: Vec<String> = BLOG_POSTS
            .iter()
            .take(3)
            .map(|p| {
                let sub = p
                    .subtitle
                    .map(|s| format!(" <small class=\"text-muted\">- {}</small>", h(s)))
                    .unwrap_or_default();
                format!(
                    "<li class=\"mb-2\"><a href=\"/{}\">{}</a>{sub}</li>",
                    h(p.slug),
                    h(p.title)
                )
            })
            .collect();
        items.join("\n                ")
    }

    /// The blog page's post list.
    pub fn blog_entries(&self) -> String {
        let mut o = String::new();
        for (i, p) in BLOG_POSTS.iter().enumerate() {
            o.push_str(&PageInfo::post(p, "").blog_entry(p.slug));
            if i + 1 < BLOG_POSTS.len() {
                o.push_str("<hr class='my-5'>\n");
            }
        }
        o
    }

    pub fn has_research(&self, category: &str) -> bool {
        RESEARCH.iter().any(|r| r.category == category)
    }

    pub fn research_list(&self, category: &str) -> String {
        RESEARCH
            .iter()
            .filter(|r| r.category == category)
            .enumerate()
            .map(|(i, e)| {
                ResearchEntry {
                    c: self,
                    e,
                    first: i == 0,
                }
                .render()
                .unwrap()
            })
            .collect()
    }

    pub fn press_list(&self) -> String {
        PRESS
            .iter()
            .enumerate()
            .map(|(i, e)| {
                PressEntry {
                    c: self,
                    e,
                    first: i == 0,
                }
                .render()
                .unwrap()
            })
            .collect()
    }

    pub fn cvl_stat_wheels(&self) -> String {
        radar::cvl_stat_wheels()
    }
    pub fn cvl_decision_radar(&self) -> String {
        radar::cvl_decision_radar()
    }
}

#[derive(Template)]
#[template(path = "layout/top.html", escape = "none")]
struct Top<'a> {
    c: &'a Ctx,
}

#[derive(Template)]
#[template(path = "layout/footer.html", escape = "none")]
struct Footer<'a> {
    c: &'a Ctx,
}

#[derive(Template)]
#[template(path = "entries/research.html", escape = "none")]
struct ResearchEntry<'a> {
    c: &'a Ctx,
    e: &'a Research,
    first: bool,
}

#[derive(Template)]
#[template(path = "entries/press.html", escape = "none")]
struct PressEntry<'a> {
    c: &'a Ctx,
    e: &'a Press,
    first: bool,
}

/// Page metadata. The canonical URL comes from the page name, never the request.
fn page_info(fname: &str) -> Option<PageInfo> {
    let canonical = if fname == "index" {
        "/".to_string()
    } else {
        format!("/{fname}")
    };
    Some(match fname {
        "404" => return None,
        "index" => PageInfo::website(
            "John H. Ring IV - Home",
            "Principal Data Scientist for Cybersecurity & Enterprise Technology at MassMutual, leading the enterprise's move to agentic AI. PhD in Computer Science, University of Vermont.",
            "/img/open_graph/home.svg",
            &canonical,
        ),
        "blog" => PageInfo::website(
            "Blog | John H. Ring IV",
            "Technical blog posts on AI, machine learning, software engineering, and computer science.",
            "/img/blog/open_graph/blog.svg",
            &canonical,
        ),
        "research" => PageInfo::website(
            "Research & Innovation | John H. Ring IV",
            "Research publications, preprints, and patents in cybersecurity, computational finance, and network security.",
            "/img/abstracts/complexity_2022.jpg",
            &canonical,
        ),
        "press" => PageInfo::website(
            "Press | John H. Ring IV",
            "Media coverage and press releases featuring John H. Ring IV's research in computational finance and cybersecurity.",
            "/img/press/2025_Marblehead.jpg",
            &canonical,
        ),
        slug => PageInfo::post(
            data::post(slug).unwrap_or_else(|| {
                panic!(
                    "page {slug} is neither a listed page nor a blog post in data/blog_posts.toml"
                )
            }),
            &canonical,
        ),
    })
}

/// The page name for a request path, if it is a page (`/` → index, `/blog` → blog).
pub fn page_for(path: &str) -> Option<&'static str> {
    let name = if path == "/" {
        "index"
    } else {
        path.strip_prefix('/')?
    };
    data::PAGES
        .iter()
        .copied()
        .find(|p| *p == name && *p != "404")
}

/// Render a full page: layout top + the page + layout footer.
pub fn render_page(fname: &'static str, nonce: String, year: i32) -> String {
    let c = Ctx {
        info: page_info(fname),
        nonce,
        fname,
        year,
    };
    let mut out = Top { c: &c }.render().unwrap();
    out.push_str(&data::render_body(&c));
    out.push_str(&Footer { c: &c }.render().unwrap());
    out
}
