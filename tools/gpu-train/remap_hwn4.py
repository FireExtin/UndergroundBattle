"""Remap a 700-slot HWN4 file into the current manifest by card ID."""

import argparse
import json
import subprocess
from pathlib import Path
from tempfile import TemporaryDirectory

from hwn_codec import CARD_SLOTS, EMB_DIM, HEADER, MAGIC, OFFSETS, RUST_GAME, WEIGHT_COUNT

OLD_MAX_CARDS = 700
# These preceded the printed societies at both supported source commits.
BUILTIN_SOCIETIES = (
    "MSJC09", "MSJC01", "MSJC07", "MSJC06", "MSJC08", "MSJC11", "MSJC02",
    "MSJC03", "MSJC04", "MSJC05", "MSJC13", "MSJC14", "MSBQ02", "MSJZ04",
    "MSBQ01", "MSJC12", "MSWM01", "MSWM02", "MSBQ03", "MSCQ02", "MSJC16",
    "MSWM03", "MSJZ03",
)


def historical_slots(ref):
    raw = json.loads(subprocess.check_output(
        ["git", "show", f"{ref}:rust-game/data/cards.json"], cwd=RUST_GAME.parent
    ))
    ids = [card["id"] for card in raw["cards"]] + list(BUILTIN_SOCIETIES)
    ids.extend(card["id"] for card in raw["societies"])
    return list(dict.fromkeys(ids))[:OLD_MAX_CARDS]


def remap(data, source_ids):
    emb_offset = OFFSETS["card_emb"][0]
    old_count = emb_offset + OLD_MAX_CARDS * EMB_DIM
    if len(data) != HEADER.size + old_count * 2 or HEADER.unpack_from(data) != (MAGIC, old_count):
        raise ValueError("expected a 700-slot HWN4 source file")
    if len(source_ids) > OLD_MAX_CARDS or len(set(source_ids)) != len(source_ids):
        raise ValueError("source layout must list up to 700 unique card IDs in slot order")

    row_bytes = EMB_DIM * 2
    emb_start = HEADER.size + emb_offset * 2
    output = bytearray(HEADER.size + WEIGHT_COUNT * 2)
    HEADER.pack_into(output, 0, MAGIC, WEIGHT_COUNT)
    output[HEADER.size:emb_start] = data[HEADER.size:emb_start]
    for old_slot, card_id in enumerate(source_ids):
        if card_id in CARD_SLOTS:
            src = emb_start + old_slot * row_bytes
            dst = emb_start + CARD_SLOTS[card_id] * row_bytes
            output[dst:dst + row_bytes] = data[src:src + row_bytes]
    return output


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("source", type=Path)
    parser.add_argument("output", type=Path)
    layout = parser.add_mutually_exclusive_group(required=True)
    layout.add_argument("--source-ref", choices=("8836ac20", "eb9a074c"))
    layout.add_argument("--source-slots", type=Path, help="JSON array of source IDs in slot order")
    args = parser.parse_args()
    source_ids = (historical_slots(args.source_ref) if args.source_ref else
                  json.loads(args.source_slots.read_text(encoding="utf-8")))
    if args.source.resolve() == args.output.resolve():
        parser.error("source and output must be different files")
    data = remap(args.source.read_bytes(), source_ids)
    with TemporaryDirectory(dir=args.output.parent) as tmp:
        binary = Path(tmp) / args.output.name
        binary.write_bytes(data)
        binary.replace(args.output)


if __name__ == "__main__":
    main()
