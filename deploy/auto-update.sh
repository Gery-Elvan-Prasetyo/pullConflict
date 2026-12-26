#!/bin/sh
# Auto-update pullConflict from origin/main on Alpine Linux (OpenRC).
# Run as root from cron, for example every 5 minutes:
#   */5 * * * * /opt/pullconflict/src/deploy/auto-update.sh >> /var/log/pullconflict-update.log 2>&1

set -eu

PATH="/root/.cargo/bin:/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin"
export PATH

APP_DIR="${PULLCONFLICT_HOME:-/opt/pullconflict}"
SRC_DIR="${PULLCONFLICT_SRC:-$APP_DIR/src}"
BIN_DEST="${PULLCONFLICT_BIN:-$APP_DIR/pullconflict}"
STATE_FILE="${PULLCONFLICT_UPDATE_STATE:-$APP_DIR/.last-deploy}"
LOCK_FILE="${PULLCONFLICT_UPDATE_LOCK:-/run/pullconflict-update.lock}"
BRANCH="${PULLCONFLICT_BRANCH:-main}"
SERVICE="${PULLCONFLICT_SERVICE:-pullconflict}"
CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-2}"
export CARGO_BUILD_JOBS

log() {
    printf '%s %s\n' "$(date '+%Y-%m-%d %H:%M:%S')" "$*"
}

exec 9>"$LOCK_FILE"
if ! flock -n 9; then
    log "another update is already running; skipping"
    exit 0
fi

cd "$SRC_DIR"

if ! git fetch --quiet origin "$BRANCH"; then
    log "git fetch failed; keeping current binary"
    exit 1
fi

target_rev="$(git rev-parse "origin/$BRANCH")"
deployed_rev="$(cat "$STATE_FILE" 2>/dev/null || true)"

if [ "$target_rev" = "$deployed_rev" ] && [ -x "$BIN_DEST" ]; then
    exit 0
fi

log "update available: ${deployed_rev:-none} -> $target_rev"

if ! git merge --ff-only "origin/$BRANCH"; then
    log "git merge --ff-only failed; keeping current binary"
    exit 1
fi

log "building release with CARGO_BUILD_JOBS=$CARGO_BUILD_JOBS"
if ! cargo build --release --locked; then
    log "cargo build failed; keeping current binary (will retry next run)"
    exit 1
fi

if [ -x "$BIN_DEST" ]; then
    cp -p "$BIN_DEST" "$BIN_DEST.prev"
fi
install -m 0755 "$SRC_DIR/target/release/pullconflict" "$BIN_DEST.new"
mv -f "$BIN_DEST.new" "$BIN_DEST"

rc-service "$SERVICE" restart || log "service restart command failed"
sleep 3

if rc-service "$SERVICE" status; then
    printf '%s\n' "$target_rev" > "$STATE_FILE"
    rm -f "$BIN_DEST.prev"
    log "deployed $target_rev and restarted $SERVICE"
else
    log "new version $target_rev failed to start; rolling back"
    if [ -x "$BIN_DEST.prev" ]; then
        mv -f "$BIN_DEST.prev" "$BIN_DEST"
        rc-service "$SERVICE" restart || true
    fi
    # Remember the failed revision so cron does not retry it every 5 minutes.
    printf '%s\n' "$target_rev" > "$STATE_FILE"
    exit 1
fi
