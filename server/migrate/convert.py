#!/usr/bin/env python3
"""One-off: convert the PHP pages into askama templates (server/templates/).

Literal text is copied exactly. Each PHP tag is replaced through a lookup table (exact
match on the tag's code, whitespace-normalized); an unknown tag is an error, so nothing
is silently dropped. PHP swallows a single newline right after `?>`; the converter drops
it too, so the askama template renders the same bytes.

Run from the repo root: python3 server/migrate/convert.py
"""

from __future__ import annotations

import re
import sys
from collections.abc import Callable
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
WWW = ROOT / "www"
OUT = ROOT / "server" / "templates"

TAG = re.compile(r"<\?(?:php\b|=)(.*?)\?>", re.S)
TOP = "\0TOP\0"
# Static HTML includes, compiled into the templates (server/templates/fragments/).
FRAGMENTS = {"includes/say_hello.html": "say_hello", "includes/image_modal.php": "image_modal"}
FOOTER = "\0FOOTER\0"


def norm(code: str) -> str:
    return " ".join(code.split())


# ── PHP literal argument parsing (responsiveImage calls) ─────────────────────


def php_args(src: str) -> list:
    """Parse a PHP argument list of string literals and arrays of string literals."""
    src = re.sub(r"(?<=[\s,(\[])//[^\n]*", "", src)  # line comments (not the // in http://)
    pos = 0

    def ws():
        nonlocal pos
        while pos < len(src) and src[pos] in " \t\r\n,":
            pos += 1

    def string():
        nonlocal pos
        q = src[pos]
        pos += 1
        out = []
        while src[pos] != q:
            c = src[pos]
            if c == "\\" and src[pos + 1] in (q, "\\"):
                out.append(src[pos + 1])
                pos += 2
                continue
            if q == '"' and c == "$":
                raise ValueError(f"interpolation in {src!r}")
            out.append(c)
            pos += 1
        pos += 1
        return "".join(out)

    def value():
        nonlocal pos
        ws()
        if src[pos] in "'\"":
            return string()
        if src[pos] == "[":
            pos += 1
            items = []
            while True:
                ws()
                if src[pos] == "]":
                    pos += 1
                    return items
                items.append(value())
        raise ValueError(f"unsupported argument at {src[pos:pos + 40]!r}")

    args = []
    while True:
        ws()
        if pos >= len(src):
            return args
        args.append(value())


def lit(s: str) -> str:
    """askama string literal."""
    if '"' in s or "\\" in s:
        raise ValueError(f"needs escaping: {s!r}")
    return f'"{s}"'


def responsive(code: str) -> str | None:
    m = re.fullmatch(r"\s*echo\s+responsiveImage\((.*)\);?\s*", code, re.S)
    if not m:
        return None
    args = php_args(m.group(1))
    src, preset, alt, cls, sizes, *rest = args
    data, style = (rest + [[], ""])[:2] if rest else ([], "")
    if data:
        raise ValueError(f"data attributes not supported: {data!r}")
    return "{{ c.img(%s, %s, %s, %s, %s, %s) }}" % (
        lit(src), lit(preset), lit(alt), lit(cls), lit(", ".join(sizes)), lit(style)
    )


def include(code: str) -> str | None:
    m = re.fullmatch(r"\s*include(?:_once)?\s*\(?\s*\"([^\"]+)\"\s*\)?\s*;?\s*", code)
    if not m:
        return None
    path = m.group(1)
    if path in ("includes/footer.php", "footer.php"):
        return FOOTER
    if path in ("includes/top.php", "top.php"):
        return TOP
    if path.startswith("generated/"):
        return "{{ c.include(%s) }}" % lit("/" + path)
    if path in FRAGMENTS:
        return '{%% include "fragments/%s.html" %%}' % FRAGMENTS[path]
    return None


def icon(code: str) -> str | None:
    m = re.fullmatch(r"\s*echo\s+bi_inline\(\"([^\"]+)\"\);?\s*", code)
    return "{{ c.icon(%s) }}" % lit(m.group(1)) if m else None


