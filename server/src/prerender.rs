//! The pages and the feed, rendered once at startup (production only). Nothing a page
//! is built from changes while the process runs (templates and data are compiled in, the
//! files are held in memory), so every request for a page gets the same HTML except for
//! its CSP nonce. Rendering per request cost 8-26 µs a page; filling in the nonce costs
//! a copy (under 1 µs).
//!
//! Each page is rendered with a random placeholder for the nonce and cut there; a
//! request joins the pieces with its own nonce. The output also holds the year (the
//! footer, the feed's rights line), so a process still running after New Year renders
//! per request again, as dev mode always does.

use std::collections::HashMap;
use std::sync::OnceLock;

use crate::{data, feed, pages};

struct Prerendered {
    year: i32,
    /// Each page's HTML, cut wherever the nonce goes.
    pages: HashMap<&'static str, Vec<String>>,
    feed: String,
}

static DONE: OnceLock<Prerendered> = OnceLock::new();

/// Render every page and the feed for `year`. `placeholder` stands in for the nonce: a
/// fresh random nonce, so it can't occur anywhere else in a page.
pub fn install(year: i32, placeholder: &str) {
    assert!(!placeholder.is_empty());
    let pages = (data::PAGES.iter())
        .map(|&name| {
            let html = pages::render_page(name, placeholder.to_string(), year);
            let pieces = html.split(placeholder).map(str::to_string).collect();
            (name, pieces)
        })
        .collect();
    let _ = DONE.set(Prerendered {
        year,
        pages,
        feed: feed::render(year),
    });
}

/// The page with `nonce` filled in: exactly what `pages::render_page` returns. None if
/// nothing was prerendered (dev mode) or the year has changed since.
pub fn page(name: &str, nonce: &str, year: i32) -> Option<String> {
    let done = DONE.get().filter(|d| d.year == year)?;
    Some(done.pages.get(name)?.join(nonce))
}

/// The feed, under the same conditions.
pub fn feed(year: i32) -> Option<&'static str> {
    let done = DONE.get().filter(|d| d.year == year)?;
    Some(&done.feed)
}
