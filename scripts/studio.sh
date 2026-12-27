#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
cargo build --locked -p salmon-lang --target wasm32-unknown-unknown --release
wasm-bindgen --target no-modules --out-dir target/studio target/wasm32-unknown-unknown/release/salmon_lang.wasm
python3 scripts/assemble.py
