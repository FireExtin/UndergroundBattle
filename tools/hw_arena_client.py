#!/usr/bin/env python3
"""Open-HW Bot Arena Client: connects any external AI (via stdio JSONL or Python hook)
to a live Hidden World server (Standard or Master AI) and records full training trajectories.
Uses HTTP Keep-Alive + zero redundant GET /state calls. Zero external dependencies (Python 3.9+ stdlib)."""

import argparse
import http.client
import json
import random
import re
import secrets
import subprocess
import sys
import time
import uuid
from collections import Counter
from math import ceil
from pathlib import Path
from urllib.parse import urlparse

from arena_records import redact_bot_trace

SHARED_PRESETS = [
    "veil-sanctuary",
    "hunters-return",
    "mist-court",
    "clock-watch",
    "rb-sacrifice",
    "bg-suppression",
]


class KeepAliveClient:
    """Minimal stdlib HTTP/HTTPS Keep-Alive JSON client with auto-reconnect."""

    def __init__(self, base_url, timeout=45):
        parsed = urlparse(base_url.rstrip("/"))
        self.scheme = parsed.scheme or "http"
        self.host = parsed.hostname or "127.0.0.1"
        self.port = parsed.port or (443 if self.scheme == "https" else 80)
        self.base_path = parsed.path.rstrip("/")
        self.timeout = timeout
        self.conn = None

    def _connect(self):
        if self.conn is not None:
            try:
                self.conn.close()
            except Exception:
                pass
        if self.scheme == "https":
            self.conn = http.client.HTTPSConnection(self.host, self.port, timeout=self.timeout)
        else:
            self.conn = http.client.HTTPConnection(self.host, self.port, timeout=self.timeout)

    def request(self, method, path, body=None, token=None):
        full_path = self.base_path + path
        headers = {"Accept": "application/json", "Connection": "keep-alive"}
        data = None
        if body is not None:
            data = json.dumps(body, ensure_ascii=False).encode("utf-8")
            headers["Content-Type"] = "application/json"
            headers["Content-Length"] = str(len(data))
        if token:
            headers["Authorization"] = f"Bearer {token}"

        for attempt in range(2):
            if self.conn is None:
                self._connect()
            try:
                self.conn.request(method, full_path, body=data, headers=headers)
                resp = self.conn.getresponse()
                raw = resp.read().decode("utf-8", errors="replace")
                parsed = json.loads(raw) if raw else None
                if resp.status not in (502, 503, 504) or attempt == 1:
                    return resp.status, parsed
            except (http.client.HTTPException, OSError):
                self._connect()
                if attempt == 1:
                    raise

    def close(self):
        if self.conn is not None:
            try:
                self.conn.close()
            except Exception:
                pass
            self.conn = None


def fallback_choice(choice):
    """Safe legal fallback when external bot returns {} or omits fields for a pendingChoice."""
    kind = choice.get("kind", "")
    opts = choice.get("options") or []
    ids = [o["id"] for o in opts]
    if kind in ("order", "investigation"):
        return {"top": ids, "bottom": []}
    if kind == "damage":
        amount = int(choice.get("amount") or 0)
        alloc = {}
        if ids and amount > 0:
            alloc[ids[0]] = amount
        return {"allocations": alloc}
    if kind in ("guessCost", "import20-xg20-number"):
        return {"amount": int(choice.get("min") or 2)}
    if kind == "mulligan":
        return {"selected": []}
    if kind == "trigger" and choice.get("allowDecline") and ids == ["accept"]:
        return {"selected": ["accept"]}
    mn = int(choice.get("min") if choice.get("min") is not None else 1)
    mx = int(choice.get("max") if choice.get("max") is not None else len(ids))
    take = min(max(mn, 0), mx, len(ids))
    return {"selected": ids[:take]}


class StdioBotBridge:
    """Runs an external bot command over newline-delimited JSON stdin/stdout."""

    def __init__(self, cmd):
        self.proc = subprocess.Popen(
            cmd,
            shell=True,
            stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,
            stderr=sys.stderr,
            text=True,
            bufsize=1,
        )

    def ask(self, payload):
        self.proc.stdin.write(json.dumps(payload, ensure_ascii=False) + "\n")
        self.proc.stdin.flush()
        line = self.proc.stdout.readline()
        if not line:
            raise RuntimeError("External bot exited unexpectedly")
        return json.loads(line)

    def close(self):
        if self.proc.poll() is None:
            try:
                if self.proc.stdin:
                    self.proc.stdin.close()
                self.proc.wait(timeout=3)
            except Exception:
                self.proc.kill()


