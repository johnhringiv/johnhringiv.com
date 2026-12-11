#!/bin/sh
# Rolling deploy for johnhringiv.com's two-container HAProxy setup (no compose).
#
# Deploys the newest main build (:latest, published by CI on every push).
# No config file: the site has no secrets and there is exactly one production
# host, so the values below are hardcoded as defaults. Every one is overridable
# by an env var for one-offs — e.g. roll back with
#   IMAGE=ghcr.io/johnhringiv/johnhringiv.com:sha-abc123 sh deploy.sh
#
# The host runs a primary and a backup app container behind HAProxy (pfSense);
# HAProxy serves the primary and fails over to the backup when the primary's
# /health check stops answering. This script recreates them ONE AT A
# TIME — backup first, then primary — health-gating each before touching the
# next, so at least one instance is always serving. That is the zero-downtime
# story: while one container restarts on the new image, HAProxy keeps serving
# from the other.
#
# Usage:
#   sh deploy.sh                 # pull IMAGE and roll both containers
#   sh deploy.sh <image-tarball> # load a saved image instead of pulling (offline)
#
# Idempotent: re-running recreates both containers on the current image.
set -e

IMAGE_TAR="${1:-}"

IMAGE="${IMAGE:-ghcr.io/johnhringiv/johnhringiv.com:latest}"
CONTAINER_PRIMARY="${CONTAINER_PRIMARY:-johnhringiv-primary}"
CONTAINER_BACKUP="${CONTAINER_BACKUP:-johnhringiv-backup}"
PORT_PRIMARY="${PORT_PRIMARY:-8080}"   # HAProxy primary backend
PORT_BACKUP="${PORT_BACKUP:-8086}"     # HAProxy backup backend
# Must match HAProxy's check: a container healthy here but not to HAProxy would be a
# silent outage. (PHP-era images answer only /nginx-health; rolling back to one means
# switching HAProxy's check back too, then HEALTH_PATH=/nginx-health; see README.)
HEALTH_PATH="${HEALTH_PATH:-/health}"
PUBLIC_URL="${PUBLIC_URL:-https://johnhringiv.com}"

if [ -n "$IMAGE_TAR" ]; then
    docker load -i "$IMAGE_TAR"
else
    docker pull "$IMAGE" || echo "pull failed; will use local image $IMAGE if present"
fi

# Version baked into this image (git describe, also in /health). We read
# it straight from the image so each container can be checked against the build
# we intend to ship — not just "is it up". Empty for pre-version images, in
# which case the gate below degrades to a plain health check.
# The Rust image is FROM scratch (no cat), so its binary prints the version; older
# (PHP) images are read with cat, which keeps a rollback to them gated too.
EXPECTED_VERSION=$( { docker run --rm "$IMAGE" --version 2>/dev/null \
    || docker run --rm --entrypoint cat "$IMAGE" /var/www/html/generated/version.txt 2>/dev/null; } \
    | tr -d '[:space:]' || true)
echo "$(date -u +%FT%TZ) deploying version ${EXPECTED_VERSION:-unknown}"

# Recreate one container and wait until /health reports healthy AND is
# serving EXPECTED_VERSION. Returns non-zero (and, under set -e, aborts the
# whole deploy) if it never does — so a broken or wrong-version image can't
# take down both instances. /health returns "healthy <version>".
deploy_one() {
    name="$1"
    port="$2"
    image="$3"
    expected="$4"                  # empty: plain health check
    health="${5:-$HEALTH_PATH}"    # paths to try, space-separated
    echo "$(date -u +%FT%TZ) recreating $name on :$port"
    # Graceful stop first (SIGTERM -> the server shuts down cleanly -> exit 0) so
    # Synology's Container Manager doesn't report a "stopped unexpectedly" (which
    # a SIGKILL from `rm -f` on a running container triggers). rm -f then just
    # removes the already-stopped container.
    docker stop "$name" >/dev/null 2>&1 || true
    docker rm -f "$name" >/dev/null 2>&1 || true
    docker run -d --name "$name" --restart unless-stopped \
        -p "$port:8080" "$image" >/dev/null
    i=0
    while [ $i -lt 24 ]; do  # up to ~2 min
        body=""
        for path in $health; do
            body=$(curl -sf -m 5 "http://localhost:$port$path" 2>/dev/null) && break
        done
        if [ -n "$body" ]; then
            reported=$(printf '%s' "$body" | awk '{print $2}')
            if [ -n "$expected" ] && [ "$reported" != "$expected" ]; then
                echo "$(date -u +%FT%TZ) FAILED: $name serving '$reported', expected '$expected'"
                return 1
            fi
            echo "$(date -u +%FT%TZ) $name healthy (version ${reported:-unknown})"
            return 0
        fi
        # A container that exits or restart-loops (e.g. its startup check failed) won't
        # recover: fail now, with its log, instead of waiting out the 2 minutes.
        state=$(docker inspect "$name" --format '{{.RestartCount}} {{.State.Status}}' 2>/dev/null || echo "0 missing")
        if [ "${state%% *}" != 0 ] || [ "${state#* }" = exited ] || [ "${state#* }" = dead ]; then
            echo "$(date -u +%FT%TZ) FAILED: $name is not staying up ($state); its log:"
            docker logs --tail 20 "$name" 2>&1 | sed 's/^/    /'
            return 1
        fi
        i=$((i + 1))
        sleep 5
    done
    echo "$(date -u +%FT%TZ) FAILED: $name did not become healthy on :$port"
    return 1
}

# The image the primary runs now: where a failed backup goes back to.
PREVIOUS_IMAGE=$(docker inspect "$CONTAINER_PRIMARY" --format '{{.Image}}' 2>/dev/null || true)

# Backup first so the primary keeps serving the old image throughout. If the
# backup never comes up healthy on the new version, the deploy stops BEFORE the
# primary is touched: the site stays up on the old primary, and the backup is put
# back on the primary's image so failover keeps working until a fix ships.
if ! deploy_one "$CONTAINER_BACKUP" "$PORT_BACKUP" "$IMAGE" "$EXPECTED_VERSION"; then
    if [ -n "$PREVIOUS_IMAGE" ]; then
        echo "$(date -u +%FT%TZ) restoring $CONTAINER_BACKUP to the primary's image ($PREVIOUS_IMAGE)"
        # The previous image may be PHP-era, which answers only /nginx-health.
        deploy_one "$CONTAINER_BACKUP" "$PORT_BACKUP" "$PREVIOUS_IMAGE" "" "$HEALTH_PATH /nginx-health" || true
    fi
    exit 1
fi
# Now the primary. HAProxy fails over to the (updated, healthy) backup while
# the primary is down, then returns to the primary once it's healthy again.
deploy_one "$CONTAINER_PRIMARY" "$PORT_PRIMARY" "$IMAGE" "$EXPECTED_VERSION"

docker image prune -f >/dev/null 2>&1 || true

docker ps --filter "name=$CONTAINER_PRIMARY" --filter "name=$CONTAINER_BACKUP" \
    --format '{{.Names}}: {{.Status}}'
echo "$(date -u +%FT%TZ) deployed $IMAGE"
[ -n "$PUBLIC_URL" ] && echo "verify: curl $PUBLIC_URL$HEALTH_PATH"
exit 0
