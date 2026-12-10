//! Page templates (server/templates/, converted from the PHP pages) and the context
//! they render with.

use askama::Template;

use crate::data::{self, BLOG_POSTS, PRESS, Press, RESEARCH, Research};
use crate::php::{h, strip_tags};
use crate::radar;
use crate::render::{self, PageInfo};

/// Everything a template can reach as `c`.
pub struct Ctx {
    pub info: Option<PageInfo>,
    /// CSP nonce for this response.
    pub nonce: String,
    /// The page's PHP file name (`<body id>`, nav highlighting, footer logos).
    pub fname: &'static str,
    pub year: i32,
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
    pub fn include(&self, rel: &str) -> String {
        render::include(rel)
    }
    pub fn img(
        &self,
        src: &str,
        preset: &str,
        alt: &str,
        class: &str,
        sizes: &str,
        style: &str,
    ) -> String {
        let sizes: Vec<&str> = if sizes.is_empty() {
            vec![]
        } else {
            sizes.split(", ").collect()
        };
        render::responsive_image(src, preset, alt, class, &sizes, &[], style)
    }
    pub fn h(&self, s: &str) -> String {
        h(s)
    }
    pub fn h_strip(&self, s: &str) -> String {
        h(&strip_tags(s))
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

    pub fn cissp_models(&self) -> &'static str {
        data::CISSP_MODELS_JSON
    }
    pub fn cissp_per_question(&self) -> &'static str {
        data::CISSP_PER_QUESTION_JSON
    }
    pub fn cissp_agreement(&self) -> &'static str {
        data::CISSP_AGREEMENT_JSON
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

macro_rules! pages {
    ($($fname:literal => $ty:ident @ $path:literal),* $(,)?) => {
        $(
            #[derive(Template)]
            #[template(path = $path, escape = "none")]
            #[allow(dead_code)] // `c` is unused by templates that need no context (404)
            struct $ty<'a> {
                c: &'a Ctx,
            }
        )*

        /// Every page, by PHP file name.
        pub const PAGES: &[&str] = &[$($fname),*];

        fn body(c: &Ctx) -> String {
            match c.fname {
                $($fname => $ty { c }.render().unwrap(),)*
                other => unreachable!("no template for {other}"),
            }
        }
    };
}

pages! {
    "index" => Index @ "pages/index.html",
    "blog" => Blog @ "pages/blog.html",
    "research" => ResearchPage @ "pages/research.html",
    "press" => PressPage @ "pages/press.html",
    "404" => NotFound @ "pages/404.html",
    "a_subtle_python_threading_bug" => ThreadingBug @ "pages/a_subtle_python_threading_bug.html",
    "ai-cyber-doom" => AiCyberDoom @ "pages/ai-cyber-doom.html",
    "claude-vs-local" => ClaudeVsLocal @ "pages/claude-vs-local.html",
    "ncc-not-complete-but-capable" => Ncc @ "pages/ncc-not-complete-but-capable.html",
    "secure-scalable-home-web-hosting" => Hosting @ "pages/secure-scalable-home-web-hosting.html",
    "small-brains-big-test" => SmallBrains @ "pages/small-brains-big-test.html",
    "when-five-plus-five-equals-eleven" => FivePlusFive @ "pages/when-five-plus-five-equals-eleven.html",
}

/// The PageInfo each page built in PHP. `uri_path` is the request path (REQUEST_URI
/// without the query), which PHP used for the canonical URL.
fn page_info(fname: &str, uri_path: &str) -> Option<PageInfo> {
    let canonical = if fname == "index" || uri_path == "/index" {
        "/".to_string()
    } else {
        uri_path
            .strip_suffix(".php")
            .unwrap_or(uri_path)
            .to_string()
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
            data::post(slug).unwrap_or_else(|| panic!("no post {slug}")),
            &canonical,
        ),
    })
}

/// Render a full page: top.php + the page + footer.php.
pub fn render_page(fname: &'static str, uri_path: &str, nonce: String, year: i32) -> String {
    let c = Ctx {
        info: page_info(fname, uri_path),
        nonce,
        fname,
        year,
    };
    let mut out = Top { c: &c }.render().unwrap();
    out.push_str(&body(&c));
    out.push_str(&Footer { c: &c }.render().unwrap());
    out
}
