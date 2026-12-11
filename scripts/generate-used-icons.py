#!/usr/bin/env python3
"""Write .build/used-icons.txt: the SVGs (in icons/) of every icon the site renders.

Run from the project root by scripts/generate_sprite.sh, which sprites just these. The
icon names come from the server (`site --manifest`): every icon its pages render,
including the research link icons from data/research.toml (a link with an `image` shows
that instead, so its `icon` is never rendered and not listed).

A rendered name with no icons/<name>.svg fails here.
"""

import os
import sys

import site_manifest

ICON_DIR = "icons"
OUTPUT_FILE = ".build/used-icons.txt"

icons = site_manifest.load()["icons"]
missing = [name for name in icons if not os.path.isfile(f"{ICON_DIR}/{name}.svg")]
if missing:
    for name in missing:
        print(f"❌ icon '{name}' has no {ICON_DIR}/{name}.svg", file=sys.stderr)
    sys.exit(1)

os.makedirs(".build", mode=0o755, exist_ok=True)
with open(OUTPUT_FILE, "w", encoding="utf-8") as f:
    f.write("\n".join(f"{ICON_DIR}/{name}.svg" for name in sorted(icons)))

print(f"✅ Generated used-icons.txt with {len(icons)} icon(s).")
