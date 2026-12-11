#!/usr/bin/env python3
"""Generate www/sitemap.xml. Run from the project root.

Every page the server has (`site --manifest`, see scripts/site_manifest.py) gets a <url>. The Atom feed is left out: a sitemap lists
pages to index, and Google never indexes the feed. (The feed can't be submitted as
a sitemap either: its press/research entries link off-site, which sitemaps forbid.)
lastmod comes from, in order of preference:
  - blog posts: modified_time in data/blog_posts.toml (authoritative)
  - index, blog: the newest blog post's modified_time
  - research, press: last git commit touching data/research.toml / data/press.toml
  - everything else: last git commit touching the page template (today if none)
"""

import subprocess
from datetime import UTC, datetime

import site_manifest

BASE_URL = "https://johnhringiv.com/"

PRIORITY_MAP = {
    "index": "1.00",
    "research": "0.80",
    "press": "0.64",
    "blog": "0.72",
}


def git_lastmod(path):
    """ISO commit date of the last commit touching path, or '' if none."""
    result = subprocess.run(
        ["git", "log", "-1", "--format=%cI", "--", path], stdout=subprocess.PIPE, text=True, check=False
    )
    return result.stdout.strip()


def today():
    return datetime.now(UTC).strftime("%Y-%m-%d")


pages = site_manifest.load()["pages"]  # every page except 404, with blog posts' modified dates
blog_modified = {p["name"]: p["post_modified"] for p in pages if p["post_modified"]}
newest_blog = max(blog_modified.values(), default="1970-01-01")

data_modified = {
    "index": newest_blog,
    "blog": newest_blog,
    "research": git_lastmod("data/research.toml"),
    "press": git_lastmod("data/press.toml"),
}

urls = []
for page in pages:
    slug = page["name"]
    file = f"server/templates/pages/{slug}.html"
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
