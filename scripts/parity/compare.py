#!/usr/bin/env python3
"""Compare two running builds of the site, response by response.

Used for the Rust port (#19): run the PHP image as the reference and the Rust image as
the candidate, then iterate until this reports no differences (or only accepted ones).

    python3 scripts/parity/compare.py http://localhost:8082 http://localhost:8083 --out parity-report

What it fetches from both (with Accept-Encoding: identity):
  - every page in the reference's /sitemap.xml, plus EXTRA_PATHS (feed, 404, health) and
    PROBE_PATHS (the routing edge cases: .php/.html redirects, query strings, includes/,
    dotfiles, directories)
  - every same-site asset those pages reference (href, src, srcset, xlink:href, og:image,
    manifest), compared by content hash, and again with Accept-Encoding: br (the encoded
    bytes must match too: they are the build's pre-compressed .br files)

What it compares:
  - status code
  - the headers in HEADERS (missing on one side counts as a difference)
  - the body, after normalize(): the CSP nonce is random per request and the health
    version differs between builds, so both are masked; nothing else is

Differences go to <out>/<n>-<slug>.diff (unified diff of the normalized bodies) and a
summary on stdout. Exit status is 1 if anything differs, so it can gate CI.

Stdlib only, so it runs anywhere Python 3.12 does.
"""

from __future__ import annotations

import argparse
import difflib
import hashlib
import re
import sys
import urllib.error
import urllib.request
from concurrent.futures import ThreadPoolExecutor
from dataclasses import dataclass, field
from html.parser import HTMLParser
from pathlib import Path
from urllib.parse import urljoin, urlsplit

HEADERS = (
    "content-type",
    "cache-control",
    "content-security-policy",
    "strict-transport-security",
    "x-frame-options",
    "x-content-type-options",
    "referrer-policy",
    "permissions-policy",
    "vary",
    "content-encoding",
    "location",
)
EXTRA_PATHS = ("/feed", "/sitemap.xml", "/robots.txt", "/parity-check-missing-page", "/nginx-health")
PROBE_PATHS = (
    "/index",
    "/index.php",
    "/blog.php",
    "/blog.php?x=1",
    "/blog.html",
    "/blog?utm_source=x",
    "/blog/",
    "/Blog",
    "/feed.php",
    "/img/missing.png",
    "/includes/say_hello.html",
    "/includes/",
    "/.git/config",
    "/img/favicon_io/site.webmanifest",
    "/generated/version.txt",
    "/nginx-health-x",
)
TEXT_TYPES = ("text/", "application/xml", "application/atom+xml", "application/json", "image/svg+xml", "javascript")

NONCE_RE = re.compile(r"(nonce=\"|'nonce-)[A-Za-z0-9+/=]+")
HEALTH_RE = re.compile(r"^healthy .*$", re.MULTILINE)


@dataclass
class Response:
    status: int
    headers: dict[str, list[str]]
    body: bytes

    @property
    def content_type(self) -> str:
        return ",".join(self.headers.get("content-type", []))

    @property
    def is_text(self) -> bool:
        return any(t in self.content_type for t in TEXT_TYPES)


@dataclass
class Difference:
    path: str
    problems: list[str] = field(default_factory=list)
    diff: str = ""


class _NoRedirect(urllib.request.HTTPRedirectHandler):
    def redirect_request(self, *args, **kwargs):  # compare redirects themselves, don't follow
        return None


_opener = urllib.request.build_opener(_NoRedirect)


def fetch(base: str, path: str, encoding: str = "identity") -> Response:
    req = urllib.request.Request(base + path, headers={"Accept-Encoding": encoding, "User-Agent": "parity-check"})
    try:
        with _opener.open(req, timeout=30) as r:
            status, raw_headers, body = r.status, r.headers, r.read()
    except urllib.error.HTTPError as e:
        status, raw_headers, body = e.code, e.headers, e.read()
    headers: dict[str, list[str]] = {}
    for name, value in raw_headers.items():
        headers.setdefault(name.lower(), []).append(value)
    return Response(status, headers, body)


LOOSE = False  # --loose: compare markup ignoring whitespace layout
PRESERVE_RE = re.compile(r"(<(pre|script|textarea)\b.*?</\2>)", re.DOTALL | re.IGNORECASE)


def collapse_whitespace(text: str) -> str:
    """Whitespace-insensitive form of HTML: runs collapse to one space and whitespace
    between tags goes away. <pre>, <script> and <textarea> are left exactly as they are."""
    parts = PRESERVE_RE.split(text)
    out = []
    for i, part in enumerate(parts):
        if i % 3 == 1:
            out.append(part)
        elif i % 3 == 0:
            part = re.sub(r"\s+", " ", part)
            part = re.sub(r">\s+<", "><", part)
            # also at the edges next to a preserved block, and at the document's ends
            out.append(re.sub(r"(?<=>)\s+$", "", re.sub(r"^\s+(?=<)", "", part)))
    # Split lines at tag boundaries so a diff stays readable.
    return re.sub(r"><", ">\n<", "".join(out)).strip()


def normalize(text: str) -> str:
    text = NONCE_RE.sub(r"\1NONCE", text)
    text = HEALTH_RE.sub("healthy VERSION", text)
    if LOOSE and "<" in text:
        text = collapse_whitespace(text)
    return text


