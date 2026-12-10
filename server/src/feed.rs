//! Atom feed (was www/feed.php).

use std::fmt::Write as _;

use crate::data::{BLOG_POSTS, PRESS, RESEARCH};
use crate::php::{h_xml, strip_tags, substr_bytes};

const BASE: &str = "https://johnhringiv.com";

struct Entry {
    title: String,
    url: String,
    id: String,
    /// ISO 8601 as PHP's `format('c')` prints it (all entries are UTC).
    published: String,
    updated: String,
    summary: String,
    section: &'static str,
    thumbnail: Option<String>,
}

/// `new DateTime($iso)->format('c')` for the stored `...T00:00:00+00:00` dates.
fn iso(date: &str) -> String {
    assert!(
        date.ends_with("+00:00") && date.len() == 25,
        "unexpected date {date}"
    );
    date.to_string()
}

pub fn render(year: i32) -> String {
    let mut entries = Vec::new();
    for p in BLOG_POSTS {
        let title = match p.subtitle {
            Some(s) => format!("{}: {s}", p.title),
            None => p.title.to_string(),
        };
        let og = match p.og_image.strip_suffix(".svg") {
            Some(stem) => format!("{stem}.png"),
            None => p.og_image.to_string(),
        };
        entries.push(Entry {
            title,
            url: format!("{BASE}/{}", p.slug),
            id: format!("tag:johnhringiv.com,2024:blog/{}", p.slug),
            published: format!("{}T12:00:00+00:00", p.published),
            updated: format!("{}T12:00:00+00:00", p.modified),
            summary: h_xml(p.description),
            section: "blog",
            thumbnail: Some(format!("{BASE}{og}")),
        });
    }
    for r in RESEARCH {
        let mut url = r
            .links
            .first()
            .map(|l| l.url.to_string())
            .unwrap_or_else(|| format!("{BASE}/research"));
        if !(url.starts_with("http://") || url.starts_with("https://")) {
            url = format!("{BASE}/{}", url.trim_start_matches('/'));
        }
        let stripped = strip_tags(r.description);
        // substr() counts bytes; a cut inside a UTF-8 character makes htmlspecialchars return "".
        let summary = substr_bytes(&stripped, 300)
            .map(|s| h_xml(&format!("{s}...")))
            .unwrap_or_default();
        entries.push(Entry {
            title: r.title.to_string(),
            url,
            id: format!("tag:johnhringiv.com,2024:research/{}", r.slug),
            published: iso(r.date),
            updated: iso(r.date),
            summary,
            section: "research",
            thumbnail: r
                .image
                .filter(|i| !i.is_empty())
                .map(|i| format!("{BASE}{i}")),
        });
    }
    for p in PRESS {
        entries.push(Entry {
            title: p.title.to_string(),
            url: p.url.to_string(),
            id: format!("tag:johnhringiv.com,2024:press/{}", p.slug),
            published: iso(p.date),
            updated: iso(p.date),
            summary: h_xml(p.description),
            section: "press",
            thumbnail: (!p.image.is_empty()).then(|| format!("{BASE}{}", p.image)),
        });
    }
    // usort by published, newest first (stable, like PHP 8's sort). Same-offset ISO strings
    // compare chronologically.
    entries.sort_by(|a, b| b.published.cmp(&a.published));
    let feed_updated = entries
        .first()
        .map(|e| e.updated.clone())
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
    o.push_str("  <icon>https://johnhringiv.com/img/favicon_io/favicon-32x32.png</icon>\n");
    o.push_str(
        "  <logo>https://johnhringiv.com/img/favicon_io/android-chrome-192x192.png</logo>\n",
    );
    let _ = writeln!(
        o,
        "  <rights>Copyright (c) {year} John H. Ring IV</rights>\n"
    );
    for e in &entries {
        o.push_str("  <entry>\n");
        let _ = writeln!(o, "    <title>{}</title>", h_xml(&e.title));
        let _ = writeln!(
            o,
            "    <link href=\"{}\" rel=\"alternate\" type=\"text/html\"/>",
            h_xml(&e.url)
        );
        let _ = writeln!(o, "    <id>{}</id>", h_xml(&e.id));
        let _ = writeln!(o, "    <published>{}</published>", e.published);
        let _ = writeln!(o, "    <updated>{}</updated>", e.updated);
        let _ = writeln!(o, "    <summary type=\"text\">{}</summary>", e.summary);
        let _ = writeln!(o, "    <category term=\"{}\"/>", h_xml(e.section));
        if let Some(t) = &e.thumbnail {
            let _ = writeln!(o, "    <media:thumbnail url=\"{}\"/>", h_xml(t));
        }
        o.push_str("  </entry>\n");
    }
    o.push_str("</feed>\n");
    o
}
