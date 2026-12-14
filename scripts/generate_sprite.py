#!/usr/bin/env python3
"""Build www/generated/sprite.svg from the icons the site renders.

Run from the project root. The icon names come from the server (`site --manifest`):
every icon its pages render, including the research link icons from data/research.toml
(a link with an `image` shows that instead, so its `icon` is never rendered and not
listed). Each name needs icons/<name>.svg (sources and licenses in icons/README.md); a
name with no SVG fails the build.

Each icon becomes `<symbol id="<name>" viewBox="...">` holding the icon's drawing:

- The root <svg>'s presentation attributes (fill, preserveAspectRatio, ...) move to the
  symbol; its size, id, class, version and editor attributes are dropped.
- Comments, <title>, <desc>, <metadata> and anything in an editor namespace (Inkscape,
  Sodipodi, RDF) are dropped, as is whitespace between elements.
- fill="#000" and stroke="none" are dropped unless an ancestor sets fill or stroke, so a
  plain black logo follows the text colour (see drop_default_paint).
- Every `style` attribute is dropped, and a <style> or <script> element fails the build:
  the sprite is served under a CSP with no inline styles (`style-src 'self'`), so icon
  colours must come from fill/stroke attributes.
- An id inside an icon is kept only if something in the icon refers to it (`url(#id)`,
  `href="#id"`), and becomes `<name>-<id>` so ids can't collide across symbols (the
  layered gradient logos, see CLAUDE.md "Icon System"). A reference to an id the icon
  doesn't define, or a collision, fails the build.

Symbols are sorted by name and nothing time-dependent is written, so the output is the
same on every run for the same icons. Path data is rounded to three decimals and loses
redundant separators and zeros (see compact_path); nothing else is minified.
"""

import copy
import os
import re
import sys
import xml.etree.ElementTree as ET
from decimal import ROUND_HALF_UP, Decimal

import site_manifest

ICON_DIR = "icons"
OUTPUT_FILE = "www/generated/sprite.svg"

SVG_NS = "http://www.w3.org/2000/svg"
XLINK_NS = "http://www.w3.org/1999/xlink"
XML_NS = "http://www.w3.org/XML/1998/namespace"
SVG = f"{{{SVG_NS}}}"
XLINK_HREF = f"{{{XLINK_NS}}}href"

# Root <svg> attributes that describe the file, not the drawing.
ROOT_DROP = {"width", "height", "x", "y", "version", "id", "class", "style", "baseProfile"}
# Elements that carry no drawing.
DROP_ELEMENTS = {f"{SVG}title", f"{SVG}desc", f"{SVG}metadata"}
# Elements the sprite's CSP would block.
REFUSED_ELEMENTS = {f"{SVG}style", f"{SVG}script"}

URL_REF = re.compile(r"url\(\s*['\"]?#([^)'\"\s]+)['\"]?\s*\)")

ET.register_namespace("", SVG_NS)
ET.register_namespace("xlink", XLINK_NS)


def fail(msg):
    print(f"❌ {msg}", file=sys.stderr)
    sys.exit(1)


def keep_attr(key):
    """SVG attributes have no namespace; xlink:href and xml:space are the only others kept."""
    return not key.startswith("{") or key == XLINK_HREF or key.startswith(f"{{{XML_NS}}}")


def clean(elem):
    """Drop non-drawing children, foreign attributes, style, and inter-element whitespace;
    compact path data."""
    for child in list(elem):
        if not isinstance(child.tag, str) or not child.tag.startswith(SVG) or child.tag in DROP_ELEMENTS:
            elem.remove(child)  # comments, processing instructions, editor elements
            continue
        clean(child)
        if child.tail is not None and not child.tail.strip():
            child.tail = None
    if len(elem) and elem.text is not None and not elem.text.strip():
        elem.text = None
    for key in list(elem.attrib):
        if not keep_attr(key) or key == "style":
            del elem.attrib[key]
    if "d" in elem.attrib:
        elem.set("d", compact_path(elem.get("d")))


