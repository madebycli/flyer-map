#!/usr/bin/env bash
# Builds Flyer Map 7 on Cloudflare (fm/crates/fm-edge) and runs it in workerd (wrangler dev: local D1 with the directory schema, a Durable
# Object with SQLite per Aktion, local R2), then the flow over real HTTP and WebSockets. Nothing leaves this machine.
#   scripts/fm-edge-local.sh
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
CRATE="$ROOT/fm/crates/fm-edge"
WORK="${TMPDIR:-/tmp}/fm-edge-local"
PORT="${PORT:-8797}"
W="$ROOT/node_modules/.bin/wrangler"
SETUP_KEY="local-setup-key"
[ -f "$ROOT/dist-fm/index.html" ] || "$ROOT/scripts/fm-web-build.sh" --release
rm -rf "$WORK" && mkdir -p "$WORK"
cd "$CRATE"
for m in "$ROOT"/flyermap-rs/crates/flyermap-server/migrations/*.sql; do
  "$W" d1 execute DB -c wrangler.toml --local --persist-to "$WORK/state" --file "$m" > "$WORK/seed.log" 2>&1 || { cat "$WORK/seed.log"; exit 1; }
done
SEAL_KEY="$(node -e "console.log(Buffer.alloc(32, 7).toString('base64url'))")"
SETUP_SHA="$(printf '%s' "$SETUP_KEY" | sha256sum | cut -d' ' -f1)"
setsid "$W" dev -c wrangler.toml --local --persist-to "$WORK/state" --port "$PORT" --ip 127.0.0.1 \
  --var RP_ID:127.0.0.1 --var "ORIGINS:http://127.0.0.1:$PORT" --var "SETUP_KEY_SHA256:$SETUP_SHA" --var "SEAL_KEY:$SEAL_KEY" > "$WORK/dev.log" 2>&1 &
DEV=$!
trap 'kill -- -$DEV 2>/dev/null || kill $DEV 2>/dev/null || true' EXIT
for _ in $(seq 1 200); do grep -q "Ready on" "$WORK/dev.log" && break; sleep 2; done
grep -q "Ready on" "$WORK/dev.log" || { echo "the server did not start:"; tail -30 "$WORK/dev.log"; exit 1; }
BASE="http://127.0.0.1:$PORT" SETUP_KEY="$SETUP_KEY" node "$ROOT/scripts/fm-e2e/edge-flow.mjs" || { echo "--- server log"; tail -40 "$WORK/dev.log"; exit 1; }
