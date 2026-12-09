# Generates www/img/blog/open_graph/ai-cyber-doom.svg (the post's Open Graph image, 1200x630)
# Usage: python3 scripts/diagrams/ai_cyber_doom_og.py [output.svg]
# Uses the site's OG background (#D4C4A8) rather than the in-post diagram palette.
import math
import os
import sys
from pathlib import Path

BG = "#D4C4A8"
BAR = "#0bab64"
TXT = "#2a2520"
SUB = "#5c4033"
RUST = "#993f00"
GREEN = "#0bab64"
GREEN_TXT = "#0b6b3a"
CARD = "#efe4cc"


def head(o):
    o.append('<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1200 630">')
    o.append(f"""<defs><style>
 .hook{{font-family:Georgia,'Times New Roman',serif;font-size:54px;font-weight:bold;fill:{TXT}}}
 .hooksub{{font-family:Georgia,'Times New Roman',serif;font-size:24px;fill:{SUB}}}
 .big{{font-family:'Segoe UI',Arial,sans-serif;font-size:34px;font-weight:bold}}
 .lbl{{font-family:'Segoe UI',Arial,sans-serif;font-size:19px;fill:{SUB}}}
 .tag{{font-family:'Segoe UI',Arial,sans-serif;font-size:17px;font-weight:bold;letter-spacing:2px}}
 .brand{{font-family:Georgia,'Times New Roman',serif;font-size:16px;fill:{SUB}}}
</style></defs>""")
    o.append(
        f'<rect fill="{BG}" width="1200" height="630"/><rect width="1200" height="8" fill="{BAR}"/><rect y="622" width="1200" height="8" fill="{BAR}"/>'
    )
    o.append('<text class="hook" x="600" y="92" text-anchor="middle">Why AI Cyber Doom Doesn\'t Hold Up</text>')
    o.append(
        '<text class="hooksub" x="600" y="132" text-anchor="middle">What thousands of years of broken ciphers say about AI</text>'
    )


def foot(o):
    o.append('<text class="brand" x="1170" y="600" text-anchor="end">johnhringiv.com</text></svg>')


def arrow(o, x1, y, x2, color=SUB, w=5):
    o.append(
        f'<path d="M {x1} {y} H {x2} m -16 -13 l 16 13 l -16 13" fill="none" stroke="{color}" stroke-width="{w}" stroke-linecap="round" stroke-linejoin="round"/>'
    )


def crack(o, x, y, s=1.0):
    o.append(
        f'<path d="M {x} {y} l {10 * s} {16 * s} l {-9 * s} {8 * s} l {13 * s} {20 * s} l {-6 * s} {6 * s} l {9 * s} {14 * s}" fill="none" stroke="{RUST}" stroke-width="4" stroke-linecap="round" stroke-linejoin="round"/>'
    )


AMBER = "#a0740a"


def wheel(o, cx, cy, r=62, col=RUST):
    o.append(f'<circle cx="{cx}" cy="{cy}" r="{r}" fill="{CARD}" stroke="{col}" stroke-width="5"/>')
    o.append(f'<circle cx="{cx}" cy="{cy}" r="{r * 0.58}" fill="{BG}" stroke="{col}" stroke-width="3"/>')
    for i, ch in enumerate("ABCDEFGH"):
        ang = math.radians(-90 + i * 45)
        o.append(
            f'<text x="{cx + r * 0.8 * math.cos(ang):.1f}" y="{cy + r * 0.8 * math.sin(ang) + 6:.1f}" text-anchor="middle" font-family="Courier New, monospace" font-weight="bold" font-size="16" fill="{SUB}">{ch}</text>'
        )
        o.append(
            f'<text x="{cx + r * 0.36 * math.cos(ang):.1f}" y="{cy + r * 0.36 * math.sin(ang) + 5:.1f}" text-anchor="middle" font-family="Courier New, monospace" font-weight="bold" font-size="13" fill="{col}">{"DEFGHIJK"[i]}</text>'
        )


def rotors(o, cx, cy, col=RUST):
    for k, dx in enumerate((-40, 0, 40)):
        x = cx + dx
        o.append(
            f'<rect x="{x - 17}" y="{cy - 62}" width="34" height="124" rx="8" fill="{CARD}" stroke="{col}" stroke-width="4"/>'
        )
        for j in range(4):
            o.append(
                f'<line x1="{x - 17}" y1="{cy - 40 + j * 27}" x2="{x + 17}" y2="{cy - 40 + j * 27}" stroke="{col}" stroke-opacity="0.45" stroke-width="2"/>'
            )
        o.append(
            f'<text x="{x}" y="{cy + 7}" text-anchor="middle" font-family="Courier New, monospace" font-weight="bold" font-size="18" fill="{col}">{"QEV"[k]}</text>'
        )


