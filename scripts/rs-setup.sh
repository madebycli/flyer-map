#!/usr/bin/env bash
# Installs the Rust tools Flyer Map 7 needs (once per machine). Versions follow fm/Cargo.lock: the wasm-bindgen CLI must match the crate, and
# worker-build refuses to build a `worker` crate of another minor version.
set -euo pipefail
LOCK="$(dirname "$0")/../fm/Cargo.lock"
version_of() { grep -A1 "name = \"$1\"\$" "$LOCK" 2>/dev/null | sed -n 's/version = "\(.*\)"/\1/p' | head -1; }
rustup target add wasm32-unknown-unknown
WB=$(version_of wasm-bindgen)
WK=$(version_of worker)
# only what is missing or of another version: a restored cache brings the binaries without cargo's own list of them, and `cargo install`
# would then refuse to overwrite them
have() { "$1" --version 2>/dev/null | awk '{print $NF}'; }
[ -n "$WB" ] && [ "$(have wasm-bindgen)" = "$WB" ] || cargo install wasm-bindgen-cli --locked --force ${WB:+--version "$WB"}
[ -n "$WK" ] && [ "$(have worker-build | cut -d. -f1-2)" = "${WK%.*}" ] || cargo install worker-build --locked --force ${WK:+--version "~${WK%.*}"}
