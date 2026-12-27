# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## Contribution Workflow (IMPORTANT)

- **All changes go on a branch and are squash-merged into `main`** — never commit directly to `main`.
- **Never `git push` without explicit approval.** Prepare commits locally and ask before pushing or opening a PR.
- `main` is continuously deployed (see [Deployment Model](#deployment-model-cicd)), so anything merged ships to production within one poll cycle — this is why review-before-push matters.

## Project Overview

Personal website for John H. Ring IV: a small Rust web server (`server/`, axum + askama), vanilla CSS (modern features, no Bootstrap), and minimal JavaScript. The site runs in a `FROM scratch` Docker container holding just the static server binary and the files it serves. It was ported from PHP + nginx + PHP-FPM (#19); the HTML output was byte-identical at the switchover.

## Development Environment

- **Operating System**: WSL (Windows Subsystem for Linux)
- **Dev server**: `npm run serve` (`cargo run` in `server/` with SITE_DEV=1) on port 8080 (see [Local Development Setup](#local-development-setup-wsllinux))
- **Docker Testing**: Release candidate images tested on port 8082
  - Compare against production (<https://johnhringiv.com>) to check for breakage
- **Local Production Environment**: <http://192.168.55.246:8080/>
  - Full production stack with HAProxy (compression enabled)
  - Use this to test production configuration without Cloudflare
- **Production**: <https://johnhringiv.com> (behind Cloudflare)

### Chrome DevTools MCP (Browser Testing)

The Chrome DevTools MCP allows Claude to interact with the browser for visual testing, taking snapshots, and verifying the site renders correctly.

**Setup (one-time):**

```bash
# Add the MCP to Claude Code (user scope) with isolation for security
claude mcp add chrome-devtools --scope user -- npx chrome-devtools-mcp@latest --headless=true --isolated=true

# Install Google Chrome in WSL (required - MCP looks for /opt/google/chrome/chrome)
wget https://dl.google.com/linux/direct/google-chrome-stable_current_amd64.deb
sudo dpkg -i google-chrome-stable_current_amd64.deb
sudo apt-get install -f  # Fix any missing dependencies
```

**About `--isolated` flag:**

- Creates a temporary user-data-dir that is automatically cleaned up after the browser is closed
- Recommended for security - prevents cross-contamination between sessions
- Each session starts fresh without saved credentials or browsing history

**Claude Instructions:**

- Use the Chrome DevTools MCP tools to visually verify Docker builds and test site functionality
- If the MCP fails with "Could not find Google Chrome executable", inform the user they need to run the Chrome installation commands above
- Prefer `take_snapshot` over `take_screenshot` for faster text-based verification
- Use `navigate_page`, `click`, `fill` for interactive testing

## Key Development Commands

### Local Development Setup (WSL/Linux)

```bash
# Install Node.js (if not present)
curl -o- https://raw.githubusercontent.com/nvm-sh/nvm/master/install.sh | bash
nvm install node

# Install dependencies
npm ci

# Chart data for small-brains-big-test (from data/cissp_results.json)
python3 scripts/build_cissp_data.py

# Icon sprite (just the icons the site uses, from icons/; asks the server, so needs Rust, and svgo from npm ci)
python3 scripts/generate_sprite.py

# Watch CSS and JS changes, rebuild bundles automatically
npm run watch

# Code snippets and images (see below)
npm run generate:shiki
python3 scripts/generate_images_build.py

# Run the server against the working tree on port 8080 (needs a stable Rust toolchain via rustup)
npm run serve   # cd server && SITE_ROOT=../www SITE_DEV=1 PORT=8080 cargo run
```

Templates and data are compiled into the binary, so after editing a template, `server/src/` or `data/*.toml`, rerun `cargo run` (or use `cargo watch -x run` if installed). Static files (CSS/JS bundles, images, sprite) are served from disk and need no rebuild. SITE_DEV=1 makes the server re-read changed files: CSS/JS from `npm run watch`, new snippets from `generate:shiki` and images show on a plain refresh (it recomputes each asset's `?v=<md5>` per request and sends static files `no-cache`), and a missing asset doesn't stop it. Without SITE_DEV (production) hashes are computed once per process and the versioned URLs the pages emit are `immutable`; a deploy is a new process, so URLs still change when files do.

### Build Commands

```bash
# Development build (CSS + JS bundles, with source maps)
npm run build:dev

# Production build (CSS + JS bundles, minified/prefixed)
npm run build:prod

# Docker production build
docker build -t johnhringiv.com:latest .
docker run -p 8082:8080 johnhringiv.com:latest
```

**Bundles created in `www/generated/`:**

- `bundle.css` - Built from `src/css/main.css` (vanilla CSS with modern features)
- `bundle.js` - Bundled from `src/js/main.js` (imports collapse, zoom_detection, image_modal, code_copy, theme_toggle)

### Docker Testing

Simple script to build and test Docker images before deployment:

```bash
npm run test:docker
# or: ./scripts/test-simple.sh
```

**What it does:**

1. Starts HTML validator (`ghcr.io/validator/validator` Docker container on port 8888; reused if already running)
2. Builds Docker image
3. Starts container on port 8082
4. Runs the Playwright E2E suite across every page (HTML validation, SEO/metadata, image generation, code highlighting, interactive features, feed + sitemap, responsive design, CSS validation — full list under **Test coverage** below)
5. Shows results
6. Cleans up (container + validator)

**Requirements:**

- Docker (also used for the validator and the app image) — no Java needed

**Test coverage:**

- HTML validation (W3C, no errors/warnings)
- SEO metadata (canonical URLs, Open Graph, meta descriptions)
- Image generation (AVIF srcsets, dimensions, cache busting)
- Code highlighting (copy buttons, syntax themes)
- Interactive features (modals, collapse, navigation)
- Feed validation (Atom 1.0 spec compliance)
- Sitemap validation (XML structure, URL quality)
- Responsive design (mobile, tablet, desktop)
- CSS validation (used classes defined, unused classes reported)
- JavaScript error detection

**Test output filtering:**

```bash
# Quiet mode (only show failures and summary)
npm run test:e2e:quiet

# Full output
npm run test:e2e

# View detailed report in browser
npm run test:report
```

**Test warnings:**
Tests emit warnings for non-fatal issues using `console.log("⚠️  message")`:

- Image dimensions not ideal (694x630 vs 1200x630)
- Unused CSS classes (dead code)
- Orphaned Bootstrap classes

See `tests/README.md` for detailed test documentation.

### Code Highlighting System

```bash
# Generate syntax-highlighted HTML for blog posts (vitesse-dark theme)
npm run generate:shiki
```

### Open Graph Image Generation

Open Graph images are automatically generated from SVG sources during the build process.

**Workflow:**

1. Create SVG file at any path (e.g., `/www/img/blog/open_graph/my-post.svg`)
2. Set `og_image = "/img/blog/open_graph/my-post.svg"` on the post in `data/blog_posts.toml` (non-blog pages: the `og_image` argument of `PageInfo::website(...)` in `server/src/pages.rs`)
3. Run `python3 scripts/generate_images_build.py` to generate PNGs and optimized versions (needs libvips and `pyvips`; see `docs/CONTRIBUTING.md`)
4. The server (`PageInfo` in `server/src/render.rs`) rewrites `.svg` → `.png` in og:image meta tags

**SVG Requirements:**

- viewBox="0 0 1200 630" for correct 1.91:1 aspect ratio
- All fonts converted to paths or using web-safe fonts
- PNG is generated with Inkscape at `--export-width=1200` (maintains aspect ratio)

**Build Process:**

- During Docker build, `generate_images_build.py` detects `.svg` og_images
- Converts SVG → PNG using Inkscape (e.g., `my-post.svg` → `my-post.png`)
- Raster og_images get a libvips-optimized copy in `/generated/og_images/` for serving
- Checks file timestamps to skip regeneration if PNG is up-to-date

## Architecture & Key Patterns

### File Structure & Workflow

**Server (`/server/`, a Rust crate: axum 0.8 + askama 0.16, edition 2024):**

- `src/main.rs` - Routing, headers, static file serving, `/health`, CLI flags
- `src/pages.rs` - `Ctx` (what templates see as `c`), per-page metadata (`page_info()`), page lookup
- `src/render.rs` - `PageInfo` (meta/OG tags, canonical URL, blog header and listing entry), responsive images, OG image paths, tag badges, versioned assets, sprite icons
- `src/memfs.rs` - the static files, held in memory: the document root in production, for serving (a whitelist) and for rendering (`render.rs` reads hashes, image sizes and snippets from it; dev mode and `--manifest` read the disk). Served from memory (`ServeDir` hops through tokio's blocking pool per file operation and 64 KiB read: ~6k req/s for a small file, ~2.4k for a 430 KB photo, against ~65k and ~49k from memory). Files of 16 KiB and up (most of the bytes: images, PDFs, the bundles; not the small `.br` copies) are memory-mapped rather than kept on the heap, so the kernel keeps only the requested ones resident and can drop them under pressure, and a container's heap is ~10 MB instead of the whole site. This relies on the document root never changing under a running server: run without `SITE_DEV=1` only against a tree nothing is rewriting. The total, heap and mapped, is capped at 128 MiB (raise it with `ENV SITE_MEMORY_MB=<MiB>` in the Dockerfile, so CI and the host run the same setting): a site over the cap stops the server at startup, so CI and the deploy's health gate catch it
- `src/log.rs` - the access log: request lines go over a bounded queue to one writer thread, which writes what has queued up in one write (`eprintln!` per request made 6 syscalls under the global stderr lock and held the server to ~48k req/s in Docker); a full queue drops lines (and says how many) rather than stalling requests
- `src/prerender.rs` - production renders every page and the feed once at startup and fills in the CSP nonce per request (rendering per request cost 8-26 µs a page); dev mode, and a process still running after New Year (the footer year), render per request
- `src/feed.rs` - Atom feed; `src/radar.rs` - claude-vs-local radar SVGs; `src/data.rs` - data types
- `src/html.rs` - escaping, `strip_tags`, date formatting; `src/tests.rs` - routing/header unit tests
- `build.rs` - compiles `data/*.toml` into the binary as static Rust data and generates the page list (see [Data Layer](#data-layer-toml--compiled-in-data))
- `templates/` - askama templates: `layout/{top,footer}.html`, `pages/<name>.html` (one per page, incl. `404.html`), `entries/{research,press}.html`, `fragments/`

**Source files (not in Docker image):**

- `/src/css/main.css` - Vanilla CSS source with modern features (@layer, OKLCH, native nesting)
- `/src/js/` - JS source files (main.js imports all modules)
- `/dist/` - Build scratch directory

**Data source files (not in Docker image):**

- `/data/blog_posts.toml` - Blog post metadata (HTML fields as `'''literal'''` strings)
- `/data/research.toml` - Research publications
- `/data/press.toml` - Press coverage
- `/data/cissp_results.json` - CISSP benchmark data (machine-generated JSON)

**Generated files (in Docker image via `/www/generated/`):**

- `cissp-data.js` - small-brains-big-test chart data (`window.CISSP_*`), written by `scripts/build_cissp_data.py`
- `bundle.css` - Minified CSS (via LightningCSS)
- `bundle.js` - Bundled JS (collapse + zoom_detection + image_modal + code_copy + theme_toggle via esbuild)
- `sprite.svg` - Icon sprite
- `highlighted-shiki/<blog-name>/` - Syntax-highlighted code HTML
- `version.txt` - `git describe` output, reported by `/health` and `site --version`

**Other www files** (`www/` is the document root, loaded into memory at startup; dev mode serves it from disk):

- `/www/img/` - Images
- `/www/PDF/`, `robots.txt`, `sitemap.xml`

### Page Templates

Every page is an askama template in `server/templates/pages/<name>.html`; `build.rs` finds them (no list to maintain). The server renders `layout/top.html` (head, meta tags, nav, `bundle.css` + `extra_css`), then the page, then `layout/footer.html` (`extra_js` + `bundle.js`). A page URL is its name (`/blog` → `pages/blog.html`, `/` → `pages/index.html`).

Templates use `escape = "none"`, so escaping is explicit: `{{ c.h(value) }}`. Helpers available on `c` (`Ctx` in `pages.rs`):

```html
{{ c.full_header() }}          <!-- blog post title/subtitle/dates/badges -->
{{ c.html_description() }}     <!-- blog post intro HTML from the TOML -->
{{ c.image("/img/x.png", "Alt text") }}   <!-- responsive image, common case -->
{{ c.img("/img/x.png", "standard", "Alt text", "img-fluid", "(min-width: 768px) 50vw, 100vw") }}
{{ c.icon("github-icon") }}    <!-- sprite icon -->
{{ c.include("/generated/highlighted-shiki/<post>/<file>.html") }}
{{ c.vurl("/img/logo.svg") }}  <!-- ?v=<md5> versioned URL -->
{% include "fragments/say_hello.html" %}
{% include "fragments/image_modal.html" %}
```

`c.image(src, alt)` uses the "standard" widths, class `img-fluid` and sizes `100vw`. `c.img` takes (src, preset, alt, class, sizes), and `c.img_priority` the same: use it for a page's main image if it shows without scrolling (loaded early, not lazily); `sizes` is one string, its parts joined by `", "`. Arguments can be any expression: the build scripts learn what to build from `site --manifest` (what rendering actually touched), not by reading templates. Link every local file through a helper (`c.vurl`, `c.img`, `c.image`, `c.icon`, ...), never a bare `src="/img/..."`: that versions it (immutable caching) and puts it under the startup check. A unit test (`templates_link_local_files_only_through_helpers`) enforces it. Links from the data files go through `c.link_url(l.url)` (`render::link_url`), which versions a file on this site (`PDF/CCM.pdf`) and leaves off-site URLs and page links as written; the feed versions its local links, thumbnails, icon and logo the same way.

The templates were machine-converted from the PHP pages (byte-identical output at the switchover), then reformatted. Whitespace in the output is layout only: `scripts/parity/compare.py --loose` checks a template refactor changed nothing but whitespace.

### PageInfo

`PageInfo` in `server/src/render.rs` holds a page's SEO and Open Graph metadata. `page_info()` in `pages.rs` picks it per page:

- **Blog posts**: `PageInfo::post()` from the post's row in `data/blog_posts.toml` (title, subtitle, description, `html_description`, dates, tags, section, `og_image`, `blog_image`, `extra_css`/`extra_js`)
- **Non-blog pages** (index, blog, research, press): `PageInfo::website(title, description, og_image, canonical)` written in `page_info()`
- The canonical URL comes from the page name (`https://johnhringiv.com/<name>`, `/` for the home page), never from the request
- **Methods**: `meta_tags()`, `full_header()`, `blog_entry()`, `was_modified()`
- `extra_css`/`extra_js` are loaded by `layout/top.html`/`layout/footer.html`

### Data Layer: TOML → Compiled-in Data

All structured site data lives in **TOML files in `data/`**. `server/build.rs` compiles them into the server binary as static Rust data (malformed data fails the build), so the server reads no data files at runtime. There is no database: the Python build scripts ask the server what the site uses (`site --manifest`, via `scripts/site_manifest.py`) instead.

**Data source files** (`data/`):

- `blog_posts.toml` — Blog post metadata (title, subtitle, description, dates, tags, extra assets), one `[[post]]` per entry
- `research.toml` — Research publications (authors, venue, links, category), one `[[paper]]` per entry
- `press.toml` — Press coverage entries (publication, date, images), one `[[article]]` per entry
- `cissp_results.json` — CISSP benchmark results (machine-generated JSON, not hand-edited)

TOML is used instead of JSON because several fields contain HTML (`html_description`, `caption`, `description_html`): TOML's `'''literal'''` strings hold HTML with no escaping, and it has comments and native dates. Array order is display order. Optional fields are omitted rather than left empty (TOML has no null). Dates are TOML dates/datetimes, not quoted strings (`published_time = 2026-12-08`); `server/build.rs` fails the build on a quoted one.

**Chart data** (`scripts/build_cissp_data.py`): turns `data/cissp_results.json` into `www/generated/cissp-data.js` (the `window.CISSP_*` data for small-brains-big-test, loaded as a versioned, Brotli-compressed asset via the post's `extra_js`). Fails if the results file is missing.

**`site --manifest`** prints JSON of what rendering every page touches: icons, responsive images with their width presets, OG images, pages (with blog posts' modified dates), and the image size constants. `generate_sprite.py`, `generate_images_build.py` and `sitemap.py` read it, so they can't drift from the server. It needs no assets, so the Docker build runs it before generating any.

**Accessing the data** (`server/build.rs` → `server/src/data.rs`):

- `build.rs` parses `data/{blog_posts,research,press}.toml` at compile time (`SITE_DATA` overrides the directory), validates dates and links, and generates `BLOG_POSTS`, `RESEARCH`, `PRESS`, plus the page list (`PAGES`) and one askama template struct per `templates/pages/*.html`
- After editing `data/*.toml` or adding a template, rebuild the server (`build.rs` reruns on changes); rerun the image script if it adds images

**Adding a new blog post**:

1. Create `server/templates/pages/<slug>.html` (copy an existing post's structure: `{{ c.full_header() }}`, `{{ c.html_description() }}`, sections)
2. Add a `[[post]]` entry to `data/blog_posts.toml` (slug must match the template filename)
3. Rebuild the server (and run `python3 scripts/generate_images_build.py` for its images)
4. The e2e suite picks the post up from the TOML (`tests/fixtures/test-data.ts` reads the slugs, and derives `hasCodeBlocks`/`hasDiagrams` from the template). Only a post with JS charts needs an `INTERACTIVE_CHARTS` entry there. See `tests/README.md` → "Adding a New Blog Post".

**Adding research/press entries**: Add to the respective TOML data file and rebuild.

**Key design decisions**:

- Blog post templates contain only content; all metadata lives in data files
- Research and press entries render through `server/templates/entries/{research,press}.html`
- The blog listing, the home page's recent posts and the feed read the compiled-in data

### Sitemap Generation

`scripts/sitemap.py` generates `www/sitemap.xml` with lastmod dates from multiple sources:

- **Blog posts**: `modified_time` from `blog_posts.toml` (authoritative)
- **Blog listing, index**: newest blog post's `modified_time`
- **Feed**: not listed (it is not an HTML page). Don't submit `/feed` to Search Console as a sitemap either: its press/research entries link off-site, which sitemaps reject
- **Research, press**: git history on their data source files (`data/research.toml`, `data/press.toml`)
- Every page except `404` gets an entry (from `site --manifest`); every page is a blog post or one of the four above, so `sitemap.py` fails on a page with no lastmod source

### Feed System

`server/src/feed.rs` serves `/feed`, an Atom 1.0 feed built from the blog posts, research and press data:

- Sorted by date descending across all content types
- Includes Media RSS thumbnails from og_image

### Asset Versioning

The `versioned_asset()` / `versioned_url()` helpers in `server/src/render.rs` (templates: `c.head_assets()` / `c.body_assets()` / `c.vurl()`) add MD5-based cache busting to CSS/JS, the favicon set, and the manifest:

- Automatically append `?v=<md5hash>` to the asset URL
- The hash is the MD5 of **that file**, so changing the file invalidates browser caches
- A PDF is at two URLs (the versioned one the pages link, and the bare one), so every PDF response carries `Link: <https://johnhringiv.com/PDF/x.pdf>; rel="canonical"` (`static_file()` in `main.rs`) naming the bare URL for search engines

**Responsive images (`responsive_image()` in `server/src/render.rs`, `c.img()` in templates) version by the SOURCE file's hash, not the generated output — this is deliberate, do not "simplify" it to hash the AVIF.** The pre-generated AVIFs are served `immutable, max-age=1y` (the server marks exactly the versioned URLs its pages emit as immutable, recorded at startup) under stable filenames (e.g. `name_800w.avif`), so without a version query a redesigned image keeps serving the stale cached copy. The version appended to `src` and every `srcset` URL is the MD5 (`md5_file()`) of the original source image because:

- AVIF bytes can differ between builds (encoder version, platform), so hashing the output would churn the version on every deploy even when nothing changed.
- The source hash is stable across encoders/rebuilds and changes only when the base image actually changes, so caches bust automatically on a redesign with **no Cloudflare purge needed** (the new URL bypasses the immutable cache).

### Code Highlighting for Blog Posts

1. Place raw code in `/code_snippets/<blog-name>/<filename>.<ext>`
2. Run `npm run generate:shiki` to create highlighted HTML
3. Include in the page template: `{{ c.include("/generated/highlighted-shiki/<blog-name>/<filename>.html") }}`
4. Add `// shiki: nolinenum` comment in code to disable line numbers
5. Copy button and styling automatically available via bundles
6. New snippets and languages need no CSS change unless they use a token style no snippet has used before: then the script exits 1 and prints the rule to paste into the shiki layer of `src/css/main.css`
7. Languages Shiki lacks use TextMate grammars committed in `scripts/grammars/` (no network fetch at build time): `ebnf.json` is vendored from Alhadis/language-grammars (ISC, `ebnf.LICENSE.txt`); custom `ast-tree`/`tokens`/`llm-prompt`; `haproxy.json` is our own, classifying words by position: section, directive, sub-directive, name, value). `.cfg` snippets highlight as HAProxy config

### Diagrams for Blog Posts

Diagrams are static SVGs committed under `/www/img/blog/<post>/`, each generated by a small Python script in `scripts/diagrams/` (no dependencies; palette in `docs/STYLE_GUIDE.md` → "Static SVG Diagrams"). Run the script after editing it and commit the SVG; nothing renders diagrams at build time, so the builder needs no headless browser. Embed with the figure pattern from the style guide.

### Image Modal System

- The lightbox is a native `<dialog class="image-modal-popup">` (`server/templates/fragments/image_modal.html`, added to a page with `{% include "fragments/image_modal.html" %}`) opened with `showModal()`: Esc, focus trap, inert background and focus restore come from the browser; CSS does the scroll lock (`html:has(dialog[open])`) and the open/close animation (`@starting-style` + `allow-discrete`)
- Images with `image-modal-content` class become clickable for modal display
- Modal displays `img.src` (the full-size image) by default
- Optional `data-modal-src` attribute can specify a different image for the modal
- Preloading on hover improves modal performance
- No additional classes needed - `img.src` is already the full-resolution image

### Icon System

There are **two** ways an icon reaches a page:

**1. Sprite-based (`c.icon()`)** — the default for UI/brand glyphs:

- One sprite everywhere (dev and Docker): `python3 scripts/generate_sprite.py` (svgo optimises each icon, then the script assembles them; needs `npm ci`) → `www/generated/sprite.svg`, built from just the icons the site uses: one `<symbol id="<name>">` per icon, sorted, deterministic
- The SVGs are committed in `icons/` (Bootstrap Icons, Academicons, gilbarbara/logos and custom ones; sources and licenses in `icons/README.md`). To add an icon, put `<name>.svg` there; a rendered name with no SVG fails the script, and an icon missing from the sprite stops the server at startup
- Access via `{{ c.icon("name") }}` in templates (`icon("name")` in Rust, `render::icon`) → emits `<svg class="bi"><use xlink:href="/generated/sprite.svg?v=<md5>#$name">`
- `generate_sprite.py` takes the icon list from `site --manifest`: every icon rendering touches (template `c.icon()` calls, tag badges in `render.rs`, research link icons; a link with an `image` shows that instead, so its `icon` is never rendered). Grepping the templates alone will not give the full set.
- `generate_sprite.py` drops every inline `style="…"` attribute and fails on a `<style>`/`<script>` element (the sprite is served with `style-src 'self'`, which blocks inline styles). Icon colors must therefore come from `fill`/`stroke` attributes, not `style`. svgo drops a default black fill, so a plain black logo (rust, usenix) takes the text colour (`.bi { fill: currentColor }`), dark mode included; a logo that must stay black needs a non-default spelling such as `#010101`.
- Ids inside an icon (gradients, clip paths) become `<icon>-<id>` in the sprite and their `url(#…)`/`href="#…"` references follow, so icons can't collide; unreferenced ids are dropped, and a dangling reference or a collision fails the script. Path data is shortened by svgo (`scripts/svgo.config.mjs`, `preset-default`), with no visible change.

**2. Image-based (`<img class="icon-size">`)** — for research/press link logos:

- Research/press link entries (`data/research.toml`, `data/press.toml`) render via `server/templates/entries/{research,press}.html`.
- Each link may provide **either** `icon = "<sprite-name>"` **or** `image = "<path>"`. **`image` takes precedence** — when present, the link renders as `<img class="icon-size">` and the sprite is never consulted (the `icon` key becomes dead data). Example: the PLOS research link uses a PNG `image` and has no `icon`. `site --manifest` (and so the sprite) leaves out the `icon` of a link with an `image`.

**Safari caveat — gradients/clip-paths in sprite icons (important when adding colorful logos):** WebKit/Safari does **not** resolve internal `url(#…)` references (gradients, clipPaths, masks, filters) when a symbol is instantiated through an **external** `<use xlink:href="sprite.svg#id">`. Solid `fill` values clone fine; `url(#…)` references silently fail — and the failed shape paints **transparent, not black** (e.g. Instagram rendered with no color, Reddit lost its gradient face). Chrome/Firefox resolve these fine, so the breakage only shows in Safari. Monochrome `currentColor` icons are unaffected.

**The fix this repo uses — "layered" icons with a baked solid fallback.** Because the failed shape paints transparent, you put a **solid-fill copy of each shape underneath the gradient-filled shape** in the same SVG:

- Chrome/Firefox paint the gradient on top → real logo.
- Safari paints the gradient as nothing → the solid base shows through → flat fallback logo.

One icon, no JS, no UA sniffing, no per-page payload — stays in the external sprite. Costs ~2× markup for that symbol. The affected logos (`reddit-icon`, `instagram-icon`, `lm-studio-icon`, `python`) live as layered versions in `icons/`; `c` was a no-op clipPath (clipped to the full canvas) and just had the clip removed. **When adding any new gradient/clip logo to the sprite, give it a layered fallback the same way** (solid base layer, then gradient layer, then any always-solid glyph like white camera/text on top). Verify in real Safari — a few older/mobile WebKit builds render the failed gradient as a black box instead of transparent, in which case fall back to a fully-flat (solid-fill) icon.

### CSS Architecture

**Source:** `/src/css/main.css` - Single vanilla CSS file using modern features

**Bootstrap is NOT used.** The CSS uses Bootstrap-compatible class naming conventions so the markup reads familiarly, but Bootstrap is not a dependency and is never loaded. Only a curated subset of Bootstrap-compatible classes are actually defined:

- Layout: `container`, `container-lg`, `row`, `col-*`, `col-md-*`, `col-lg-*`
- Spacing: `mt-5`, `mb-4`, `ms-4`, `me-2`, `p-3`, `pt-2`, `pb-2`, `pb-3`, `ps-2`, `ps-3`, `py-2`, `mx-auto`
- Typography: `fw-bold`, `fw-bolder`, `fs-4`, `fs-5`, `fs-6`, `lead`, `text-muted`
- Display/flex: `d-flex`, `rounded`, `rounded-3`, `shadow-sm`, `bg-primary`, `badge`
- Navbar and button classes (custom implementations)

**Notably absent** — these Bootstrap classes are NOT defined and do nothing: `table`, `table-sm`, `table-responsive`, `caption-top`, `d-none`, `d-block`, most `text-*` color utilities, most spacing variants. Tables are styled via element selectors (`table`, `thead`, `th`, `td`), not Bootstrap classes.

**Modern CSS Features Used:**

- `@layer` for cascade/specificity control (reset, base, layout, components, site, shiki, utilities)
- OKLCH color model for perceptually uniform colors
- Native CSS nesting (no preprocessor needed)
- `:has()` selector for parent-based styling
- `clamp()` for fluid sizing
- CSS custom properties for theming

**Build Pipeline:**

- Development: `cp src/css/main.css www/generated/bundle.css` (simple copy)
- Production: `lightningcss --minify --bundle` for minification with native feature support

**Colour scheme (light/dark):** `:root` sets `color-scheme: light dark` and every surface/text token is `light-dark(<light>, <dark>)`, so the page follows the OS. The navbar toggle pins a choice with `[data-theme="light"|"dark"]` on `<html>`. **Use tokens for any new colour on a page surface** (not literals), or it won't adapt; translucent tints and colours on always-dark (code, lightbox) or always-green (navbar) surfaces are fine as literals. Chart JS sets them as style properties (`style: { fill: 'var(--…)' }` in `chart-kit.js`'s `el()`), since SVG presentation attributes can't hold `var()`.

**Accessibility conventions:** focus uses one shared `:focus-visible` outline (`--focus-ring-*` tokens; override only `--focus-ring-color` on dark/green surfaces). Motion is cut for `prefers-reduced-motion: reduce` by a global rule in the reset layer. Mask-painted icons need a `forced-colors` rule (system colour), see the site layer.

**Color System (OKLCH):**

| Purpose         | OKLCH                                              |
| --------------- | -------------------------------------------------- |
| Primary (green) | `oklch(60% 0.17 155)` (both schemes)               |
| Body text       | `oklch(35% 0.04 75)` / dark `oklch(82% 0.025 85)`  |
| Page background | `oklch(97% 0.025 90)` / dark `oklch(17% 0.012 70)` |
| Links (rust)    | `oklch(48% 0.14 50)` / dark `oklch(74% 0.12 55)`   |
| Code background | `oklch(18% 0.02 60)`                               |

**Layer Order (specificity):**

1. `reset` - Box model, normalize
2. `base` - Typography, links, lists
3. `layout` - Container, grid, columns
4. `components` - Navbar, cards, buttons
5. `site` - Site-specific styles
6. `shiki` - Code highlighting
7. `utilities` - Spacing, display (wins without !important)

### JavaScript Architecture

- `/src/js/main.js` - Entry point that imports all modules
- `/src/js/collapse.js` - Mobile navbar toggle: flips `.show` + `aria-expanded`; CSS animates the height with `grid-template-rows: 0fr → 1fr` (works in every browser, unlike `interpolate-size`)
- `/src/js/theme_toggle.js` - Sun/moon colour-scheme toggle: follows the OS until clicked, then remembers the choice in `localStorage` (choosing the OS's own scheme clears it); an inline nonce'd script in `server/templates/layout/top.html` applies it before first paint
- `/src/js/zoom_detection.js`, `image_modal.js`, `code_copy.js` - Feature modules
- Bundled with esbuild into `www/generated/bundle.js`
- `npm run watch` rebuilds bundles on any source file change
- `/src/js/cissp-charts.js` - the small-brains-big-test charts, its own bundle (`www/generated/cissp-charts.js`, loaded by that post's `extra_js`), built by `npm run build:prod` or, alone, `npm run build:charts` / `build:charts:dev`; `npm run watch` and `build:dev` do not rebuild it. Plain DOM code on `/src/js/chart-kit.js` (an element helper, scales, an axis, colour ramps; no d3 or any other library). The kit does only what these charts need: its header lists the limits to check, and extend, before a new chart relies on them
- No npm package ships to production: both bundles are this repo's own code, and npm supplies only build and test tools

## Important Implementation Details

### Syntax Highlighting Configuration

**How It Works:**
Uses Shiki v4 with the official `transformerStyleToClass` (`@shikijs/transformers`). Instead of
an inline style on every token (`style="color:#4D9375"`), each distinct token style gets a class
named by its hash (`class="sgrb92d"`). The output carries no `style=` at all: the page CSP has no
`'unsafe-inline'` for styles, so an inline style would be dropped by the browser.

**Pipeline:**

1. Shiki parses code and assigns TextMate scopes to tokens (e.g., `keyword.control`)
2. The vitesse-dark theme maps scopes to styles (e.g., `keyword.control` → `color:#4D9375`; markdown headings and bold add `font-weight:bold`)
3. `transformerStyleToClass` (one instance for the whole run) replaces each token's style with its class; the script's own `pre` hook adds `shiki-pre` and drops the theme's background style; `transformerRenderLineNumber` adds the `.ln` line numbers
4. The class rules are committed in the shiki layer of `src/css/main.css` (bundled into bundle.css). At the end of a run the script compares `getCSS()` against main.css: a class the snippets use that main.css doesn't define, or any style left inline, fails the run (exit 1) and prints the rule to paste. Rules no snippet uses any more get a warning

**Key Files:**

- `scripts/generate_shiki_highlights.mjs` - ESM script that runs Shiki with transformers
- `src/css/main.css` (shiki layer) - token classes + container/line-number/copy-button styles

**Styling Details:**

- Dark papyrus background (#2a2520) on all code blocks
- Base text color (#dbd7caee) inherited by line numbers
- Line numbers at 50% opacity for subtle appearance
- Base64 encoding for copy functionality to preserve formatting

**Changing the theme:** set `THEME` in `generate_shiki_highlights.mjs`, run it, and replace the token rules in main.css's shiki layer with the ones it prints.

### Docker Optimization

- **Compression:** the builder writes Brotli 11 (`.br`) copies of static text files (css/js/svg/xml/txt/ico/webmanifest over 1 KB); the Rust server serves the `.br` copy when the client accepts br (`static_file()` in `server/src/main.rs`; from memory in production, `src/memfs.rs`, tower-http `ServeDir` with `precompressed_br()` in dev; `Vary: Accept-Encoding` on every static file). No `.gz` copies: Cloudflare always asks the origin for br, and anything else gets the plain file, which HAProxy gzips. The server never compresses on the fly: HAProxy gzips dynamic responses (HTML, feed). Cloudflare caches and passes the `.br` through; its own compression is faster but larger. Any step that writes into `www/` must come before the compression step in the Dockerfile.
- **Three stages:** `rust:alpine` first (static musl binary with `data/*.toml` and the templates compiled in, jemalloc as its allocator since musl's is slow under concurrency, `cargo build --release --locked`, one plain build with no separate dependency layer), then the `node:alpine` builder (chart data, sprite, shiki, images, bundles; the scripts ask the binary what to build via `site --manifest`; `.git` is copied last, for the sitemap and `version.txt`, so a new commit doesn't rerun image generation; then the Brotli copies), then `FROM scratch` with only `/site` and the served files at `/var/www/html`
- No shell, no package manager, no init: the binary handles SIGTERM itself, draining first (`/health` answers 503 for 5 s while pages still serve, so HAProxy fails over; then a 5 s bounded shutdown; `deploy.sh` runs containers with `--stop-timeout 20`). `HEALTHCHECK` runs `/site --healthcheck`
- Runs as non-root user (`USER 65534`, nobody; numeric because scratch has no `/etc/passwd`)
- Final image is ~60 MB (the PHP image was ~123 MB)
- `.dockerignore` excludes `www/generated` and the sitemap: the image builds them fresh, so a local build matches CI instead of shipping stale local files

### Security Patterns

- Templates don't auto-escape (`escape = "none"`); escape values explicitly with `c.h(...)` (`html::h`)
- Security headers (HSTS, `X-Frame-Options`, `X-Content-Type-Options`, `Referrer-Policy`, `Permissions-Policy`) and the CSP are set in `server/src/main.rs`. Pages get a CSP with a fresh per-request nonce (`c.nonce` in templates) and `style-src 'self'` with no `'unsafe-inline'`: no `style="..."` attribute or `<style>` element in any page (use a class in `src/css/main.css`; script may still set `element.style.x`, which the CSP allows, but not `setAttribute('style', ...)` or an `innerHTML` string containing `style=`). The unit test `pages_have_no_inline_styles` and the e2e `csp-violations` spec check it. Static files get a stricter fixed CSP
- Caching: a static file is `public, max-age=31536000, immutable` only at a versioned URL the pages emit (`c.vurl`, the asset tags, icons, every `src`/`srcset` URL of a responsive image, og:image), as recorded when the startup check renders every page; nothing is hashed per request. Other static URLs (unversioned, a stale `?v=`, path aliases like `//x`) get `no-cache` (revalidated with Last-Modified). Pages and the feed are `no-cache, no-store, must-revalidate`
- Routing (`handle()` in `main.rs`): `/health`; GET/HEAD only (405 otherwise; OPTIONS also on `/health` for HAProxy); `/x.php`, `/x.html`, `/index` 301 to the clean URL only when `/x` is a page (so nothing redirects off-site); pages and `/feed`; then static files. In production the in-memory files (`src/memfs.rs`) are a whitelist: a path must be one of them exactly, or it gets the 404 page without touching the disk (scanners' guesses, and aliases like `//x` or `%2e`, as for pages); every listed file is answered from memory: each response is captured from `ServeDir` at startup, and requests follow ServeDir's rules (encoding choice, conditional GETs, one byte range; a unit test compares them case by case), except where ServeDir departs from RFC 9110 (If-Range is honoured; a HEAD, a unit other than bytes and several satisfiable ranges get the whole file; a suffix longer than the file is all of it; on an empty file a Range naming a position is a 416 and a non-zero suffix gets the whole empty file; range units are case-insensitive, and leading zeros and an end or suffix past 64 bits parse; in a list of ranges the ones past the end are dropped, then one left is served, several get the whole file and none is a 416; a malformed header is a 416, one the parser turns away for its size (a number over 30 characters, 16 empty or malformed members, over 100 ranges, repeated overlaps) is ignored, as the RFC always allows (our range parser is `http-range-header` 1.x, RFC 9110; tower-http still uses 0.4); an entity-tag list over several header lines is one list). After startup production never calls `ServeDir`. In dev mode every file comes from disk through `ServeDir` (path-safe, Range, conditional GETs), with dotfiles (checked on the percent-decoded path) refused; anything missing and any file error ServeDir reports get the 404 page
- At startup the server loads the files into memory, then renders every page and the feed against them (the check; production then renders them once more to keep, `src/prerender.rs`) and exits if a snippet include, versioned asset or og:image is missing, an icon isn't in the sprite, or a page panics, so a broken image fails the deploy's health gate (not in dev mode). Each request is logged to stderr (`docker logs`, via `src/log.rs`), except health probes

### Deployment Model (CI/CD)

**Continuous deploy from `main`** — no manual promote/`:prod` gate. Full runbook: [`deploy/README.md`](deploy/README.md).

- **CI** (`.github/workflows/ci.yml`): on every push/PR, runs `cargo fmt --check`, `cargo clippy --locked --all-targets -- -D warnings` and `cargo test --locked` in `server/` (with the Rust version the Dockerfile's `rust:` tag names), then builds the image (which validates the data, image generation, the sprite and shiki, and the container's startup check) and runs the **full multi-browser E2E suite** (chromium + mobile/tablet viewports, firefox, webkit — same suite as `npm run test:docker`) against the running container, with the W3C Nu validator started as a sidecar container for the HTML-validation specs. This works because the suite tests the final container, not local build output: `css-validation` fetches stylesheets over HTTP from the container rather than reading `www/generated/` off disk. CI fetches **Git LFS** content (`lfs: true`) since images + `data/cissp_results.json` are LFS-tracked; without it the build fails parsing the cissp pointer.
- On push to `main` (or a `v*` tag), CI publishes to GHCR **the image the E2E suite tested** (built once, never rebuilt): the checks job pushes it as `:sha-<commit>`, then `publish` re-tags that digest as `:latest` (what the host deploys) or `:v5` for a `v*` git tag (plain release number, no semver). A `concurrency` group cancels an older run on the same ref, so two quick merges can't leave `:latest` on the older commit.
- Base images are pinned (`rust:1.xx-alpine`, `node:NN-alpine`, the `uv` image); a monthly scheduled run (and the manual "rebuild fresh" dispatch) rebuilds without cache to pick up patched images within those tags and current apk packages. The runtime is `FROM scratch`, so a fix in a Rust crate needs a `Cargo.lock` update instead: Dependabot opens monthly grouped PRs for crates, npm, uv, the Docker base image tags and Actions, and `.github/workflows/audit.yml` runs `cargo audit` daily (and on lockfile changes), separate from CI so an advisory never blocks a deploy. A known vulnerability is fixed without anyone stepping in: Dependabot opens a security update (alerts and security updates are on in the repository's settings), and `.github/workflows/security-automerge.yml` squash-merges it once CI has passed on that commit, then starts CI on `main` to publish (a merge made with the workflow token starts no push workflow). Only security updates to what ships (the crates; no npm package ships): updates to build and test tooling, and the grouped monthly version updates, stay open for review. Alerts for npm and Python packages (build and test tooling, none of it ships) are dismissed by two Dependabot rules in the repository's settings (`ecosystem:npm`, `ecosystem:pip`; web UI only, no API), so they raise no notification or security update. Note GitHub disables scheduled workflows after 60 days without repository activity; re-enable them in the Actions tab if the site goes quiet. The "Report runtime versions" step prints `site --build-info`.
- **Host** (Synology NAS, behind pfSense/HAProxy + Cloudflare) runs `deploy/poll-deploy.sh` on a root cron every 5 min: pulls `:latest`, and on a digest change runs `deploy/deploy.sh` — a rolling **two-container** update (backup→primary, each gated on health **and** the version baked into the image) so HAProxy keeps the site up.
- `/health` returns `healthy <git-describe>` (HAProxy's check, the deploy scripts, the container HEALTHCHECK). The version is read at startup from `generated/version.txt`, written by the Dockerfile. `deploy.sh` reads an image's version with `docker run --rm IMAGE --version`. If either container fails its gate, `deploy.sh` puts it back on the previous image so both keep serving; the poller retries (and mails) every run until a fix ships. `poll-deploy.sh` holds a lock so overlapping cron runs can't deploy at once. HAProxy's OPTIONS http-check keys off the 200 status, not the body.
- **Rollback**: host-side pin (`sudo IMAGE=…:sha-<commit> sh deploy.sh`) as an immediate stopgap, then `git revert` + push for the durable fix (the poller watches `:latest`, so a pin alone gets re-pulled).
- Deploy scripts have **no config file / no secrets**; defaults (image, container names, ports 8090/8096) are hardcoded and env-var-overridable. On DSM the Docker socket is root-only, so scripts run with `sudo` / the cron task runs as `root`.

## Manual Docker Comparison (Optional)

For manual verification, start a container and compare against production:

```bash
# Start container manually
docker build -t johnhringiv.com:latest .
docker run -d -p 8082:8080 --name test johnhringiv.com:latest

# Use Chrome DevTools MCP for visual verification
# Navigate to http://localhost:8082 and take a snapshot

# Or compare with curl
curl -s http://localhost:8082/ | grep 'canonical'
curl -s https://johnhringiv.com/ | grep 'canonical'

# Cleanup
docker stop test && docker rm test
```

**File size notes:**

- Browser DevTools shows **compressed** (gzip) sizes from production
- Local `curl | wc -c` or `ls -la` shows **uncompressed** sizes
- Gzip typically reduces CSS/JS by 70-80%

## Style Guide Compliance

The site has a comprehensive style guide at `docs/STYLE_GUIDE.md`. When creating or modifying content:

1. **Always reference the style guide** for:
   - Heading patterns (H1-H4 with appropriate classes and anchor links)
   - Color palette (green accents, warm brown text, parchment backgrounds)
   - Layout patterns (two-column splits, containers, spacing)
   - Code block styling (dark papyrus background, copy buttons)
   - List and callout patterns

2. **Before completing content changes**, verify against the style guide:
   - Headings use correct classes (`fw-bolder mb-4 mt-5` for H2, etc.)
   - Major headings have self-referential anchor links
   - Lead paragraphs use `class="lead"`
   - Definition callouts use `lead shadow-sm py-2 ps-2 rounded-3`
   - Images in columns use `image-modal-content` for modal support

3. **Common patterns to check**:

   ```html
   <!-- H2 with anchor link -->
   <h2 id="section-id" class="fw-bolder mb-4 mt-5">
       <a href="#section-id" class="text-reset text-decoration-none">Heading</a>
   </h2>

   <!-- Definition callout -->
   <p class="lead shadow-sm py-2 ps-2 rounded-3">
       <b class="fs-5">Term:</b> Definition text.
   </p>
   ```

## Proactive Reminders for User

When working with page templates, remind the user if they're missing:

1. **Page metadata** - Required for proper SEO and Open Graph tags
   - Blog posts: a `[[post]]` entry in `data/blog_posts.toml`; other pages: a `PageInfo::website(...)` arm in `page_info()` in `server/src/pages.rs`
   - Ensure it includes title, description at minimum
   - Suggest adding og_image for better social media sharing

2. **Open Graph images** - Especially important for:
   - Blog posts (should have custom preview images)
   - Main pages (homepage, research, etc.)
   - Any page likely to be shared on social media

3. **Canonical URLs** - Critical for SEO
   - Should be present on every page
   - Must match the production URL structure

4. **Style guide compliance** - When adding or modifying content:
   - Verify headings follow the documented patterns
   - Check that layouts use consistent column splits
   - Ensure code blocks and callouts match established styles

Example reminder: "This page has no metadata entry (TOML post or `page_info()` arm), which is needed for SEO. Also consider adding an og_image for better social media previews."

Example style reminder: "This H2 is missing the anchor link pattern from the style guide. Should be `<h2 id='...' class='fw-bolder mb-4 mt-5'><a href='#...' class='text-reset text-decoration-none'>...</a></h2>`"
