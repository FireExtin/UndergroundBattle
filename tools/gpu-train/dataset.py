"""Stream public decision records into Rust base features and card slot IDs."""

import gzip
import json
import sys
from collections import Counter
from dataclasses import dataclass
from functools import cache
from glob import glob
from itertools import chain
from pathlib import Path
from time import perf_counter

from hwn_codec import ACTION_BASE, CARD_SLOTS, RUST_GAME, STATE_BASE, f32

sys.path.append(str(Path(__file__).resolve().parents[1]))
from arena_records import local_decision

CATALOG_PATH = RUST_GAME / "data/cards.json"
TAG_TEXT = (
    ("快速", "响应"), ("终止", "无效", "取消", "防止"), ("消灭", "伤害", "创伤", "牺牲"),
    ("抽", "检视", "检索", "预测", "搜寻"), ("弃", "碾磨"), ("暗藏", "翻面", "隐蔽", "背面"),
    ("移动", "压制", "横置", "锁定", "冻结"), ("护盾", "屏障", "保护", "免疫", "不能成为"),
    ("势力标志", "得分", "阈值", "名望", "对抗"), ("费用减少", "资产", "重置", "免费", "额外"),
)
ICONS = ("investigation", "combat", "influence")
COLORS = {color: i for i, color in enumerate("红黑蓝灰黄绿白紫")}
ACTION_KINDS = {kind: i for i, kind in enumerate(
    ("pass", "asset", "deploy", "conceal", "reveal", "play", "activate", "privilege")
)}
ZERO_TAGS = (0,) * 16


@dataclass(slots=True)
class Sample:
    game: tuple
    state_base: list
    state_ids: tuple
    action_bases: list
    action_ids: list
    policy: list
    value: float | None


def card_tags(card):
    text = card["text"]
    subtypes = card.get("subtypes", ())
    return tuple(any(key in text for key in keys) for keys in TAG_TEXT) + (
        any("徽章" in subtype for subtype in subtypes), card.get("unique", False),
        any(key in text for key in ("进场触发", "进场时")),
        any(key in text for key in ("离场", "死亡", "被消灭")),
        card["kind"] == "attachment" or any(key in text for key in ("持续", "结附")),
        any(key in subtype for subtype in subtypes for key in ("吸血鬼", "邪教徒", "猎人", "异类", "异域"))
        or any(key in text for key in ("吸血鬼", "邪教徒", "猎人", "异类", "秘社")),
    )


@cache
def catalog():
    raw = json.loads(CATALOG_PATH.read_text(encoding="utf-8"))
    cards = raw["cards"]
    tags = {card["id"]: card_tags(card) for card in cards}
    definitions = {card["id"]: card for card in chain(cards, raw["societies"])}
    return CARD_SLOTS, tags, definitions


def clip(number, low=-2.0, high=2.0):
    return min(max(number, low), high)


def hp(card, default):
    defense = card.get("defense")
    return max(0, (default if defense is None else defense) - (card.get("damage") or 0))


