# Generates www/img/blog/ai_cyber_doom/defense-layers.svg
# Usage: python3 scripts/diagrams/ai_cyber_doom_layers.py [output.svg]
import html
import os
import sys
from pathlib import Path

# Diagram palette (see docs/STYLE_GUIDE.md "Static SVG Diagrams").
# SVGs loaded via <img> can't read CSS variables, so theme colors are baked in.
BG = "#fcf5e3"  # --color-bg (light cream; lifts off the parchment content column)
TXT = "#473822"  # --color-text
GREEN = "#009c50"  # --color-primary: defender / fixed / positive
RUST = "#993f00"  # --color-link: attacker / broken / negative
MUTED = "#7a6a5a"  # chart-only muted labels and gridlines
GR, RU = GREEN, RUST
W = 860
L = 210
R = 840
TOP = 120
ROWH = 62
stages = ["Get in", "Escalate", "Move laterally", "Reach target", "Act"]
layers = [
    ("Ingress security", 0, 0, "filtering, patching, MFA"),
    ("Least privilege", 1, 4, "a foothold is worth little"),
    ("Defense in depth", 0, 4, "hardened configs, endpoint protection, segmentation"),
    ("Detection", 0, 4, "behavior that doesn't fit the user"),
]

colw = (R - L) / len(stages)
H = TOP + ROWH * len(layers) + 8
o = []
a = o.append
a(f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {W} {H}" font-family="Segoe UI, Arial, sans-serif">')
a(
    "<title>Diagram: the steps of an intrusion across the top, and the defensive layers each step has to get past</title>"
)
a(f'<rect width="{W}" height="{H}" fill="{BG}"/>')
a(
    f'<text x="{W / 2}" y="32" font-size="20" font-weight="bold" fill="{TXT}" text-anchor="middle">Every step of an intrusion meets more than one layer</text>'
)
# attacker arrow and stage chevrons
for i, st in enumerate(stages):
    x0 = L + i * colw + 4
    x1 = L + (i + 1) * colw - 4
    y = 60
    h = 38
    pts = f"{x0},{y} {x1 - 14},{y} {x1},{y + h / 2} {x1 - 14},{y + h} {x0},{y + h} {x0 + (14 if i else 0)},{y + h / 2}"
    a(f'<polygon points="{pts}" fill="{RU}" fill-opacity="{0.55 + 0.09 * i:.2f}"/>')
    a(
        f'<text x="{(x0 + x1) / 2 + 4:.1f}" y="{y + h / 2 + 5}" font-size="13" font-weight="bold" fill="#fff" text-anchor="middle">{html.escape(st)}</text>'
    )
a(f'<text x="{L - 12}" y="84" font-size="13" fill="{MUTED}" text-anchor="end">Attacker\'s steps</text>')
# column guides
for i in range(len(stages) + 1):
    x = L + i * colw
    a(
        f'<line x1="{x:.1f}" y1="{TOP - 8}" x2="{x:.1f}" y2="{TOP + ROWH * len(layers) - 14}" stroke="{MUTED}" stroke-opacity="0.25" stroke-dasharray="3 4"/>'
    )
for r, (name, c0, c1, sub) in enumerate(layers):
    y = TOP + r * ROWH
    a(
        f'<text x="{L - 12}" y="{y + 20}" font-size="15" font-weight="bold" fill="{TXT}" text-anchor="end">{html.escape(name)}</text>'
    )
    x0 = L + c0 * colw + 6
    x1 = L + (c1 + 1) * colw - 6
    a(
        f'<rect x="{x0:.1f}" y="{y + 2}" width="{x1 - x0:.1f}" height="32" rx="7" fill="{GR}" fill-opacity="{0.22 + 0.12 * r:.2f}" stroke="{GR}" stroke-width="1.5"/>'
    )
    if c1 > c0:
        a(
            f'<text x="{(x0 + x1) / 2:.1f}" y="{y + 23}" font-size="13" fill="{TXT}" text-anchor="middle">{html.escape(sub)}</text>'
        )
    else:
        a(f'<text x="{x1 + 10:.1f}" y="{y + 23}" font-size="13" fill="{TXT}">{html.escape(sub)}</text>')
a("</svg>")
out = (
    sys.argv[1]
    if len(sys.argv) > 1
    else os.path.join(
        os.path.dirname(__file__), "..", "..", "www", "img", "blog", "ai_cyber_doom", "defense-layers.svg"
    )
)
Path(out).write_text("\n".join(o))
