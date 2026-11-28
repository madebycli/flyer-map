#!/usr/bin/env bash
# Installs the Rust tools Flyer Map 7 needs (once per machine). Versions follow fm/Cargo.lock: the wasm-bindgen CLI must match the crate, and
# worker-build refuses to build a `worker` crate of another minor version.
set -euo pipefail
LOCK="$(dirname "$0")/../fm/Cargo.lock"
version_of() { grep -A1 "name = \"$1\"\$" "$LOCK" 2>/dev/null | sed -n 's/version = "\(.*\)"/\1/p' | head -1; }
rustup target add wasm32-unknown-unknown
WB=$(version_of wasm-bindgen)
WK=$(version_of worker)
cargo install wasm-bindgen-cli --locked ${WB:+--version "$WB"}
cargo install worker-build --locked ${WK:+--version "~${WK%.*}"}
