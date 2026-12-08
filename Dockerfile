# Stage 1: Site database
# data/*.php are PHP arrays (several fields hold raw HTML), so build_db.php needs a PHP
# interpreter to evaluate them. It runs in this small stage on the same PHP 8.5 the
# runtime serves with, which keeps PHP out of the asset builder below. Its validation
# (blog slug <-> page file, OG image exists) needs www/ alongside data/.
FROM alpine:latest AS data

WORKDIR /app
RUN apk --no-cache add php85 php85-sqlite3

COPY scripts/build_db.php /app/scripts/
COPY data/ /app/data/
COPY www/ /app/www/
RUN php85 scripts/build_db.php

# Stage 2: Build static assets (Node + Python; no PHP)
FROM node:alpine AS builder

WORKDIR /app

COPY package.json package-lock.json ./
RUN npm ci --omit=dev
# Image pipeline: libvips through the pyvips binding (from PyPI; Alpine doesn't package
# it). vips-heif plus the libheif-aom encoder plugin provide AVIF output; Inkscape
# renders SVG Open Graph images to PNG.
RUN apk --no-cache add git bash python3 py3-pip py3-cffi \
    vips vips-heif libheif-aom \
    chromium nss freetype harfbuzz ca-certificates \
    font-jetbrains-mono ttf-liberation \
    inkscape \
    && pip install --no-cache-dir --break-system-packages pyvips==3.2.0
# Pin the fonts the SVGs name (Georgia, Segoe UI, ...) to installed fonts so an Alpine
# update can't silently change fontconfig's fallback and the rendered OG images.
COPY config/fontconfig/99-site-fonts.conf /etc/fonts/conf.d/

# Configure Puppeteer to use system Chromium
ENV PUPPETEER_SKIP_CHROMIUM_DOWNLOAD=true
ENV PUPPETEER_EXECUTABLE_PATH=/usr/bin/chromium-browser

COPY .git /app/.git
COPY scripts /app/scripts/

COPY www/ /app/www/
COPY src /app/src/
COPY custom_icons /app/custom_icons/
COPY code_snippets /app/code_snippets/
COPY data/ /app/data/

# Generate assets (the sprite's used-icons list, the sitemap and the image list all
# read the site database built in the data stage)
COPY --from=data /app/www/generated/site.db /app/www/generated/site.db
RUN bash scripts/generate_sprite.sh prod && python3 scripts/sitemap.py
RUN node scripts/generate_shiki_highlights.mjs
RUN node scripts/generate_mermaid_diagrams.js

# Pre-generate all responsive image sizes and OG images (includes SVG → PNG conversion)
RUN python3 scripts/generate_images_build.py

# Build CSS and JS bundles (minified)
RUN npm run build:prod

# Version string baked into /nginx-health. `--tags --always` only reads history
# (no working-tree check — this stage is a partial checkout), so no --dirty.
RUN git describe --tags --always > www/generated/version.txt

FROM alpine:latest

WORKDIR /var/www/html

# Runtime serves the site with PHP 8.5. OPcache is built into the php85 base package
# (no separate php85-opcache); config/php.ini only tunes it.
RUN apk upgrade --no-cache && apk --no-cache add php85 php85-fpm php85-sqlite3 nginx tini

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
