"""HWN4 f16 weights and a scalar reference for rust-game/src/bot/nn.rs."""

import json
from array import array
from itertools import accumulate, chain
from math import exp, prod, tanh
from pathlib import Path
from struct import Struct

RUST_GAME = Path(__file__).resolve().parents[2] / "rust-game"
_manifest = json.loads((RUST_GAME / "data/nn-card-slots.json").read_text(encoding="utf-8"))
MAX_CARDS, EMB_DIM = _manifest["max_cards"], 16
CARD_SLOTS = _manifest["slots"]
STATE_BASE, ACTION_BASE = 126, 46
STATE_DIM = STATE_BASE + 3 * EMB_DIM
ACTION_DIM = ACTION_BASE + 2 * EMB_DIM
VAL_H1, VAL_H2 = 256, 128
POL_CTX, POL_ACT, POL_H = 160, 160, 128

SHAPES = {
    "val_w1": (VAL_H1, STATE_DIM), "val_b1": (VAL_H1,),
    "val_w2": (VAL_H2, VAL_H1), "val_b2": (VAL_H2,),
    "val_w3": (1, VAL_H2), "val_b3": (1,),
    "pol_ctx_w": (POL_CTX, STATE_DIM), "pol_ctx_b": (POL_CTX,),
    "pol_act_w": (POL_ACT, ACTION_DIM), "pol_act_b": (POL_ACT,),
    "pol_h_w": (POL_H, POL_CTX + POL_ACT), "pol_h_b": (POL_H,),
    "pol_out_w": (1, POL_H), "pol_out_b": (1,),
    "card_emb": (MAX_CARDS, EMB_DIM),
}
BOUNDARIES = tuple(accumulate((prod(shape) for shape in SHAPES.values()), initial=0))
OFFSETS = dict(zip(SHAPES, zip(BOUNDARIES, BOUNDARIES[1:])))
WEIGHT_COUNT = BOUNDARIES[-1]
MAGIC = b"HWN4"
HEADER = Struct("<4sI")
HALVES = Struct(f"<{WEIGHT_COUNT}e")
F32 = Struct("<f")
U32 = Struct("<I")
WEIGHT_FILE = RUST_GAME / "src/bot/master_weights.bin"


def decode(data):
    """Return named flat float32 arrays in Rust row-major order."""
    if len(data) != HEADER.size + HALVES.size or HEADER.unpack_from(data) != (MAGIC, WEIGHT_COUNT):
        raise ValueError(f"expected HWN4 with {WEIGHT_COUNT:,} little-endian f16 weights")
    flat = array("f", HALVES.unpack_from(data, HEADER.size))
    return {name: flat[start:end] for name, (start, end) in OFFSETS.items()}


def rust_half(value):
    bits = U32.unpack(F32.pack(value))[0]
    sign = (bits >> 16) & 0x8000
    exponent = ((bits >> 23) & 0xff) - 112
    fraction = bits & 0x007fffff
    if exponent < -10:
        return sign
    if exponent <= 0:
        mantissa = (fraction | 0x00800000) >> (1 - exponent)
        return sign | ((mantissa + 0x1000) >> 13)
    if exponent >= 31:
        return sign | 0x7bff
    rounded = fraction + 0x1000
    if rounded & 0x00800000:
        return sign | (min(exponent + 1, 30) << 10)
    return sign | (exponent << 10) | (rounded >> 13)


def encode(weights):
    half_bits = (rust_half(value) for value in chain.from_iterable(weights[name] for name in SHAPES))
    return HEADER.pack(MAGIC, WEIGHT_COUNT) + Struct(f"<{WEIGHT_COUNT}H").pack(*half_bits)


def read_hwn4(path):
    return decode(Path(path).read_bytes())


def write_hwn4(path, weights):
    Path(path).write_bytes(encode(weights))


def round_trip_matches(path=WEIGHT_FILE):
    data = Path(path).read_bytes()
    return encode(decode(data)) == data


def f32(value):
    return F32.unpack(F32.pack(value))[0]


def silu(value):
    # Rust's f32 exp overflows at this input, leaving signed zero.
    if value <= -88.722839:
        return -0.0
    return f32(value / f32(1.0 + f32(exp(-value))))


def linear(inputs, weights, biases, *, stride=None, offset=0):
    stride = len(inputs) if stride is None else stride
    outputs = []
    for row, bias in enumerate(biases):
        start = row * stride + offset
        total = bias
        for weight, value in zip(weights[start:start + len(inputs)], inputs):
            total = f32(total + f32(weight * value))
        outputs.append(total)
    return outputs


def reference_forward(weights, state_base, state_ids, action_bases, action_ids):
    """Return (value, logits); state IDs are hand/own board/enemy board, -1 means absent."""
    def embedding(slot):
        start = slot * EMB_DIM
        return weights["card_emb"][start:start + EMB_DIM] if slot >= 0 else [0.0] * EMB_DIM

    state = [f32(x) for x in state_base]
    for group in state_ids:
        slots = [slot for slot in group if slot >= 0]
        pooled = [0.0] * EMB_DIM
        if slots:
            inv = f32(1.0 / len(slots))
            for slot in slots:
                pooled = [f32(x + f32(y * inv)) for x, y in zip(pooled, embedding(slot))]
        state.extend(pooled)

    def hidden(inputs, weight, bias):
        return [silu(x) for x in linear(inputs, weights[weight], weights[bias])]

    val = hidden(state, "val_w1", "val_b1")
    val = hidden(val, "val_w2", "val_b2")
    value = f32(tanh(linear(val, weights["val_w3"], weights["val_b3"])[0]))
    context = hidden(state, "pol_ctx_w", "pol_ctx_b")
    stride = POL_CTX + POL_ACT
    projection = linear(context, weights["pol_h_w"], weights["pol_h_b"], stride=stride)
    logits = []
    for base, (card, target) in zip(action_bases, action_ids):
        features = [f32(x) for x in base] + list(embedding(card)) + list(embedding(target))
        act = hidden(features, "pol_act_w", "pol_act_b")
        joint = linear(act, weights["pol_h_w"], projection, stride=stride, offset=POL_CTX)
        logits.append(linear([silu(x) for x in joint], weights["pol_out_w"], weights["pol_out_b"])[0])
    return value, logits
