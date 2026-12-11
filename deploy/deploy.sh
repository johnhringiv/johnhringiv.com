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
CONTAINER_PRIMARY="${CONTAINER_PRIMARY:-johnhringiv-site-primary}"
CONTAINER_BACKUP="${CONTAINER_BACKUP:-johnhringiv-site-backup}"
PORT_PRIMARY="${PORT_PRIMARY:-8090}"   # HAProxy primary backend
PORT_BACKUP="${PORT_BACKUP:-8096}"     # HAProxy backup backend
# Must match HAProxy's check: a container healthy here but not to HAProxy would be a
# silent outage.
HEALTH_PATH="${HEALTH_PATH:-/health}"
PUBLIC_URL="${PUBLIC_URL:-https://johnhringiv.com}"

if [ -n "$IMAGE_TAR" ]; then
    docker load -i "$IMAGE_TAR"
else
    docker pull "$IMAGE" || echo "pull failed; will use local image $IMAGE if present"
fi

# Version baked into this image (git describe, also in /health). We read
# it straight from the image (its binary prints it; the image is FROM scratch) so each
# container can be checked against the build we intend to ship, not just "is it up".
EXPECTED_VERSION=$(docker run --rm "$IMAGE" --version 2>/dev/null | tr -d '[:space:]' || true)
if [ -z "$EXPECTED_VERSION" ]; then
    echo "$(date -u +%FT%TZ) FAILED: can't read the version from $IMAGE"
    exit 1
fi
echo "$(date -u +%FT%TZ) deploying version ${EXPECTED_VERSION:-unknown}"

# Recreate one container and wait until /health reports healthy AND is
# serving EXPECTED_VERSION. Returns non-zero if it never does (the caller then
# restores the previous image), so a broken or wrong-version image can't take
# down both instances. It runs under `||`, so set -e is off: check each step. /health returns "healthy <version>".
deploy_one() {
    name="$1"
    port="$2"
    image="$3"
    expected="$4"                  # empty: plain health check
    echo "$(date -u +%FT%TZ) recreating $name on :$port"
    # Graceful stop first (SIGTERM -> the server shuts down cleanly -> exit 0) so
    # Synology's Container Manager doesn't report a "stopped unexpectedly" (which
    # a SIGKILL from `rm -f` on a running container triggers). rm -f then just
    # removes the already-stopped container.
    docker stop "$name" >/dev/null 2>&1 || true
    docker rm -f "$name" >/dev/null 2>&1 || true
    # --stop-timeout: room for the server's drain (5 s with /health failing, so HAProxy
    # moves traffic to the other container) plus up to 5 s for in-flight requests.
    docker run -d --name "$name" --restart unless-stopped --stop-timeout 20 \
        -p "$port:8080" "$image" >/dev/null || return 1
    i=0
    while [ $i -lt 24 ]; do  # up to ~2 min
        if body=$(curl -sf -m 5 "http://localhost:$port$HEALTH_PATH" 2>/dev/null); then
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

# The image the primary runs now: what a container that fails its gate goes back to.
PREVIOUS_IMAGE=$(docker inspect "$CONTAINER_PRIMARY" --format '{{.Image}}' 2>/dev/null || true)

# Put a container that failed its gate back on the previous image, so both instances
# keep serving (and failover keeps working) until a fix ships; then fail the deploy.
restore() {
    if [ -n "$PREVIOUS_IMAGE" ]; then
        echo "$(date -u +%FT%TZ) restoring $1 to the previous image ($PREVIOUS_IMAGE)"
        deploy_one "$1" "$2" "$PREVIOUS_IMAGE" "" || true
    fi
    exit 1
}

# Backup first so the primary keeps serving the old image throughout. If the
# backup never comes up healthy on the new version, the deploy stops BEFORE the
# primary is touched.
deploy_one "$CONTAINER_BACKUP" "$PORT_BACKUP" "$IMAGE" "$EXPECTED_VERSION" \
    || restore "$CONTAINER_BACKUP" "$PORT_BACKUP"
# Now the primary. HAProxy fails over to the (updated, healthy) backup while
# the primary is down, then returns to the primary once it's healthy again.
deploy_one "$CONTAINER_PRIMARY" "$PORT_PRIMARY" "$IMAGE" "$EXPECTED_VERSION" \
    || restore "$CONTAINER_PRIMARY" "$PORT_PRIMARY"

docker image prune -f >/dev/null 2>&1 || true

docker ps --filter "name=$CONTAINER_PRIMARY" --filter "name=$CONTAINER_BACKUP" \
    --format '{{.Names}}: {{.Status}}'
echo "$(date -u +%FT%TZ) deployed $IMAGE"
[ -n "$PUBLIC_URL" ] && echo "verify: curl $PUBLIC_URL$HEALTH_PATH"
exit 0