def header_block(code: str) -> str | None:
    """The page's opening block: requires, PageInfo, include top.php (plus data loading)."""
    if re.search(r"include(_once)?\s+\"includes/top\.php\"|include\s+\"top\.php\"", code):
        return TOP
    return None


GENERIC: list[Callable[[str], str | None]] = [header_block, responsive, include, icon]

POST_TABLE = {
    "$page_info->renderFullHeader();": "{{ c.full_header() }}",
    "echo $page_info->html_description": "{{ c.html_description() }}",
    "= $csp_nonce": "{{ c.nonce }}",
    "= $experiment_repo": "https://github.com/johnhringiv/claude-vs-local",
    "= $cissp_models_json": "{{ c.cissp_models() }}",
    "= $cissp_per_question_json": "{{ c.cissp_per_question() }}",
    "= $cissp_agreement_json": "{{ c.cissp_agreement() }}",
}


def html_escape(s: str) -> str:
    """PHP htmlspecialchars() defaults."""
    return s.replace("&", "&amp;").replace("<", "&lt;").replace(">", "&gt;").replace('"', "&quot;").replace("'", "&#039;")


def config_list(tuples: list) -> str:
    """generate_config_list() from the hosting post, evaluated at conversion time."""
    out = '<ul class="">'
    for key, value in tuples:
        if isinstance(value, list):
            out += "<li><b>" + html_escape(key) + ":</b> " + config_list(value) + "</li>"
        else:
            value = "✓" if value == "Checked" else html_escape(value)
            out += "<li><b>" + html_escape(key) + "</b> → <kbd>" + html_escape(value) + "</kbd></li>"
    return out + "</ul>"


def config_lists(code: str) -> str | None:
    """A block of `$tuples = [...]; echo generate_config_list($tuples);` statements."""
    if "generate_config_list($tuples)" not in code:
        return None
    rest = code
    out = []
    pos = 0
    stmt = re.compile(r"\s*(?:\$tuples\s*=\s*(\[.*?\]);|echo generate_config_list\(\$tuples\);)", re.S)
    tuples = None
    while pos < len(rest.rstrip()):
        m = stmt.match(rest, pos)
        if not m:
            raise ValueError(f"unexpected code in config list block: {rest[pos:pos + 80]!r}")
        if m.group(1):
            tuples = php_args(m.group(1))[0]
        else:
            out.append(config_list(tuples))
        pos = m.end()
    return "".join(out)


def post_special(code: str) -> str | None:
    if "function generate_config_list" in code:
        return TOP
    listing = config_lists(code)
    if listing is not None:
        return listing
    m = re.fullmatch(r"\s*'([^'\\]*)'\s*", code)
    if m:  # <?='literal'?>
        return m.group(1)
    m = re.fullmatch(r"\s*(?:echo\s+)?versioned_url\('([^']+)'\);?\s*", code)
    if m:
        return "{{ c.vurl(%s) }}" % lit(m.group(1))
    if "render_radar_overlay(" in code:
        return "{{ c.cvl_decision_radar() }}"
    if "render_radar(" in code:
        return "{{ c.cvl_stat_wheels() }}"
    return None


def convert(text: str, table: dict[str, str], extra: list[Callable[[str], str | None]] = ()) -> str:
    out = []
    pos = 0
    for m in TAG.finditer(text):
        out.append(text[pos : m.start()])
        code = m.group(1)
        prefix = "=" if m.group(0).startswith("<?=") else ""
        key = norm(prefix + " " + code if prefix else code)
        repl = table.get(key)
        if repl is None:
            for f in [*extra, *GENERIC]:
                repl = f(code)
                if repl is not None:
                    break
        if repl is None:
            raise SystemExit(f"unhandled PHP tag: {m.group(0)[:200]!r}")
        out.append(repl)
        pos = m.end()
        if text[pos : pos + 1] == "\n":
            pos += 1
    out.append(text[pos:])
    result = "".join(out)
    for bad in ("{{", "{%", "{#"):
        literal = TAG.sub("", text)
        if bad in literal:
            raise SystemExit(f"template syntax {bad!r} in literal text")
    return result


