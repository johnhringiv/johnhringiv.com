#!/usr/bin/env python3
"""Build www/generated/site.db from the data/ source files.

Run from the project root: python3 scripts/build_db.py
Idempotent: deletes and recreates the database on each run.

Inputs:
  data/blog_posts.toml, data/research.toml, data/press.toml  (hand-edited)
  data/cissp_results.json                                     (machine-generated)

Lists and link tables are stored as JSON strings, encoded the way the original
PHP builder did (json_encode: compact, \\/ for slashes, \\uXXXX for non-ASCII), so
the PHP pages that decode them see exactly the same values.
"""

import datetime as dt
import json
import re
import sqlite3
import sys
import textwrap
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
WWW = ROOT / "www"
PAGES = ROOT / "server" / "templates" / "pages"
DATA = ROOT / "data"
DB_PATH = WWW / "generated" / "site.db"

# ─── Model metadata for CISSP ────────────────────────────────────────────────
# prefix: (family, effective params B, total params B, display name, short name)
MODELS = {
    "llama3.1_8b-instruct": ("Llama", 8.0, 8.0, "Llama 3.1 8B", "Llama 3.1"),
    "llama3.2_3b-instruct": ("Llama", 3.0, 3.0, "Llama 3.2 3B", "Llama 3.2 3B"),
    "llama3.2_1b-instruct": ("Llama", 1.0, 1.0, "Llama 3.2 1B", "Llama 3.2 1B"),
    "gemma3_4b-it": ("Gemma", 4.0, 4.0, "Gemma 3 4B", "Gemma 3 4B"),
    "gemma3_1b-it": ("Gemma", 1.0, 1.0, "Gemma 3 1B", "Gemma 3 1B"),
    "gemma3n_e4b-it": ("Gemma 3n", 4.0, 8.0, "Gemma 3n E4B", "Gemma 3n E4B"),
    "gemma3n_e2b-it": ("Gemma 3n", 2.0, 6.0, "Gemma 3n E2B", "Gemma 3n E2B"),
    "phi4-mini_3.8b": ("Phi", 3.8, 3.8, "Phi-4 Mini", "Phi-4 Mini"),
    "mistral_7b-instruct": ("Mistral", 7.0, 7.0, "Mistral 7B", "Mistral 7B"),
    "ministral-3_8b-instruct-2512": ("Mistral", 8.0, 8.0, "Ministral 3 8B", "Ministral 8B"),
    "ministral-3_3b-instruct-2512": ("Mistral", 3.0, 3.0, "Ministral 3 3B", "Ministral 3B"),
    "deepseek-r1_8b-0528-qwen3": ("DeepSeek", 8.0, 8.0, "DeepSeek R1 8B", "DeepSeek R1"),
    "qwen3_8b": ("Qwen", 8.0, 8.0, "Qwen3 8B", "Qwen3 8B"),
    "qwen3_4b": ("Qwen", 4.0, 4.0, "Qwen3 4B", "Qwen3 4B"),
    "qwen3_1.7b": ("Qwen", 1.7, 1.7, "Qwen3 1.7B", "Qwen3 1.7B"),
    "smollm3_3b": ("SmolLM", 3.0, 3.0, "SmolLM3 3B", "SmolLM3 3B"),
}
QUANT_RE = re.compile(r"-(fp16|q[0-9_a-zA-Z]+)$")


def model_meta(model_key):
    """(family, params_eff, params_total) from the longest matching prefix."""
    best = max((p for p in MODELS if model_key.startswith(p)), key=len, default=None)
    return MODELS[best][:3] if best else ("Other", 0.0, 0.0)


def model_names(model_key):
    """(display_name, short_name) for the key with its quantization suffix removed."""
    base = QUANT_RE.sub("", model_key)
    return MODELS[base][3:] if base in MODELS else (base, base)


def quantization(model_key):
    m = QUANT_RE.search(model_key)
    return m.group(1) if m else "unknown"


def php_json(value):
    """json_encode() with PHP's default flags."""
    return json.dumps(value, separators=(",", ":")).replace("/", "\\/")


def json_or_none(value):
    return None if value is None else php_json(value)


def abs_path(path):
    """Prefix a site path with / ; empty → None."""
    if not path:
        return None
    return path if path.startswith("/") else "/" + path


def date_str(value):
    """TOML dates/datetimes back to the ISO strings the pages expect."""
    return value.isoformat() if isinstance(value, (dt.date, dt.datetime)) else value


def ddl(db, sql):
    """Run CREATE statements, dedented so the schema text stored in the DB is tidy."""
    db.executescript(textwrap.dedent(sql))


def load_toml(name, table):
    with open(DATA / name, "rb") as f:
        return tomllib.load(f).get(table, [])


