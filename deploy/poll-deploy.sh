#!/bin/sh
# Poll the :latest image tag and redeploy when its digest changes — and
# self-heal: an unchanged tag with a container not running (typical after a
# host reboot) also triggers a redeploy, which recreates both containers.
#
# No config file: the site has no secrets and there is one production host, so
# the values below are hardcoded as defaults, each overridable by an env var.
#
# Runs from cron on the production host (the host has no inbound access, so
# deploys are pull-based). An unchanged, healthy tag costs one manifest check
# and one edge /health probe; layers only download when CI has published a new
# :latest, i.e. after a push to main. This is continuous deploy from main.
#
#   sh poll-deploy.sh
#
# Exit codes: 0 = no-op or successful deploy; 1 = unhealthy (a deploy ran but
# the edge never came up, or the containers are running yet the edge is
# unreachable — Cloudflare/HAProxy/DNS trouble a redeploy wouldn't fix).
# Configure cron/mail to notify on non-zero exit.
set -e

DIR=$(dirname "$0")

IMAGE="${IMAGE:-ghcr.io/johnhringiv/johnhringiv.com:latest}"
CONTAINER_PRIMARY="${CONTAINER_PRIMARY:-johnhringiv-site-primary}"
CONTAINER_BACKUP="${CONTAINER_BACKUP:-johnhringiv-site-backup}"
HEALTH_PATH="${HEALTH_PATH:-/health}"
PUBLIC_URL="${PUBLIC_URL:-https://johnhringiv.com}"
LOCK_DIR="${LOCK_DIR:-$DIR/.poll-deploy.lock}"

# One run at a time: cron fires every 5 min, and a deploy can take longer. mkdir is
# atomic and needs no flock binary; the lock holds its start time, and one older than
# 30 min (left by a killed run) is stale.
if ! mkdir "$LOCK_DIR" 2>/dev/null; then
    started=$(cat "$LOCK_DIR/started" 2>/dev/null)
    # Only digits reach the arithmetic (it runs as root); anything else, or a start
    # time in the future, counts as stale.
    case "$started" in '' | *[!0-9]*) started=0 ;; esac
    age=$(( $(date +%s) - started ))
    if [ "$age" -gt 1800 ] || [ "$age" -lt 0 ]; then
        rm -rf "$LOCK_DIR" && mkdir "$LOCK_DIR"
    else
        echo "$(date -u +%FT%TZ) another poll-deploy run is in progress; skipping"
        exit 0
    fi
fi
date +%s > "$LOCK_DIR/started"
trap 'rm -rf "$LOCK_DIR"' EXIT

container_running() {
    [ "$(docker inspect "$1" --format '{{.State.Running}}' 2>/dev/null)" = "true" ]
}

# Three attempts, 5s apart — one blip shouldn't page or churn containers.
edge_healthy() {
    [ -n "$PUBLIC_URL" ] || return 0
    i=0
    while [ $i -lt 3 ]; do
        curl -sf -m 5 "$PUBLIC_URL$HEALTH_PATH" >/dev/null 2>&1 && return 0
        i=$((i + 1))
        sleep 5
    done
    return 1
}

# A failed pull (GHCR or DNS blip) still checks the running site against the local
# image, so the self-heal and the edge check below keep working.
if ! docker pull -q "$IMAGE" >/dev/null 2>&1; then
    echo "$(date -u +%FT%TZ) pull failed for $IMAGE; checking with the local image"
fi
# Before CI's first publish there is no image at all; that is not an error.
if ! latest=$(docker image inspect "$IMAGE" --format '{{.Id}}' 2>/dev/null); then
    echo "$(date -u +%FT%TZ) no local $IMAGE (tag not published yet?); skipping"
    exit 0
fi
running=$(docker inspect "$CONTAINER_PRIMARY" --format '{{.Image}}' 2>/dev/null || echo none)

if [ "$latest" = "$running" ]; then
    if container_running "$CONTAINER_PRIMARY" && container_running "$CONTAINER_BACKUP"; then
        if edge_healthy; then
            exit 0
        fi
        echo "$(date -u +%FT%TZ) UNHEALTHY: containers running but ${PUBLIC_URL}${HEALTH_PATH} unreachable (Cloudflare/HAProxy/DNS?); not redeploying"
        exit 1
    fi
    echo "$(date -u +%FT%TZ) a container is not running on unchanged image (host rebooted?); redeploying"
else
    echo "$(date -u +%FT%TZ) new image for $IMAGE (running=$running -> $latest); deploying"
fi

# deploy.sh health-gates each container locally as it recreates them. A failed deploy
# leaves the primary on the previous image, so the next run retries (and mails
# again) until a fix ships: CI already ran this image, so a failure here is rare and
# worth hearing about.
if ! sh "$DIR/deploy.sh"; then
    echo "$(date -u +%FT%TZ) DEPLOY FAILED for $latest"
    exit 1
fi

# Confirm the edge too (deploy.sh only checks localhost).
if [ -n "$PUBLIC_URL" ]; then
    if edge_healthy; then
        echo "$(date -u +%FT%TZ) deploy healthy at edge"
        exit 0
    fi
    echo "$(date -u +%FT%TZ) DEPLOY UNHEALTHY: ${PUBLIC_URL}${HEALTH_PATH} not responding"
    exit 1
fi
echo "$(date -u +%FT%TZ) deployed (no PUBLIC_URL; edge check skipped)"
