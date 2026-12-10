//! Byte-for-byte equivalents of the PHP functions the old pages used, so the port
//! renders exactly what PHP did (checked by scripts/parity/compare.py).

use std::fmt::Write;

/// `htmlspecialchars($s)` with PHP 8 defaults (ENT_QUOTES | ENT_SUBSTITUTE | ENT_HTML401).
pub fn h(s: &str) -> String {
    escape(s, true, true)
}

/// `htmlspecialchars($s, ENT_COMPAT, 'UTF-8')`: leaves single quotes alone.
pub fn h_compat(s: &str) -> String {
    escape(s, true, false)
}

/// `htmlspecialchars($s, ENT_XML1, 'UTF-8')`: no quote flag, so neither quote is escaped.
pub fn h_xml(s: &str) -> String {
    escape(s, false, false)
}

fn escape(s: &str, double: bool, single: bool) -> String {
    let mut out = String::with_capacity(s.len() + 16);
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' if double => out.push_str("&quot;"),
            '\'' if single => out.push_str("&#039;"),
            c => out.push(c),
        }
    }
    out
}

/// PHP `strip_tags()` for the simple markup in the data files (no `<` inside attribute
/// values): drops `<...>` tags and `<!-- -->` comments, keeps text and entities.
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
            None => return out, // unterminated tag: PHP drops the rest
        }
    }
    out.push_str(rest);
    out
}

/// `substr($s, 0, $n)`: PHP counts bytes. If the cut lands inside a UTF-8 sequence the
/// result is invalid UTF-8, which `htmlspecialchars` (without ENT_SUBSTITUTE) turns into
/// an empty string; `None` reports that case.
pub fn substr_bytes(s: &str, n: usize) -> Option<&str> {
    if s.len() <= n { Some(s) } else { s.get(..n) }
}

/// `echo $float` / string interpolation of a float (precision=14, shortest form).
pub fn float_str(x: f64) -> String {
    if x == x.trunc() && x.abs() < 1e15 {
        if x == 0.0 && x.is_sign_negative() {
            return "-0".to_string();
        }
        return format!("{}", x as i64);
    }
    // precision=14: round to 14 significant digits, then print the shortest form.
    let s = format!("{:.13e}", x);
    let (mant, exp) = s.split_once('e').unwrap();
    let exp: i32 = exp.parse().unwrap();
    let mant = mant.trim_end_matches('0').trim_end_matches('.');
    let digits: String = mant.chars().filter(|c| c.is_ascii_digit()).collect();
    positional_or_exp(x < 0.0, &digits, exp).replace('e', "E") // echo prints 1.0E-7
}

/// `json_encode` of a float (serialize_precision=-1: shortest round-trip digits; integral
/// values print without a fraction).
#[allow(dead_code)] // used by build.rs
pub fn json_float(x: f64) -> String {
    if x == x.trunc() && x.abs() < 1e15 {
        return format!("{}", x as i64);
    }
    let s = format!("{:e}", x); // shortest round-trip, e.g. "1.234e-1"
    let (mant, exp) = s.split_once('e').unwrap();
    let exp: i32 = exp.parse().unwrap();
    let digits: String = mant.chars().filter(|c| c.is_ascii_digit()).collect();
    positional_or_exp(x < 0.0, &digits, exp)
}

/// Lay out significant `digits` (d.ddd × 10^exp) the way PHP's zend_gcvt does: positional
/// for -5 < exp < 15, otherwise `d.ddde±X` (".0" on a one-digit mantissa).
fn positional_or_exp(neg: bool, digits: &str, exp: i32) -> String {
    let mut out = String::new();
    if neg {
        out.push('-');
    }
    if !(-4..15).contains(&exp) {
        out.push_str(&digits[..1]);
        out.push('.');
        if digits.len() > 1 {
            out.push_str(&digits[1..]);
        } else {
            out.push('0');
        }
        let _ = write!(out, "e{}{}", if exp < 0 { '-' } else { '+' }, exp.abs());
        return out;
    }
    if exp < 0 {
        out.push_str("0.");
        for _ in 0..(-exp - 1) {
            out.push('0');
        }
        out.push_str(digits);
    } else {
        let int_len = exp as usize + 1;
        if digits.len() <= int_len {
            out.push_str(digits);
            for _ in digits.len()..int_len {
                out.push('0');
            }
        } else {
            out.push_str(&digits[..int_len]);
            out.push('.');
            out.push_str(&digits[int_len..]);
        }
    }
    out
}

/// `json_encode` of a string with PHP's default flags: `/` escaped as `\/`, non-ASCII as
/// `\uXXXX` (UTF-16 surrogate pairs above the BMP).
#[allow(dead_code)] // used by build.rs
pub fn json_str(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '/' => out.push_str("\\/"),
            '\u{08}' => out.push_str("\\b"),
            '\u{0c}' => out.push_str("\\f"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 || (c as u32) > 0x7e => {
                let mut buf = [0u16; 2];
                for unit in c.encode_utf16(&mut buf) {
                    let _ = write!(out, "\\u{:04x}", unit);
                }
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// `date->format('F j, Y')` for a `YYYY-MM-DD` date.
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
    let (y, m, d) = split_ymd(ymd);
    format!("{} {}, {}", MONTHS[m as usize - 1], d, y)
}

pub fn split_ymd(s: &str) -> (i32, u32, u32) {
    let y = s[0..4].parse().expect("year");
    let m = s[5..7].parse().expect("month");
    let d = s[8..10].parse().expect("day");
    (y, m, d)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escaping_matches_php() {
        assert_eq!(h("a\"b'c&<>"), "a&quot;b&#039;c&amp;&lt;&gt;");
        assert_eq!(h_compat("x'\""), "x'&quot;");
        assert_eq!(h_xml("a\"b'c&<"), "a\"b'c&amp;&lt;");
    }

    #[test]
    fn json_matches_php() {
        // php -r 'echo json_encode([0.5, 85.0, 1e-7, 0.1+0.2, "a/b", "é", 1.5e20]);'
        assert_eq!(json_float(0.5), "0.5");
        assert_eq!(json_float(85.0), "85");
        assert_eq!(json_float(1e-7), "1.0e-7");
        assert_eq!(json_float(0.1 + 0.2), "0.30000000000000004");
        assert_eq!(json_float(1.5e20), "1.5e+20");
        assert_eq!(json_str("a/b"), "\"a\\/b\"");
        assert_eq!(json_str("é"), "\"\\u00e9\"");
    }

    #[test]
    fn floats_echo_like_php() {
        assert_eq!(float_str(110.0), "110");
        assert_eq!(float_str(45.3), "45.3");
        assert_eq!(float_str(-12.5), "-12.5");
    }

    #[test]
    fn strip_tags_keeps_text() {
        assert_eq!(
            strip_tags("a <b>bold</b> &amp; <!-- c -->d"),
            "a bold &amp; d"
        );
    }
}
