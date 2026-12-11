# Stage 1: Build static assets (Node + Python)
FROM node:alpine AS builder

WORKDIR /app

COPY package.json package-lock.json ./
RUN npm ci --omit=dev
# Image pipeline: libvips (vips-heif plus the libheif-aom encoder plugin provide AVIF
# output) through the pyvips binding; Inkscape renders SVG Open Graph images to PNG.
# git: sitemap lastmod and the version string.
# Fonts: the families the OG SVGs name (see config/fontconfig). CA certificates come with
# the base image (ca-certificates-bundle).
RUN apk --no-cache add git python3 brotli \
    vips vips-heif libheif-aom \
    font-jetbrains-mono ttf-liberation \
    inkscape
# Python dependencies (pyvips + cffi) from uv.lock, hash-checked, into a venv on the
# system python3; scripts below run on it via PATH.
COPY --from=ghcr.io/astral-sh/uv:0.11.26 /uv /usr/local/bin/uv
ENV UV_PROJECT_ENVIRONMENT=/opt/venv UV_PYTHON=python3 UV_PYTHON_DOWNLOADS=never UV_LINK_MODE=copy
COPY pyproject.toml uv.lock ./
RUN uv sync --frozen --no-dev --no-cache
ENV PATH=/opt/venv/bin:$PATH
# Pin the fonts the SVGs name (Georgia, Segoe UI, ...) to installed fonts so an Alpine
# update can't silently change fontconfig's fallback and the rendered OG images.
COPY config/fontconfig/99-site-fonts.conf /etc/fonts/conf.d/


COPY .git /app/.git
COPY scripts /app/scripts/

COPY www/ /app/www/
COPY src /app/src/
COPY icons /app/icons/
COPY code_snippets /app/code_snippets/
COPY data/ /app/data/
# The build scripts read the page templates (icons, images, sitemap, slug check) and
# the image constants in render.rs.
COPY server/templates /app/server/templates/
COPY server/src /app/server/src/

# Site database from data/*.toml (+ CISSP JSON). Also validates blog slugs, dates and
# OG images, failing the build on a problem. The sprite's used-icons list, the sitemap
# and the image list all read this database.
RUN python3 scripts/build_db.py
RUN sh scripts/generate_sprite.sh && python3 scripts/sitemap.py
RUN node scripts/generate_shiki_highlights.mjs

# Pre-generate all responsive image sizes and OG images (includes SVG → PNG conversion)
RUN python3 scripts/generate_images_build.py

# Build CSS and JS bundles (minified)
RUN npm run build:prod

# Pre-compress static text files to Brotli 11 next to the originals. The server sends them
# to clients that accept br, and Cloudflare (which always asks the origin for br) caches and
# passes them through: its own on-the-fly compression is faster but larger. No .gz copies:
# a client without br gets the plain file, which HAProxy gzips. HTML and the feed are
# dynamic, so HAProxy compresses those. Keep this after every step that writes into www/.
RUN find www -type f \( -name '*.css' -o -name '*.js' -o -name '*.svg' -o -name '*.xml' \
        -o -name '*.txt' -o -name '*.ico' -o -name '*.webmanifest' \) -size +1k \
        -exec brotli -q 11 -k -f {} +

# Version reported by /health and `site --version`. `--tags --always` only reads
# history (no working-tree check — this stage is a partial checkout), so no --dirty.
RUN git describe --tags --always > www/generated/version.txt

# site.db only feeds the build scripts above (the server compiles data/*.toml itself).
RUN rm www/generated/site.db

# Stage 2: the server (server/), a static musl binary
FROM rust:alpine AS server
RUN apk --no-cache add musl-dev
WORKDIR /app/server
# Dependencies first, compiled in their own layer, so a template or data edit only
# rebuilds the site crate.
COPY server/Cargo.toml server/Cargo.lock ./
RUN mkdir src && echo 'fn main() {}' > src/main.rs \
    && cargo build --release --locked && rm -rf src target/release/deps/site-* target/release/site
COPY server/ ./
COPY data/ /app/data/
RUN cargo build --release --locked --offline && cp target/release/site /site

# Stage 3: runtime. Just the binary and the files it serves: no shell, no package
# manager, nothing to patch but the binary itself.
FROM scratch
COPY --from=server /site /site
COPY --from=builder /app/www /var/www/html
ENV SITE_ROOT=/var/www/html PORT=8080
# nobody:nobody (scratch has no /etc/passwd, so numeric)
USER 65534:65534
EXPOSE 8080
HEALTHCHECK --interval=30s --timeout=10s --start-period=10s CMD ["/site", "--healthcheck"]
ENTRYPOINT ["/site"]
