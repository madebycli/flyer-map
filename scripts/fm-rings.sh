#!/usr/bin/env bash
# The ring rule of Flyer Map 7 (Plan 062 §6, fm/Cargo.toml): every crate of the workspace has a ring in fm/rings.txt; what it is built from
# (dev-dependencies do not count) may not contain a crate of a later ring, and below ring 2 nothing that reaches a platform.
set -euo pipefail
cd "$(dirname "$0")/../fm"
PLATFORM='^(wasm-bindgen|wasm-bindgen-futures|js-sys|web-sys|worker|leptos|tokio|getrandom|gloo[a-z-]*)$'
declare -A RING
while read -r name ring; do
  case "$name" in ''|'#'*) continue ;; esac
  RING[$name]=$ring
done < rings.txt
fail=0
members=$(cargo metadata --no-deps --format-version 1 | python3 -c 'import json,sys; print("\n".join(p["name"] for p in json.load(sys.stdin)["packages"]))')
for crate in $members; do
  ring=${RING[$crate]:-}
  if [ -z "$ring" ]; then echo "no ring for $crate: add it to fm/rings.txt"; fail=1; continue; fi
  deps=$(cargo tree -p "$crate" -e normal --prefix none --format '{p}' | awk '{print $1}' | sort -u | grep -vx "$crate" || true)
  for dep in $deps; do
    other=${RING[$dep]:-}
    if [ -n "$other" ] && [ "$other" -gt "$ring" ]; then echo "$crate (ring $ring) is built from $dep (ring $other)"; fail=1; fi
    if [ "$ring" -lt 2 ] && [[ "$dep" =~ $PLATFORM ]]; then echo "$crate (ring $ring) is built from the platform crate $dep"; fail=1; fi
  done
done
for name in "${!RING[@]}"; do
  echo "$members" | grep -qx "$name" || { echo "fm/rings.txt names $name, which is not in the workspace"; fail=1; }
done
[ "$fail" = 0 ] && echo "rings: ok ($(echo "$members" | wc -l) crates)"
exit "$fail"
