#!/usr/bin/env bash
# Local-only acceptance profiles. Run all shards even when a seed finds a failure.
set -euo pipefail
cd "$(dirname "$0")/.."
case ${1:-} in
  quick) native_games=200; stack_games=5; base=1 ;;
  full) native_games=2400; stack_games=40; base=100001 ;;
  *) echo 'Usage: scripts/selfplay.sh quick|full [output-dir]' >&2; exit 2 ;;
esac
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-${UNDERGROUNDBATTLE_BUILD_ROOT:-$PWD/.build-cache}/p3tools-target}"
out=${2:-"${UNDERGROUNDBATTLE_BUILD_ROOT:-$PWD/.build-cache}/selfplay/$1-$(date +%Y%m%d-%H%M%S)-$$"}
mkdir -p "$out"
out=$(cd "$out" && pwd)
start=$SECONDS
cargo build --release --locked -j 8 --bin selfplay
cargo build --release --locked -j 8 -p hegemony-wasm --target wasm32-unknown-unknown
wasm-bindgen "$CARGO_TARGET_DIR/wasm32-unknown-unknown/release/hegemony_wasm.wasm" --target web --out-dir rust-game-wasm/pkg --out-name hegemony_wasm
failed=0
for layer in native stack; do
  if [[ $layer == native ]]; then
    games=$native_games; runner=("$CARGO_TARGET_DIR/release/selfplay")
  else
    games=$stack_games; runner=(node scripts/selfplay-stack.mjs)
  fi
  for mode in duel teams; do
    before=$SECONDS
    pids=()
    for ((i=0;i<4;i++)); do
      lo=$((i*games/4)); hi=$(((i+1)*games/4))
      "${runner[@]}" --mode "$mode" --games "$((hi-lo))" --seed "$((base+lo))" --out "$out/repros" >"$out/$layer-$mode-$i.jsonl" 2>"$out/$layer-$mode-$i.log" &
      pids+=("$!")
    done
    for pid in "${pids[@]}"; do wait "$pid" || failed=1; done
    echo "$layer $mode $games games $((SECONDS-before)) seconds" | tee -a "$out/timing.log"
  done
done
echo "$1 $((SECONDS-start)) seconds" | tee -a "$out/timing.log"
exit "$failed"