def build_cissp(db):
    print("── CISSP data ──")
    ddl(
        db,
        """
    CREATE TABLE runs (
      id INTEGER PRIMARY KEY,
      model_key TEXT NOT NULL,
      model_family TEXT NOT NULL,
      params_effective REAL NOT NULL,
      params_total REAL NOT NULL,
      quantization TEXT NOT NULL,
      display_name TEXT NOT NULL,
      short_name TEXT NOT NULL,
      accuracy REAL NOT NULL,
      total_time_sec REAL NOT NULL,
      avg_tokens_per_sec REAL NOT NULL,
      peak_vram_mb REAL,
      avg_vram_mb REAL,
      total_eval_tokens INTEGER,
      total_prompt_tokens INTEGER
    );
    CREATE TABLE domain_accuracy (
      run_id INTEGER NOT NULL REFERENCES runs(id),
      domain INTEGER NOT NULL,
      correct INTEGER NOT NULL,
      total INTEGER NOT NULL,
      accuracy REAL NOT NULL
    );
    CREATE TABLE question_results (
      run_id INTEGER NOT NULL REFERENCES runs(id),
      question_id TEXT NOT NULL,
      domain INTEGER NOT NULL,
      correct INTEGER NOT NULL
    );
    """,
    )

    cissp_file = DATA / "cissp_results.json"
    if not cissp_file.exists():
        print("  Skipping CISSP (no data file)")
        return

    runs = json.loads(cissp_file.read_text()).get("runs", [])
    questions = 0

    def opt(value, cast):
        return None if value is None else cast(value)

    for run in runs:
        key = run["model_key"]
        print(f"  Processing {key}...")
        family, p_eff, p_total = model_meta(key)
        display, short = model_names(key)
        cur = db.execute(
            """INSERT INTO runs (model_key, model_family, params_effective, params_total,
                 quantization, display_name, short_name, accuracy, total_time_sec,
                 avg_tokens_per_sec, peak_vram_mb, avg_vram_mb, total_eval_tokens,
                 total_prompt_tokens)
               VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)""",
            (
                key,
                family,
                p_eff,
                p_total,
                quantization(key),
                display,
                short,
                float(run.get("accuracy") or 0),
                float(run.get("total_time_sec") or 0),
                float(run.get("avg_tokens_per_sec") or 0),
                opt(run.get("peak_vram_mb"), float),
                opt(run.get("avg_vram_mb"), float),
                opt(run.get("total_eval_tokens"), int),
                opt(run.get("total_prompt_tokens"), int),
            ),
        )
        run_id = cur.lastrowid

        for domain, da in (run.get("domain_accuracy") or {}).items():
            db.execute(
                "INSERT INTO domain_accuracy (run_id, domain, correct, total, accuracy) VALUES (?, ?, ?, ?, ?)",
                (
                    run_id,
                    int(domain),
                    int(da.get("correct") or 0),
                    int(da.get("total") or 0),
                    float(da.get("accuracy") or 0),
                ),
            )

        results = run.get("question_results") or []
        items = results.items() if isinstance(results, dict) else enumerate(results)
        db.executemany(
            "INSERT INTO question_results (run_id, question_id, domain, correct) VALUES (?, ?, ?, ?)",
            [(run_id, str(i), int(q.get("domain") or 0), 1 if q.get("correct") else 0) for i, q in items],
        )
        questions += len(results)

    print(f"  Runs inserted:      {len(runs)}")
    print(f"  Questions inserted: {questions}")
    ddl(
        db,
        """
    CREATE INDEX idx_qr_run_id ON question_results(run_id);
    CREATE INDEX idx_qr_question_id ON question_results(question_id);
    CREATE INDEX idx_runs_model_key ON runs(model_key);
    CREATE INDEX idx_runs_quantization ON runs(quantization);
    """,
    )


def build_research(db):
    print("── Research data ──")
    ddl(
        db,
        """
    CREATE TABLE research (
      id INTEGER PRIMARY KEY AUTOINCREMENT,
      slug TEXT NOT NULL UNIQUE,
      title TEXT NOT NULL,
      authors TEXT NOT NULL,
      venue TEXT NOT NULL,
      date TEXT NOT NULL,
      date_display TEXT NOT NULL,
      image TEXT,
      image_alt TEXT,
      caption TEXT,
      description TEXT NOT NULL,
      links TEXT NOT NULL,
      category TEXT NOT NULL,
      sort_order INTEGER NOT NULL
    )
    """,
    )
    papers = load_toml("research.toml", "paper")
    for i, r in enumerate(papers):
        db.execute(
            """INSERT INTO research (slug, title, authors, venue, date, date_display, image,
                 image_alt, caption, description, links, category, sort_order)
               VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)""",
            (
                r["slug"],
                r["title"],
                php_json(r["authors"]),
                r["venue"],
                date_str(r["date"]),
                r["date_display"],
                abs_path(r.get("image")),
                r.get("image_alt"),
                r.get("caption"),
                r["description"],
                php_json(r["links"]),
                r["category"],
                i,
            ),
        )
    print(f"  Research entries: {len(papers)}")