class RandomFallbackBot:
    """Simple built-in baseline if --cmd is omitted."""

    def __init__(self, seed):
        self.rng = random.Random(seed)

    def ask(self, payload):
        if payload["type"] == "choice":
            return fallback_choice(payload["choice"])
        actions = payload["legalActions"]
        non_pass = [i for i, a in enumerate(actions) if a.get("kind") != "pass"]
        return {"index": self.rng.choice(non_pass) if non_pass else 0}


def strip_legal_to_action(legal):
    """Build clean Game Action payload from a LegalAction entry."""
    action = {k: v for k, v in legal.items() if k not in ("id", "label", "description", "amountRange")}
    if "amountRange" in legal and "amount" not in action:
        action["amount"] = legal["amountRange"]["min"]
    return action


def extract_view(resp):
    """POST /commands returns RoomView directly (or wrapped in {view} on some error codes)."""
    if not isinstance(resp, dict):
        return None
    if "version" in resp and "players" in resp:
        return resp
    if isinstance(resp.get("view"), dict):
        return resp["view"]
    return None


def load_custom_deck(http_client, deck_file="", deck_code=""):
    """Load a custom constructed DeckDraft from JSON file or HW1: deck code (fetches live catalog versions)."""
    st, cat = http_client.request("GET", "/api/catalog")
    if st != 200 or not cat:
        raise RuntimeError(f"GET /api/catalog failed: HTTP {st}")
    base = {
        "id": "arena-custom",
        "name": "约架自定义牌组",
        "description": "Loaded by hw_arena_client",
        "societyId": None,
        "rulesVersion": cat["rulesVersion"],
        "cardPoolVersion": cat["cardPoolVersion"],
        "engineVersion": cat["engineVersion"],
        "updatedAt": "",
    }
    if deck_code:
        m = re.match(r"^HW1:([\w-]*):([\w-]*):(.+)$", deck_code.strip())
        if not m:
            raise RuntimeError("Invalid HW1 deck code format; expected HW1:<society>:<core>:<card>*<count>,...")
        soc, core, items = m.groups()
        cards = []
        for tok in items.split(","):
            em = re.match(r"^([\w-]+)\*(\d+)$", tok.strip())
            if not em:
                raise RuntimeError(f"Invalid HW1 card entry: {tok}")
            cards.append({"cardId": em.group(1), "count": int(em.group(2))})
        base["societyId"] = soc or None
        if core:
            base["coreCardId"] = core
        base["cards"] = cards
        return base
    raw = json.loads(Path(deck_file).read_text(encoding="utf-8"))
    if isinstance(raw, str) and raw.strip().startswith("HW1:"):
        return load_custom_deck(http_client, deck_code=raw.strip())
    base.update({k: v for k, v in raw.items() if v is not None})
    return base


