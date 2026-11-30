#!/usr/bin/env python3
"""JSONL selfplay player for a text-only OpenAI-compatible chat endpoint."""
import argparse
from collections import Counter
from http.client import HTTPException
import json
from pathlib import Path
import random
import re
import sys
import time
from urllib.request import ProxyHandler, Request, build_opener


CATALOG = Path(__file__).resolve().parents[1] / "rust-game/data/cards.json"
PROMPT_BYTES = 8192
INSTRUCTION = "赢取地区可为本队得分，横置资产可支付费用。从以下合法动作中选一项，只回复行首的十进制编号。"
HTTP = build_opener(ProxyHandler({}))
STEPS = {"start": "开始", "prepare": "准备", "draw": "抓牌", "action": "行动", "team": "队",
         "confrontation": "对抗", "mobility": "机动", "investigation": "调查", "combat": "战斗",
         "influence": "势力", "before": "前", "after": "后", "win": "赢区", "end": "结束"}
KINDS = {"character": "角色", "spell": "法术", "attachment": "附属"}


def step_name(step):
    parts = step.split(":")
    if parts[0] == "region":
        parts[:2] = [f"地区{int(parts[1]) + 1}"]
    return "".join(STEPS.get(p, p) for p in parts)


def icons(values):
    return "/".join(str(values[k]) for k in ("investigation", "combat", "influence"))


def visible_cards(view):
    for c in view["hand"]:
        yield "手牌", c
    for r in view["regions"]:
        for c in r["characters"]:
            yield f"地区{r['index'] + 1} {c['controller']}", c
    for c in view["attachments"] + view.get("sealedCards", []):
        yield "封印" if c["kind"] == "sealed" else "附属", c
    for z in view["societyZones"] + view.get("coreZones", []):
        if z["card"]:
            yield f"{z['playerId']} {'秘社' if 'secrecy' in z else '核心'}", z["card"]
    for z in view.get("headquarters", []):
        for c in z["cards"]:
            yield z["name"], c
    for z in view.get("revealedHands", []):
        for c in z["cards"]:
            yield z["playerId"] + "展示的手牌", c
    for inspection in view.get("privateInspections", []):
        for c in inspection["cards"]:
            yield f"地区{inspection['region'] + 1} 检视", c
    if view.get("privateDeckTop"):
        yield "已知牌库顶", view["privateDeckTop"]
    for c in view["assets"] + view["graveyard"] + view["scoreCards"]:
        yield "候选牌", c


def card_line(zone, c, catalog):
    definition = catalog.get(c.get("cardId"), c)
    name = definition["name"] if zone == "手牌" else c["name"]
    parts = [f"{zone} {name}[{c['instanceId']}]"]
    if zone == "手牌":
        parts.append(c["color"] + KINDS.get(c["kind"], c["kind"]))
        if c.get("magic"):
            parts.append(c["magic"] + "领域")
        parts.append(f"{c['effectiveCost']}费" if "effectiveCost" in c else "无印刷费用")
    if c["faceDown"]:
        parts.append("背面")
    if c["exhausted"]:
        parts.append("横置")
    if "defense" in c:
        parts.append(f"调/战/势{icons(c['icons'])} 防{c['defense']}")
    for key, label in (("damage", "伤害"), ("wounds", "创伤"), ("shield", "护盾"), ("lockMarkers", "锁定")):
        if c.get(key):
            parts.append(f"{label}{c[key]}")
    rules = c.get("text")
    if rules:
        parts.append(" ".join((definition["text"] if zone == "手牌" else rules).split()))
    return " ".join(parts)


def choice_line(action, names):
    def group(ids):
        return "、".join(names[i] for i in ids) or "无"

    if "top" in action:
        return f"依序放牌库顶 {group(action['top'])} / 底 {group(action['bottom'])}"
    if "allocations" in action:
        return "分配伤害 " + "、".join(f"{names[i]}×{n}" for i, n in action["allocations"].items())
    if "amount" in action:
        return f"选择数值 {action['amount']}"
    return "选择 " + group(action["selected"])


