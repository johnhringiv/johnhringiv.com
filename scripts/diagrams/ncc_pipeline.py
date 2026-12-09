# Generates www/img/blog/ncc_not_complete/compiler-pipeline.svg
# Usage: python3 scripts/diagrams/ncc_pipeline.py [output.svg]
# A committed SVG rather than a Mermaid render, so the site build needs no headless browser.
import html
import os
import sys
from pathlib import Path

# Diagram palette (see docs/STYLE_GUIDE.md "Static SVG Diagrams").
BG = "#fcf5e3"
TXT = "#473822"
GREEN = "#009c50"
MUTED = "#7a6a5a"
# Pass boxes: --color-primary at ~12% over the background, so they read as the site's green
# rather than a white card on cream.
TINT = "#deead1"

W = 860
BW = 118
BH = 42
SLOT = 118
ROW1 = 34
ROW2 = 150
row1 = ["SOURCE", "Lexer", "Parser", "Validator"]
edges1 = ["", "Tokens", "AST"]
row2 = ["Tackifier", "Codegen", "Emitter", "Linker", "EXE"]
edges2 = ["TACKY IR", "Assembly AST", "Object file", ""]
WRAP_LABEL = "Typechecked AST + symbol table"
ICON_W = 40  # file / terminal icons are narrower than a pass box


def xs(n, right=20):
    gap = (W - 20 - right - n * SLOT) / (n - 1)
    return [20 + i * (SLOT + gap) for i in range(n)]


o = []
a = o.append
H = ROW2 + BH + 14
a(f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {W} {H}" font-family="Segoe UI, Arial, sans-serif">')
a(
    "<title>NCC compiler pipeline: source file through lexer, parser, validator, tackifier, codegen, emitter and linker to an executable</title>"
)
a(f'<rect width="{W}" height="{H}" fill="{BG}"/>')
a(
    f'<defs><marker id="arr" viewBox="0 0 10 10" refX="9" refY="5" markerWidth="7" markerHeight="7" orient="auto-start-reverse"><path d="M0,0 L10,5 L0,10 z" fill="{GREEN}"/></marker></defs>'
)


def file_icon(cx, y):
    """Page with a folded corner; returns the icon's (left, right) x."""
    x = cx - SLOT / 2 + 4
    h = BH + 4
    y0 = y - 2
    f = 11
    a(
        f'<path d="M {x} {y0} H {x + ICON_W - f} L {x + ICON_W} {y0 + f} V {y0 + h} H {x} Z" fill="{TINT}" stroke="{TXT}" stroke-width="2" stroke-linejoin="round"/>'
    )
    a(
        f'<path d="M {x + ICON_W - f} {y0} V {y0 + f} H {x + ICON_W}" fill="none" stroke="{TXT}" stroke-width="2" stroke-linejoin="round"/>'
    )
    a(
        f'<text x="{x + ICON_W / 2 - 2}" y="{y0 + h - 11}" font-size="13" font-weight="bold" fill="{TXT}" text-anchor="middle" font-family="\'Courier New\', monospace">.c</text>'
    )
    a(f'<text x="{x + ICON_W + 8}" y="{y + BH / 2 + 5}" font-size="15" fill="{TXT}">Source</text>')
    return x, x + ICON_W + 62


def exe_icon(cx, y):
    """Terminal window with a prompt."""
    w = 46
    x = cx - SLOT / 2 + 4
    h = BH
    t = 9
    a(f'<rect x="{x}" y="{y}" width="{w}" height="{h}" rx="4" fill="{TXT}"/>')
    a(f'<rect x="{x + 2}" y="{y + t}" width="{w - 4}" height="{h - t - 2}" rx="2" fill="#2a2520"/>')
    for i in range(3):
        a(f'<circle cx="{x + 6 + i * 6}" cy="{y + t / 2}" r="1.8" fill="{BG}"/>')
    a(
        f'<path d="M {x + 8} {y + t + 9} l 6 5 l -6 5" fill="none" stroke="{GREEN}" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"/>'
    )
    a(
        f'<line x1="{x + 18}" y1="{y + t + 21}" x2="{x + 28}" y2="{y + t + 21}" stroke="{BG}" stroke-width="2.2" stroke-linecap="round"/>'
    )
    a(f'<text x="{x + w + 8}" y="{y + BH / 2 + 5}" font-size="15" fill="{TXT}">Executable</text>')
    return x, x + w + 80


def node(x, y, label):
    if label == "SOURCE":
        return file_icon(x + SLOT / 2, y)
    if label == "EXE":
        return exe_icon(x + SLOT / 2, y)
    a(
        f'<rect x="{x:.1f}" y="{y}" width="{SLOT}" height="{BH}" rx="6" fill="{TINT}" stroke="{GREEN}" stroke-width="2.5"/>'
    )
    a(
        f'<text x="{x + SLOT / 2:.1f}" y="{y + BH / 2 + 5}" font-size="16" font-weight="bold" fill="{TXT}" text-anchor="middle">{html.escape(label)}</text>'
    )
    return x, x + SLOT


def row(items, edges, y, right=20):
    X = xs(len(items), right)
    spans = [node(X[i], y, lab) for i, lab in enumerate(items)]
    for i in range(len(items) - 1):
        x1 = spans[i][1] + 5
        x2 = spans[i + 1][0] - 5
        cy = y + BH / 2
        a(
            f'<line x1="{x1:.1f}" y1="{cy}" x2="{x2:.1f}" y2="{cy}" stroke="{GREEN}" stroke-width="2.5" marker-end="url(#arr)"/>'
        )
        if edges[i]:
            a(
                f'<text x="{(x1 + x2) / 2:.1f}" y="{y - 8}" font-size="13" fill="{MUTED}" text-anchor="middle">{html.escape(edges[i])}</text>'
            )
    return X


X1 = row(row1, edges1, ROW1)
X2 = row(row2, edges2, ROW2, right=62)  # room for the "Executable" label
# wrap from Validator (end of row 1) down and back to Tackifier (start of row 2)
vx = X1[-1] + SLOT / 2
tx = X2[0] + SLOT / 2
my = (ROW1 + BH + ROW2) / 2 - 4
a(
    f'<path d="M {vx:.1f} {ROW1 + BH + 4} V {my} H {tx:.1f} V {ROW2 - 5}" fill="none" stroke="{GREEN}" stroke-width="2.5" stroke-linejoin="round" marker-end="url(#arr)"/>'
)
a(f'<rect x="{W / 2 - 118}" y="{my - 11}" width="236" height="22" fill="{BG}"/>')
a(f'<text x="{W / 2}" y="{my + 5}" font-size="13" fill="{MUTED}" text-anchor="middle">{html.escape(WRAP_LABEL)}</text>')
a("</svg>")

out = (
    sys.argv[1]
    if len(sys.argv) > 1
    else os.path.join(os.path.dirname(__file__), "../../www/img/blog/ncc_not_complete/compiler-pipeline.svg")
)
Path(out).write_text("\n".join(o) + "\n")
print(out, W, H)
