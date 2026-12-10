# Contributing to johnhringiv.com

Local development setup and the build pipelines for the site. Architecture,
conventions, and design decisions live in [CLAUDE.md](../CLAUDE.md); content and
visual conventions are in [STYLE_GUIDE.md](STYLE_GUIDE.md).

Made to be developed on WSL or Ubuntu/Linux — both use the same setup (Node via
nvm, Rust via rustup).

## Development Environment Setup

### Prerequisites

- **Rust (stable, via rustup)** — the web server in `server/` (edition 2024, so any recent stable)
- **Python 3.11+** — the site database build (`scripts/build_db.py`, stdlib only)
- **Python 3 + libvips** — only for the image build (see [Image toolchain](#image-toolchain-python--libvips))
- **Node.js & npm**
- **Docker** — to build and test the production image

### Rust via rustup

```sh
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
rustup default stable
```

The crate compiles with SQLite bundled at build time (`rusqlite` in `build.rs`), so
`build-essential` (a C compiler) is the only system package it needs.

### Node.js via nvm (recommended)

```sh
curl -o- https://raw.githubusercontent.com/nvm-sh/nvm/master/install.sh | bash
nvm install node
```

### Image toolchain (Python + libvips)

The image build script (`scripts/generate_images_build.py`: responsive AVIF
srcsets plus OG image conversion) uses libvips through the
[`pyvips`](https://pypi.org/project/pyvips/) binding, and Inkscape for SVG Open
Graph images. It needs libvips 8.15+ (Ubuntu 24.04 ships 8.15.1) with the AOM
AVIF encoder plugin. The Python side (pyvips, plus ruff and rumdl for linting) is managed
by [uv](https://docs.astral.sh/uv/) from `pyproject.toml` / `uv.lock`, the same
lockfile the Docker build installs from:

```sh
sudo apt install -y libvips42t64 libheif-plugin-aomenc inkscape
uv sync                      # creates .venv/ with the locked versions
uv run ruff check . && uv run ruff format --check .   # what CI runs
uv run rumdl check .         # Markdown lint (rules in .rumdl.toml); `uv run rumdl fmt .` fixes most
```

Run it from the project root after `python3 scripts/build_db.py` (it reads image
paths from `www/generated/site.db`):

```sh
uv run scripts/generate_images_build.py
```

## Quick Start

```sh
git clone https://github.com/johnhringiv/johnhringiv.com.git
cd johnhringiv.com

npm ci
python3 scripts/build_db.py             # site database (the server compiles it in)
./scripts/generate_sprite.sh            # icon sprite (reads the database)
npm run build:dev                       # CSS/JS bundles (or `npm run watch` in another terminal)
npm run generate:shiki                  # highlighted code snippets
uv run scripts/generate_images_build.py # responsive AVIFs and OG images

npm run serve    # cd server && SITE_ROOT=../www SITE_DEV=1 PORT=8080 cargo run
```

The dev server runs on port **8080**. Templates (`server/templates/`), server code
and data are compiled into the binary, so after editing them (for `data/*.toml`,
rerun `build_db.py` first) run `cargo run` again, or use `cargo watch -x run` if
you have [cargo-watch](https://crates.io/crates/cargo-watch). Static files (CSS/JS
bundles, images, sprite) are served from disk and need no rebuild: SITE_DEV=1 makes the server re-read changed files: CSS/JS from `npm run watch`, new snippets from `generate:shiki` and images show on a plain refresh (it recomputes each asset's `?v=<md5>` per request and sends static files `no-cache` instead of `immutable`). Build and test a release-candidate Docker image with
`npm run test:docker` (see [Testing](#testing)).

Before pushing server changes, run what CI runs in `server/`:

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
```

All generated output lands in `www/generated/` — it's gitignored and rebuilt
during the Docker build.

## Build Pipelines

### CSS

Source is `src/css/main.css` — vanilla CSS with modern features (`@layer`, OKLCH
colors, native nesting). `npm run watch` rebuilds on change.

- **Development build:** simple copy to `www/generated/bundle.css`
- **Production build (`npm run build:prod`):** minified/flattened via LightningCSS

### JavaScript

Source in `src/js/` — no Bootstrap JS, only lightweight custom scripts. Bundled
with esbuild: `collapse.js + zoom_detection.js + image_modal.js + code_copy.js`
→ `www/generated/bundle.js`. `npm run build:prod` minifies both bundles.

### Icons

```sh
./scripts/generate_sprite.sh
```

Creates `www/generated/sprite.svg` from the icons the site uses (run
`scripts/build_db.py` first: research link icons come from the database). The SVGs
are committed in `icons/`; `icons/README.md` lists their sources (Bootstrap Icons,
Academicons, gilbarbara/logos, custom) and licenses. To add an icon, put its SVG
there; a referenced icon with no SVG fails the script.

### Code highlighting (Shiki)

Raw code for blog posts lives in `code_snippets/<blog-name>/`. Generate
syntax-highlighted HTML with:

```sh
npm run generate:shiki
```

Uses `shiki-class-transformer` to emit lightweight HTML with CSS classes instead
of inline styles (theme colors live in the shiki layer of `src/css/main.css`).
Output goes to `www/generated/highlighted-shiki/<blog-name>/` and is pulled into
a post template with `{{ c.include("/generated/highlighted-shiki/<blog-name>/<file>.html") }}`.

### Diagrams

Blog diagrams are static SVGs committed under `www/img/blog/<post>/`, each
generated by a dependency-free Python script in `scripts/diagrams/`:

```sh
python3 scripts/diagrams/ncc_pipeline.py   # rewrites the SVG; commit it
```

### Images (responsive AVIF + Open Graph)

Handled by the image script above (`scripts/generate_images_build.py`).
See [IMAGE_STRATEGY.md](IMAGE_STRATEGY.md) for the strategy, and CLAUDE.md for the
source-hash cache-busting behavior of `responsive_image()` (`c.img()` in templates).

## Adding Content

### Page templates

Pages are askama templates in `server/templates/pages/<name>.html`, listed in the
`pages!{}` macro in `server/src/pages.rs`. The server wraps every page in
`server/templates/layout/top.html` and `layout/footer.html`, so a page template
holds only its content:

```html
    <div class="container blog-post pb-2">
        <article>
            {{ c.full_header() }}
            {{ c.html_description() }}
            <section>
                <!-- Page content -->
            </section>
        </article>
    </div>
```

SEO and Open Graph metadata (`PageInfo` in `server/src/render.rs`) comes from the
post's entry in `data/blog_posts.toml` for blog posts, and from a
`PageInfo::website(title, description, og_image, ...)` arm in `page_info()` in
`server/src/pages.rs` for other pages. Templates don't auto-escape; use
`{{ c.h(value) }}` for anything that needs escaping. See CLAUDE.md for the full
list of template helpers.

### Data layer & Atom feed

Structured data lives in `data/*.toml` (`blog_posts.toml`, `research.toml`,
`press.toml`) and is built into `www/generated/site.db` by `scripts/build_db.py`.
`server/build.rs` compiles that database into the server binary, which renders the
listings and the Atom feed (`/feed`) from it, so rebuild the server after changing data. See CLAUDE.md for
the full data-layer pattern and the steps for adding a blog post (including
registering it in `tests/fixtures/test-data.ts`).

### Testing Open Graph images

Use [OpenGraph.xyz](https://www.opengraph.xyz/) to preview how a page appears on
social media: enter a page URL (e.g. `https://johnhringiv.com/a_subtle_python_threading_bug`),
and it renders the card across Facebook, Twitter, LinkedIn, and Discord. Verify
image dimensions/cropping (1200×630), per-platform appearance, and that all OG
tags are present.

## Testing

```bash
npm run test:docker      # or ./scripts/test-simple.sh
```

Builds the production image and runs the full Playwright suite on port 8082 —
HTML validation (W3C), SEO/Open Graph metadata, responsive design, code
highlighting and interactive features, feed + sitemap, CSS validation,
favicon/manifest assets, and JavaScript error detection. **Requirement: Docker
only (no Java).** See [tests/README.md](../tests/README.md) for details.

## Commits & Pull Requests

- Branch off `main`; open the PR back to `main`.
- Use conventional-commit prefixes: `feat:`, `fix:`, `docs:`, `test:`,
  `refactor:`, `chore:`. Keep PRs focused.
- Run `npm run test:docker` green before opening a PR.
- **Assets:** raster binaries (PNG/JPG/PDF/ICO) are tracked with **Git LFS**;
  SVGs are versioned as plain text in Git (see `.gitattributes`).
