#!/usr/bin/env bash
# Builds Flyer Map 7 on Cloudflare (fm/crates/fm-edge) and runs it in workerd (wrangler dev: local D1 with the directory schema, a Durable
# Object with SQLite per Aktion, local KV), then the flow over real HTTP and WebSockets. Nothing leaves this machine.
#   scripts/fm-edge-local.sh
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
CRATE="$ROOT/fm/crates/fm-edge"
WORK="${TMPDIR:-/tmp}/fm-edge-local"
PORT="${PORT:-8797}"
W="$ROOT/node_modules/.bin/wrangler"
SETUP_KEY="local-setup-key"
rm -rf "$WORK" && mkdir -p "$WORK"
"$ROOT/scripts/fm-web-build.sh" --release > /dev/null
# a piece of the made-up place, for the app flow
PIECE="$(cd "$ROOT/fm" && CARGO_TARGET_DIR="${FM_NATIVE_TARGET_DIR:-$ROOT/fm/target/native}" cargo run -q -p fm-maps --example piece -- 13.0 51.2005 "$WORK/piece.bin")"
# the made-up map source, standing in for Overpass when the app makes a map itself (no network)
(cd "$ROOT/fm" && CARGO_TARGET_DIR="${FM_NATIVE_TARGET_DIR:-$ROOT/fm/target/native}" cargo build -q -p fm-maps --example overpass)
OVERPASS_BIN="${FM_NATIVE_TARGET_DIR:-$ROOT/fm/target/native}/debug/examples/overpass"
cd "$CRATE"
for m in "$ROOT"/fm/crates/fm-directory/migrations/*.sql; do
  "$W" d1 execute DB -c wrangler.toml --local --persist-to "$WORK/state" --file "$m" > "$WORK/seed.log" 2>&1 || { cat "$WORK/seed.log"; exit 1; }
done
SEAL_KEY="$(node -e "console.log(Buffer.alloc(32, 7).toString('base64url'))")"
SETUP_SHA="$(printf '%s' "$SETUP_KEY" | sha256sum | cut -d' ' -f1)"
setsid "$W" dev -c wrangler.toml --local --persist-to "$WORK/state" --port "$PORT" --ip 127.0.0.1 \
  --var RP_ID:localhost --var "ORIGINS:http://127.0.0.1:$PORT,http://localhost:$PORT" --var "SETUP_KEY_SHA256:$SETUP_SHA" --var "SEAL_KEY:$SEAL_KEY" > "$WORK/dev.log" 2>&1 &
DEV=$!
trap 'kill -- -$DEV 2>/dev/null || kill $DEV 2>/dev/null || true' EXIT
for _ in $(seq 1 200); do grep -q "Ready on" "$WORK/dev.log" && break; sleep 2; done
grep -q "Ready on" "$WORK/dev.log" || { echo "the server did not start:"; tail -30 "$WORK/dev.log"; exit 1; }
BASE="http://127.0.0.1:$PORT" SETUP_KEY="$SETUP_KEY" node "$ROOT/scripts/fm-e2e/edge-flow.mjs" || { echo "--- server log"; tail -40 "$WORK/dev.log"; exit 1; }
OVERPASS_BIN="$OVERPASS_BIN" SERVER_PGID="$DEV" BASE="http://127.0.0.1:$PORT" SETUP_KEY="$SETUP_KEY" PIECE="$PIECE" PIECE_FILE="$WORK/piece.bin" NODE_PATH="$(npm root -g)" node "$ROOT/scripts/fm-e2e/app-flow.mjs" || { echo "--- server log"; tail -40 "$WORK/dev.log"; exit 1; }