def action_line(a, label, cards, names, regions):
    kind = a["kind"]
    source = cards.get(a.get("cardId"))
    if source:
        name = source["name"]
        reference = f"{name}[{source['instanceId']}]"
        label = label.replace(name, reference, 1) if name in label.partition("→")[0] else f"{reference} · {label}"
    parts = [{"activate": "发动 ", "play": "打出 "}.get(kind, "") + label]
    if "region" in a and regions[a["region"]]["name"] not in label:
        parts.append(f"地区{a['region'] + 1} {regions[a['region']]['name']}")
    if "targetId" in a and f"[{a['targetId']}]" not in label:
        parts.append("目标 " + names.get(a["targetId"], a["targetId"]))
    for field, title in (("selected", "选择"), ("costSelected", "支付牌")):
        if a.get(field):
            parts.append(title + " " + "、".join(names.get(i, i) for i in a[field]))
    if "amount" in a:
        parts.append(f"数量{a['amount']}")
    if kind in ("pass", "asset", "inspect-hidden"):
        parts.append("0费")
    elif kind == "conceal" and "费用" not in label:
        parts.append("支付1")
    elif kind in ("play", "deploy", "reveal") and source:
        if "effectiveCost" in source:
            parts.append(f"手牌费用{source['effectiveCost']}")
        elif "cost" in source:
            parts.append(f"印刷费用{source['cost']}")
        else:
            parts.append("费用见卡文")
    elif kind == "activate" and "费用" not in label and "支付" not in label:
        clauses = re.findall(r"(?:^|[\n；])\s*(【?(?:(?:快速|手牌|墓地)行动|行动)[^：:\n；]*?)\s*[：:]",
                             (source or {}).get("text", ""))
        parts.append("卡文 " + " / ".join(clauses) if clauses else "发动费用见卡文")
    return " ".join(parts)


def position(packet, catalog):
    v, legal = packet["view"], packet["legal"]
    choice = v["pendingChoice"]
    heading = [f"你是{v['you']}，第{v['turn']}回合 {STEPS[v['phase']]}·{step_name(v['step'])}。"
               f"先手队{v['firstTeam']}，行动队{v['activeTeam']}，优先队{v['priorityTeam']}，胜分{v['winScore']}。"]
    ready = Counter(c["controller"] for c in v["assets"] if not c["exhausted"])
    for p in v["players"]:
        heading.append(f"{p['id']} 队{p['team']} {p['score']}分 手牌{p['handCount']} 牌库{p['deckCount']}"
                       f" 可用资源{ready[p['id']] + p.get('stepResources', 0)} 名誉{p.get('honor', 0)}"
                       + (" 已淘汰" if p["eliminated"] else ""))
    rows = list(visible_cards(v))
    names = {c["instanceId"]: f"{c['name']}[{c['instanceId']}]" for _, c in rows}
    details = []
    for r in v["regions"]:
        key, place = f"region:{r['index']}", f"地区{r['index'] + 1} {r['name']}"
        names[r["id"]] = names[key] = place
        heading.append(f"{place} {r['points']}分 门槛{r['threshold']} "
                       f"势力标志{r['influence'][0]}/{r['influence'][1]}（队0/1） "
                       f"调/战/势 {icons(r['iconsByTeam'][0])} 对 {icons(r['iconsByTeam'][1])}"
                       + (" 已摧毁" if r.get("destroyed") else "")
                       + (" 跳过对抗" if r["skipConfrontation"] else ""))
        if r["cardId"]:
            details.append((key, f"{place} " + " ".join(catalog[r["cardId"]]["text"].split())))
    for z in v["societyZones"]:
        names[z["id"]] = z["playerId"] + "的秘社"
        if z["exposure"] or z["secrecy"]:
            heading.append(f"{names[z['id']]} 暴露{z['exposure']} 隐秘{z['secrecy']}")
    if v["stack"]:
        heading.append("待结算 " + v["stack"][-1]["label"])
    if choice:
        count = f"（选{choice['min']}至{choice['max']}项）" if "min" in choice and "max" in choice else ""
        damage = f" 共{choice['amount']}点" if choice["kind"] == "damage" else ""
        heading.append(f"待选 {choice['title']}{count}。{choice['description']}{damage}")
        counts = Counter(o["label"] for o in choice["options"])
        for o in choice["options"]:
            names[o["id"]] = o["label"] + (f"[{o['id']}]" if counts[o["label"]] > 1 else "")
            if "card" in o:
                rows.append(("待选牌", o["card"]))
        rows.extend(("待选预览", c) for c in choice.get("previewCards", []))
        lines = [choice_line(a, names) for a in legal]
    else:
        cards = {c["instanceId"]: c for _, c in rows}
        lines = [action_line(a, hint["label"], cards, names, v["regions"])
                 for a, hint in zip(legal, v["legalActions"])]

    relevant = {i for a in legal for field in ("selected", "costSelected", "top", "bottom", "allocations")
                for i in a.get(field, [])}
    for a in legal:
        relevant.update(a[k] for k in ("cardId", "targetId") if k in a)
        if "region" in a:
            relevant.add(f"region:{a['region']}")
    if choice:
        relevant.update(o["card"]["instanceId"] for o in choice["options"] if "card" in o and o["id"] in relevant)
    seen = set()
    for zone, c in rows:
        i = c["instanceId"]
        if zone == "待选预览":
            relevant.add(i)
        face = (i, c.get("cardId"))
        if face not in seen and (zone != "候选牌" or i in relevant):
            if "hostId" in c:
                zone = f"{c['controller']} {zone}于{names.get(c['hostId'], c['hostId'])}"
            details.append((i, card_line(zone, c, catalog)))
            seen.add(face)
    return "\n".join(heading), details, relevant, {i: " ".join(s.split()) for i, s in enumerate(lines)}


