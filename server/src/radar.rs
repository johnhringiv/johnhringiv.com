//! Radar ("stat wheel") SVGs for claude-vs-local.

use std::fmt::Write as _;

use crate::html::h;

const RADAR_AXES: [&str; 5] = ["Context", "Speed", "Precision", "Headroom", "Plan"];

pub struct Series<'a> {
    pub name: &'a str,
    pub variant: &'a str,
    pub scores: &'a [(&'a str, f64)],
}

/// Coordinates are rounded to one decimal; Display prints the shortest form ("110", "45.3").
fn fmt(x: f64) -> String {
    format!("{x}")
}

fn score(scores: &[(&str, f64)], axis: &str) -> f64 {
    scores
        .iter()
        .find(|(a, _)| *a == axis)
        .map(|(_, v)| *v)
        .unwrap_or(0.0)
}

/// Round to one decimal (half away from zero).
fn round1(v: f64) -> f64 {
    (v * 10.0).round() / 10.0
}

fn radar_svg(axes: &[&str], series: &[Series], caption: &str, size: u32) -> String {
    let n = axes.len();
    let size_f = size as f64;
    let cx = size_f / 2.0;
    let cy = size_f / 2.0 - if caption.is_empty() { 0.0 } else { 8.0 };
    let r = size_f * 0.30;
    let label_r = r + size_f * 0.075;
    let vb_h = size + if caption.is_empty() { 0 } else { 6 };

    let angle = |i: usize| (-90.0 + i as f64 * (360.0 / n as f64)).to_radians();
    let pt = |value: f64, radius: f64, i: usize| {
        let rad = angle(i);
        let d = (value / 10.0) * radius;
        (round1(cx + d * rad.cos()), round1(cy + d * rad.sin()))
    };

    let label = if caption.is_empty() {
        String::new()
    } else {
        h(caption)
    };
    let aria = if label.is_empty() {
        format!("{} ", axes.join(", "))
    } else {
        format!("{label} ")
    };
    let mut svg = format!(
        "<svg viewBox=\"0 0 {size} {vb_h}\" role=\"img\" aria-label=\"{}radar\" class=\"radar-wheel\">",
        h(&aria)
    );

    for ring in [2.0, 4.0, 6.0, 8.0, 10.0] {
        let pts: Vec<String> = (0..n)
            .map(|i| pt(ring, r, i))
            .map(|(x, y)| format!("{},{}", fmt(x), fmt(y)))
            .collect();
        let _ = write!(
            svg,
            "<polygon points=\"{}\" class=\"radar-grid\"/>",
            pts.join(" ")
        );
    }
    for (i, axis) in axes.iter().enumerate() {
        let (x, y) = pt(10.0, r, i);
        let _ = write!(
            svg,
            "<line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" class=\"radar-spoke\"/>",
            fmt(cx),
            fmt(cy),
            fmt(x),
            fmt(y)
        );
        let (lx, ly) = pt(10.0, label_r, i);
        let rad = angle(i);
        let anchor = if rad.cos().abs() < 0.3 {
            "middle"
        } else if rad.cos() > 0.0 {
            "start"
        } else {
            "end"
        };
        let dy = if rad.sin() > 0.3 {
            8.0
        } else if rad.sin() < -0.3 {
            -2.0
        } else {
            3.0
        };
        let _ = write!(
            svg,
            "<text x=\"{}\" y=\"{}\" text-anchor=\"{anchor}\" class=\"radar-axis-label\">{}</text>",
            fmt(lx),
            fmt(ly + dy),
            h(axis)
        );
    }
    for s in series {
        let pts: Vec<String> = (0..n)
            .map(|i| pt(score(s.scores, axes[i]), r, i))
            .map(|(x, y)| format!("{},{}", fmt(x), fmt(y)))
            .collect();
        let _ = write!(
            svg,
            "<polygon points=\"{}\" class=\"radar-data radar-data-{}\"/>",
            pts.join(" "),
            s.variant
        );
    }
    for s in series {
        for (i, axis) in axes.iter().enumerate() {
            let (x, y) = pt(score(s.scores, axis), r, i);
            let _ = write!(
                svg,
                "<circle cx=\"{}\" cy=\"{}\" r=\"2.4\" class=\"radar-dot-{}\"/>",
                fmt(x),
                fmt(y),
                s.variant
            );
        }
    }
    if !label.is_empty() {
        let _ = write!(
            svg,
            "<text x=\"{}\" y=\"{}\" text-anchor=\"middle\" class=\"radar-title\">{label}</text>",
            fmt(cx),
            size - 1
        );
    }
    svg + "</svg>"
}

/// `render_radar()`: one stat wheel over the fixed hardware axes.
pub fn render_radar(title: &str, scores: &[(&str, f64)]) -> String {
    radar_svg(
        &RADAR_AXES,
        &[Series {
            name: "",
            variant: "a",
            scores,
        }],
        title,
        220,
    )
}

/// `render_radar_overlay()`: (svg, legend html).
pub fn render_radar_overlay(axes: &[&str], series: &[Series], size: u32) -> (String, String) {
    let svg = radar_svg(axes, series, "", size);
    let mut legend = String::from("<ul class=\"radar-legend\">");
    for s in series {
        let _ = write!(
            legend,
            "<li class=\"radar-legend-item\"><span class=\"radar-swatch radar-swatch-{}\"></span>{}</li>",
            s.variant,
            h(s.name)
        );
    }
    legend.push_str("</ul>");
    (svg, legend)
}

/// The four stat wheels in claude-vs-local.
pub fn cvl_stat_wheels() -> String {
    [
        render_radar(
            "27B · Q4",
            &[
                ("Context", 4.0),
                ("Speed", 6.5),
                ("Precision", 7.0),
                ("Headroom", 3.0),
                ("Plan", 4.8),
            ],
        ),
        render_radar(
            "27B · Q3",
            &[
                ("Context", 7.1),
                ("Speed", 8.0),
                ("Precision", 5.0),
                ("Headroom", 7.0),
                ("Plan", 6.3),
            ],
        ),
        render_radar(
            "35B-A3B",
            &[
                ("Context", 5.8),
                ("Speed", 5.5),
                ("Precision", 7.0),
                ("Headroom", 5.0),
                ("Plan", 6.5),
            ],
        ),
        render_radar(
            "9B",
            &[
                ("Context", 10.0),
                ("Speed", 10.0),
                ("Precision", 10.0),
                ("Headroom", 10.0),
                ("Plan", 4.7),
            ],
        ),
    ]
    .concat()
}

/// The decision overlay radar in claude-vs-local.
pub fn cvl_decision_radar() -> String {
    let axes = [
        "Quality",
        "Parallelism",
        "Speed",
        "Privacy",
        "Availability",
        "Control",
    ];
    let (svg, legend) = render_radar_overlay(
        &axes,
        &[
            Series {
                name: "Local (Qwen 27B Q3)",
                variant: "qwen",
                scores: &[
                    ("Quality", 5.0),
                    ("Parallelism", 2.0),
                    ("Speed", 4.0),
                    ("Privacy", 10.0),
                    ("Availability", 9.0),
                    ("Control", 9.0),
                ],
            },
            Series {
                name: "Claude Code",
                variant: "claude",
                scores: &[
                    ("Quality", 10.0),
                    ("Parallelism", 10.0),
                    ("Speed", 9.0),
                    ("Privacy", 2.0),
                    ("Availability", 5.0),
                    ("Control", 4.0),
                ],
            },
        ],
        320,
    );
    svg + &legend
}