PATH_TOKEN = re.compile(r"([MmLlHhVvCcSsQqTtAaZz])|([-+]?(?:\d+\.?\d*|\.\d+)(?:[eE][-+]?\d+)?)|([\s,]+)|(.)")
# What each parameter of a path command is: x or y coordinate, "f" an arc flag, "n" a
# plain number (arc radii and rotation).
PARAMS = {
    "M": "xy",
    "L": "xy",
    "T": "xy",
    "H": "x",
    "V": "y",
    "C": "xyxyxy",
    "S": "xyxy",
    "Q": "xyxy",
    "A": "nnnffxy",
    "Z": "",
}
# Path numbers are rounded to three decimals (the vendor logos are written to six). A
# relative coordinate is rounded against the rounded current point, so errors
# don't add up along the path: every point stays within 0.0005 user units of the source
# (0.00003 of a 16-unit icon, far below a pixel at any size the site draws).
STEP = Decimal("0.001")


def parse_path(d):
    """[(command, [number text, ...]), ...], or None if d isn't plain valid path data."""
    segments = []
    for cmd, num, _space, other in PATH_TOKEN.findall(d):
        if other or (num and not segments):
            return None
        if cmd:
            segments.append((cmd, []))
        elif num:
            segments[-1][1].append(num)
    for cmd, nums in segments:
        kinds = PARAMS[cmd.upper()]
        if (not kinds and nums) or (kinds and (not nums or len(nums) % len(kinds))):
            return None
        # Flags written run together ("a1 1 0 011 1") parse as one number: leave it alone
        if any(kinds[i % len(kinds)] == "f" and n not in ("0", "1") for i, n in enumerate(nums)):
            return None
    return segments


def short_number(value):
    """A Decimal in the fewest characters: Decimal("-0.500") -> "-.5"."""
    text = format(value, "f")
    if "." in text:
        text = text.rstrip("0").rstrip(".")
    negative = text.startswith("-")
    text = text.lstrip("-").lstrip("0")
    if not text:
        return "0"
    return "-" + text if negative else text


def compact_path(d):
    """d with numbers rounded (see STEP) and redundant separators and zeros dropped
    ("M 0.50,1.0 L 2,-3" -> "M.5 1L2-3"). Returns d unchanged if it doesn't parse."""
    segments = parse_path(d)
    if segments is None:
        return d
    zero = Decimal(0)
    cur, rcur = [zero, zero], [zero, zero]  # current point: exact, and as rounded output
    start, rstart = cur[:], rcur[:]  # start of the subpath, where Z returns
    out, prev = [], ""
    for cmd, nums in segments:
        out.append(cmd)
        prev = ""
        kinds = PARAMS[cmd.upper()]
        if not kinds:
            cur, rcur = start[:], rstart[:]
            continue
        relative = cmd.islower()
        for group in range(0, len(nums), len(kinds)):
            new_cur, new_rcur = cur[:], rcur[:]
            for kind, num in zip(kinds, nums[group : group + len(kinds)], strict=True):
                if kind == "f":
                    text = num
                elif kind == "n":
                    text = short_number(Decimal(num).quantize(STEP, ROUND_HALF_UP))
                else:
                    axis = 0 if kind == "x" else 1
                    exact = cur[axis] + Decimal(num) if relative else Decimal(num)
                    base = rcur[axis] if relative else zero
                    emitted = (exact - base).quantize(STEP, ROUND_HALF_UP)
                    text = short_number(emitted)
                    # The last x and y of a group are its end point
                    new_cur[axis], new_rcur[axis] = exact, base + emitted
                if prev and not text.startswith("-") and not (text.startswith(".") and "." in prev):
                    out.append(" ")
                out.append(text)
                prev = text
            cur, rcur = new_cur, new_rcur
            if cmd in "Mm" and group == 0:
                start, rstart = cur[:], rcur[:]
    return "".join(out)


BLACK = {"#000", "#000000", "black"}


def drop_default_paint(elem, fill_set=False, stroke_set=False):
    """Drop fill="#000" and stroke="none" where no ancestor in the symbol sets that
    property. Those are the SVG defaults, so dropping them changes nothing in a file of its
    own, but in the sprite an unset fill inherits from the page (`.bi { fill: currentColor }`):
    a logo drawn in plain black (rust, usenix) then follows the text colour, dark mode
    included, as it always has on this site."""
    for child in elem:
        if child.get("fill", "").lower() in BLACK and not fill_set:
            del child.attrib["fill"]
        if child.get("stroke") == "none" and not stroke_set:
            del child.attrib["stroke"]
        drop_default_paint(child, fill_set or "fill" in child.attrib, stroke_set or "stroke" in child.attrib)


