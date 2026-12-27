"""Train HWN4 or HWN5 from streamed decision records on ROCm, CUDA, or CPU."""

import argparse
import json
import random
from hashlib import blake2b
from itertools import islice
from pathlib import Path
from tempfile import TemporaryDirectory
from time import perf_counter

from dataset import data_files, iter_samples, sources
from hwn_codec import ACTION_BASE, CARD_SLOTS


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


def pass_epoch(model, stream, batch_size, device, dtype, timings, *,
               optimizer=None, scaler=None, teacher=None):
    import torch

    training = optimizer is not None
    model.train(training)
    totals = torch.zeros(3, device=device)
    count = 0
    start = perf_counter()
    input_time = timings["load"] + timings["featurize"]
    with torch.set_grad_enabled(training):
        while samples := list(islice(stream, batch_size)):
            collate_start = perf_counter()
            batch = collate(samples)
            timings["featurize"] += perf_counter() - collate_start
            inputs = [tensor.to(device) for tensor in batch]
            legal, policy, value, labeled = inputs[4:]
            if training:
                optimizer.zero_grad(set_to_none=True)
            with torch.autocast(device_type=device.type, dtype=dtype, enabled=dtype is not None):
                pred, logits = model(*inputs[:4])
                if teacher is not None:
                    with torch.no_grad():
                        teacher_value, teacher_logits = teacher(*inputs[:4])
            logp = logits.float().masked_fill(~legal, -torch.inf).log_softmax(dim=-1)
            logp = logp.masked_fill(~legal, 0)
            ce = -(policy * logp).sum()
            value_errors = (pred.float() - value).square()
            se = (value_errors * labeled).sum()
            labeled_count = labeled.sum()
            if training:
                if teacher is None:
                    loss = ce / len(samples) + se / labeled_count.clamp_min(1)
                else:
                    soft_policy = teacher_logits.float().masked_fill(~legal, -torch.inf).softmax(dim=-1)
                    soft_ce = -(soft_policy * logp).sum() / len(samples)
                    soft_se = (pred.float() - teacher_value.float()).square()
                    value_loss = torch.where(labeled, (value_errors + soft_se) / 2, soft_se)
                    loss = (ce / len(samples) + soft_ce) / 2 + value_loss.mean()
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
    timings["fit" if training else "eval"] = (
        perf_counter() - start - (timings["load"] + timings["featurize"] - input_time)
    )
    return ce / count, se / max(1, labels), count


def train(args, paths, winners):
    import torch

    from models import HWN4TorchNet, HWN5ResAttentionNet

    torch.manual_seed(0)
    rng = random.Random(0)
    device = torch.device("cuda" if torch.cuda.is_available() else "cpu")
    if args.require_gpu and device.type != "cuda":
        raise SystemExit("GPU training requested, but PyTorch cannot access a CUDA or ROCm device")
    dtype = None
    if device.type == "cuda":
        dtype = torch.bfloat16 if torch.cuda.is_bf16_supported(including_emulation=False) else torch.float16
    model = HWN4TorchNet() if args.arch == "hwn4" else HWN5ResAttentionNet()
    if args.init_hwn4:
        model.load_hwn4(args.init_hwn4)
    model.to(device)
    teacher = None
    if args.distill_from:
        checkpoint = torch.load(args.distill_from, map_location="cpu", weights_only=True)
        slots = checkpoint.get("card_slots")
        if (checkpoint.get("arch") != "hwn5" or not slots
                or any(CARD_SLOTS.get(card_id) != slot for card_id, slot in slots.items())):
            raise ValueError("--distill-from requires an HWN5 checkpoint trained with the stable slot manifest")
        teacher = HWN5ResAttentionNet()
        teacher.load_state_dict(checkpoint["model"])
        teacher.to(device).eval().requires_grad_(False)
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
        timings = dict(load=0.0, featurize=0.0)
        train_set = iter_samples(order, winners=winners, include=lambda game: not held_out(game), timings=timings)
        train_set = shuffled(train_set, 8 * args.batch_size, rng)
        val_set = iter_samples(paths, winners=winners, include=held_out, timings=timings)
        train_ce, train_mse, n_train = pass_epoch(
            model, train_set, args.batch_size, device, dtype, timings,
            optimizer=optimizer, scaler=scaler, teacher=teacher
        )
        val_ce, val_mse, n_val = pass_epoch(
            model, val_set, args.batch_size, device, dtype, timings
        )
        loss = val_ce + val_mse
        improved = loss < best
        if improved:
            best = loss
            with TemporaryDirectory(dir=args.out_dir) as tmp:
                checkpoint = Path(tmp) / "best.pt"
                torch.save({
                    "arch": args.arch, "epoch": epoch, "val_loss": loss,
                    "card_slots": CARD_SLOTS, "model": model.state_dict(),
                }, checkpoint)
                if args.arch == "hwn4":
                    binary = Path(tmp) / "hwn4.bin"
                    model.export_hwn4(binary)
                    binary.replace(args.out_dir / binary.name)
                checkpoint.replace(args.out_dir / checkpoint.name)
        print(f"epoch {epoch}/{args.epochs}  train n={n_train} ce={train_ce:.5f} mse={train_mse:.5f}"
              f"  val n={n_val} ce={val_ce:.5f} mse={val_mse:.5f}"
              f"{'  best' if improved else ''}  "
              + " ".join(f"{stage}={seconds:.3f}s" for stage, seconds in timings.items()), flush=True)
        scheduler.step()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--arch", choices=("hwn4", "hwn5"), required=True)
    parser.add_argument("--data", required=True, help="JSONL shard, live JSON file, directory, or quoted glob")
    parser.add_argument("--init-hwn4", type=Path)
    parser.add_argument("--distill-from", type=Path, help="HWN5 best.pt teacher for an HWN4 student")
    parser.add_argument("--out-dir", required=True, type=Path)
    parser.add_argument("--require-gpu", action="store_true", help="Exit if CUDA or ROCm is unavailable")
    parser.add_argument("--epochs", type=int, default=10)
    parser.add_argument("--batch-size", type=int, default=128)
    parser.add_argument("--lr", type=float, default=3e-4)
    parser.add_argument("--val-split", type=float, default=0.1)
    args = parser.parse_args()
    if args.init_hwn4 and args.arch != "hwn4":
        parser.error("--init-hwn4 applies to --arch hwn4")
    if args.distill_from and args.arch != "hwn4":
        parser.error("--distill-from applies to --arch hwn4")
    if args.epochs < 1 or args.batch_size < 1 or not 0 < args.lr < float("inf"):
        parser.error("--epochs, --batch-size, and --lr must be positive and finite")
    if not 0 < args.val_split < 1:
        parser.error("--val-split must be between 0 and 1")
    scan_start = perf_counter()
    paths, winners = sources(data_files(args.data))
    if not paths:
        parser.error("--data must include decision rows with views and legal actions")
    print(f"source scan load={perf_counter() - scan_start:.3f}s", flush=True)
    try:
        train(args, paths, winners)
    except ModuleNotFoundError as error:
        if error.name != "torch":
            raise
        parser.exit(1, "PyTorch is required for training. See setup-rocm-venv.sh and README.md.\n")


if __name__ == "__main__":
    main()
