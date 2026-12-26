"""Train HWN4 or HWN5 from streamed decision records on ROCm, CUDA, or CPU."""

import argparse
import json
import random
from hashlib import blake2b
from itertools import islice
from pathlib import Path
from tempfile import TemporaryDirectory

from dataset import data_files, iter_samples, sources
from hwn_codec import ACTION_BASE


def validation_game(game, fraction):
    data = json.dumps(game, separators=(",", ":")).encode()
    bucket = int.from_bytes(blake2b(data, digest_size=8).digest(), "big")
    return bucket < int(fraction * (1 << 64))


def shuffled(stream, capacity, rng):
    buffer = list(islice(stream, capacity))
    for sample in stream:
        i = rng.randrange(len(buffer))
        yield buffer[i]
        buffer[i] = sample
    rng.shuffle(buffer)
    yield from buffer


def collate(samples):
    import torch

    count = max(len(s.policy) for s in samples)
    width = max(1, max(len(group) for s in samples for group in s.state_ids))
    state_bases = []
    state_ids = []
    action_bases = []
    action_ids = []
    legal, policy, value, labeled = [], [], [], []
    for s in samples:
        n = len(s.policy)
        padding = count - n
        state_bases.append(s.state_base)
        state_ids.append([group + [-1] * (width - len(group)) for group in s.state_ids])
        action_bases.append(s.action_bases + [[0.0] * ACTION_BASE] * padding)
        action_ids.append(s.action_ids + [(-1, -1)] * padding)
        legal.append([True] * n + [False] * padding)
        policy.append(s.policy + [0.0] * padding)
        value.append(s.value if s.value is not None else 0.0)
        labeled.append(s.value is not None)
    return (
        torch.tensor(state_bases, dtype=torch.float32), torch.tensor(state_ids, dtype=torch.long),
        torch.tensor(action_bases, dtype=torch.float32), torch.tensor(action_ids, dtype=torch.long),
        torch.tensor(legal, dtype=torch.bool), torch.tensor(policy, dtype=torch.float32),
        torch.tensor(value, dtype=torch.float32), torch.tensor(labeled, dtype=torch.bool),
    )


def pass_epoch(model, stream, batch_size, device, dtype, *, optimizer=None, scaler=None):
    import torch

    training = optimizer is not None
    model.train(training)
    totals = torch.zeros(3, device=device)
    count = 0
    with torch.set_grad_enabled(training):
        while samples := list(islice(stream, batch_size)):
            inputs = [tensor.to(device) for tensor in collate(samples)]
            legal, policy, value, labeled = inputs[4:]
            if training:
                optimizer.zero_grad(set_to_none=True)
            with torch.autocast(device_type=device.type, dtype=dtype, enabled=dtype is not None):
                pred, logits = model(*inputs[:4])
            logp = logits.float().masked_fill(~legal, -torch.inf).log_softmax(dim=-1)
            ce = -(policy * logp.masked_fill(~legal, 0)).sum()
            se = ((pred.float() - value).square() * labeled).sum()
            labeled_count = labeled.sum()
            if training:
                loss = ce / len(samples) + se / labeled_count.clamp_min(1)
                scaler.scale(loss).backward()
                scaler.unscale_(optimizer)
                torch.nn.utils.clip_grad_norm_(model.parameters(), 1.0)
                scaler.step(optimizer)
                scaler.update()
            totals += torch.stack((ce.detach(), se.detach(), labeled_count))
            count += len(samples)
    if not count:
        split = "training" if training else "validation"
        raise ValueError(f"empty {split} split; use more games or adjust --val-split")
    ce, se, labels = totals.tolist()
    return ce / count, se / max(1, labels), count