def play_one_game(args, http_client, bot, game_idx, rng, custom_deck=None, custom_opp_deck=None):
    my_deck = custom_deck if custom_deck is not None else (
        rng.choice(SHARED_PRESETS) if args.my_deck == "random" else args.my_deck
    )
    my_deck_label = "custom" if isinstance(my_deck, dict) else my_deck
    opp_deck = custom_opp_deck if custom_opp_deck is not None else (
        my_deck if args.opp_deck == "mirror" else (
            rng.choice(SHARED_PRESETS) if args.opp_deck == "random" else args.opp_deck
        )
    )
    opp_deck_label = "custom" if isinstance(opp_deck, dict) else opp_deck

    pair = game_idx // 2 if args.swap_sides else game_idx
    capacity = 2 if args.mode == "duel" else 4
    seed = args.game_seed + pair if args.game_seed is not None else None
    seat = args.my_seat
    first_team = args.first_team
    if args.swap_sides:
        seat = ((seat or 0) + (game_idx % 2) * (capacity // 2)) % capacity
        first_team = pair % 2 if first_team is None else first_team

    match_body = {
        "ticket": secrets.token_hex(32),
        "name": args.name,
        "mode": args.mode,
        "deck": my_deck,
        "botDeck": opp_deck,
        "botDifficulty": args.opponent,
        "allowBots": True,
        "botAfterSeconds": 0,
    }
    if seed is not None:
        match_body["gameSeed"] = seed
    if seat is not None:
        match_body["mySeat"] = seat
    if first_team is not None:
        match_body["firstTeam"] = first_team

    st, data = http_client.request("POST", "/api/match", match_body)
    if st != 200 or not data or "ticket" not in data:
        raise RuntimeError(f"POST /api/match failed: HTTP {st}")
    ticket = data["ticket"]

    matched = None
    for _ in range(30):
        st, poll = http_client.request("GET", f"/api/match/{ticket}")
        if st == 200 and poll and poll.get("status") == "matched":
            matched = poll
            break
        time.sleep(0.2)
    if not matched:
        raise RuntimeError("Match ticket did not match in time")

    room_id = matched["roomId"]
    token = matched["token"]
    seat = matched["seat"]
    view = matched.get("view")
    traces = []
    steps = 0

    def refresh_state():
        s, v = http_client.request("GET", f"/api/rooms/{room_id}/state", token=token)
        if s != 200 or not v:
            raise RuntimeError(f"GET state failed: HTTP {s}")
        return v

    def send_command(version, session_action):
        cmd = {
            "commandId": str(uuid.uuid4()),
            "expectedVersion": version,
            "action": session_action,
        }
        return http_client.request("POST", f"/api/rooms/{room_id}/commands", cmd, token=token)

    if not view:
        view = refresh_state()

    for _ in range(args.max_steps):
        if view.get("status") == "finished":
            break

        version = view["version"]
        my_player = next((p for p in view["players"] if p["id"] == view["you"]), None)
        my_team = my_player["team"] if my_player else 0
        pending = view.get("pendingChoice")
        rw = view.get("responseWindow")
        legal = view.get("legalActions") or []

        # Case A: Pending choice belonging to us
        if pending and pending.get("playerId") == view["you"]:
            choose_action = next((a for a in legal if a.get("kind") == "choose"), None)
            if not choose_action:
                time.sleep(0.15)
                view = refresh_state()
                continue
            t0 = time.perf_counter()
            reply = bot.ask({"type": "choice", "view": view, "choice": pending}) or {}
            think_ms = (time.perf_counter() - t0) * 1000.0
            fb = fallback_choice(pending)
            act = {"kind": "choose", "choiceId": pending["id"]}
            if "allocations" in reply or "allocations" in fb:
                act["allocations"] = reply.get("allocations", fb.get("allocations", {}))
            elif "top" in reply or "top" in fb:
                act["top"] = reply.get("top", fb.get("top", []))
                act["bottom"] = reply.get("bottom", fb.get("bottom", []))
            elif "amount" in reply or "amount" in fb:
                act["amount"] = reply.get("amount", fb.get("amount", 0))
            else:
                act["selected"] = reply.get("selected", fb.get("selected", []))

            st, res = send_command(version, {"kind": "game", "action": act})
            if st == 200:
                traces.append({
                    "roomId": room_id, "gameIndex": game_idx, "mode": args.mode,
                    "myDeck": my_deck_label, "oppDeck": opp_deck_label, "opponent": args.opponent,
                    "turn": view.get("turn"), "phase": view.get("phase"), "step": view.get("step"),
                    "seat": seat, "team": my_team, "decisionType": "choice",
                    "view": view, "choice": pending, "chosenAction": act, "thinkMs": round(think_ms, 2),
                    "fallback": not fb.keys() <= reply.keys(),
                })
                steps += 1
                view = extract_view(res) or refresh_state()
            elif st == 409:
                view = extract_view(res) or refresh_state()
            else:
                raise RuntimeError(f"Choice command rejected: HTTP {st}")
            continue

        # Case B: Response window decision
        if rw:
            member = next((m for m in rw.get("members", []) if m["playerId"] == view["you"]), None)
            if member and member["status"] == "undecided":
                if not rw.get("canBegin"):
                    st, res = send_command(version, {"kind": "passResponse", "windowId": rw["id"]})
                    view = extract_view(res) or refresh_state()
                    steps += 1
                    continue
                intent_id = str(uuid.uuid4())
                st, res = send_command(version, {"kind": "beginResponse", "windowId": rw["id"], "intentId": intent_id})
                view = extract_view(res) or refresh_state()
                if st != 200:
                    continue
                version = view["version"]
                rw = view.get("responseWindow")
                legal = view.get("legalActions") or []

            member = next((m for m in (rw or {}).get("members", []) if m["playerId"] == view["you"]), None)
            if rw and member and member["status"] == "composing" and rw.get("myIntentId"):
                playable = [a for a in legal if a.get("kind") not in ("choose", "restart", "deck", "ready", "start", "inspect-hidden")]
                if not playable:
                    st, res = send_command(version, {"kind": "cancelAndPass", "windowId": rw["id"], "intentId": rw["myIntentId"]})
                    view = extract_view(res) or refresh_state()
                    steps += 1
                    continue
                t0 = time.perf_counter()
                reply = bot.ask({"type": "action", "view": view, "legalActions": playable}) or {}
                think_ms = (time.perf_counter() - t0) * 1000.0
                idx = int(reply.get("index", 0))
                used_fallback = "index" not in reply or not 0 <= idx < len(playable)
                if used_fallback:
                    idx = 0
                picked = playable[idx]
                if picked.get("kind") == "pass":
                    session_act = {"kind": "cancelAndPass", "windowId": rw["id"], "intentId": rw["myIntentId"]}
                else:
                    session_act = {
                        "kind": "submitResponse",
                        "windowId": rw["id"],
                        "intentId": rw["myIntentId"],
                        "action": strip_legal_to_action(picked),
                    }
                st, res = send_command(version, session_act)
                if st == 200:
                    traces.append({
                        "roomId": room_id, "gameIndex": game_idx, "mode": args.mode,
                        "myDeck": my_deck_label, "oppDeck": opp_deck_label, "opponent": args.opponent,
                        "turn": view.get("turn"), "phase": view.get("phase"), "step": view.get("step"),
                        "seat": seat, "team": my_team, "decisionType": "response",
                        "view": view, "legalActions": playable, "chosenIndex": idx,
                        "chosenAction": picked, "thinkMs": round(think_ms, 2), "fallback": used_fallback,
                    })
                    steps += 1
                    view = extract_view(res) or refresh_state()
                elif st == 409:
                    view = extract_view(res) or refresh_state()
                else:
                    raise RuntimeError(f"Response command rejected: HTTP {st}")
                continue

        # Case C: Normal action window
        playable = [a for a in legal if a.get("kind") not in ("choose", "restart", "deck", "ready", "start", "inspect-hidden")]
        if not playable:
            time.sleep(0.15)
            view = refresh_state()
            continue

        if len(playable) == 1:
            idx, think_ms = 0, 0.0
        else:
            t0 = time.perf_counter()
            reply = bot.ask({"type": "action", "view": view, "legalActions": playable}) or {}
            think_ms = (time.perf_counter() - t0) * 1000.0
            idx = int(reply.get("index", 0))
            used_fallback = "index" not in reply or not 0 <= idx < len(playable)
            if used_fallback:
                idx = 0

        picked = playable[idx]
        st, res = send_command(version, {"kind": "game", "action": strip_legal_to_action(picked)})
        if st == 200:
            if len(playable) > 1:
                traces.append({
                    "roomId": room_id, "gameIndex": game_idx, "mode": args.mode,
                    "myDeck": my_deck_label, "oppDeck": opp_deck_label, "opponent": args.opponent,
                    "turn": view.get("turn"), "phase": view.get("phase"), "step": view.get("step"),
                    "seat": seat, "team": my_team, "decisionType": "action",
                    "view": view, "legalActions": playable, "chosenIndex": idx,
                    "chosenAction": picked, "thinkMs": round(think_ms, 2), "fallback": used_fallback,
                })
            steps += 1
            view = extract_view(res) or refresh_state()
            if args.verbose and steps % 25 == 0:
                print(f"  [game {game_idx + 1}] step={steps} turn={view.get('turn')} phase={view.get('phase')}", flush=True)
        elif st == 409:
            view = extract_view(res) or refresh_state()
        else:
            raise RuntimeError(f"Game command rejected: HTTP {st}")

    finished = view.get("status") == "finished"
    winner = view.get("winnerTeam")
    my_player = next((p for p in (view or {}).get("players", []) if p["id"] == (view or {}).get("you")), None)
    my_team = my_player["team"] if my_player else 0
    outcome = (0 if winner is None else 1 if winner == my_team else -1) if finished else None
    if not finished:
        traces.clear()
    for rec in traces:
        rec.update(source=args.source, revision=str(rec["view"]["version"]), winnerTeam=winner, outcome=outcome,
                   accepted=True, executedIndex=rec.get("chosenIndex"))
        redact_bot_trace(rec)


    if args.replay_dir and finished:
        st, rep = http_client.request("GET", f"/api/rooms/{room_id}/replay", token=token)
        if st == 200 and rep:
            rdir = Path(args.replay_dir)
            rdir.mkdir(parents=True, exist_ok=True)
            (rdir / f"game-{game_idx:04d}-{room_id}.json").write_text(
                json.dumps(rep, ensure_ascii=False), encoding="utf-8"
            )

    bot_traces = []
    if args.bot_trace_out and finished:
        st_bt, bt = http_client.request("GET", f"/api/rooms/{room_id}/bot-traces", token=token)
        if st_bt != 200 or not isinstance(bt, list):
            raise RuntimeError(f"GET bot-traces failed: HTTP {st_bt}")
        for rec in bt:
            rec["gameIndex"] = game_idx
            rec["source"] = args.source
            rec["revision"] = str(rec["version"])
            rec["winnerTeam"] = winner
            rec["outcome"] = 0 if winner is None else (1 if winner == rec.get("team") else -1)
            bot_traces.append(redact_bot_trace(rec))

    return {
        "roomId": room_id, "myDeck": my_deck_label, "oppDeck": opp_deck_label,
        "turn": view.get("turn", 0), "outcome": outcome, "seat": seat, "seed": seed, "steps": steps,
        "samples": len(traces), "traces": traces, "botTraces": bot_traces,
    }


def main():
    p = argparse.ArgumentParser(description="Open-HW Cross-Repo AI Arena Client & Trajectory Recorder")
    p.add_argument("--server", default="http://8.145.46.171:8090", help="Server base URL")
    p.add_argument("--name", default="UWProBot", help="External bot display name")
    p.add_argument("--mode", choices=["duel", "teams"], default="duel")
    p.add_argument("--opponent", choices=["standard", "master"], default="master")
    p.add_argument("--my-deck", default="random", help="Preset deck ID or 'random'")
    p.add_argument("--my-deck-file", default="", help="Custom constructed deck JSON file (or file containing HW1:...)")
    p.add_argument("--my-deck-code", default="", help="Custom constructed deck HW1:... code (any 50+ legal cards + society)")
    p.add_argument("--opp-deck", default="mirror", help="Preset deck ID, 'mirror', or 'random'")
    p.add_argument("--opp-deck-file", default="", help="Custom opponent constructed deck JSON file (or file containing HW1:...)")
    p.add_argument("--opp-deck-code", default="", help="Custom opponent constructed deck HW1:... code (any 50+ legal cards + society)")
    p.add_argument("--games", type=int, default=2, help="Number of games to play")
    p.add_argument("--seed", type=int, default=2026, help="Deck sampling seed")
    p.add_argument("--game-seed", type=int, default=None, help="Fixed engine RNG seed for the first game or pair")
    p.add_argument("--swap-sides", action="store_true", help="Play pairs with the same seed and decks in opposite seats")
    p.add_argument("--source", help="Arena source identity for deduplication, such as aliyun or sites")
    p.add_argument("--my-seat", type=int, default=None, help="External bot seat (0–1 in duel, 0–3 in teams)")
    p.add_argument("--first-team", type=int, choices=[0, 1], default=None, help="Fixed first-mover team (0 or 1)")
    p.add_argument("--max-steps", type=int, default=1500)
    p.add_argument("--cmd", default="", help="External stdio JSONL bot command (omit for built-in random bot)")
    p.add_argument("--out", default="", help="Output trajectory JSONL file path")
    p.add_argument("--bot-trace-out", default="", help="Output Master AI search-trace JSONL file path (fetched after game finish)")
    p.add_argument("--replay-dir", default="", help="Optional directory to save finished server replay JSONs")
    p.add_argument("--verbose", action="store_true", help="Print progress every 25 steps")
    args = p.parse_args()
    capacity = 2 if args.mode == "duel" else 4
    if args.games < 1 or args.max_steps < 1 or (args.swap_sides and args.games % 2):
        p.error("--games and --max-steps must be positive, and --swap-sides needs an even game count")
    if args.my_seat is not None and not 0 <= args.my_seat < capacity:
        p.error("--my-seat is outside the selected mode")
    if args.swap_sides and args.game_seed is None:
        args.game_seed = random.Random(args.seed).getrandbits(52)
    if args.game_seed is not None and not 0 <= args.game_seed + args.games < 1 << 53:
        p.error("--game-seed and its offsets must fit the shared JSON safe-integer range")

    http_client = KeepAliveClient(args.server)
    custom_deck = load_custom_deck(http_client, args.my_deck_file, args.my_deck_code) if (args.my_deck_file or args.my_deck_code) else None
    custom_opp_deck = load_custom_deck(http_client, args.opp_deck_file, args.opp_deck_code) if (args.opp_deck_file or args.opp_deck_code) else None
    args.source = args.source or f"{http_client.host}:{http_client.port}"
    bot = StdioBotBridge(args.cmd) if args.cmd else None
    wins = losses = draws = truncated = total_samples = total_steps = 0
    timings = []
    coverage = Counter()
    started = time.perf_counter()
    out_fh = open(args.out, "a", encoding="utf-8") if args.out else None
    bt_fh = open(args.bot_trace_out, "a", encoding="utf-8") if args.bot_trace_out else None

    try:
        for i in range(args.games):
            t0 = time.perf_counter()
            pair = i // 2 if args.swap_sides else i
            rng = random.Random(args.seed + pair)
            res = play_one_game(args, http_client, bot or RandomFallbackBot(args.seed + pair), i, rng,
                                custom_deck=custom_deck, custom_opp_deck=custom_opp_deck)
            dt = time.perf_counter() - t0
            if res["outcome"] is None:
                truncated += 1
                tag = "TRUNCATED"
            elif res["outcome"] > 0:
                wins += 1
                tag = "WIN "
            elif res["outcome"] < 0:
                losses += 1
                tag = "LOSS"
            else:
                draws += 1
                tag = "DRAW"
            total_samples += res["samples"]
            total_steps += res["steps"]
            for rec in res["traces"]:
                coverage[rec["decisionType"]] += 1
                timings.append(rec["thinkMs"])
            if out_fh:
                for rec in res["traces"]:
                    out_fh.write(json.dumps(rec, ensure_ascii=False) + "\n")
                out_fh.flush()
            if bt_fh:
                for rec in res.get("botTraces", []):
                    bt_fh.write(json.dumps(rec, ensure_ascii=False) + "\n")
                bt_fh.flush()
            print(
                f"[{i + 1}/{args.games}] {tag} vs {args.opponent} | deck={res['myDeck']} vs {res['oppDeck']} "
                f"| seat={res['seat']} seed={res['seed']} turns={res['turn']} samples={res['samples']} | {dt:.1f}s",
                flush=True,
            )
    finally:
        if out_fh:
            out_fh.close()
        if bt_fh:
            bt_fh.close()
        if bot:
            bot.close()
        http_client.close()

    total = wins + losses + draws
    wr = (wins * 100.0 / total) if total else 0.0
    elapsed = time.perf_counter() - started
    timings.sort()
    latency = (" ".join(f"think_p{percent}={timings[ceil(len(timings) * percent / 100) - 1]:.2f}ms"
                        for percent in (50, 95)) if timings else "think=n/a")
    print(f"=== {args.mode}: {wins}W-{losses}L-{draws}D ({wr:.1f}%), {truncated} truncated, "
          f"{total * 60 / elapsed:.2f} finished/min, {total_steps / elapsed:.2f} actions/s, "
          f"{total_samples} samples {dict(coverage)}, {latency} ===")


if __name__ == "__main__":
    main()
