# Generates www/img/blog/ai_cyber_doom/physical-layers.svg
# Usage: python3 scripts/diagrams/ai_cyber_doom_physical.py [output.svg]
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

W = 860
L = 60
R = 600
TOP = 118
ROW = 64
layers = [
    ("Business network", "email, laptops, file shares", "sw"),
    ("Control system", "the computers that run the process", "sw"),
    ("Safety instrumented system", "separate controllers that shut the process down", "sw"),
    ("Mechanical protection", "relief valves and rupture discs: physics, no code", "mech"),
    ("The physical process", "pressure, temperature, flow", "proc"),
]
reach = [("Stuxnet 2010 (one facility)", 4, 560), ("Triton 2017 (plant)", 2, 490), ("Ukraine 2015 (grid)", 1, 420)]
H = TOP + ROW * len(layers) + 20
o = []
a = o.append
a(f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {W} {H}" font-family="Segoe UI, Arial, sans-serif">')
a("<title>Layers between an attacker and a physical failure, and how far two real attacks got</title>")
a(f'<rect width="{W}" height="{H}" fill="{BG}"/>')
a(
    f'<text x="{W / 2}" y="34" font-size="20" font-weight="bold" fill="{TXT}" text-anchor="middle">What stands between a hack and a physical disaster</text>'
)
for i, (name, sub, kind) in enumerate(layers):
    y = TOP + i * ROW
    if kind == "sw":
        fill, stroke, op = RUST, RUST, 0.10
    elif kind == "mech":
        fill, stroke, op = GREEN, GREEN, 0.22
    else:
        fill, stroke, op = TXT, TXT, 0.10
    a(
        f'<rect x="{L}" y="{y}" width="{R - L}" height="{ROW - 10}" rx="8" fill="{fill}" fill-opacity="{op}" stroke="{stroke}" stroke-width="2"/>'
    )
    a(f'<text x="{L + 16}" y="{y + 23}" font-size="16" font-weight="bold" fill="{TXT}">{html.escape(name)}</text>')
    a(f'<text x="{L + 16}" y="{y + 42}" font-size="13" fill="{MUTED}">{html.escape(sub)}</text>')
# bracket: software-reachable
by0 = TOP
by1 = TOP + 3 * ROW - 10
a(f'<path d="M {R + 14} {by0} h 10 V {by1} h -10" fill="none" stroke="{RUST}" stroke-width="2.5"/>')
a(
    f'<text x="{R + 32}" y="{(by0 + by1) / 2 + 5}" font-size="14" font-weight="bold" fill="{RUST}">Reachable by software</text>'
)
my = TOP + 3 * ROW
a(f'<path d="M {R + 14} {my} h 10 V {my + ROW - 10} h -10" fill="none" stroke="{GREEN}" stroke-width="2.5"/>')
a(
    f'<text x="{R + 32}" y="{my + ROW / 2}" font-size="14" font-weight="bold" fill="{GREEN}">No software to attack</text>'
)
# attack arrows: labels staggered in rows above the stack, dots mark how deep each got
for k, (lab, depth, ax) in enumerate(reach):
    ly = TOP - 56 + k * 16
    yend = TOP + depth * ROW + ROW / 2 - 5
    a(
        f'<text x="{ax - 7}" y="{ly + 4}" font-size="12" font-weight="bold" fill="{RUST}" text-anchor="end">{html.escape(lab)}</text>'
    )
    a(f'<line x1="{ax}" y1="{ly + 5}" x2="{ax}" y2="{yend}" stroke="{RUST}" stroke-width="3"/>')
    a(f'<circle cx="{ax}" cy="{yend}" r="6" fill="{RUST}"/>')
a("</svg>")
out = (
    sys.argv[1]
    if len(sys.argv) > 1
    else os.path.join(
        os.path.dirname(__file__), "..", "..", "www", "img", "blog", "ai_cyber_doom", "physical-layers.svg"
    )
)
Path(out).write_text("\n".join(o))
