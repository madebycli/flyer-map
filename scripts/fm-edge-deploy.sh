#!/usr/bin/env bash
# Deploys Flyer Map 7 as its own Worker on Cloudflare: `flyer-map-7` with its own D1 (`flyer-map-7-db`), its own KV namespace for the
# pieces of map (`flyer-map-7-pieces`; R2 would need a payment method on the account) and one Durable Object per Aktion. It never touches the Worker `flyer-map` or the D1 `flyer-map-db` (production)
# or any other existing Worker: every name here is new, and the script stops if a name it would create belongs to something else.
#   scripts/fm-edge-deploy.sh
# Needs a Cloudflare API token for wrangler (Workers Scripts, D1, Workers KV edit). The two secrets of the directory (SEAL_KEY, SETUP_KEY_SHA256)
# are made once and stay on Cloudflare; the setup key itself (to create the first Organisation) is written to $SETUP_KEY_FILE only,
# never printed and never into the repository.
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
CRATE="$ROOT/fm/crates/fm-edge"
W="$ROOT/node_modules/.bin/wrangler"
NAME=flyer-map-7 DB=flyer-map-7-db PIECES=flyer-map-7-pieces
SETUP_KEY_FILE="${SETUP_KEY_FILE:?where the setup key goes (outside the repository)}"
case "$NAME$DB$PIECES" in *flyer-map-db*) echo "refusing: production names"; exit 1;; esac
export CLOUDFLARE_API_TOKEN="${CLOUDFLARE_API_TOKEN:-proxy-injected}"

"$ROOT/scripts/fm-web-build.sh" --release > /dev/null

# the workers.dev host decides where passkeys belong and which origin may call with cookies
ACCOUNT="$("$W" whoami 2>/dev/null | grep -oE '[0-9a-f]{32}' | head -1)"
[ -n "$ACCOUNT" ] || { echo "wrangler is not signed in to Cloudflare"; exit 1; }
SUB="$(curl -sf -H "Authorization: Bearer $CLOUDFLARE_API_TOKEN" "https://api.cloudflare.com/client/v4/accounts/$ACCOUNT/workers/subdomain" | node -e 'let s="";process.stdin.on("data",d=>s+=d).on("end",()=>console.log(JSON.parse(s).result.subdomain))')"
HOST="$NAME.$SUB.workers.dev"

# D1: made once, then reused (only ever this name)
DB_ID="$("$W" d1 list --json 2>/dev/null | node -e "let s='';process.stdin.on('data',d=>s+=d).on('end',()=>{const d=JSON.parse(s).find(x=>x.name==='$DB');console.log(d?d.uuid:'')})")"
if [ -z "$DB_ID" ]; then
  "$W" d1 create "$DB" > /dev/null
  DB_ID="$("$W" d1 list --json | node -e "let s='';process.stdin.on('data',d=>s+=d).on('end',()=>console.log(JSON.parse(s).find(x=>x.name==='$DB').uuid))")"
  FRESH_DB=1
fi
# KV: made once, then reused (only ever this title)
kv_id() { "$W" kv namespace list 2>/dev/null | node -e "let s='';process.stdin.on('data',d=>s+=d).on('end',()=>{const n=JSON.parse(s).find(x=>x.title==='$PIECES');console.log(n?n.id:'')})"; }
KV_ID="$(kv_id)"
[ -n "$KV_ID" ] || { "$W" kv namespace create "$PIECES" > /dev/null; KV_ID="$(kv_id)"; }
[ -n "$KV_ID" ] || { echo "no KV namespace $PIECES"; exit 1; }

CONF="$CRATE/wrangler.deploy.toml"
cat > "$CONF" <<TOML
# made by scripts/fm-edge-deploy.sh; not committed
name = "$NAME"
main = "build/index.js"
compatibility_date = "2025-09-01"
workers_dev = true

[build]
command = "CARGO_PROFILE_RELEASE_STRIP=false worker-build --release"

[assets]
directory = "../../../dist-fm"
not_found_handling = "single-page-application"
run_worker_first = ["/v6/*", "/v7/*"]

[vars]
RP_ID = "$HOST"
ORIGINS = "https://$HOST"

[[durable_objects.bindings]]
name = "AKTION"
class_name = "AktionObject"

[[migrations]]
tag = "v1"
new_sqlite_classes = ["AktionObject"]

[[d1_databases]]
binding = "DB"
database_name = "$DB"
database_id = "$DB_ID"

[[kv_namespaces]]
binding = "PIECES"
id = "$KV_ID"
TOML

cd "$CRATE"
# the schema of the directory, on the new database only
if [ "${FRESH_DB:-0}" = 1 ]; then
  for m in "$ROOT"/fm/crates/fm-directory/migrations/*.sql; do "$W" d1 execute "$DB" -c "$CONF" --remote --file "$m" > /dev/null; done
fi
"$W" deploy -c "$CONF"
# the secrets, once
if ! "$W" secret list -c "$CONF" 2>/dev/null | grep -q SEAL_KEY; then
  node -e "console.log(require('crypto').randomBytes(32).toString('base64url'))" | "$W" secret put SEAL_KEY -c "$CONF" > /dev/null
  umask 077
  node -e "console.log(require('crypto').randomBytes(24).toString('base64url'))" > "$SETUP_KEY_FILE"
  printf '%s' "$(cat "$SETUP_KEY_FILE")" | sha256sum | cut -d' ' -f1 | "$W" secret put SETUP_KEY_SHA256 -c "$CONF" > /dev/null
  echo "setup key written to $SETUP_KEY_FILE"
fi
echo "deployed: https://$HOST"
