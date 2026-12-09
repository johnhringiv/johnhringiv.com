#!/usr/bin/env python3
"""Write .build/used-icons.txt: the sprite icons the site actually uses.

Run from the project root by `scripts/generate_sprite.sh prod`, which builds the
production sprite from just these icons. Icons come from three sources:
  1. bi_inline('name') calls in www/ (.php/.html/.js)
  2. 'icon' => 'name' entries in those same files
  3. the `icon` field of research link entries in www/generated/site.db
"""

import json
import os
import re
import sqlite3

PROJECT_ROOT = "www/"
OUTPUT_FILE = ".build/used-icons.txt"

BI_INLINE_RE = re.compile(r"""bi_inline\(['"]([a-zA-Z0-9_-]+)['"]\)""")
DATA_ICON_RE = re.compile(r"""['"]icon['"]\s*=>\s*['"]([a-zA-Z0-9_-]+)['"]""")
SOURCE_FILE_RE = re.compile(r"\.(php|html|js)$")

icons = set()

for dirpath, _dirnames, filenames in os.walk(PROJECT_ROOT):
    for name in filenames:
        if not SOURCE_FILE_RE.search(name):
            continue
        path = os.path.join(dirpath, name)
        print(f"🔍 Scanning: {path}")
        with open(path, encoding="utf-8", errors="surrogateescape") as f:
            contents = f.read()
        icons.update(BI_INLINE_RE.findall(contents))
        icons.update(DATA_ICON_RE.findall(contents))

db = sqlite3.connect(os.path.join(PROJECT_ROOT, "generated", "site.db"))
for (links,) in db.execute("SELECT links FROM research"):
    for link in json.loads(links):
        if link.get("icon"):
            icons.add(link["icon"])
db.close()

os.makedirs(".build", mode=0o755, exist_ok=True)
with open(OUTPUT_FILE, "w", encoding="utf-8") as f:
    f.write("\n".join(f".build/svg/{name}.svg" for name in sorted(icons)))

print(f"✅ Generated used-icons.txt with {len(icons)} icon(s).")