def extract_features(view, actions, scores):
    """Use the feature positions and normalization in nn.rs::extract_{state,action}."""
    slots, tags, definitions = catalog()
    players = {p["id"]: p for p in view["players"]}
    you = view["you"]
    me = players[you]
    team, enemy = me["team"], 1 - me["team"]

    def side(pid):
        player = players.get(pid)
        if player is not None:
            return int(player["team"] != team)

    def known_slots(cards):
        return [slots[c["cardId"]] for c in cards if c.get("cardId") in slots]

    hand, assets, graveyard, stack = (view[zone] for zone in ("hand", "assets", "graveyard", "stack"))
    regions = view["regions"]
    zones = view.get("societyZones", ())
    attachments = view.get("attachments", ())
    characters = [c for region in regions for c in region["characters"]]
    my_assets = [c for c in assets if c["controller"] == you]
    enemy_assets = [c for c in assets if side(c["controller"]) == 1]
    money = sum(not c["exhausted"] for c in my_assets) + me.get("stepResources", 0)
    hand_limit = next((z["handLimit"] for z in zones if z["playerId"] == you), 7)
    enemies = [p for p in players.values() if p["team"] != team and not p["eliminated"]]
    enemy_count = max(1, len(enemies))
    mates = [p for p in players.values() if p["team"] == team and p["id"] != you and not p["eliminated"]]
    emblems = [c for c in attachments if c["controller"] == you
               and "徽章" in definitions.get(c.get("cardId"), {}).get("subtypes", ())]
    thresholds = view.get("teamWinScores") or [view["winScore"]] * 2
    own_score, enemy_score = (
        f32(sum(p["score"] for p in players.values() if p["team"] == t) / max(1, thresholds[t]))
        for t in (team, enemy)
    )
    state = [0.0] * STATE_BASE
    state[0] = min(view["turn"] / 12, 2)
    state[{"start": 1, "action": 2, "confrontation": 3}.get(view["phase"], 4)] = 1.0
    state[5:26] = [
        team == view["firstTeam"], team == view["activeTeam"], len(players) > 2,
        min(len(stack) / 4, 2), min(view.get("worldDeckCount", 0) / 20, 2),
        own_score, enemy_score, own_score - enemy_score,
        min(len(my_assets) / 8, 2), min(money / 8, 2), min(len(hand) / 7, 2),
        min(max(0, hand_limit - len(hand)) / 7, 2), min(me["deckCount"] / 40, 1.5),
        min(len(emblems) / 3, 2), min(sum(not c["exhausted"] for c in emblems) / 3, 2),
        f32(sum(p["handCount"] for p in enemies) / enemy_count) / 7,
        f32(sum(p["deckCount"] for p in enemies) / enemy_count) / 40,
        min(sum(p["handCount"] for p in mates) / 7, 2),
        min(sum(side(c["controller"]) == 0 for c in characters) / 8, 2),
        min(len(enemy_assets) / enemy_count / 8, 2),
        min(sum(not c["exhausted"] for c in enemy_assets) / enemy_count / 8, 2),
    ]
    icon_totals = [0, 0]
    region_offset = 26
    for region in regions:
        own_icons, opp_icons = (region["iconsByTeam"][t] for t in (team, enemy))
        icon_totals[0] += sum(own_icons[k] for k in ICONS)
        icon_totals[1] += sum(opp_icons[k] for k in ICONS)
        if region["cardId"] and region_offset < 58:
            threshold = max(1, region["threshold"])
            own_count = sum(side(c["controller"]) == 0 for c in region["characters"])
            opp_count = sum(side(c["controller"]) == 1 for c in region["characters"])
            state[region_offset:region_offset + 8] = [
                region["points"] / 4, threshold / 6,
                min(region["influence"][team] / threshold, 2),
                min(region["influence"][enemy] / threshold, 2),
                *(clip((own_icons[k] - opp_icons[k]) / 4) for k in ICONS),
                clip((own_count - opp_count) / 4),
            ]
            region_offset += 8

    counts = [0] * 16
    for card in hand:
        for idx, tag in enumerate(tags.get(card.get("cardId"), ZERO_TAGS)):
            counts[idx] += tag
    state[58:74] = [min(n / 3, 2) for n in counts]
    visible = [c for c in characters if not c["faceDown"]]
    for s in (0, 1):
        state[74 + s] = min(sum(hp(c, 1) for c in visible if side(c["controller"]) == s) / 16, 2)
        state[76 + s] = min(sum(c["faceDown"] for c in characters if side(c["controller"]) == s) / 4, 2)
        state[78 + s] = min(sum(side(c["owner"]) == s for c in graveyard) / 12, 2)
        state[84 + s] = min(icon_totals[s] / 16, 2)

    if deck := view.get("yourDeck"):
        seen = Counter(c.get("cardId") for c in chain(
            hand, assets, graveyard, view["scoreCards"], characters, attachments
        ) if c["owner"] == you)
        remaining = 0
        deck_tags = [0] * 16
        for entry in deck["cards"]:
            cid = entry["cardId"]
            count = max(0, entry["count"] - seen[cid])
            remaining += count
            for idx, tag in enumerate(tags.get(cid, ZERO_TAGS)):
                deck_tags[idx] += count * tag
        if remaining:
            inv = f32(1 / remaining)
            state[86:102] = [n * inv for n in deck_tags]

    public_count = [0, 0]
    for card in chain(assets, graveyard, attachments, visible):
        sides = (side(card["owner"]), side(card["controller"]))
        s = 0 if 0 in sides else 1 if 1 in sides else None
        if s is not None:
            public_count[s] += 1
            color = COLORS.get((card.get("color") or "").strip().rstrip("色"))
            if color is not None:
                state[102 + 8 * s + color] += 1
    for s, count in enumerate(public_count):
        if count:
            start = 102 + 8 * s
            state[start:start + 8] = [n / count for n in state[start:start + 8]]

    if stack:
        top = stack[-1]
        threat_tags = (2, 1, 8, 3, 6)
        state[80:84] = [side(top["controller"]) == 1, *(
            tags.get(top.get("cardId"), ZERO_TAGS)[i] for i in threat_tags[:3]
        )]
        enemy_layers = 0
        targeting_us = 0
        threat = [0.0] * len(threat_tags)
        for layer in stack:
            hostile = side(layer["controller"]) == 1
            enemy_layers += hostile
            if hostile:
                targeting_us += any(t["valid"] and side(t.get("owner")) == 0
                                    for t in layer.get("targetSummaries", ()))
            layer_tags = tags.get(layer.get("cardId"), ZERO_TAGS)
            for j, idx in enumerate(threat_tags):
                threat[j] += (1.0 if hostile else -0.5) * layer_tags[idx]
        state[118:126] = [state[8], enemy_layers / len(stack), *map(clip, threat), min(targeting_us / 2, 2)]

    board = [
        known_slots(chain((c for c in chain(attachments, visible) if side(c["controller"]) == s),
                          (z["card"] for z in zones if z.get("card") and side(z["playerId"]) == s)))
        for s in (0, 1)
    ]
    state_ids = (known_slots(hand), *board, known_slots(stack))

    # Reverse insertion keeps the first match in Rust find_card's zone order.
    cards = {c["instanceId"]: c for c in chain(assets, graveyard, attachments, characters, hand)}
    stack_by_id = {layer["id"]: layer for layer in stack}
    bases, card_ids = [], []
    for action, score in zip(actions, scores):
        base = [0.0] * ACTION_BASE
        kind = action["kind"]
        if kind in ACTION_KINDS:
            base[ACTION_KINDS[kind]] = 1.0
        base[8] = clip(score / 50, -3, 3)
        source = cards.get(action.get("cardId"), {})
        cid = source.get("cardId")
        definition = definitions.get(cid, source)
        cost = next((n for n in (source.get("effectiveCost"), source.get("cost"), definition.get("cost"))
                     if n is not None), 0)
        cost = 1 if kind == "conceal" else 0 if kind in ("asset", "pass") else cost
        base[9] = min(cost / 6, 2)
        if cid is not None:
            perm = definition.get("icons", {}).get("permanent", {})
            temp = definition.get("icons", {}).get("temporary", {}) if team == view["firstTeam"] else {}
            base[10:17] = [
                *(definition["kind"] == k for k in ("character", "spell", "attachment")),
                "徽章" in definition.get("subtypes", ()),
                *((perm.get(k, 0) + temp.get(k, 0)) / 3 for k in ICONS),
            ]
            base[24:40] = tags.get(cid, ZERO_TAGS)
            base[40] = (definition.get("defense") or 0) / 5
        base[17] = clip((money - cost) / 8, -1, 2)
        target_id = action.get("targetId") or ""
        region_index = action.get("region")
        if region_index is None:
            region_index = source.get("region")
        if region_index is None and target_id.startswith("region:"):
            region_number = target_id.removeprefix("region:")
            if region_number.isascii() and region_number.isdecimal():
                region_index = int(region_number)
        if region_index is not None and 0 <= region_index < len(regions):
            region = regions[region_index]
            threshold = max(1, region["threshold"])
            icons = region["iconsByTeam"]
            base[18:23] = [
                region["points"] / 4, min(region["influence"][team] / threshold, 2),
                min(region["influence"][enemy] / threshold, 2),
                clip((icons[team]["combat"] - icons[enemy]["combat"]) / 4),
                any(c["controller"] != you and side(c["controller"]) == 0 for c in region["characters"]),
            ]
        base[23] = bool(stack)
        base[41] = source.get("faceDown", False)
        target = cards.get(target_id) or stack_by_id.get(target_id, {})
        tcid = target.get("cardId")
        base[42] = side(target.get("controller")) == 1
        if target_id in cards:
            base[43] = hp(target, 0) / 5
            if tcid is not None:
                td = definitions.get(tcid, target)
                base[44] = sum(td.get("icons", {}).get("permanent", {}).values()) / 6
                base[45] = td.get("unique", False) or td["kind"] == "attachment"
        bases.append(base)
        card_ids.append((slots.get(cid, -1), slots.get(tcid, -1)))
    return state, state_ids, bases, card_ids


