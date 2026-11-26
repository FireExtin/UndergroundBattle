#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
export UNDERGROUNDBATTLE_BUILD_ROOT="${UNDERGROUNDBATTLE_BUILD_ROOT:-$PWD/.build-cache}"
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$UNDERGROUNDBATTLE_BUILD_ROOT/target}"
mkdir -p "$UNDERGROUNDBATTLE_BUILD_ROOT"
run=$(mktemp -d "$UNDERGROUNDBATTLE_BUILD_ROOT/wasm-check.XXXXXX")
trap 'rm -rf "$run"' EXIT
build=true
mode=(--smoke)
for arg in "$@"; do
  case "$arg" in
    --built) build=false ;;
    --full) mode=() ;;
    *) echo 'Usage: verify.sh [--built] [--full]' >&2; exit 2 ;;
  esac
done
if "$build"; then bash rust-game-wasm/build.sh; fi
cargo run --locked -j 12 -p hegemony-wasm --example native_fixtures -- "$run/smoke.json" ${mode[@]+"${mode[@]}"}
node rust-game-wasm/tests/compare.mjs "$run/smoke.json"
BQ058_NATIVE_OUT="$run/bq058.json" XQ24_CONTAINER_EVIDENCE_FILE="$run/invalid.json" XQ24_TRACE_DIR="$run/room" \
  cargo test --locked -j 12 -p hegemony-server --lib -- \
  bq058_native_bounded_room_export \
  xq24_entry_frame_container_restore_rejects_response_bypass \
  xq24_continuous_duel_teams_room_pause_restore_journal_and_receipt_inputs
node tools/cards/check-xq24-containers.mjs rust-game-wasm/pkg/hegemony_wasm.js "" "$run"
node rust-game-wasm/tests/compare-room.mjs "$run/bq058.json"