def build_press(db):
    print("── Press data ──")
    ddl(
        db,
        """
    CREATE TABLE press (
      id INTEGER PRIMARY KEY AUTOINCREMENT,
      slug TEXT NOT NULL UNIQUE,
      title TEXT NOT NULL,
      url TEXT NOT NULL,
      publication TEXT NOT NULL,
      date TEXT NOT NULL,
      date_display TEXT NOT NULL,
      image TEXT NOT NULL,
      image_alt TEXT NOT NULL,
      caption TEXT,
      description TEXT NOT NULL,
      description_html TEXT,
      sort_order INTEGER NOT NULL
    )
    """,
    )
    articles = load_toml("press.toml", "article")
    for i, p in enumerate(articles):
        db.execute(
            """INSERT INTO press (slug, title, url, publication, date, date_display, image,
                 image_alt, caption, description, description_html, sort_order)
               VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)""",
            (
                p["slug"],
                p["title"],
                p["url"],
                p["publication"],
                date_str(p["date"]),
                p["date_display"],
                abs_path(p.get("image")),
                p["image_alt"],
                p.get("caption"),
                p["description"],
                p.get("description_html"),
                i,
            ),
        )
    print(f"  Press entries: {len(articles)}")


def build_blog(db):
    print("── Blog posts data ──")
    ddl(
        db,
        """
    CREATE TABLE blog_posts (
      id INTEGER PRIMARY KEY AUTOINCREMENT,
      slug TEXT NOT NULL UNIQUE,
      title TEXT NOT NULL,
      subtitle TEXT,
      description TEXT NOT NULL,
      html_description TEXT,
      og_image TEXT NOT NULL,
      blog_image TEXT,
      published_time TEXT NOT NULL,
      modified_time TEXT NOT NULL,
      tags TEXT NOT NULL,
      section TEXT NOT NULL DEFAULT 'Technology',
      extra_css TEXT,
      extra_js TEXT,
      sort_order INTEGER NOT NULL
    )
    """,
    )
    posts = load_toml("blog_posts.toml", "post")
    for i, b in enumerate(posts):
        db.execute(
            """INSERT INTO blog_posts (slug, title, subtitle, description, html_description,
                 og_image, blog_image, published_time, modified_time, tags, section,
                 extra_css, extra_js, sort_order)
               VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)""",
            (
                b["slug"],
                b["title"],
                b.get("subtitle"),
                b["description"],
                b.get("html_description"),
                abs_path(b.get("og_image")),
                abs_path(b.get("blog_image")),
                date_str(b.get("published_time")),
                date_str(b.get("modified_time")),
                php_json(b.get("tags", [])),
                b.get("section", "Technology"),
                json_or_none(b.get("extra_css")),
                json_or_none(b.get("extra_js")),
                i,
            ),
        )
    print(f"  Blog entries: {len(posts)}")
    return posts


def validate_blog(posts):
    """Slug ↔ page file, required fields, dates, OG image exists."""
    errors = []
    for b in posts:
        slug = b.get("slug", "?")
        page = PAGES / f"{slug}.html"
        if not page.exists():
            errors.append(f"Blog slug '{slug}' has no matching page template: {page}")

        for field in ("title", "description", "og_image", "published_time", "modified_time"):
            if not b.get(field):
                errors.append(f"Blog '{slug}' missing required field: {field}")

        pub, mod = b.get("published_time"), b.get("modified_time")
        for field, val in (("published_time", pub), ("modified_time", mod)):
            # TOML already rejects malformed dates; this catches quoted strings.
            if val and not isinstance(val, (dt.date, dt.datetime)):
                errors.append(f"Blog '{slug}': {field} must be a TOML date (2026-01-31), got {val!r}")
        dates = (dt.date, dt.datetime)
        if isinstance(pub, dates) and isinstance(mod, dates) and date_str(mod) < date_str(pub):
            errors.append(f"Blog '{slug}': modified_time ({mod}) < published_time ({pub})")

        og = b.get("og_image")
        if og:
            og_abs = WWW / og.lstrip("/")
            og_svg = og_abs.with_suffix(".svg") if og_abs.suffix == ".png" else og_abs
            if not og_abs.exists() and not og_svg.exists():
                errors.append(f"Blog '{slug}': og_image not found: {og} (checked {og_abs} and {og_svg})")
    return errors


def main():
    DB_PATH.parent.mkdir(parents=True, exist_ok=True)
    DB_PATH.unlink(missing_ok=True)

    db = sqlite3.connect(DB_PATH)
    try:
        build_cissp(db)
        build_research(db)
        build_press(db)
        posts = build_blog(db)
        db.commit()
    finally:
        db.close()

    print("── Validation ──")
    errors = validate_blog(posts)
    if errors:
        print("\nBuild validation FAILED:", file=sys.stderr)
        for e in errors:
            print(f"  - {e}", file=sys.stderr)
        sys.exit(1)
    print("  All validations passed")

    print("\nDone!")
    print(f"  DB size: {DB_PATH.stat().st_size / 1024 / 1024:.2f} MB")
    print(f"  DB path: {DB_PATH}")


if __name__ == "__main__":
    main()
