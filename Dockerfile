# Stage 1: Build static assets (Node + Python; no PHP)
FROM node:alpine AS builder

WORKDIR /app

COPY package.json package-lock.json ./
RUN npm ci --omit=dev
# Image pipeline: libvips (vips-heif plus the libheif-aom encoder plugin provide AVIF
# output) through the pyvips binding; Inkscape renders SVG Open Graph images to PNG.
# git: sitemap lastmod, the version string, and the icon-set clones in generate_sprite.sh.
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
COPY custom_icons /app/custom_icons/
COPY code_snippets /app/code_snippets/
COPY data/ /app/data/

# Site database from data/*.toml (+ CISSP JSON). Also validates blog slugs, dates and
# OG images, failing the build on a problem. The sprite's used-icons list, the sitemap
# and the image list all read this database.
RUN python3 scripts/build_db.py
RUN sh scripts/generate_sprite.sh prod && python3 scripts/sitemap.py
RUN node scripts/generate_shiki_highlights.mjs

# Pre-generate all responsive image sizes and OG images (includes SVG → PNG conversion)
RUN python3 scripts/generate_images_build.py

# Build CSS and JS bundles (minified)
RUN npm run build:prod

# Pre-compress static text files to Brotli 11 next to the originals. nginx serves them with
# brotli_static, and Cloudflare (which always asks the origin for br) caches and passes them
# through: its own on-the-fly compression is faster but larger. No .gz copies: a client
# without br gets the plain file, which HAProxy gzips. HTML and the feed are dynamic, so
# HAProxy compresses those. Keep this after every step that writes into www/.
RUN find www -type f \( -name '*.css' -o -name '*.js' -o -name '*.svg' -o -name '*.xml' \
        -o -name '*.txt' -o -name '*.ico' -o -name '*.webmanifest' \) -size +1k \
        -exec brotli -q 11 -k -f {} +

# Version string baked into /nginx-health. `--tags --always` only reads history
# (no working-tree check — this stage is a partial checkout), so no --dirty.
RUN git describe --tags --always > www/generated/version.txt

FROM alpine:latest

WORKDIR /var/www/html

# Runtime serves the site with PHP 8.5. OPcache is built into the php85 base package
# (no separate php85-opcache); config/php.ini only tunes it.
RUN apk upgrade --no-cache && apk --no-cache add php85 php85-fpm php85-sqlite3 nginx nginx-mod-http-brotli tini

# Configure nginx
COPY config/nginx.conf /etc/nginx/nginx.conf

# Bake the build version into /nginx-health while still root (the container runs
# as nobody and can't edit nginx.conf at startup). $(cat) strips the trailing
# newline; git describe output has no characters that would break the sed.
COPY --from=builder /app/www/generated/version.txt /tmp/version.txt
RUN sed -i "s|__APP_VERSION__|$(cat /tmp/version.txt)|" /etc/nginx/nginx.conf && rm /tmp/version.txt

# Configure PHP-FPM
COPY config/fpm-pool.conf /etc/php85/php-fpm.d/www.conf
COPY config/php.ini /etc/php85/conf.d/custom.ini

COPY config/start.sh /usr/local/bin/start.sh
RUN chmod +x /usr/local/bin/start.sh

# Make sure files/folders needed by the processes are accessable when they run under the nobody user
RUN chown -R nobody:nobody /var/www/html /run /var/lib/nginx /var/log/nginx

# Switch to use a non-root user from here on
USER nobody

# Add application
COPY --from=builder --chown=nobody app/www /var/www/html/


# Expose the port nginx is reachable on
EXPOSE 8080

# Use tini for proper signal handling
ENTRYPOINT ["/sbin/tini", "--"]
CMD ["/usr/local/bin/start.sh"]

HEALTHCHECK --interval=30s --timeout=10s --start-period=10s CMD pidof php-fpm85 && pidof nginx
