# Offline GPU training

## Set up the R9700

With a working AMDGPU driver, access to `/dev/kfd` and `/dev/dri/renderD*`, and Ubuntu's `python3-venv` package installed, run this from the repository root. The script installs AMD's PyTorch 2.14.0 / ROCm 10.2.0 wheel for the R9700's `gfx1201` target and runs a GPU matmul. It uses the system Python ABI, including Python 3.14 on Ubuntu 26.04 and Python 3.12 on Ubuntu 24.04. [AMD compatibility matrix](https://rocm.docs.amd.com/en/latest/compatibility/compatibility-matrix.html) · [AMD PyTorch wheel instructions](https://rocm.docs.amd.com/projects/ai-ecosystem/en/latest/frameworks/pytorch/install.html)

```bash
tools/gpu-train/setup-rocm-venv.sh
source "$HOME/.venvs/hwn-rocm/bin/activate"
```

For NVIDIA, use an environment with a CUDA build of PyTorch. Training uses `cuda` on ROCm and CUDA, with native BF16 or FP16 with gradient scaling. It uses FP32 on CPU.

## Download and train

Set `R2_ENV_FILE` to a local credentials file and `R2_DECISION_PREFIX` to the prefix of your decision exports. The sync tool also accepts `R2_ENDPOINT`, `R2_BUCKET`, `R2_ACCESS_KEY_ID`, and `R2_SECRET_ACCESS_KEY` in the environment.

```bash
python3 tools/r2-arena-sync.py --env-file "$R2_ENV_FILE" pull \
  --prefix "$R2_DECISION_PREFIX" --dest ./training-data
```

Decision JSONL or gzip JSONL contains one pre-decision `view` per line with `legalActions` and an `executedIndex` or `chosenIndex`. Live decision exports carry a source and the final outcome. Training also reads nested `botTraces` and explicit API JSON arrays. If the decisions lack outcomes, include finished-room exports from the same source.

Export from a native SQLite backup or a local SQLite database restored from a D1 export. Keep the outbox across hourly runs so a failed upload can resume even when the source snapshot changes.

```bash
python3 tools/r2-arena-sync.py --env-file "$R2_ENV_FILE" sync-sqlite \
  --db "$ARENA_SNAPSHOT" --source aliyun --outbox ./arena-outbox
```

Use `--source sites` for the overseas D1 snapshot. The finished revision is journaled before a room can restart. The producer uses immutable keys under `meta/live/<source>/`, `meta/decisions/<source>/`, and `meta/decks/<source>/`. For local verification, `export-sqlite --source ... --out-decisions ...` generates a flat shard without reading R2 credentials. Rust `selfplay train-loop --decision-shard` and the GPU trainer both accept the flat shard.

For live exports, `meta/live/` contains room summaries and `meta/decisions/` contains pre-decision views with an attached final outcome. Consumers should use the outcome on each decision. A room may finish more than once after a restart. For consumers of the bundled format, omit `--out-decisions` from `export-sqlite` to retain `botTraces` in the finished-room rows.

### Self-play delivery

Use a distinct `--export-run` for each run. For example, write one complete local game with `selfplay train-loop ./smoke 1 1 0 --mode duel --export-run review-smoke --export-decisions ./smoke.jsonl.gz`. The export contains the acting seat's pre-action view, `view.legalActions`, actual `chosenAction`, and the final `outcome` from that seat's team perspective. A truncated game contributes no rows. Each row includes the run, generation, game, and rules/card-pool versions.

- `supervision: search` carries real IS-MCTS counts and `root_q`. `search.candidate_indices[i]` points to the full legal menu entry for `search.visit_probs[i]`.
- `supervision: behavior` carries an executed ordinary action indexed by `executedIndex`. `search`, `visits`, and `root_q` are null. Importers use the actual action as a behavior target.
- `supervision: menu` keeps the parameterized choice in `chosenAction` and `view.pendingChoice`, including choice options and movement context. `menuIndex` points to the generic choose entry. For a parameterized action, `executedIndex` is null when the exact action is absent from the flat menu. Current policy loaders skip these rows. The search fields describe the IS-MCTS root, so a choice resolved through a short tactical lookahead also has null search fields.

Prepare from a **closed** gzip export. The local producer reads through EOF and takes whole games. Use the generated manifest filename in the second command.

```bash
python3 tools/r2-arena-sync.py prepare-selfplay --file ./smoke.jsonl.gz \
  --outbox ./arena-outbox --source hidden-world --run review-smoke --games 1
python3 tools/r2-arena-sync.py verify-selfplay --outbox ./arena-outbox --manifest "$MANIFEST"
selfplay inspect-decisions "$DECISION_SHARD"
```

Prepared files use `meta/selfplay/<source>/<run>/<sha256>.jsonl.gz` and a sibling `.manifest.json` with bytes, SHA-256, games, rows, coverage and versions. Repeating preparation on the same input yields the same object key. After approval to share, `sync-selfplay --outbox ... --manifest ... --env-file ...` verifies the local shard, uploads and reads back the data object, then publishes the manifest. Download both objects and run `verify-selfplay` before importing. Do not point preparation at an active run or use its partially written gzip as a delivery artifact. Preexisting Run4 exports contain searched decisions only.

