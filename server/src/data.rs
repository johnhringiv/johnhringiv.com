//! Site content, compiled in from data/*.toml by build.rs, plus the generated page list.

pub struct BlogPost {
    pub slug: &'static str,
    pub title: &'static str,
    pub subtitle: Option<&'static str>,
    pub description: &'static str,
    pub html_description: Option<&'static str>,
    pub og_image: &'static str,
    pub blog_image: Option<&'static str>,
    /// `YYYY-MM-DD`
    pub published: &'static str,
    pub modified: &'static str,
    pub tags: &'static [&'static str],
    pub section: &'static str,
    pub extra_css: &'static [&'static str],
    pub extra_js: &'static [&'static str],
}

pub struct Link {
    pub icon: Option<&'static str>,
    pub image: Option<&'static str>,
    pub label: &'static str,
    pub url: &'static str,
}

pub struct Research {
    pub slug: &'static str,
    pub title: &'static str,
    pub authors: &'static [&'static str],
    pub venue: &'static str,
    /// ISO 8601 UTC, e.g. `2022-06-01T00:00:00+00:00`
    pub date: &'static str,
    pub date_display: &'static str,
    pub image: Option<&'static str>,
    pub image_alt: Option<&'static str>,
    pub caption: Option<&'static str>,
    pub description: &'static str,
    pub links: &'static [Link],
    pub category: &'static str,
}

pub struct Press {
    pub slug: &'static str,
    pub title: &'static str,
    pub url: &'static str,
    pub publication: &'static str,
    /// ISO 8601 UTC
    pub date: &'static str,
    pub date_display: &'static str,
    pub image: &'static str,
    pub image_alt: &'static str,
    pub caption: Option<&'static str>,
    pub description: &'static str,
    pub description_html: Option<&'static str>,
}

include!(concat!(env!("OUT_DIR"), "/generated.rs"));

pub fn post(slug: &str) -> Option<&'static BlogPost> {
    BLOG_POSTS.iter().find(|p| p.slug == slug)
}
