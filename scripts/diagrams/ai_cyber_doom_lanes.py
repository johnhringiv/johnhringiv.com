# Generates www/img/blog/ai_cyber_doom/crypto-lanes.svg
# Usage: python3 scripts/diagrams/ai_cyber_doom_lanes.py [output.svg]
import html
import os
import sys
from pathlib import Path

# Diagram palette (see docs/STYLE_GUIDE.md "Static SVG Diagrams").
BG = "#fcf5e3"
TXT = "#473822"
GREEN = "#009c50"
RUST = "#993f00"
MUTED = "#7a6a5a"

W = 900
L = 150
R = 870
TOP = 96
LANE = 74
Y0 = 1975
Y1 = 2037


def x(y):
    return L + (y - Y0) * (R - L) / (Y1 - Y0)


# (name, sub, start, end, events) events: (year, kind, label) kind: break|fix
lanes = [
    # (year, kind, label, side, anchor): side above|below; anchor start|middle|end
    (
        "DES",
        "encryption",
        1977,
        2005,
        [
            (1998, "break", "cracked in 56 h", "above", "middle"),
            (2001, "fix", "AES", "below", "end"),
            (2005, "fix", "withdrawn", "below", "start"),
        ],
    ),
    (
        "MD5",
        "hashing",
        1992,
        2011,
        [
            (2004, "break", "collisions", "above", "end"),
            (2011, "fix", "barred for signatures", "below", "middle"),
            (2012, "break", "Flame forgery", "above", "start"),
        ],
    ),
    (
        "SHA-1",
        "hashing",
        1995,
        2030,
        [
            (2011, "fix", "deprecated", "below", "middle"),
            (2017, "break", "first collision", "above", "middle"),
            (2030, "fix", "retired", "below", "middle"),
        ],
    ),
    (
        "RC4",
        "encryption",
        1987,
        2015,
        [(2013, "break", "TLS attacks", "above", "end"), (2015, "fix", "banned in TLS", "below", "start")],
    ),
    (
        "RSA / ECC",
        "public key",
        1977,
        2035,
        [
            (2024, "fix", "post-quantum standards", "above", "end"),
            (2030, "fix", "deprecated", "below", "start"),
            (2035, "fix", "disallowed", "above", "end"),
        ],
    ),
]
H = TOP + LANE * len(lanes) + 70
o = []
a = o.append
a(f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {W} {H}" font-family="Segoe UI, Arial, sans-serif">')
a(
    "<title>Each algorithm from introduction to retirement, with public breaks and the standards changes that followed</title>"
)
a(f'<rect width="{W}" height="{H}" fill="{BG}"/>')
a(
    f'<text x="{W / 2}" y="34" font-size="20" font-weight="bold" fill="{TXT}" text-anchor="middle">From standard to retirement, one algorithm at a time</text>'
)
# axis
ay = TOP + LANE * len(lanes) - 10
for yr in range(1980, 2036, 10):
    a(f'<line x1="{x(yr):.1f}" y1="{TOP - 20}" x2="{x(yr):.1f}" y2="{ay}" stroke="{MUTED}" stroke-opacity="0.2"/>')
    a(f'<text x="{x(yr):.1f}" y="{ay + 18}" font-size="12" fill="{MUTED}" text-anchor="middle">{yr}</text>')
# today
tx = x(2026.9)
a(
    f'<line x1="{tx:.1f}" y1="{TOP - 24}" x2="{tx:.1f}" y2="{ay}" stroke="{TXT}" stroke-dasharray="3 4" stroke-opacity="0.6"/>'
)
a(f'<text x="{tx:.1f}" y="{TOP - 30}" font-size="12" fill="{TXT}" text-anchor="middle">today</text>')
for i, (name, sub, st, en, ev) in enumerate(lanes):
    cy = TOP + i * LANE + 14
    a(
        f'<text x="{L - 14}" y="{cy + 2}" font-size="15" font-weight="bold" fill="{TXT}" text-anchor="end">{html.escape(name)}</text>'
    )
    since = "1977/85" if name.startswith("RSA") else st
    a(f'<text x="{L - 14}" y="{cy + 19}" font-size="12" fill="{MUTED}" text-anchor="end">{sub} · {since}</text>')
    a(
        f'<rect x="{x(st):.1f}" y="{cy - 6}" width="{x(en) - x(st):.1f}" height="12" rx="6" fill="{TXT}" fill-opacity="0.16"/>'
    )
    for yr, kind, lab, side, anchor in ev:
        ex = x(yr)
        if kind == "break":
            a(
                f'<path d="M {ex - 7:.1f} {cy - 17} l 14 14 m 0 -14 l -14 14" stroke="{RUST}" stroke-width="3.5" stroke-linecap="round"/>'
            )
            col = RUST
        else:
            a(
                f'<rect x="{ex - 6:.1f}" y="{cy - 6}" width="12" height="12" transform="rotate(45 {ex:.1f} {cy})" fill="{GREEN}"/>'
            )
            col = GREEN
        ly = (cy - 24 if kind == "break" else cy - 14) if side == "above" else cy + 27
        ex = ex + 8 if anchor == "start" else (ex - 8 if anchor == "end" else ex)
        a(
            f'<text x="{ex:.1f}" y="{ly}" font-size="12" fill="{col}" text-anchor="{anchor}">{yr} {html.escape(lab)}</text>'
        )
lx = L
ly = H - 22
a(
    f'<path d="M {lx} {ly - 7} l 14 14 m 0 -14 l -14 14" stroke="{RUST}" stroke-width="3.5" stroke-linecap="round"/><text x="{lx + 22}" y="{ly + 5}" font-size="13" fill="{TXT}">Public break</text>'
)
a(
    f'<rect x="{lx + 130}" y="{ly - 6}" width="12" height="12" transform="rotate(45 {lx + 136} {ly})" fill="{GREEN}"/><text x="{lx + 150}" y="{ly + 5}" font-size="13" fill="{TXT}">Standard changed</text>'
)
a(
    f'<rect x="{lx + 290}" y="{ly - 6}" width="34" height="12" rx="6" fill="{TXT}" fill-opacity="0.16"/><text x="{lx + 332}" y="{ly + 5}" font-size="13" fill="{TXT}">In widespread use</text>'
)
a("</svg>")
out = (
    sys.argv[1]
    if len(sys.argv) > 1
    else os.path.join(os.path.dirname(__file__), "..", "..", "www", "img", "blog", "ai_cyber_doom", "crypto-lanes.svg")
)
Path(out).write_text("\n".join(o))
