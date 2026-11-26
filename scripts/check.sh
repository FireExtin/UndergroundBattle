#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
export UNDERGROUNDBATTLE_BUILD_ROOT="${UNDERGROUNDBATTLE_BUILD_ROOT:-$PWD/.build-cache}"
mkdir -p "$UNDERGROUNDBATTLE_BUILD_ROOT"
UNDERGROUNDBATTLE_BUILD_ROOT=$(cd "$UNDERGROUNDBATTLE_BUILD_ROOT" && pwd)
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$UNDERGROUNDBATTLE_BUILD_ROOT/target}"
export CARGO_BUILD_JOBS=12 RUST_TEST_THREADS="${RUST_TEST_THREADS:-8}"
run=$(mktemp -d "$UNDERGROUNDBATTLE_BUILD_ROOT/check.XXXXXX")
export NATIVE_FIXTURE_DIR="$run/native" TMPDIR="$run/tmp"
mkdir -p "$NATIVE_FIXTURE_DIR" "$TMPDIR"
trap 'rm -rf "$run"' EXIT

echo '== Cargo workspace and current Native exports =='
python3 scripts/native-inputs.py workspace
echo '== WASM build and current Native comparisons =='
bash rust-game-wasm/build.sh
bash rust-game-wasm/verify.sh --built
echo '== Assemble current browser and Worker inputs =='
python3 scripts/native-inputs.py selectors
python3 scripts/assemble-inputs.py
echo '== Web tests =='
npm --prefix web test -- --maxWorkers=4
echo '== Sites build and local D1 tests =='
npm --prefix sites run build
node tools/build-current-clock-worker.mjs "$run/worker"
export CURRENT_CLOCK_WORKER="$run/worker/worker.js"
node tools/build-next20-public-test-worker.mjs "$run/seed-worker"
export NEXT20_PUBLIC_WORKER="$run/seed-worker/worker.js"
(cd sites && node --test --test-concurrency=4 test/*.test.mjs)
echo '== Source and tool tests =='
node --test --test-concurrency=4 tools/*.test.mjs tools/cards/*.test.mjs
