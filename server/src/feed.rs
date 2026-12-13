//! Atom feed (was www/feed.php).

use std::fmt::Write as _;

use crate::data::{BLOG_POSTS, PRESS, RESEARCH};
use crate::html::{h, strip_tags, truncate};
use crate::render::{link_url, og_image_url, versioned_path, versioned_url};

const BASE: &str = "https://johnhringiv.com";

struct Entry {
    title: String,
    url: String,
    id: String,
    /// ISO 8601, UTC (`+00:00`); build.rs validates the stored dates.
    published: String,
    updated: String,
    summary: String,
    section: &'static str,
    thumbnail: Option<String>,
}

/// A data-file link as the feed gives it: a file on this site by its versioned URL, as on
/// the page (`link_url`), and anything on this site made absolute.
fn absolute(url: &str) -> String {
    let url = link_url(url);
    let first = url.split('/').next().unwrap_or_default();
    if first.contains(':') || url.starts_with("//") {
        url
    } else {
        format!("{BASE}/{}", url.trim_start_matches('/'))
    }
}

pub fn render(year: i32) -> String {
    let mut entries = Vec::new();
    for p in BLOG_POSTS {
        let title = match p.subtitle {
            Some(s) => format!("{}: {s}", p.title),
            None => p.title.to_string(),
        };
        entries.push(Entry {
            title,
            url: format!("{BASE}/{}", p.slug),
            id: format!("tag:johnhringiv.com,2024:blog/{}", p.slug),
            published: format!("{}T12:00:00+00:00", p.published),
            updated: format!("{}T12:00:00+00:00", p.modified),
            summary: h(p.description),
            section: "blog",
            // The same generated, versioned image as the post's og:image.
            thumbnail: og_image_url(p.og_image),
        });
    }
    for r in RESEARCH {
        let url = match r.links.first() {
            Some(l) => absolute(l.url),
            None => format!("{BASE}/research"),
        };
        let stripped = strip_tags(r.description);
        // Summaries are the first 300 bytes of the plain text (cut at a character boundary).
        let summary = h(&format!("{}...", truncate(&stripped, 300)));
        entries.push(Entry {
            title: r.title.to_string(),
            url,
            id: format!("tag:johnhringiv.com,2024:research/{}", r.slug),
            published: r.date.to_string(),
            updated: r.date.to_string(),
            summary,
            section: "research",
            thumbnail: r
                .image
                .filter(|i| !i.is_empty())
                .map(|i| format!("{BASE}{}", versioned_path(i))),
        });
    }
    for p in PRESS {
        entries.push(Entry {
            title: p.title.to_string(),
            url: absolute(p.url),
            id: format!("tag:johnhringiv.com,2024:press/{}", p.slug),
            published: p.date.to_string(),
            updated: p.date.to_string(),
            summary: h(p.description),
            section: "press",
            thumbnail: (!p.image.is_empty()).then(|| format!("{BASE}{}", versioned_path(p.image))),
        });
    }
    // Newest first (stable sort). All dates are UTC ISO strings, so they
    // compare chronologically.
    entries.sort_by(|a, b| b.published.cmp(&a.published));
    // The feed changed when any entry did: the newest `updated`, not the newest post's.
    let feed_updated = entries
        .iter()
        .map(|e| e.updated.clone())
        .max()
        .unwrap_or_default();

    let mut o = String::from("<?xml version=\"1.0\" encoding=\"utf-8\"?>\n");
    o.push_str("<feed xmlns=\"http://www.w3.org/2005/Atom\" xmlns:media=\"http://search.yahoo.com/mrss/\">\n");
    o.push_str("  <title>John H. Ring IV</title>\n");
    o.push_str("  <subtitle>Blog, research publications, and press coverage</subtitle>\n");
    o.push_str("  <link href=\"https://johnhringiv.com/feed\" rel=\"self\" type=\"application/atom+xml\"/>\n");
    o.push_str(
        "  <link href=\"https://johnhringiv.com/\" rel=\"alternate\" type=\"text/html\"/>\n",
    );
    o.push_str("  <id>tag:johnhringiv.com,2024:feed</id>\n");
    let _ = writeln!(o, "  <updated>{feed_updated}</updated>");
    o.push_str("  <author>\n    <name>John H. Ring IV</name>\n    <uri>https://johnhringiv.com/</uri>\n  </author>\n");
    let _ = writeln!(
        o,
        "  <icon>{BASE}{}</icon>",
        versioned_url("/img/favicon_io/favicon.ico")
    );
    let _ = writeln!(
        o,
        "  <logo>{BASE}{}</logo>",
        versioned_url("/img/favicon_io/android-chrome-192x192.png")
    );
    let _ = writeln!(
        o,
        "  <rights>Copyright (c) {year} John H. Ring IV</rights>\n"
    );
    for e in &entries {
        o.push_str("  <entry>\n");
        let _ = writeln!(o, "    <title>{}</title>", h(&e.title));
        let _ = writeln!(
            o,
            "    <link href=\"{}\" rel=\"alternate\" type=\"text/html\"/>",
            h(&e.url)
        );
        let _ = writeln!(o, "    <id>{}</id>", h(&e.id));
        let _ = writeln!(o, "    <published>{}</published>", e.published);
        let _ = writeln!(o, "    <updated>{}</updated>", e.updated);
        let _ = writeln!(o, "    <summary type=\"text\">{}</summary>", e.summary);
        let _ = writeln!(o, "    <category term=\"{}\"/>", h(e.section));
        if let Some(t) = &e.thumbnail {
            let _ = writeln!(o, "    <media:thumbnail url=\"{}\"/>", h(t));
        }
        o.push_str("  </entry>\n");
    }
    o.push_str("</feed>\n");
    o
}
