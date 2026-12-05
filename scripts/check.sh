#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
export UNDERGROUNDBATTLE_BUILD_ROOT="${UNDERGROUNDBATTLE_BUILD_ROOT:-$PWD/.build-cache}"
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$UNDERGROUNDBATTLE_BUILD_ROOT/target}"
export CARGO_BUILD_JOBS=12 RUST_TEST_THREADS="${RUST_TEST_THREADS:-8}"

echo '== Cargo workspace =='
cargo test --locked --workspace
echo '== WASM build =='
bash rust-game-wasm/build.sh
echo '== Web tests =='
npm --prefix web test -- --maxWorkers=4
echo '== Sites build and local D1 tests =='
npm --prefix sites run build
(cd sites && node --test --test-concurrency=4 test/*.test.mjs)