def body_of(converted: str, name: str) -> str:
    """The part between the top.php and footer.php includes."""
    if converted.count(TOP) != 1 or converted.count(FOOTER) != 1:
        raise SystemExit(f"{name}: expected one top and one footer include")
    before, rest = converted.split(TOP)
    body, after = rest.split(FOOTER)
    if before.strip() or after.strip():
        raise SystemExit(f"{name}: text outside top/footer: {before!r} {after!r}")
    return body


def write(name: str, text: str) -> None:
    # askama drops one trailing newline at the end of a template file; keep it.
    if text.endswith("\n"):
        text += '{{ "" }}'
    path = OUT / name
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(text)
    print(f"wrote {path.relative_to(ROOT)}")


# ── Layout: top.php / footer.php ─────────────────────────────────────────────


def heredoc_affiliates(footer: str) -> str:
    m = re.search(r"echo <<<HTML\n(.*?)\n( *)HTML;", footer, re.S)
    indent = len(m.group(2))
    lines = [line[indent:] if line.startswith(" " * indent) else line.lstrip(" ") for line in m.group(1).split("\n")]
    return "\n".join(lines)


def layout() -> None:
    top = (WWW / "includes/top.php").read_text()
    top_table = {
        "= $csp_nonce": "{{ c.nonce }}",
        "echo $csp_nonce;": "{{ c.nonce }}",
        'versioned_asset("/generated/bundle.css");': '{{ c.asset("/generated/bundle.css") }}',
        "if (isset($page_info) && !empty($page_info->extra_css)) foreach ($page_info->extra_css as $css) "
        "versioned_asset($css);": "{{ c.extra_css() }}",
        "echo $fname;": "{{ c.fname }}",
    }

    def top_special(code: str) -> str | None:
        if "function versioned_url" in code:
            return ""
        if "renderMetaTags" in code:
            return "{{ c.meta_tags() }}"
        if "$pages = array(" in code:
            return "{{ c.nav() }}"
        m = re.fullmatch(r"\s*echo versioned_url\('([^']+)'\);\s*", code)
        if m:
            return "{{ c.vurl(%s) }}" % lit(m.group(1))
        m = re.fullmatch(r"\s*echo bi_inline\(\"([^\"]+)\"\);\s*", code)
        if m:
            return "{{ c.icon(%s) }}" % lit(m.group(1))
        return None

    write("layout/top.html", convert(top, top_table, [top_special]))

    footer = (WWW / "includes/footer.php").read_text()
    affiliates = heredoc_affiliates(footer)
    footer_table = {
        'echo date("Y");': "{{ c.year }}",
        "if (isset($page_info) && !empty($page_info->extra_js)) foreach ($page_info->extra_js as $js) "
        "versioned_asset($js);": "{{ c.extra_js() }}",
        'versioned_asset("/generated/bundle.js");': '{{ c.asset("/generated/bundle.js") }}',
    }

    def footer_special(code: str) -> str | None:
        if "<<<HTML" in code:
            return '{% if c.fname == "index" || c.fname == "research" %}' + affiliates + "{% endif %}"
        return None

    write("layout/footer.html", convert(footer, footer_table, [footer_special]))


# ── Entries rendered by classes.php functions ────────────────────────────────


def function_template(src: str, name: str) -> str:
    """Body of a PHP function that is `?> ...template... <?php`."""
    m = re.search(r"function " + name + r"\(.*?\{\n\s*\?>\n(.*?)<\?php\n\}", src, re.S)
    return m.group(1)


