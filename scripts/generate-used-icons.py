#!/usr/bin/env python3
"""Write .build/used-icons.txt: the SVGs (in icons/) of every icon the site uses.

Run from the project root by scripts/generate_sprite.sh, which sprites just these.
Icons come from three sources:
  1. c.icon("name") calls in the page templates (server/templates/)
  2. icon("name") calls in the server source (badges, layout: server/src/)
  3. the `icon` field of research links in www/generated/site.db (unless the link has
     an `image`, which takes precedence and makes the icon dead data)

A used name with no icons/<name>.svg fails here, naming where it is referenced.
"""

import json
import os
import re
import sqlite3
import sys

SOURCES = ("server/templates", "server/src")
DB = "www/generated/site.db"
ICON_DIR = "icons"
OUTPUT_FILE = ".build/used-icons.txt"

ICON_RE = re.compile(r"""\bicon\(\s*"([a-zA-Z0-9_-]+)"\s*\)""")
SOURCE_FILE_RE = re.compile(r"\.(html|rs)$")

used: dict[str, set[str]] = {}  # icon name -> where it is referenced

for root in SOURCES:
    for dirpath, _dirnames, filenames in os.walk(root):
        for name in sorted(filenames):
            if not SOURCE_FILE_RE.search(name):
                continue
            path = os.path.join(dirpath, name)
            with open(path, encoding="utf-8") as f:
                content = f.read()
            found = ICON_RE.findall(content)
            # In templates every c.icon( call must have a literal name, or its icon
            # would silently be missing from the sprite.
            if path.endswith(".html") and content.count("c.icon(") != len(found):
                sys.exit(f"❌ {path}: a c.icon() call without a literal name")
            for icon in found:
                used.setdefault(icon, set()).add(path)

db = sqlite3.connect(DB)
for slug, links in db.execute("SELECT slug, links FROM research"):
    for link in json.loads(links):
        if link.get("icon") and not link.get("image"):
            used.setdefault(link["icon"], set()).add(f"data/research.toml ({slug})")
db.close()

missing = {name: refs for name, refs in used.items() if not os.path.isfile(f"{ICON_DIR}/{name}.svg")}
if missing:
    for name, refs in sorted(missing.items()):
        print(f"❌ icon '{name}' has no {ICON_DIR}/{name}.svg (used in {', '.join(sorted(refs))})", file=sys.stderr)
    sys.exit(1)

os.makedirs(".build", mode=0o755, exist_ok=True)
with open(OUTPUT_FILE, "w", encoding="utf-8") as f:
    f.write("\n".join(f"{ICON_DIR}/{name}.svg" for name in sorted(used)))

print(f"✅ Generated used-icons.txt with {len(used)} icon(s).")
