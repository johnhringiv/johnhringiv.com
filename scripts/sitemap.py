#!/usr/bin/env python3
"""Generate www/sitemap.xml. Run from the project root after scripts/build_db.py.

Every page template (server/templates/pages/*.html, minus 404) gets a <url>. The Atom feed is left out: a sitemap lists
pages to index, and Google never indexes the feed. (The feed can't be submitted as
a sitemap either: its press/research entries link off-site, which sitemaps forbid.)
lastmod comes from, in order of preference:
  - blog posts: modified_time in site.db (authoritative)
  - index, blog: the newest blog post's modified_time
  - research, press: last git commit touching data/research.toml / data/press.toml
  - everything else: last git commit touching the page template (today if none)
"""

import os
import sqlite3
import subprocess
from datetime import UTC, datetime
from glob import glob

BASE_URL = "https://johnhringiv.com/"

PRIORITY_MAP = {
    "index": "1.00",
    "research": "0.80",
    "press": "0.64",
    "blog": "0.72",
}


# Page templates that are not indexable pages
NOT_PAGES = {"404"}  # the feed is not a template; 404 is not a page


def git_lastmod(path):
    """ISO commit date of the last commit touching path, or '' if none."""
    result = subprocess.run(
        ["git", "log", "-1", "--format=%cI", "--", path], stdout=subprocess.PIPE, text=True, check=False
    )
    return result.stdout.strip()


def today():
    return datetime.now(UTC).strftime("%Y-%m-%d")


db = sqlite3.connect("www/generated/site.db")
newest_blog = db.execute("SELECT MAX(modified_time) FROM blog_posts").fetchone()[0] or "1970-01-01"
blog_modified = dict(db.execute("SELECT slug, modified_time FROM blog_posts"))
db.close()

data_modified = {
    "index": newest_blog,
    "blog": newest_blog,
    "research": git_lastmod("data/research.toml"),
    "press": git_lastmod("data/press.toml"),
}

urls = []
for file in sorted(glob("server/templates/pages/*.html")):
    slug = os.path.basename(file)[: -len(".html")]
    if slug in NOT_PAGES:
        continue
    url = BASE_URL if slug == "index" else BASE_URL + slug

    if blog_modified.get(slug) is not None:
        lastmod = blog_modified[slug]
    elif data_modified.get(slug):
        lastmod = data_modified[slug]
    else:
        lastmod = git_lastmod(file) or today()

    urls.append((url, lastmod[:10], PRIORITY_MAP.get(slug, "0.80")))

xml = '<?xml version="1.0" encoding="UTF-8"?>\n'
xml += '<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">\n'
for loc, lastmod, priority in urls:
    xml += "  <url>\n"
    xml += f"    <loc>{loc}</loc>\n"
    xml += f"    <lastmod>{lastmod}</lastmod>\n"
    xml += f"    <priority>{priority}</priority>\n"
    xml += "  </url>\n"
xml += "</urlset>"

with open("www/sitemap.xml", "w", encoding="utf-8") as f:
    f.write(xml)