def entries() -> None:
    classes = (WWW / "includes/classes.php").read_text()
    common = {
        "= htmlspecialchars($entry['title'])": "{{ c.h(e.title) }}",
        "= htmlspecialchars($entry['date_display'])": "{{ c.h(e.date_display) }}",
        "if (!empty($entry['caption'])):": "{% if let Some(cap) = e.caption %}",
        "= $entry['caption']": "{{ cap }}",
        "else:": "{% else %}",
        "endif;": "{% endif %}",
        "endforeach;": "{% endfor %}",
    }
    research = {
        **common,
        "= $isFirst ? 'mb-4 ' : 'mt-2 mb-4 '": "{% if first %}mb-4 {% else %}mt-2 mb-4 {% endif %}",
        "= htmlspecialchars(implode(', ', $entry['authors']))": "{{ c.h(e.authors.join(\", \").as_str()) }}",
        "= htmlspecialchars($entry['venue'])": "{{ c.h(e.venue) }}",
        "if (!empty($entry['image'])):": "{% if e.image.is_some() %}",
        "= $entry['description']": "{{ e.description }}",
        "foreach ($entry['links'] as $link):": "{% for l in e.links %}",
        "if (isset($link['image'])):": "{% if let Some(img) = l.image %}",
        "= htmlspecialchars($link['url'])": "{{ c.h(l.url) }}",
        "= htmlspecialchars($link['image'])": "{{ c.h(img) }}",
        "= htmlspecialchars($link['label'])": "{{ c.h(l.label) }}",
        "= bi_inline($link['icon'])": "{{ c.link_icon(l) }}",
    }

    def research_image(code: str) -> str | None:
        return "{{ c.research_image(e) }}" if "responsiveImage(" in code else None

    write("entries/research.html", convert(function_template(classes, "renderResearchEntry"), research, [research_image]))

    press = {
        **common,
        "= $isFirst ? 'mb-4' : 'mt-2 mb-4'": "{% if first %}mb-4{% else %}mt-2 mb-4{% endif %}",
        "= htmlspecialchars($entry['url'])": "{{ c.h(e.url) }}",
        "= htmlspecialchars($entry['publication'])": "{{ c.h(e.publication) }}",
        "if (strpos($entry['image'], '/img/press/in_a_flash') !== false):": '{% if e.image.contains("/img/press/in_a_flash") %}',
        "= htmlspecialchars(ltrim($entry['image'], '/'))": "{{ c.h(e.image.trim_start_matches('/')) }}",
        "= htmlspecialchars($entry['image_alt'])": "{{ c.h(e.image_alt) }}",
        "= htmlspecialchars(strip_tags($entry['caption']))": "{{ c.h_strip(cap) }}",
        "if (isset($entry['description_html'])):": "{% if let Some(d) = e.description_html %}",
        "= $entry['description_html']": "{{ d }}",
        "= htmlspecialchars($entry['description'])": "{{ c.h(e.description) }}",
    }

    def press_image(code: str) -> str | None:
        return "{{ c.press_image(e) }}" if "responsiveImage(" in code else None

    write("entries/press.html", convert(function_template(classes, "renderPressEntry"), press, [press_image]))


# ── Pages ────────────────────────────────────────────────────────────────────


def pages() -> None:
    def listing_special(code: str) -> str | None:
        if "SELECT slug, title, subtitle FROM blog_posts" in code:
            return "{{ c.recent_posts() }}"
        if "renderBlogEntry" in code:
            return "{{ c.blog_entries() }}"
        if "foreach ($peerReviewed" in code:
            return "{{ c.research_list(\"peer-reviewed\") }}"
        if "foreach ($preprints" in code:
            return "{{ c.research_list(\"preprint\") }}"
        if "foreach ($patents" in code:
            return "{{ c.research_list(\"patent\") }}"
        if "renderPressEntry" in code:
            return "{{ c.press_list() }}"
        if 'include "includes/image_modal.php";' in code and "footer.php" in code:
            return '{% include "fragments/image_modal.html" %}' + FOOTER
        return None

    listing = {
        "if (!empty($patents)):": "{% if c.has_research(\"patent\") %}",
        "endif;": "{% endif %}",
    }
    for php in sorted(WWW.glob("*.php")):
        if php.name == "feed.php":
            continue  # rendered in Rust (src/feed.rs)
        text = php.read_text()
        converted = convert(text, {**POST_TABLE, **listing}, [post_special, listing_special])
        write(f"pages/{php.stem}.html", body_of(converted, php.name))

    not_found = convert((WWW / "includes/404.php").read_text(), {})
    write("pages/404.html", body_of(not_found, "404.php"))


def fragments() -> None:
    for src, name in FRAGMENTS.items():
        write(f"fragments/{name}.html", (WWW / src).read_text())


if __name__ == "__main__":
    fragments()
    layout()
    entries()
    pages()
    sys.exit(0)
