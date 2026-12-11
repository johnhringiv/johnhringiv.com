# Build and Test Scripts

This directory contains scripts for building, testing, and deploying the johnhringiv.com website.

## Docker Testing

### test-simple.sh

**Purpose:** Simple Docker build and test runner with HTML validation.

**Usage:**

```bash
npm run test:docker
# or: ./scripts/test-simple.sh
```

**What it does:**

1. Starts HTML validator (`ghcr.io/validator/validator` Docker container on port 8888; reused if already running)
2. Builds Docker image
3. Starts container on port 8082
4. Runs the Playwright E2E suite across every page — HTML validation, SEO/metadata, image generation, code highlighting, interactive features, feed + sitemap, responsive design, and CSS validation
5. Shows pass/fail
6. Cleans up (container + validator)

**Requirements:**

- Docker installed and running (also runs the HTML validator — no Java needed)
- Node.js and npm dependencies installed

**Error handling:**

- Exits immediately with error if Docker is not installed
- Exits immediately with error if validator fails to start
- Exits with test exit code if tests fail

## Content Generation

### generate_shiki_highlights.mjs

**Purpose:** Generate syntax-highlighted HTML from code snippets using Shiki v3.

**Usage:**

```bash
npm run generate:shiki
# or with specific theme:
npm run generate:shiki -- vitesse-dark
```

**Details:**

- Scans `/code_snippets/` for source code files
- Generates HTML with class-based token styling (not inline styles)
- Outputs to `/www/generated/highlighted-shiki/`
- Supports line numbers and copy buttons
- Theme colors defined in CSS (bundle.css)

### generate_images_build.py

**Purpose:** Generate responsive image variants (AVIF) and optimize images for serving.

**Usage:**

```bash
python3 scripts/generate_images_build.py
```

**Details:**