def shorten(line, limit):
    data = line.encode()
    if len(data) <= limit:
        return line
    # shortcut: 超长的单个组合保留首尾，需要逐张比较时改用选项索引表。
    half = (limit - len("…".encode())) // 2
    return data[:half].decode(errors="ignore") + "…" + data[-half:].decode(errors="ignore")


def pages(menu, capacity):
    page = {}
    used = 0
    for i, label in menu.items():
        size = len(f"{i}. {label}\n".encode())
        if page and used + size > capacity:
            yield page
            page, used = {}, 0
        page[i] = label
        used += size
    if page:
        yield page


def prompt_for(heading, details, relevant, page):
    menu = "\n".join(f"{i}. {label}" for i, label in page.items())
    end = f"{INSTRUCTION}\n{menu}"
    room = PROMPT_BYTES - len(f"{heading}\n{end}".encode())
    if sum(len(s.encode()) + 1 for _, s in details) > room:
        details = [(i, s) for i, s in details if i in relevant]
    kept = [heading]
    for _, line in details:
        size = len(line.encode()) + 1
        if size <= room:
            kept.append(line)
            room -= size
    return "\n".join([*kept, end])


def query(args, prompt):
    body = {"model": args.model, "messages": [{"role": "user", "content": prompt}],
            "temperature": args.temperature, "max_tokens": 16, "stream": False,
            "chat_template_kwargs": {"enable_thinking": False}}
    req = Request(args.base_url.rstrip("/") + "/chat/completions",
                  data=json.dumps(body, ensure_ascii=False).encode(), headers={"Content-Type": "application/json"})
    with HTTP.open(req, timeout=args.timeout) as response:
        result = json.load(response)
        if "error" in result:
            raise HTTPException(str(result["error"]))
        return result["choices"][0]["message"]["content"]


