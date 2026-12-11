//! Small HTML/text helpers for rendering.

/// Escape text for HTML or XML (element content or a quoted attribute).
pub fn h(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 16);
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#039;"),
            c => out.push(c),
        }
    }
    out
}

/// Drop `<...>` tags and `<!-- -->` comments from the simple markup in the data files
/// (no `<` inside attribute values), keeping text and entities.
pub fn strip_tags(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find('<') {
        out.push_str(&rest[..i]);
        rest = &rest[i..];
        let end = if rest.starts_with("<!--") {
            rest.find("-->").map(|j| j + 3)
        } else {
            rest.find('>').map(|j| j + 1)
        };
        match end {
            Some(j) => rest = &rest[j..],
            None => return out, // unterminated tag: drop the rest
        }
    }
    out.push_str(rest);
    out
}

/// At most `max` bytes of `s`, cut back to a character boundary.
pub fn truncate(s: &str, max: usize) -> &str {
    if s.len() <= max {
        return s;
    }
    let mut end = max;
    while !s.is_char_boundary(end) {
        end -= 1;
    }
    &s[..end]
}

/// `YYYY-MM-DD` as "December 8, 2026". Dates are validated at build time (build.rs).
pub fn long_date(ymd: &str) -> String {
    const MONTHS: [&str; 12] = [
        "January",
        "February",
        "March",
        "April",
        "May",
        "June",
        "July",
        "August",
        "September",
        "October",
        "November",
        "December",
    ];
    let mut parts = ymd.splitn(3, '-');
    let (y, m, d) = (parts.next(), parts.next(), parts.next());
    match (
        y,
        m.and_then(|m| m.parse::<usize>().ok()),
        d.and_then(|d| d.parse::<u32>().ok()),
    ) {
        (Some(y), Some(m @ 1..=12), Some(d)) => format!("{} {d}, {y}", MONTHS[m - 1]),
        _ => ymd.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escapes() {
        assert_eq!(h("a\"b'c&<>"), "a&quot;b&#039;c&amp;&lt;&gt;");
    }

    #[test]
    fn strip_tags_keeps_text() {
        assert_eq!(
            strip_tags("a <b>bold</b> &amp; <!-- c -->d"),
            "a bold &amp; d"
        );
    }

    #[test]
    fn truncate_respects_char_boundaries() {
        assert_eq!(truncate("héllo", 2), "h"); // 'é' is 2 bytes: bytes 1..3
        assert_eq!(truncate("héllo", 3), "hé");
        assert_eq!(truncate("abc", 10), "abc");
    }

    #[test]
    fn long_dates() {
        assert_eq!(long_date("2026-12-08"), "December 8, 2026");
    }
}