def feistel(o, cx, cy, col=RUST):
    # two halves L R, rounds with F box and crossing lines
    xl, xr = cx - 36, cx + 36
    y = cy - 62
    for r in range(3):
        o.append(
            f'<rect x="{xl - 18}" y="{y}" width="36" height="20" rx="4" fill="{CARD}" stroke="{col}" stroke-width="3"/>'
        )
        o.append(
            f'<rect x="{xr - 18}" y="{y}" width="36" height="20" rx="4" fill="{CARD}" stroke="{col}" stroke-width="3"/>'
        )
        o.append(
            f'<text x="{cx}" y="{y + 16}" text-anchor="middle" font-family="Courier New, monospace" font-weight="bold" font-size="15" fill="{col}">F</text>'
        )
        if r < 2:
            o.append(
                f'<path d="M {xl} {y + 20} L {xr} {y + 44} M {xr} {y + 20} L {xl} {y + 44}" stroke="{col}" stroke-width="3"/>'
            )
        y += 44
    o.append(
        f'<text x="{xl}" y="{cy + 78}" text-anchor="middle" font-size="13" font-family="Segoe UI, Arial" fill="{SUB}">L</text><text x="{xr}" y="{cy + 78}" text-anchor="middle" font-size="13" font-family="Segoe UI, Arial" fill="{SUB}">R</text>'
    )


def aesgrid(o, cx, cy, col=GREEN):
    s = 28
    x0 = cx - 2 * s
    y0 = cy - 2 * s
    vals = ["d4", "e0", "b8", "1e", "27", "bf", "b4", "41", "11", "98", "5d", "52", "ae", "f1", "e5", "30"]
    for i in range(4):
        for j in range(4):
            o.append(
                f'<rect x="{x0 + j * s}" y="{y0 + i * s}" width="{s}" height="{s}" fill="{CARD}" stroke="{col}" stroke-width="2.5"/>'
            )
            o.append(
                f'<text x="{x0 + j * s + s / 2}" y="{y0 + i * s + s / 2 + 5}" text-anchor="middle" font-family="Courier New, monospace" font-weight="bold" font-size="12" fill="{GREEN_TXT}">{vals[i * 4 + j]}</text>'
            )
    o.append(
        f'<path d="M {x0 + 4 * s + 10} {y0 + s / 2} q 18 {1.5 * s} 0 {3 * s}" fill="none" stroke="{col}" stroke-width="3"/><path d="M {x0 + 4 * s + 4} {y0 + 3.5 * s - 6} l 6 6 l 6 -8" fill="none" stroke="{col}" stroke-width="3"/>'
    )


def rsa(o, cx, cy, col=AMBER):
    o.append(
        f'<rect x="{cx - 78}" y="{cy - 50}" width="156" height="100" rx="12" fill="{CARD}" stroke="{col}" stroke-width="4"/>'
    )
    o.append(
        f'<text x="{cx}" y="{cy - 12}" text-anchor="middle" font-family="Georgia, serif" font-style="italic" font-weight="bold" font-size="25" fill="{col}">p × q = n</text>'
    )
    o.append(
        f'<text x="{cx}" y="{cy + 24}" text-anchor="middle" font-family="Courier New, monospace" font-size="14" fill="{SUB}">8051 = ? × ?</text>'
    )


def lattice(o, cx, cy, col=GREEN):
    o.append(
        f'<rect x="{cx - 78}" y="{cy - 62}" width="156" height="124" rx="12" fill="{CARD}" stroke="{col}" stroke-width="4" stroke-dasharray="10 7"/>'
    )
    for i in range(-2, 3):
        for j in range(-2, 3):
            x = cx + i * 26 + j * 10
            y = cy + j * 24
            if abs(x - cx) < 70:
                o.append(f'<circle cx="{x}" cy="{y}" r="4" fill="{col}"/>')
    o.append(
        f'<line x1="{cx}" y1="{cy}" x2="{cx + 26}" y2="{cy}" stroke="{col}" stroke-width="4" stroke-linecap="round"/><line x1="{cx}" y1="{cy}" x2="{cx + 10}" y2="{cy + 24}" stroke="{col}" stroke-width="4" stroke-linecap="round"/>'
    )
    o.append(f'<circle cx="{cx + 17}" cy="{cy - 11}" r="6" fill="none" stroke="{RUST}" stroke-width="2.5"/>')


