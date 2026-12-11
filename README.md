# johnhringiv.com

Personal website for John H. Ring IV — served by a small Rust web server (axum + askama), with vanilla CSS (modern features, no Bootstrap) and minimal JavaScript. Runs in a `FROM scratch` Docker container: one static binary plus the files it serves.

**🌐 Live site**: [https://johnhringiv.com](https://johnhringiv.com)

## Project Structure

```text
├── config/              # fontconfig (pins the fonts OG SVGs use)
├── code_snippets/       # Raw code examples for blog posts
├── data/                # Structured data (blog_posts.toml, research.toml, press.toml)
├── docs/                # CONTRIBUTING, STYLE_GUIDE, IMAGE_STRATEGY
├── scripts/             # Build scripts (Python, JS, shell); diagrams/ generates post SVGs
├── server/              # Rust web server
│   ├── src/             # Routing, page metadata, rendering helpers, feed
│   └── templates/       # askama templates (layout/, pages/, entries/, fragments/)
├── src/
│   ├── css/             # Vanilla CSS source (main.css with @layer, OKLCH, native nesting)
│   └── js/              # JS source files
├── www/
│   ├── img/             # Images
│   └── generated/       # All generated assets (bundles, sprite, shiki, cissp-data.js, images) — gitignored
├── tests/               # Playwright E2E suite
├── Dockerfile
├── pyproject.toml       # Build-time Python deps (uv.lock) and ruff config
└── CLAUDE.md            # Architecture + AI assistant instructions
```

## Usage

The build is completely self-contained in the Dockerfile — no Rust, Python or Node needed on the host to run it. A Rust stage compiles the server with the site data built in; the builder stage uses Node (CSS/JS bundles, Shiki) and Python via uv (chart data, images, sitemap), asking the server what to build (`site --manifest`); the runtime image is `FROM scratch` with just that binary and the static files.

```sh
docker build -t johnhringiv.com:latest .
docker run -p 8082:8080 johnhringiv.com:latest
```

Then open <http://localhost:8082>.

**Port notes:** the container serves on 8080 internally; map it to 8082 on the host to avoid clashing with the local dev server (`cargo run` on 8080). The test suite also uses 8082.

### Build for another host

In normal operation you don't build for the host by hand — CI builds and
publishes the image to GHCR and the host pulls it (see [Deployment](#deployment)).
For the offline fallback, save a tarball and copy it over:

```sh
docker build -t johnhringiv.com:latest .
docker save -o myimage johnhringiv.com:latest
```

## Testing

Build and test a release candidate before deploying:

```bash
npm run test:docker      # or ./scripts/test-simple.sh
```

It starts the W3C Nu HTML validator (Docker), builds the image, runs the Playwright suite on port 8082, and cleans up. **Requirement: Docker only — no Java.**

Coverage: HTML validation (W3C), SEO/Open Graph metadata, responsive design, code highlighting & interactive features, feed + sitemap, CSS validation, favicon/manifest assets, and JavaScript error detection. See [`tests/README.md`](tests/README.md) for details.

## Deployment

The site ships as the self-contained Docker image above. In production the container runs behind **HAProxy on pfSense**, fronted by Cloudflare — the same stack as [gotflashes.com](https://gotflashes.com). The full walk-through is the blog post [Secure, Scalable Home Web Hosting](https://johnhringiv.com/secure-scalable-home-web-hosting).

**Deployment stack:**

- **Cloudflare** — DNS and CDN (firewall restricts origin traffic to Cloudflare IPs only)
- **ACME / Let's Encrypt** — automated TLS certificates
- **HAProxy (on pfSense)** — SSL termination and reverse proxy, with domain/subdomain routing
- **Docker container** — the app (the Rust server binary, `FROM scratch`)

**Zero-downtime updates:** two instances of the container run behind HAProxy — a **primary** and a **backup**. HAProxy serves the primary and fails over to the backup when the primary's health check (`/health`) stops responding. `deploy/deploy.sh` recreates them one at a time — backup first, then primary, health-gating each — so while one restarts on the new version HAProxy keeps serving from the other and the site stays up.

**Pipeline (pull-based, continuous deploy from `main`).** The host has no inbound access, so deploys are pull-based, and there's no manual promote step — every push to `main` that passes CI goes live within one poll cycle:

1. **CI** ([`.github/workflows/ci.yml`](.github/workflows/ci.yml)) runs ruff and the Rust checks (`cargo fmt`, `clippy`, `test`), builds the image (validating the data, image generation, the sprite, shiki, and the container's startup check) and runs the full multi-browser E2E suite (the same one as `npm run test:docker`) against the container on every push/PR. On push to `main` (or a `v*` tag) it pushes that tested image as `:sha-<commit>` and re-tags it `:latest` (or `:v5` for a `v*` git tag), so what deploys is exactly what was tested; a newer run cancels an older one on the same branch. Markdown is linted separately by rumdl ([`.github/workflows/markdown.yml`](.github/workflows/markdown.yml)), since `ci.yml` skips docs-only changes.
2. The **host** runs [`deploy/poll-deploy.sh`](deploy/poll-deploy.sh) on cron: it pulls `:latest`, runs the rolling `deploy.sh` when the digest changes, self-heals after a reboot, and health-checks the edge. `/health` reports the live build (`healthy <git-describe>`).

Rollback is a host-side `sha-…` pin plus a `git revert`. Setup, rollback, and the offline-tarball fallback are documented in the **[deploy runbook](deploy/README.md)**.

## Development

See **[docs/CONTRIBUTING.md](docs/CONTRIBUTING.md)** for local environment setup (WSL/Ubuntu, Rust via rustup, uv + libvips for the Python build scripts, Node via nvm) and the build pipelines (CSS, JS, icons, Shiki, images).

## Documentation

- **[docs/CONTRIBUTING.md](docs/CONTRIBUTING.md)** — local setup and build pipelines
- **[deploy/README.md](deploy/README.md)** — deploy runbook (CI → GHCR → poll, continuous deploy from main, rollback)
- **[CLAUDE.md](CLAUDE.md)** — architecture, conventions, and design decisions (data layer, OG image pipeline, asset versioning, icon system)
- **[docs/STYLE_GUIDE.md](docs/STYLE_GUIDE.md)** — content and visual style guide
- **[docs/IMAGE_STRATEGY.md](docs/IMAGE_STRATEGY.md)** — responsive image / Open Graph strategy
- **[tests/README.md](tests/README.md)** — test suite documentation
