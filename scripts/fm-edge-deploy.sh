#!/usr/bin/env bash
# Deploys Flyer Map 7 as its own Worker on Cloudflare: `flyer-map-7` with its own D1 (`flyer-map-7-db`), its own KV namespace for the
# pieces of map (`flyer-map-7-pieces`; R2 would need a payment method on the account) and one Durable Object per Aktion. It never touches the Worker `flyer-map` or the D1 `flyer-map-db` (production)
# or any other existing Worker: every name here is new, and the script stops if a name it would create belongs to something else.
#   SETUP_KEY_FILE=~/somewhere/setup-key scripts/fm-edge-deploy.sh     build, deploy, and the secrets once
#   SECRETS=skip scripts/fm-edge-deploy.sh                             build and deploy only (GitHub Actions: .github/workflows/fm7-deploy.yml)
#   SETUP_KEY_FILE=... SECRETS=only scripts/fm-edge-deploy.sh          the secrets only, once (where the setup key is to be kept)
# Needs a Cloudflare API token for wrangler (Workers Scripts, D1, Workers KV edit). The two secrets of the directory (SEAL_KEY, SETUP_KEY_SHA256)
# are made once and stay on Cloudflare; the setup key itself (to create the first Organisation) is written to $SETUP_KEY_FILE only,
# never printed and never into the repository.
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
CRATE="$ROOT/fm/crates/fm-edge"
W="$ROOT/node_modules/.bin/wrangler"
NAME=flyer-map-7 DB=flyer-map-7-db PIECES=flyer-map-7-pieces
# SECRETS=skip leaves the two secrets alone (a CI run: the setup key must not end up in a log or on a runner); they are set from where the
# key is kept, with the same script and SECRETS=only.
SECRETS="${SECRETS:-set}"
[ "$SECRETS" = skip ] || SETUP_KEY_FILE="${SETUP_KEY_FILE:?where the setup key goes (outside the repository)}"
case "$NAME$DB$PIECES" in *flyer-map-db*) echo "refusing: production names"; exit 1;; esac
export CLOUDFLARE_API_TOKEN="${CLOUDFLARE_API_TOKEN:-proxy-injected}"

[ "$SECRETS" = only ] || "$ROOT/scripts/fm-web-build.sh" --release > /dev/null

API=https://api.cloudflare.com/client/v4
cf() { curl -s -H "Authorization: Bearer $CLOUDFLARE_API_TOKEN" "$API$1"; }
field() { node -e "let s='';process.stdin.on('data',d=>s+=d).on('end',()=>{try{const j=JSON.parse(s);const v=($1);console.log(v??'')}catch{console.log('')}})"; }

# the account: the one the token may use (CLOUDFLARE_ACCOUNT_ID chooses when it may use several); wrangler is told, so it never asks
if [ -z "${CLOUDFLARE_ACCOUNT_ID:-}" ]; then
  [ "$(cf /user/tokens/verify | field 'j.success')" = true ] || [ "$(cf /accounts | field 'j.success')" = true ] || {
    echo "Cloudflare does not take the API token: $(cf /accounts | field 'JSON.stringify(j.errors)')"; exit 1; }
  N="$(cf /accounts | field 'j.result.length')"
  [ "$N" = 1 ] || { echo "the token reaches $N accounts: set CLOUDFLARE_ACCOUNT_ID"; exit 1; }
  CLOUDFLARE_ACCOUNT_ID="$(cf /accounts | field 'j.result[0].id')"
fi
export CLOUDFLARE_ACCOUNT_ID
ACCOUNT="$CLOUDFLARE_ACCOUNT_ID"

# the workers.dev host decides where passkeys belong and which origin may call with cookies
SUB="$(cf "/accounts/$ACCOUNT/workers/subdomain" | field 'j.result && j.result.subdomain')"
[ -n "$SUB" ] || { echo "the account has no workers.dev subdomain yet: open Workers & Pages in the Cloudflare dashboard once and choose one"; exit 1; }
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
[ "$SECRETS" = only ] || "$W" deploy -c "$CONF"
# the secrets, once
if [ "$SECRETS" != skip ] && ! "$W" secret list -c "$CONF" 2>/dev/null | grep -q SEAL_KEY; then
  node -e "console.log(require('crypto').randomBytes(32).toString('base64url'))" | "$W" secret put SEAL_KEY -c "$CONF" > /dev/null
  umask 077
  node -e "console.log(require('crypto').randomBytes(24).toString('base64url'))" > "$SETUP_KEY_FILE"
  printf '%s' "$(cat "$SETUP_KEY_FILE")" | sha256sum | cut -d' ' -f1 | "$W" secret put SETUP_KEY_SHA256 -c "$CONF" > /dev/null
  echo "setup key written to $SETUP_KEY_FILE"
fi
echo "deployed: https://$HOST"
