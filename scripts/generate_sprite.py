#!/usr/bin/env python3
"""Build www/generated/sprite.svg from the icons the site renders.

Run from the project root. The icon names come from the server (`site --manifest`):
every icon its pages render, including the research link icons from data/research.toml
(a link with an `image` shows that instead, so its `icon` is never rendered and not
listed). Each name needs icons/<name>.svg (sources and licenses in icons/README.md); a
name with no SVG fails the build.

Each icon is first optimised by svgo (scripts/svgo.config.mjs; needs `npm ci`), which
shortens path data and drops default values, comments and editor markup. A default
black fill goes with them, so a plain black logo (rust, usenix) follows the text colour
in the sprite (`.bi { fill: currentColor }`), dark mode included.

The result becomes `<symbol id="<name>" viewBox="...">` holding the icon's drawing:

- The root <svg>'s presentation attributes (fill, preserveAspectRatio, ...) move to the
  symbol; its size, id, class, version and editor attributes are dropped.
- Comments, <title>, <desc>, <metadata> and anything in an editor namespace (Inkscape,
  Sodipodi, RDF) are dropped, as is whitespace between elements.
- Every `style` attribute is dropped, and a <style> or <script> element fails the build:
  the sprite is served under a CSP with no inline styles (`style-src 'self'`), so icon
  colours must come from fill/stroke attributes.
- An id inside an icon is kept only if something in the icon refers to it (`url(#id)`,
  `href="#id"`), and becomes `<name>-<id>` so ids can't collide across symbols (the
  layered gradient logos, see CLAUDE.md "Icon System"). A reference to an id the icon
  doesn't define, or a collision, fails the build.

Symbols are sorted by name and nothing time-dependent is written, so the output is the
same on every run for the same icons and the same svgo version.
"""

import copy
import os
import re
import subprocess
import sys
import tempfile
import xml.etree.ElementTree as ET

import site_manifest

ICON_DIR = "icons"
OUTPUT_FILE = "www/generated/sprite.svg"
SVGO = "node_modules/.bin/svgo"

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
    """Drop non-drawing children, foreign attributes, style, and inter-element whitespace.
    svgo has dropped most of these already; this makes sure of what the sprite must not have."""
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


def check_source(name):
    """A <style> or <script> in the committed icon fails the build. Checked before svgo,
    which would turn a <style> into style attributes that are then dropped: the icon
    would lose its colours without a word."""
    path = f"{ICON_DIR}/{name}.svg"
    try:
        root = ET.parse(path).getroot()
    except ET.ParseError as e:
        fail(f"{path} is not well-formed XML: {e}")
    if refused := sorted({e.tag[len(SVG) :] for e in root.iter() if e.tag in REFUSED_ELEMENTS}):
        fail(f"{path} has <{'>, <'.join(refused)}>: give colours as fill/stroke attributes instead")


def symbol(name, directory):
    path = f"{directory}/{name}.svg"
    try:
        root = ET.parse(path).getroot()
    except ET.ParseError as e:
        fail(f"{path} is not well-formed XML: {e}")
    if root.tag != f"{SVG}svg":
        fail(f"{path}: root element is {root.tag}, not an SVG <svg>")

    sym = ET.Element(f"{SVG}symbol", {"id": name, "viewBox": view_box(name, root)})
    for key, value in root.attrib.items():
        if keep_attr(key) and key not in ROOT_DROP and key != "viewBox":
            sym.set(key, value)
    sym.text = root.text
    sym.extend(copy.deepcopy(list(root)))
    clean(sym)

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

    for name in icons:
        check_source(name)
    if not os.path.isfile(SVGO):
        fail(f"{SVGO} not found: run `npm ci` first")

    sprite = ET.Element(f"{SVG}svg")
    seen = {}
    with tempfile.TemporaryDirectory() as optimised:
        subprocess.run(
            [SVGO, "--quiet", "--config", "scripts/svgo.config.mjs"]
            + [f"{ICON_DIR}/{name}.svg" for name in icons]
            + ["-o"]
            + [f"{optimised}/{name}.svg" for name in icons],
            check=True,
        )
        symbols = [(name, symbol(name, optimised)) for name in icons]
    for name, sym in symbols:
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