class _AssetCollector(HTMLParser):
    ATTRS = ("href", "src", "xlink:href", "poster", "data-modal-src")
    META_IMAGES = ("og:image", "twitter:image")

    def __init__(self) -> None:
        super().__init__()
        self.urls: set[str] = set()

    def handle_starttag(self, tag, attrs):
        a = dict(attrs)
        if tag == "meta" and (a.get("property") in self.META_IMAGES or a.get("name") in self.META_IMAGES):
            self.urls.add(a.get("content") or "")
        for name, value in attrs:
            if not value:
                continue
            if name == "srcset":
                self.urls.update(part.split()[0] for part in value.split(",") if part.strip())
            elif name in self.ATTRS:
                self.urls.add(value)

    handle_startendtag = handle_starttag


def asset_paths(base: str, page_path: str, html: str) -> set[str]:
    """Same-site paths referenced by a page that look like files (have an extension)."""
    collector = _AssetCollector()
    collector.feed(html)
    host = urlsplit(base).netloc
    paths = set()
    for url in collector.urls:
        parts = urlsplit(urljoin(base + page_path, url))
        if parts.scheme not in ("http", "https") or parts.netloc not in (host, "johnhringiv.com"):
            continue
        if "." not in parts.path.rsplit("/", 1)[-1]:
            continue  # a page link, already covered by the sitemap
        paths.add(parts.path + (f"?{parts.query}" if parts.query else ""))
    return paths


def sitemap_paths(base: str) -> list[str]:
    xml = fetch(base, "/sitemap.xml").body.decode()
    return [urlsplit(loc).path or "/" for loc in re.findall(r"<loc>([^<]+)</loc>", xml)]


def compare(path: str, a: Response, b: Response) -> Difference | None:
    d = Difference(path)
    if a.status != b.status:
        d.problems.append(f"status {a.status} != {b.status}")
    for name in HEADERS:
        va = [normalize(v) for v in a.headers.get(name, [])]
        vb = [normalize(v) for v in b.headers.get(name, [])]
        if va != vb:
            d.problems.append(f"header {name}: {va} != {vb}")
    if a.is_text:
        ta, tb = normalize(a.body.decode(errors="replace")), normalize(b.body.decode(errors="replace"))
        if ta != tb:
            lines = difflib.unified_diff(
                ta.splitlines(keepends=True), tb.splitlines(keepends=True), "reference" + path, "candidate" + path
            )
            d.diff = "".join(lines)
            changed = sum(1 for line in d.diff.splitlines() if line[:1] in "+-") - 2
            d.problems.append(f"body differs ({changed} changed lines)")
    elif hashlib.sha256(a.body).digest() != hashlib.sha256(b.body).digest():
        d.problems.append(f"body bytes differ ({len(a.body)} vs {len(b.body)} bytes)")
    return d if d.problems else None


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("reference", help="base URL of the reference build (PHP), e.g. http://localhost:8082")
    ap.add_argument("candidate", help="base URL of the candidate build (Rust)")
    ap.add_argument("--out", type=Path, default=Path("parity-report"), help="directory for .diff files")
    ap.add_argument("--no-assets", action="store_true", help="compare pages only")
    ap.add_argument(
        "--loose",
        action="store_true",
        help="ignore whitespace layout in markup (for template reformatting); <pre>/<script> stay exact",
    )
    args = ap.parse_args()
    global LOOSE
    LOOSE = args.loose
    ref, cand = args.reference.rstrip("/"), args.candidate.rstrip("/")

    pages = sorted(set(sitemap_paths(ref)) | set(EXTRA_PATHS) | set(PROBE_PATHS))
    with ThreadPoolExecutor(8) as pool:
        page_resp = dict(zip(pages, pool.map(lambda p: (fetch(ref, p), fetch(cand, p)), pages), strict=True))
        assets: set[str] = set()
        if not args.no_assets:
            for path, (a, _) in page_resp.items():
                if a.is_text and "html" in a.content_type:
                    assets |= asset_paths(ref, path, a.body.decode(errors="replace"))
        asset_list = sorted(assets - set(pages))
        asset_resp = dict(zip(asset_list, pool.map(lambda p: (fetch(ref, p), fetch(cand, p)), asset_list), strict=True))
        br_list = [p for p in asset_list if asset_resp[p][0].is_text]
        br_resp = dict(
            zip(
                [f"{p} [br]" for p in br_list],
                pool.map(lambda p: (fetch(ref, p, "br"), fetch(cand, p, "br")), br_list),
                strict=True,
            )
        )

    diffs = [d for p, (a, b) in {**page_resp, **asset_resp, **br_resp}.items() if (d := compare(p, a, b))]

    args.out.mkdir(parents=True, exist_ok=True)
    for old in args.out.glob("*.diff"):
        old.unlink()
    for n, d in enumerate(diffs, 1):
        if d.diff:
            slug = re.sub(r"[^A-Za-z0-9]+", "-", d.path).strip("-") or "root"
            (args.out / f"{n:03d}-{slug[:80]}.diff").write_text(d.diff)

    total = len(page_resp) + len(asset_resp) + len(br_resp)
    # A problem shared by many paths (one wrong header on every asset) prints once.
    by_problem: dict[str, list[str]] = {}
    for d in diffs:
        for problem in d.problems:
            by_problem.setdefault(problem, []).append(d.path)
    for problem, paths in by_problem.items():
        if len(paths) > 3:
            print(f"✗ {problem}\n    on {len(paths)} paths, e.g. {paths[0]}")
    for d in diffs:
        own = [p for p in d.problems if len(by_problem[p]) <= 3]
        if own:
            print(f"✗ {d.path}")
            for problem in own:
                print(f"    {problem}")
    print(
        f"\n{total - len(diffs)}/{total} match ({len(page_resp)} pages/endpoints, {len(asset_resp)} assets, {len(br_resp)} as br)."
    )
    if diffs:
        print(f"{len(diffs)} differ; body diffs in {args.out}/")
    return 1 if diffs else 0


if __name__ == "__main__":
    sys.exit(main())
