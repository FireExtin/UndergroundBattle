#!/usr/bin/env bash
# --record creates an independent oracle. Default replay only reads it.
set -euo pipefail
mode=${2:-}
case "$#:$mode" in
  1:|2:--record|2:--wasm) ;;
  *) echo 'Usage: scripts/equivalence.sh <baseline-dir> [--record|--wasm]' >&2; exit 2 ;;
esac
if [[ $mode == --record ]]; then
  mkdir -p "$1"
  if [[ -e "$1/SHA256SUMS" ]]; then echo 'Baseline already recorded' >&2; exit 1; fi
fi
directory=$(cd "$1" && pwd)
cd "$(dirname "$0")/.."
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-${UNDERGROUNDBATTLE_BUILD_ROOT:-$PWD/.build-cache}/target}"
runner=(cargo run --locked -j 12 -p hegemony-wasm --example native_fixtures --)
if [[ $mode == --record ]]; then
  "${runner[@]}" --record-equivalence "$directory"
  NATIVE_FIXTURE_DIR="$directory" python3 scripts/native-inputs.py equivalence
  (cd "$directory" && sha256sum commands.json commands.json.cases/*.json bq058.json death.json > SHA256SUMS)
fi
(cd "$directory" && sha256sum --check --status SHA256SUMS)
temporary=$(mktemp -d)
trap 'rm -rf "$temporary"' EXIT
original=$directory
directory=$(python3 scripts/printed-step-oracle.py "$original" "$temporary")
"${runner[@]}" --replay "$directory"
if [[ $mode == --wasm ]]; then
  bash rust-game-wasm/build.sh
  if [[ $original != "$directory" ]]; then node rust-game-wasm/tests/retired-equivalence.mjs "$original"; fi
  node rust-game-wasm/tests/compare.mjs "$directory/commands.json"
  node rust-game-wasm/tests/compare-room.mjs "$directory/bq058.json" "$directory/death.json"
fi