def choose(heading, details, relevant, menu, ask, calls, log_prompts=False):
    if len(menu) == 1:
        return 0
    heading = shorten(heading, PROMPT_BYTES // 2)
    capacity = PROMPT_BYTES - len(f"{heading}\n{INSTRUCTION}\n".encode())
    if sum(len(f"{i}. {s}\n".encode()) for i, s in menu.items()) > capacity:
        capacity -= min(1024, sum(len(s.encode()) + 1 for i, s in details if i in relevant))
        # Two finalists must fit together even when a single compound choice lists a whole deck.
        menu = {i: shorten(s, capacity // 2 - len(f"{i}. \n".encode())) for i, s in menu.items()}
    while True:
        winners = {}
        for page in pages(menu, capacity):
            prompt = prompt_for(heading, details, relevant, page)
            call = {"prompt_bytes": len(prompt.encode()), "reply": None}
            if log_prompts:
                call["prompt"] = prompt
            calls.append(call)
            reply = call["reply"] = ask(prompt)
            if not isinstance(reply, str) or not re.fullmatch(r"[0-9]+", reply.strip()):
                raise ValueError(f"回复不是单个编号 {reply!r:.80}")
            index = int(reply)
            if index not in page:
                raise ValueError(f"编号{index}不在本次候选内")
            winners[index] = page[index]
        if len(winners) == 1:
            return index
        menu = winners


def play(packet, catalog, args):
    start = time.monotonic()
    heading, details, relevant, menu = position(packet, catalog)
    calls = []
    error = None
    try:
        index = choose(heading, details, relevant, menu, lambda p: query(args, p), calls, args.log_prompts)
    except (ValueError, KeyError, IndexError, TypeError, OSError, HTTPException) as exc:
        if args.stop_on_http_error and isinstance(exc, (OSError, HTTPException)):
            stamp = time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime())
            raise SystemExit(f"{stamp} Strata 请求失败 p{packet['seat']}：{exc}")
        index, error = 0, str(exc)
        print(f"p{packet['seat']} 选用固定编号0：{' '.join(error.splitlines())}", file=sys.stderr, flush=True)
    if args.log:
        choice = packet["view"]["pendingChoice"]
        row = {"seat": packet["seat"], "turn": packet["view"]["turn"], "step": packet["view"]["step"],
               "version": packet["view"]["version"], "legal_count": len(menu),
               "chosen": packet["legal"][index], "choice_kind": choice["kind"] if choice else None,
               **(calls[-1] if calls else {"prompt_bytes": 0, "reply": None}), "index": index, "action": menu[index],
               "elapsed_ms": round((time.monotonic() - start) * 1000, 2)}
        if len(calls) > 1:
            row["calls"] = calls
            row["total_prompt_bytes"] = sum(c["prompt_bytes"] for c in calls)
        if error is not None:
            row["error"] = error
        print(json.dumps(row, ensure_ascii=False), file=args.log, flush=True)
    return index


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--base-url", default="http://127.0.0.1:18080/v1")
    parser.add_argument("--model", default="qwen3.8-flash-next-iq3_xxs")
    parser.add_argument("--temperature", type=float, default=0.0)
    parser.add_argument("--timeout", type=float, default=120, help="HTTP timeout in seconds (default 120)")
    parser.add_argument("--seat", type=int, choices=range(4), help="model seat; other seats draw uniform random indices")
    parser.add_argument("--stop-on-http-error", action="store_true", help="exit on API or transport failure")
    parser.add_argument("--log", type=argparse.FileType("a", encoding="utf-8", errors="backslashreplace"),
                        help="append one JSON line per move")
    parser.add_argument("--log-prompts", action="store_true", help="include exact private prompts in the move log")
    args = parser.parse_args()
    data = json.loads(CATALOG.read_text(encoding="utf-8"))
    catalog = {c["id"]: c for c in data["cards"] + data["societies"]}
    rng = None
    for line in sys.stdin:
        packet = json.loads(line)
        if args.seat is None or packet["seat"] == args.seat:
            index = play(packet, catalog, args)
        else:
            if rng is None:
                rng = random.Random(f"{packet['view']['roomId']}/{packet['seat']}")
            index = rng.randrange(len(packet["legal"]))
        print(json.dumps({"index": index}), flush=True)


if __name__ == "__main__":
    main()