def data_files(pattern):
    root = Path(pattern).expanduser()
    if root.suffix == ".json" and root.is_file():
        return [root.resolve()]
    paths = root.rglob("*") if root.is_dir() else map(Path, glob(str(root), recursive=True))
    return sorted({p.resolve() for p in paths if p.name.endswith((".jsonl", ".jsonl.gz")) and p.is_file()})


def records(path, timings=None):
    path = Path(path)
    open_text = gzip.open if path.suffix == ".gz" else open
    start = perf_counter()
    with open_text(path, "rt", encoding="utf-8") as source:
        if path.suffix == ".json":
            data = json.load(source)
            if timings is not None:
                timings["load"] += perf_counter() - start
            yield from data if isinstance(data, list) else (data,)
            return
        header = None
        for line in source:
            if line.strip():
                row = json.loads(line)
                if row.get("recordFormat") == "UWProLocalArenaEvents-v1":
                    header = row
                    continue
                if header is not None:
                    row = local_decision(header, row)
                    if row is None:
                        continue
                if timings is not None:
                    timings["load"] += perf_counter() - start
                yield row
                start = perf_counter()


def sources(paths):
    """Find decision shards and live room exports, and collect finished-room winners."""
    decisions, live, winners = [], [], {}
    for path in paths:
        with_rows = records(path)
        try:
            first = next(with_rows, {})
            if "view" in first:
                decisions.append(path)
            elif "commands" in first or "botTraces" in first:
                has_traces = False
                for row in chain((first,), with_rows):
                    if "winnerTeam" in row:
                        winners[room_key(row)] = row["winnerTeam"]
                    has_traces |= bool(row.get("botTraces"))
                if has_traces:
                    live.append(path)
        finally:
            with_rows.close()
    return decisions + live, winners


