#!/usr/bin/env bash
set -euo pipefail

venv="${1:-$HOME/.venvs/hwn-rocm}"
python3 -m venv "$venv"
"$venv/bin/python" -m pip install --index-url https://stable.repo.amd.com/rocm/whl-next/ \
    'torch[device-gfx1201]==2.14.0+rocm10.2.0'
"$venv/bin/python" - <<'PY'
import torch

print(f"PyTorch {torch.__version__}, HIP {torch.version.hip}")
print(torch.cuda.get_device_name(0))
x = torch.ones((16, 16), device="cuda")
print(f"GPU matmul: {(x @ x)[0, 0].item()}")
PY
printf 'Activate with: source %q\n' "$venv/bin/activate"
