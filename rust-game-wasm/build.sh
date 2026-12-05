#!/usr/bin/env bash
set -euo pipefail
project_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$project_root"
wasm_bindgen_bin="${WASM_BINDGEN:-wasm-bindgen}"
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-${UNDERGROUNDBATTLE_BUILD_ROOT:-$project_root/.build-cache}/target}"
cargo build --locked -j 12 --release -p hegemony-wasm --target wasm32-unknown-unknown
"$wasm_bindgen_bin" "$CARGO_TARGET_DIR/wasm32-unknown-unknown/release/hegemony_wasm.wasm" --target web --out-dir rust-game-wasm/pkg --out-name hegemony_wasm
printf '%s\n' '{"type":"module","private":true}' > rust-game-wasm/pkg/package.json