For paired arena matches, `python3 tools/hw_arena_client.py --server "$ARENA_URL" --source sites --mode duel --swap-sides --games 2 --game-seed 19 --out decisions.jsonl` keeps the decks, seed, and opening team fixed within each pair. Use `--mode teams` to swap opposing seats within the same positional role. The CLI reports capped games separately and prints decision coverage, throughput, and external bot thinking percentiles.

```bash
python3 tools/r2-arena-sync.py --env-file "$R2_ENV_FILE" pull \
  --prefix "$R2_ROOM_PREFIX" --dest ./training-data

python tools/gpu-train/train_gpu.py --arch hwn4 --data ./training-data \
  --init-hwn4 rust-game/src/bot/master_weights.bin --out-dir ./runs/hwn4 \
  --epochs 10 --batch-size 128 --lr 0.0003 --val-split 0.1

python tools/gpu-train/train_gpu.py --arch hwn5 --require-gpu \
  --data ./training-data \
  --out-dir ./runs/hwn5 --epochs 10 --batch-size 256 --tensor-cache ./runs/features.pt

python tools/gpu-train/train_gpu.py --arch hwn4 --data ./training-data \
  --distill-from ./runs/hwn5/best.pt --init-hwn4 rust-game/src/bot/master_weights.bin \
  --out-dir ./runs/hwn4-distilled --batch-size 256 --tensor-cache ./runs/features.pt
```

Policy targets use search visits when logged and the executed or chosen action otherwise. Value targets blend 60% final outcome and 40% side-adjusted search root Q when both are present. Decisions with one source use that value. Rejected live decisions are skipped. Rule scores from the decision or search trace are kept, with zero for missing scores. Deck and other optional view features use the data present in each export.

Training splits by `(source, roomId)` and deduplicates decisions by revision and seat. With `--tensor-cache`, it featurizes in one pass and saves padded batches to a memory-mapped `.pt` file. Matching inputs, batch size and validation split reuse those batches across runs. Training reshuffles batch order each epoch. Without a cache it streams and reshuffles individual decisions each epoch. Logs report time spent loading, featurizing, fitting and evaluating.

AdamW uses `--weight-decay` and a cosine learning-rate schedule. `--dropout` applies during training. Fine-tuning with `--init-hwn4` defaults to a learning rate of 0.0001. With `--distill-from`, the frozen HWN5 teacher supplies policy and value targets. `--distill-temperature` softens both policies for distillation, and `--distill-alpha` sets the teacher loss weight. The teacher must use compatible card slots. Each run selects `best.pt` on held-out policy cross-entropy plus value MSE and stops after `--patience` epochs without improvement. HWN4 also exports the best checkpoint to `hwn4.bin`.

## HWN4 layout

The header is `HWN4` followed by the little-endian u32 count `176066`. The payload is 176,066 little-endian f16 values, for a total file size of 352,140 bytes. Weight matrices are row-major `[out, in]`. The Rust source uses state base/dim **126/174**, action base/dim **46/78**, value widths **256/128**, policy context/action/hidden widths **160/160/128**, and **1,024 × 16** card embeddings.

Append new card IDs to `rust-game/data/nn-card-slots.json` starting at the next free slot. Leave every existing assignment in place. To migrate a 700-slot checkpoint, specify its historical catalog with `--source-ref eb9a074c` (Run 3), `--source-ref 8836ac20` (Run 2), or `--source-slots` with a JSON array of IDs in source slot order.

```bash
python3 tools/gpu-train/remap_hwn4.py old-hwn4.bin remapped-hwn4.bin --source-ref eb9a074c
```

| Array | Shape | Weight range `[start, end)` |
| --- | --- | --- |
| val_w1 | 256 × 174 | 0–44,544 |
| val_b1 | 256 | 44,544–44,800 |
| val_w2 | 128 × 256 | 44,800–77,568 |
| val_b2 | 128 | 77,568–77,696 |
| val_w3 | 1 × 128 | 77,696–77,824 |
| val_b3 | 1 | 77,824–77,825 |
| pol_ctx_w | 160 × 174 | 77,825–105,665 |
| pol_ctx_b | 160 | 105,665–105,825 |
| pol_act_w | 160 × 78 | 105,825–118,305 |
| pol_act_b | 160 | 118,305–118,465 |
| pol_h_w | 128 × 320 | 118,465–159,425 |
| pol_h_b | 128 | 159,425–159,553 |
| pol_out_w | 1 × 128 | 159,553–159,681 |
| pol_out_b | 1 | 159,681–159,682 |
| card_emb | 1,024 × 16 | 159,682–176,066 |

## Verify

```bash
python3 -m unittest discover -s tools/gpu-train -p 'test_*.py' -v
python3 -m py_compile tools/gpu-train/*.py
```

Set `HWN_CLEAN_JSONL` if the arena fixture is stored elsewhere. The tests exercise the shipped weight file, a Rust forward-pass fixture, the first 100 arena decisions, and compressed live trace ingestion. With PyTorch installed, they also exercise both models, HWN4 export, and the training CLI.

### UWPro local arena games

The GPU dataset accepts a directory of UWProLocalArenaEvents-v1 files directly. For Rust, run
`python3 tools/r2-arena-sync.py convert-local games/*.jsonl.gz --out-decisions decisions.jsonl.gz`
and use the output with `selfplay inspect-decisions` or `train-loop --decision-shard`. Keep the output outside the input directory. Both loaders use the acting player's team and the room header's result. Only receipted decisions with multiple options and an exact legal action match become behavior targets.
