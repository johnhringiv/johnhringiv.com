#!/usr/bin/env python3
"""Write .build/used-icons.txt: the sprite icons the site actually uses.

Run from the project root by `scripts/generate_sprite.sh prod`, which builds the
production sprite from just these icons. Icons come from three sources:
  1. c.icon("name") calls in the page templates (server/templates/)
  2. icon("name") calls in the server source (badges, layout: server/src/)
  3. the `icon` field of research link entries in www/generated/site.db
"""

import json
import os
import re
import sqlite3

SOURCES = ("server/templates", "server/src")
DB = "www/generated/site.db"
OUTPUT_FILE = ".build/used-icons.txt"

ICON_RE = re.compile(r"""\bicon\(\s*"([a-zA-Z0-9_-]+)"\s*\)""")
SOURCE_FILE_RE = re.compile(r"\.(html|rs)$")

icons = set()

for root in SOURCES:
    for dirpath, _dirnames, filenames in os.walk(root):
        for name in filenames:
            if not SOURCE_FILE_RE.search(name):
                continue
            path = os.path.join(dirpath, name)
            print(f"🔍 Scanning: {path}")
            with open(path, encoding="utf-8") as f:
                icons.update(ICON_RE.findall(f.read()))

db = sqlite3.connect(DB)
for (links,) in db.execute("SELECT links FROM research"):
    for link in json.loads(links):
        if link.get("icon"):
            icons.add(link["icon"])
db.close()

os.makedirs(".build", mode=0o755, exist_ok=True)
with open(OUTPUT_FILE, "w", encoding="utf-8") as f:
    f.write("\n".join(f".build/svg/{name}.svg" for name in sorted(icons)))

print(f"✅ Generated used-icons.txt with {len(icons)} icon(s).")