def label(o, cx, y, name, sub, col):
    col = GREEN_TXT if col == GREEN else col
    o.append(
        f'<text x="{cx}" y="{y}" text-anchor="middle" font-family="Segoe UI, Arial, sans-serif" font-weight="bold" font-size="22" fill="{col}">{name}</text>'
    )
    o.append(
        f'<text x="{cx}" y="{y + 24}" text-anchor="middle" font-family="Segoe UI, Arial, sans-serif" font-size="15" fill="{SUB}">{sub}</text>'
    )


# --- layout ---
o = []
head(o)
cy = 355
o.append(
    f'<text class="tag" x="365" y="218" text-anchor="middle" fill="{SUB}">EVERY BREAK FORCED A BETTER DESIGN</text>'
)
wheel(o, 115, cy, 58)
o.append(
    f'<path d="M 186 {cy} H 207 M 221 {cy} H 248 m -16 -13 l 16 13 l -16 13" fill="none" stroke="{SUB}" stroke-width="4" stroke-linecap="round" stroke-linejoin="round"/>'
)
o.append(
    f'<path d="M 204 {cy + 11} l 6 -22 M 214 {cy + 11} l 6 -22" fill="none" stroke="{SUB}" stroke-width="3" stroke-linecap="round"/>'
)
o.append(
    f'<text x="216" y="{cy - 22}" text-anchor="middle" font-family="Segoe UI, Arial, sans-serif" font-size="13" fill="{SUB}">~2,000 yrs</text>'
)
o.append(
    f'<text x="216" y="{cy + 32}" text-anchor="middle" font-family="Segoe UI, Arial, sans-serif" font-size="13" fill="{SUB}">many ciphers</text>'
)
feistel(o, 335, cy)
arrow(o, 420, cy, 478, w=4)
aesgrid(o, 580, cy)
label(o, 115, cy + 108, "Caesar", "used 1st c. BC", RUST)
o.append(
    f'<text x="115" y="{cy + 156}" text-anchor="middle" font-family="Segoe UI, Arial, sans-serif" font-size="15" fill="{SUB}">broken c. 850</text>'
)
label(o, 335, cy + 108, "DES", "published 1975", RUST)
o.append(
    f'<text x="335" y="{cy + 156}" text-anchor="middle" font-family="Segoe UI, Arial, sans-serif" font-size="15" fill="{SUB}">broken 1998</text>'
)
label(o, 585, cy + 108, "AES", "published 1998", GREEN)
o.append(
    f'<text x="585" y="{cy + 156}" text-anchor="middle" font-family="Segoe UI, Arial, sans-serif" font-size="15" fill="{SUB}">unbroken</text>'
)
o.append(
    f'<line x1="712" y1="200" x2="712" y2="525" stroke="{SUB}" stroke-opacity="0.3" stroke-width="2" stroke-dasharray="4 6"/>'
)
o.append(f'<text class="tag" x="950" y="218" text-anchor="middle" fill="{SUB}">THE NEXT ONE</text>')
rsa(o, 830, cy)
arrow(o, 918, cy, 976, w=4)
lattice(o, 1075, cy)
label(o, 830, cy + 108, "RSA / ECC", "published 1977 / 1985", AMBER)
o.append(
    f'<text x="830" y="{cy + 156}" text-anchor="middle" font-family="Segoe UI, Arial, sans-serif" font-size="15" fill="{SUB}">quantum-vulnerable</text>'
)
label(o, 1075, cy + 108, "ML-KEM", "published 2017", GREEN)
o.append(
    f'<text x="1075" y="{cy + 156}" text-anchor="middle" font-family="Segoe UI, Arial, sans-serif" font-size="15" font-weight="bold" fill="{AMBER}">unbroken</text>'
)
foot(o)
out = (
    sys.argv[1]
    if len(sys.argv) > 1
    else os.path.join(os.path.dirname(__file__), "..", "..", "www", "img", "blog", "open_graph", "ai-cyber-doom.svg")
)
Path(out).write_text("\n".join(o))