- Converts SVG Open Graph images to PNG (Inkscape)
- Generates AVIF versions of images for srcsets
- Uses libvips through the [`pyvips`](https://pypi.org/project/pyvips/) binding (libvips 8.15+ with AVIF support); see `docs/CONTRIBUTING.md` for local setup
- Takes the images, width presets, OG size and cache directory from the server (`site --manifest`, see `site_manifest.py`): exactly the images its pages render, so build and runtime can't drift
- Saves strip all metadata except the ICC color profile (some sources are Adobe RGB / Display P3)
- Called automatically during Docker build
- Skips regeneration if files are up-to-date

### generate_sprite.sh

**Purpose:** Build the icon sprite from the icons the site uses.

**Usage:**

```bash
./scripts/generate_sprite.sh
```

**Details:**

- Same in local dev and the Docker build (no dev/prod split)
- Takes the SVGs from `icons/` (committed; sources and licenses in `icons/README.md`), as listed by `generate-used-icons.py`
- Strips inline `style` attributes (Firefox CSP)
- Outputs to `www/generated/sprite.svg`

### generate-used-icons.py

**Purpose:** List the icons the site uses, so the sprite includes only those.

**Usage:**

```bash
python3 scripts/generate-used-icons.py   # normally run by: ./scripts/generate_sprite.sh
```

**Details:**

- Scans `server/templates/` and `server/src/` (.html/.rs) for `icon("name")` calls (`c.icon("name")` in templates, `icon("name")` in Rust such as the tag badges)
- Takes the icon names from `site --manifest` (every icon rendering touches, including research link icons)
- Fails if a used name has no `icons/<name>.svg`, naming where it is used
- Writes `.build/used-icons.txt`, which `generate_sprite.sh` passes to svg-sprite

## Utility Scripts

### build_cissp_data.py

**Purpose:** Write `www/generated/cissp-data.js` (the small-brains-big-test chart data, `window.CISSP_*`) from `data/cissp_results.json`.

**Usage:**

```bash
python3 scripts/build_cissp_data.py   # stdlib only; fails if the results file is missing
```

### site_manifest.py

**Purpose:** Shared helper: runs `site --manifest` (the server binary from `SITE_BIN`, or `cargo run` in `server/`) and returns what the site uses: icons, responsive images with presets, OG images, pages, image size constants. The sprite, image and sitemap scripts read it instead of scanning templates.

The data itself (`data/*.toml`) is compiled into the server by `server/build.rs`, which validates it (slugs with templates, required fields, dates, `modified_time >= published_time`).

### sitemap.py

**Purpose:** Generate sitemap.xml for search engines.

**Usage:**

```bash
python3 scripts/sitemap.py   # writes www/sitemap.xml; pages from site --manifest
```

**Details:**

- Discovers every page template in `server/templates/pages/*.html` (except `404`) automatically
- lastmod: blog posts from `modified_time` in the database; index/blog/feed from the newest post; research/press from git history of their data files; other pages from git history of the page
- Priority values based on page importance

### parity/compare.py

**Purpose:** Compare two running builds response by response: before and after a refactor, a dependency bump, or a local image against what production runs. Run the known-good build as the reference and the new one as the candidate, and iterate until it reports no differences (or only the ones you expect). It proved the Rust port (#19) byte-identical to the PHP site: 317/317 responses (pages, feed, 404, redirects, assets and their Brotli copies). `--loose` ignores whitespace layout in markup (runs collapse, gaps between tags drop; `<pre>`, `<script>` and `<textarea>` stay exact), for checking template reformatting.

**Usage:**

```bash
docker run -d --rm -p 8082:8080 --name ref ghcr.io/johnhringiv/johnhringiv.com:latest   # reference
docker run -d --rm -p 8083:8080 --name cand johnhringiv.com:latest                     # candidate
python3 scripts/parity/compare.py http://localhost:8082 http://localhost:8083 --out parity-report
```

It fetches every sitemap page plus `/feed`, `/sitemap.xml`, `/robots.txt`, a 404 and `/health`, then every same-site asset those pages reference. It compares status, the security/caching headers and the body. The CSP nonce and the health version are masked; nothing else is. Unified diffs of differing bodies go to `--out`; exit status is 1 on any difference. Stdlib only. Its routing probes still include `.php` URLs on purpose: the server keeps answering them with 301 redirects to the clean URL.

## Development Workflow

### Local Development (`cargo run` on port 8080)

1. Make code changes
2. Run `npm run watch` to auto-rebuild CSS/JS
3. Run the server: `npm run serve` (rerun after template, Rust or data changes)
4. Test at `http://localhost:8080`

### Release Candidate Testing (Docker on port 8082)

1. Run `./scripts/test-release-candidate.sh` for full validation
2. Review any failures and fix issues
3. Re-run until all tests pass
4. Deploy to production

### Production Deployment

1. Ensure all tests pass with `npm run test:rc`
2. Build production image: `docker build -t johnhringiv.com:prod .`
3. Deploy to production server
4. Verify with smoke tests against production URL

## Troubleshooting

### "Error: Docker is not installed"

The test script runs the HTML validator (and the app image) via Docker.
Install Docker and ensure the daemon is running, then re-run `npm run test:docker`.

### "Error: Validator failed to start"

Check validator logs:

```bash
docker logs johnhringiv-validator
```

Common issues:

- Port 8888 already in use
- First run is slow while `ghcr.io/validator/validator` is pulled

### Manual validator start (if needed)

```bash
docker run -d --name johnhringiv-validator -p 8888:8888 ghcr.io/validator/validator
```

### Port already in use

```bash
docker ps -a
docker stop johnhringiv-test && docker rm johnhringiv-test
```

### Tests failing

```bash
# View detailed HTML report
npm run test:report

# Run in UI mode for debugging
npm run test:e2e:ui
```

## Diagrams

### diagrams/*.py

**Purpose:** Generate the static SVG diagrams used in blog posts (no dependencies beyond Python 3).

**Usage:**

```bash
python3 scripts/diagrams/ai_cyber_doom_layers.py     # www/img/blog/ai_cyber_doom/defense-layers.svg
python3 scripts/diagrams/ai_cyber_doom_lanes.py      # www/img/blog/ai_cyber_doom/crypto-lanes.svg
python3 scripts/diagrams/ai_cyber_doom_physical.py   # www/img/blog/ai_cyber_doom/physical-layers.svg
python3 scripts/diagrams/ai_cyber_doom_og.py         # www/img/blog/open_graph/ai-cyber-doom.svg (Open Graph image)
python3 scripts/diagrams/ncc_pipeline.py             # www/img/blog/ncc_not_complete/compiler-pipeline.svg
```

Each script carries the diagram palette from `docs/STYLE_GUIDE.md` ("Static SVG Diagrams") at the top. Pass an output path to write somewhere else.