def references(value):
    """Ids a single attribute value refers to."""
    return URL_REF.findall(value)


def view_box(name, root):
    vb = root.get("viewBox")
    if vb is None:
        # Fall back to the size ("16px" -> 16).
        try:
            w, h = (float(re.sub(r"[a-z%]+$", "", root.get(k, ""))) for k in ("width", "height"))
        except ValueError:
            fail(f"{ICON_DIR}/{name}.svg has no viewBox and no numeric width/height")
        vb = f"0 0 {w} {h}"
    try:
        nums = [float(n) for n in re.split(r"[\s,]+", vb.strip())]
    except ValueError:
        nums = []
    if len(nums) != 4:
        fail(f"{ICON_DIR}/{name}.svg has an unreadable viewBox {vb!r}")
    return " ".join(f"{n:g}" for n in nums)


def symbol(name):
    path = f"{ICON_DIR}/{name}.svg"
    try:
        root = ET.parse(path).getroot()
    except ET.ParseError as e:
        fail(f"{path} is not well-formed XML: {e}")
    if root.tag != f"{SVG}svg":
        fail(f"{path}: root element is {root.tag}, not an SVG <svg>")

    if refused := sorted({e.tag[len(SVG) :] for e in root.iter() if e.tag in REFUSED_ELEMENTS}):
        fail(f"{path} has <{'>, <'.join(refused)}>: give colours as fill/stroke attributes instead")

    sym = ET.Element(f"{SVG}symbol", {"id": name, "viewBox": view_box(name, root)})
    for key, value in root.attrib.items():
        if keep_attr(key) and key not in ROOT_DROP and key != "viewBox":
            sym.set(key, value)
    sym.text = root.text
    sym.extend(copy.deepcopy(list(root)))
    clean(sym)
    drop_default_paint(sym, "fill" in sym.attrib, "stroke" in sym.attrib)

    # Ids: keep the referenced ones, prefixed with the icon name; drop the rest.
    defined = {e.get("id") for e in sym.iter() if e is not sym and e.get("id")}
    referenced = set()
    for e in sym.iter():
        for key, value in e.attrib.items():
            referenced.update(references(value))
            if key in ("href", XLINK_HREF) and value.startswith("#"):
                referenced.add(value[1:])
    if missing := referenced - defined:
        fail(f"{path} refers to ids it doesn't define: {', '.join(sorted(missing))}")

    def rename(ref_id):
        return f"{name}-{ref_id}"

    for e in sym.iter():
        if e is not sym and (old := e.get("id")) is not None:
            if old in referenced:
                e.set("id", rename(old))
            else:
                del e.attrib["id"]
        for key, value in e.attrib.items():
            if key == "id":
                continue
            value = URL_REF.sub(lambda m: f"url(#{rename(m.group(1))})", value)
            if key in ("href", XLINK_HREF) and value.startswith("#"):
                value = "#" + rename(value[1:])
            e.set(key, value)

    # An empty <defs> (Inkscape writes one) draws nothing.
    for parent in sym.iter():
        for child in list(parent):
            if child.tag == f"{SVG}defs" and len(child) == 0 and not child.attrib:
                parent.remove(child)
    return sym


def main():
    icons = sorted(site_manifest.load()["icons"])
    missing = [name for name in icons if not os.path.isfile(f"{ICON_DIR}/{name}.svg")]
    if missing:
        for name in missing:
            print(f"❌ icon '{name}' has no {ICON_DIR}/{name}.svg", file=sys.stderr)
        sys.exit(1)

    sprite = ET.Element(f"{SVG}svg")
    seen = {}
    for name in icons:
        sym = symbol(name)
        for e in sym.iter():
            if (i := e.get("id")) is not None:
                if i in seen:
                    fail(f"id {i!r} is used by both {seen[i]} and {name}")
                seen[i] = name
        sprite.append(sym)

    os.makedirs(os.path.dirname(OUTPUT_FILE), exist_ok=True)
    data = ET.tostring(sprite, encoding="unicode", short_empty_elements=True)
    with open(OUTPUT_FILE, "w", encoding="utf-8", newline="\n") as f:
        f.write(data + "\n")
    print(f"✅ Wrote {OUTPUT_FILE}: {len(icons)} icon(s), {len(data.encode()) + 1} bytes.")


if __name__ == "__main__":
    main()
