#!/usr/bin/env python3
"""Run with the path to a built selfplay binary. No model required."""
from http.server import BaseHTTPRequestHandler, HTTPServer
import json
from pathlib import Path
import re
import runpy
import shlex
import subprocess
import sys
import tempfile
import threading


PLAYER = Path(__file__).with_name("selfplay-llm-player.py").resolve()


def prompt_limits():
    adapter = runpy.run_path(str(PLAYER))
    names = {"a": "甲", "b": "乙"}
    label = adapter["choice_line"]
    assert label({"top": ["b", "a"], "bottom": []}, names) == "依序放牌库顶 乙、甲 / 底 无"
    assert label({"allocations": {"b": 2, "a": 1}}, names) == "分配伤害 乙×2、甲×1"
    assert label({"amount": 4294967295}, names) == "选择数值 4294967295"
    seen = set()

    def last_number(prompt):
        assert len(prompt.encode()) <= adapter["PROMPT_BYTES"]
        assert "目标的卡文" in prompt and "无关卡文" not in prompt
        indices = list(map(int, re.findall(r"^(\d+)\. ", prompt, re.M)))
        seen.update(indices)
        return str(indices[-1])

    menu = {i: f"派遣角色{i} → 地区1 支付3" for i in range(425)}
    menu[424] = "依序放回：" + "长卡名、" * 1000
    details = [("a", "目标的卡文"), ("b", "无关卡文" * 1000)]
    calls = []
    winner = adapter["choose"]("测试局面", details, {"a"}, menu, last_number, calls)
    assert len(calls) > 1 and winner == 424 and seen == set(menu)


class FakeChat(BaseHTTPRequestHandler):
    def do_POST(self):
        if self.path != "/v1/chat/completions":
            self.send_error(404)
            return
        body = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
        prompt = body["messages"][0]["content"]
        options = re.findall(r"^(\d+)\. (.+)$", prompt, re.M)
        replies = ["没有编号", "999999"]
        if len(self.server.calls) < len(replies):
            reply = replies[len(self.server.calls)]
        elif prompt.startswith("你是p0"):
            regions = re.findall(r"^地区\d+ (\S+) .*?调/战/势 \d+/\d+/(\d+) 对", prompt, re.M)
            by_influence = [name for name, _ in sorted(regions, key=lambda r: int(r[1]))]
            moves = [i for i, label in options if "建立资产" in label]
            moves.extend(i for place in by_influence for i, label in options
                         if label.startswith("秘密派遣") and f"→ {place}" in label)
            reply = next(iter(moves), options[0][0])
        else:
            reply = options[0][0]
        self.server.calls.append((body, reply))
        self.send_response(200)
        self.send_header("Content-Type", "application/json")
        self.end_headers()
        self.wfile.write(json.dumps({"choices": [{"message": {"role": "assistant", "content": reply}}]}).encode())

    def log_message(self, *args):
        pass


def single_seat(binary, server, tmp, url):
    log = Path(tmp) / "p2.jsonl"
    args = [sys.executable, str(PLAYER), "--seat", "2", "--log", str(log), "--log-prompts", "--stop-on-http-error"]
    game = [binary, "--mode", "teams", "--seed", "42", "--max-steps", "40", "--out", tmp, "--player-cmd"]
    traces = []
    for _ in range(2):
        server.calls = []
        log.write_text("")
        run = subprocess.run([*game, "exec " + shlex.join([*args, "--base-url", url])],
                             capture_output=True, text=True, check=True, timeout=30)
        rows = list(map(json.loads, log.read_text().splitlines()))
        queried = [r for r in rows if r["legal_count"] > 1]
        assert 0 < len(queried) == len(server.calls) <= len(rows) < json.loads(run.stdout)["steps"]
        prompts = [body["messages"][0]["content"] for body, _ in server.calls]
        assert [row["prompt"] for row in queried] == prompts
        assert all(r["seat"] == 2 for r in rows) and all(r["prompt"].startswith("你是p2") for r in queried)
        assert all(r["legal_count"] > r["index"] and "kind" in r["chosen"] for r in rows)
        traces.append(prompts)
    assert traces[0] == traces[1]

    run = subprocess.run([*game, "exec " + shlex.join([*args, "--base-url", url + "/unavailable"])],
                         capture_output=True, text=True, timeout=30)
    assert run.returncode != 0 and "Strata 请求失败 p2" in run.stderr and "404" in run.stderr
    assert json.loads(run.stdout)["outcome"] == "failed"


def short_duel(binary):
    with HTTPServer(("127.0.0.1", 0), FakeChat) as server, tempfile.TemporaryDirectory() as tmp:
        server.calls = []
        thread = threading.Thread(target=server.serve_forever)
        thread.start()
        try:
            log = Path(tmp) / "moves.jsonl"
            url = f"http://127.0.0.1:{server.server_port}/v1"
            cmd = shlex.join([sys.executable, str(PLAYER), "--base-url", url,
                              "--model", "fake", "--temperature", "0.25", "--timeout", "5", "--log", str(log)])
            game = subprocess.run([binary, "--mode", "duel", "--seed", "2", "--games", "1", "--max-steps", "500",
                                   "--player-cmd", "exec " + cmd, "--out", tmp],
                                  capture_output=True, text=True, timeout=120)
            calls = server.calls
            single_seat(binary, server, tmp, url)
        finally:
            server.shutdown()
            thread.join()
        assert game.returncode == 0, (game.stdout, game.stderr)
        result = json.loads(game.stdout)
        rows = list(map(json.loads, log.read_text().splitlines()))
        assert result["outcome"] == "finished" and result["steps"] == len(rows), result
        assert {r["seat"] for r in rows} == {0, 1} and any(r["index"] > 0 for r in rows)
        assert len(game.stderr.splitlines()) == 2 and all("固定编号0" in s for s in game.stderr.splitlines())
        opening = [body["messages"][0]["content"] for body, _ in calls[:2]]
        for seat, prompt in enumerate(opening):
            hand_ids = re.findall(r"^手牌 [^\n]+?\[(i\d+)\]", prompt, re.M)
            assert len(hand_ids) == 6 and all(f"[{i}]" not in opening[1-seat] for i in hand_ids)
        forced = [r for r in rows if r["legal_count"] == 1]
        assert forced and all(r["index"] == 0 and r["reply"] is None and r["prompt_bytes"] == 0 for r in forced)
        queried = [r for r in rows if r["legal_count"] > 1]
        for n, (row, (body, reply)) in enumerate(zip(queried, calls, strict=True)):
            prompt = body["messages"][0]["content"]
            assert body["model"] == "fake" and body["temperature"] == 0.25
            assert row["prompt_bytes"] == len(prompt.encode()) <= 8192
            assert row["elapsed_ms"] >= 0 and row["reply"] == reply
            assert "prompt" not in row
            assert row["index"] == (0 if n < 2 else int(reply))
            assert f"{row['index']}. {row['action']}" in prompt.splitlines()
            assert ("error" in row) == (n < 2)
        print(f"duel seed 2: finished in {len(rows)} steps, 2 invalid replies")
        return calls, rows


if __name__ == "__main__":
    prompt_limits()
    short_duel(sys.argv[1])