def train(args, paths, winners):
    import torch

    from models import HWN4TorchNet, HWN5ResAttentionNet

    torch.manual_seed(0)
    rng = random.Random(0)
    device = torch.device("cuda" if torch.cuda.is_available() else "cpu")
    dtype = None
    if device.type == "cuda":
        dtype = torch.bfloat16 if torch.cuda.is_bf16_supported(including_emulation=False) else torch.float16
    model = HWN4TorchNet() if args.arch == "hwn4" else HWN5ResAttentionNet()
    if args.init_hwn4:
        model.load_hwn4(args.init_hwn4)
    model.to(device)
    params = sum(p.numel() for p in model.parameters())
    print(f"{args.arch} {params:,} parameters | {device} | {dtype or torch.float32}", flush=True)
    optimizer = torch.optim.AdamW(model.parameters(), lr=args.lr, weight_decay=5e-4)
    scheduler = torch.optim.lr_scheduler.CosineAnnealingLR(optimizer, T_max=args.epochs, eta_min=args.lr / 10)
    scaler = torch.amp.GradScaler("cuda", enabled=dtype == torch.float16)
    args.out_dir.mkdir(parents=True, exist_ok=True)
    best = float("inf")

    def held_out(game):
        return validation_game(game, args.val_split)

    for epoch in range(1, args.epochs + 1):
        order = rng.sample(paths, k=len(paths))
        train_set = iter_samples(order, winners=winners, include=lambda game: not held_out(game))
        train_set = shuffled(train_set, 8 * args.batch_size, rng)
        val_set = iter_samples(paths, winners=winners, include=held_out)
        train_ce, train_mse, n_train = pass_epoch(
            model, train_set, args.batch_size, device, dtype, optimizer=optimizer, scaler=scaler
        )
        val_ce, val_mse, n_val = pass_epoch(model, val_set, args.batch_size, device, dtype)
        loss = val_ce + val_mse
        improved = loss < best
        if improved:
            best = loss
            with TemporaryDirectory(dir=args.out_dir) as tmp:
                checkpoint = Path(tmp) / "best.pt"
                torch.save({
                    "arch": args.arch, "epoch": epoch, "val_loss": loss, "model": model.state_dict(),
                }, checkpoint)
                if args.arch == "hwn4":
                    binary = Path(tmp) / "hwn4.bin"
                    model.export_hwn4(binary)
                    binary.replace(args.out_dir / binary.name)
                checkpoint.replace(args.out_dir / checkpoint.name)
        print(f"epoch {epoch}/{args.epochs}  train n={n_train} ce={train_ce:.5f} mse={train_mse:.5f}"
              f"  val n={n_val} ce={val_ce:.5f} mse={val_mse:.5f}"
              f"{'  best' if improved else ''}", flush=True)
        scheduler.step()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--arch", choices=("hwn4", "hwn5"), required=True)
    parser.add_argument("--data", required=True, help="JSONL file, directory, or quoted glob")
    parser.add_argument("--init-hwn4", type=Path)
    parser.add_argument("--out-dir", required=True, type=Path)
    parser.add_argument("--epochs", type=int, default=10)
    parser.add_argument("--batch-size", type=int, default=128)
    parser.add_argument("--lr", type=float, default=3e-4)
    parser.add_argument("--val-split", type=float, default=0.1)
    args = parser.parse_args()
    if args.init_hwn4 and args.arch != "hwn4":
        parser.error("--init-hwn4 applies to --arch hwn4")
    if args.epochs < 1 or args.batch_size < 1 or not 0 < args.lr < float("inf"):
        parser.error("--epochs, --batch-size, and --lr must be positive and finite")
    if not 0 < args.val_split < 1:
        parser.error("--val-split must be between 0 and 1")
    paths, winners = sources(data_files(args.data))
    if not paths:
        parser.error("--data must include decision rows with views and legal actions")
    try:
        train(args, paths, winners)
    except ModuleNotFoundError as error:
        if error.name != "torch":
            raise
        parser.exit(1, "PyTorch is required for training. See setup-rocm-venv.sh and README.md.\n")


if __name__ == "__main__":
    main()