def room_key(row):
    return row.get("source", ""), row["roomId"]


def sample(row, winners=None):
    if row.get("accepted") is False or row.get("supervision") == "menu":
        return None
    view = row["view"]
    legal = row.get("legalActions", view.get("legalActions"))
    trace = row.get("search") or {}
    chosen = row.get("executedIndex", row.get("chosenIndex"))
    if chosen is not None and (type(chosen) is not int or not 0 <= chosen < len(legal)):
        raise ValueError("executedIndex or chosenIndex must identify a legal action")
    indices = trace.get("candidate_indices", ())
    if (any(type(i) is not int or not 0 <= i < len(legal) for i in indices)
            or len(set(indices)) != len(indices)):
        raise ValueError("search candidates must identify distinct legal actions")
    # shortcut: unlogged scores are neutral, use scored exports for full features.
    scores = row.get("rule_scores", row.get("ruleScores"))
    if scores is None:
        scores = [0] * len(legal)
    if len(scores) != len(legal):
        raise ValueError("row rule scores must align with legal actions")
    if (search_scores := trace.get("rule_scores")) is not None:
        if len(search_scores) != len(indices):
            raise ValueError("search rule scores must align with search candidates")
        scores = list(scores)
        for i, score in zip(indices, search_scores):
            scores[i] = score
    if trace.get("visit_probs"):
        actions = [legal[i] for i in indices]
        policy = trace["visit_probs"]
        total = sum(policy)
        if len(actions) != len(policy) or any(not 0 <= p <= 1 for p in policy) or total <= 0:
            raise ValueError("search probabilities must align with search candidates")
        policy = [p / total for p in policy]
        scores = [scores[i] for i in indices]
    elif chosen is not None:
        actions = legal
        policy = [float(i == chosen) for i in range(len(legal))]
    else:
        return None

    value = row.get("outcome")
    if value is None:
        room = room_key(row)
        winner = row.get("winnerTeam", view.get("winnerTeam"))
        if "winnerTeam" not in row and winner is None and winners:
            winner = winners.get(room)
        if winner is not None:
            value = 1.0 if row["team"] == winner else -1.0
        elif "winnerTeam" in row or (winners and room in winners):
            value = 0.0
    if value is not None and not -1 <= value <= 1:
        raise ValueError("outcome must be in [-1, 1]")
    if "root_q" in trace:
        search_value = trace["root_q"] * (1 if row["team"] == trace["value_team"] else -1)
        if not -1 <= search_value <= 1:
            raise ValueError("search root value must be in [-1, 1]")
        value = search_value if value is None else 0.6 * value + 0.4 * search_value
    return Sample(room_key(row), *extract_features(view, actions, scores), policy, value)


def iter_samples(paths, *, winners=None, include=None, timings=None):
    seen = set()
    for path in paths:
        for record in records(path, timings):
            if "view" in record:
                rows = (record,)
            else:
                context = {k: record[k] for k in ("source", "roomId", "gameIndex", "winnerTeam") if k in record}
                rows = ({**context, **trace} for trace in record.get("botTraces", ()))
            for row in rows:
                game = room_key(row)
                if include is not None and not include(game):
                    continue
                revision = row.get("revision", row.get("version", row["view"].get("version")))
                key = (*game, str(revision), row.get("seat"))
                if revision is not None and key in seen:
                    continue
                start = perf_counter()
                item = sample(row, winners)
                if timings is not None:
                    timings["featurize"] += perf_counter() - start
                if item is not None:
                    if revision is not None:
                        seen.add(key)
                    yield item
