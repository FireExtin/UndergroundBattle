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

Decision JSONL or gzip JSONL contains one pre-decision `view` with `legalActions` and a `chosenIndex` per line, as in `clean-194.jsonl`. Live Master traces also support `search.candidate_indices`, `visit_probs`, `rule_scores`, and `root_q`. If saved directly from the API as a JSON array, use `jq -c '.[]' bot-traces.json > training-data/live.jsonl`. Include matching finished-room JSONL exports in the input directory to join `winnerTeam` by `roomId`.

```bash
python3 tools/r2-arena-sync.py --env-file "$R2_ENV_FILE" pull \
  --prefix "$R2_ROOM_PREFIX" --dest ./training-data

python tools/gpu-train/train_gpu.py --arch hwn4 --data ./training-data \
  --init-hwn4 rust-game/src/bot/master_weights.bin --out-dir ./runs/hwn4 \
  --epochs 10 --batch-size 128 --lr 0.0003 --val-split 0.1

python tools/gpu-train/train_gpu.py --arch hwn5 \
  --data '/home/ddd/Documents/Codex/hidden-world/jobs/master-ai/rick-arena-200/clean-194.jsonl' \
  --out-dir ./runs/hwn5 --epochs 10 --batch-size 256 --lr 0.0003 --val-split 0.1
```

The finished-room files made by `r2-arena-sync.py export-sqlite` supply outcome labels. Training also needs decision views and legal actions from an enriched export or a trace shard. Policy targets use search visits when logged and the chosen action otherwise. Value targets use the decision's outcome, the finished winner, or the search estimate in that order. Missing value labels are excluded from the value loss. Rejected live decisions are skipped. Rule scores are zero when absent, including in `clean-194.jsonl`. Deck and other optional view features use the data present in each export.

Training streams features, shuffles a bounded buffer, pads each batch to its largest card and action sets, and splits by `(roomId, gameIndex)`. AdamW with cosine decay and gradient clipping minimizes policy cross-entropy plus value MSE. Each run saves the best validation epoch as `best.pt`. HWN4 also writes `hwn4.bin`, ready to use as `rust-game/src/bot/master_weights.bin` at the next Rust build. HWN5 uses a 1,024-slot card table, eight attention heads across hand, board, and stack, and a 2,284,546-parameter residual network. Its checkpoint is a PyTorch model.

## HWN4 layout at eb9a074c

The header is `HWN4` followed by the little-endian u32 count `170882`. The payload is 170,882 little-endian f16 values, for a total file size of 341,772 bytes. Weight matrices are row-major `[out, in]`. The Rust source uses state base/dim **126/174**, action base/dim **46/78**, value widths **256/128**, policy context/action/hidden widths **160/160/128**, and **700 × 16** card embeddings.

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
| card_emb | 700 × 16 | 159,682–170,882 |

## Verify

```bash
python3 -m unittest discover -s tools/gpu-train -p 'test_*.py' -v
python3 -m py_compile tools/gpu-train/*.py
```

Set `HWN_CLEAN_JSONL` if the arena fixture is stored elsewhere. The tests exercise the shipped weight file, a Rust forward-pass fixture, the first 100 arena decisions, and compressed live trace ingestion. With PyTorch installed, they also exercise both models, HWN4 export, and the training CLI.
