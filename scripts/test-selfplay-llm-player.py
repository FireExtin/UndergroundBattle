#!/usr/bin/env python3
"""Run with the path to a built selfplay binary. No model required."""
from http.server import BaseHTTPRequestHandler, HTTPServer
import json
import os
from pathlib import Path
import re
import runpy
import shlex
import subprocess
import sys
import tempfile
import threading
from unittest.mock import patch


PLAYER = Path(__file__).with_name("selfplay-llm-player.py").resolve()
ADAPTER = runpy.run_path(str(PLAYER))


def prompt_limits():
    adapter = ADAPTER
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
        return {"reply": str(indices[-1])}

    menu = {i: f"派遣角色{i} → 地区1 支付3" for i in range(425)}
    menu[424] = "依序放回：" + "长卡名、" * 1000
    details = [("a", "目标的卡文"), ("b", "无关卡文" * 1000)]
    calls = []
    history = [f"第{i}回合 " + "历史" * 100 for i in range(1, 21)]
    memory = adapter["DecisionMemory"]("strata")
    memory.lines.extend(history)
    winner = adapter["choose"]("测试局面", details, {"a"}, menu, last_number, calls, memory=memory)
    assert len(calls) > 1 and winner == 424 and seen == set(menu)
    details = [("a", "a" * 7500)]
    prompt = adapter["prompt_for"]("局面", details, set(), {0: "甲", 1: "乙"}, history)
    assert details[0][1] in prompt and "第20回合" in prompt and "第19回合" not in prompt
    assert len(prompt.encode()) <= adapter["PROMPT_BYTES"]


def inspection_memory():
    memory = ADAPTER["DecisionMemory"]("strata")
    hidden = {"instanceId": "i292", "name": "暗藏者"}
    inspected = {"instanceId": "i292", "cardId": "WM022", "name": "阴影之子"}
    preview = {"instanceId": "i293", "cardId": "JC057", "name": "监控员"}
    memory.observe([("地区1 p1", hidden)])
    memory.notes()
    memory.lines.append("第14回合 检视暗藏者 [i292]")
    memory.observe([("地区1 p1", hidden), ("地区1 检视", inspected), ("待选预览", preview)])
    memory.observe([("地区1 p1", hidden), ("地区1 检视", inspected)])
    assert list(memory.notes()[1]) == ["第14回合 检视暗藏者 [i292]；随后新见 地区1 检视 阴影之子[i292]、待选预览 监控员[i293]"]
    memory.observe([("已知牌库顶", inspected)])
    assert memory.notes()[1][-1].endswith("随后新见 已知牌库顶 阴影之子[i292]")
    memory.lines.extend(str(i) for i in range(30))
    assert list(memory.lines) == list(map(str, range(10, 30)))

    codex = ADAPTER["DecisionMemory"]("codex")
    codex.observe([("地区1 p1", hidden)])
    assert not codex.notes()[1]
    codex.observe([("待选预览", preview), ("地区1 检视", inspected)])
    assert ADAPTER["choose"]("确认", [], set(), {0: "确认"}, None, [], memory=codex) == 0
    codex.observe([("地区1 检视", inspected)])
    calls = []
    menu = {i: "选择" + "甲" * 400 for i in range(12)}

    def first(prompt):
        return {"reply": re.search(r"^(\d+)\. ", prompt, re.M)[1]}

    ADAPTER["choose"]("局面", [], set(), menu, first, calls, log_prompts=True, memory=codex)
    assert len(calls) > 1 and "待选预览 监控员[i293]" in calls[0]["prompt"]
    assert all("i293" not in call["prompt"] for call in calls[1:])
    assert all("i292" not in call["prompt"] and ADAPTER["MEMORY_TITLE"] not in call["prompt"] for call in calls)
    assert not codex.notes()[1]


def invalid_arguments():
    for args in (["--seat-backend", "0=codex,0=strata"], ["--seat-backend", "4=codex"],
                 ["--seat-backend", "0=other"], ["--think-tokens", "-1"]):
        run = subprocess.run([sys.executable, PLAYER, *args], input="", capture_output=True, text=True)
        assert run.returncode == 2, args


def thinking_time():
    events = [
        {"type": "response.output_item.added", "item": {"type": "reasoning"}},
        {"type": "response.output_item.done", "item": {"type": "reasoning"}},
        {"type": "response.incomplete", "response": {"usage": {"output_tokens_details": {"reasoning_tokens": 4}}}},
    ]
    with patch("time.monotonic", side_effect=[10.0, 10.25]):
        result = ADAPTER["thinking_reply"](b"data: " + json.dumps(e).encode() for e in events)
    assert result == {"reply": "", "reasoning_tokens": 4, "thinking_ms": 250.0}


class FakeChat(BaseHTTPRequestHandler):
    def do_POST(self):
        thinking = self.path == "/v1/responses"
        if not thinking and self.path != "/v1/chat/completions":
            self.send_error(404)
            return
        body = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
        prompt = body["input"] if thinking else body["messages"][0]["content"]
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
        self.send_header("Content-Type", "text/event-stream" if thinking else "application/json")
        self.end_headers()
        if thinking:
            for event in [
                {"type": "response.output_item.added", "item": {"type": "reasoning"}},
                {"type": "response.reasoning_text.delta", "delta": "候选 87"},
                {"type": "response.output_item.done", "item": {"type": "reasoning"}},
                {"type": "response.output_text.done", "text": f"比较了 9 和 0。\n最终编号：{reply}"},
                {"type": "response.completed", "response": {"usage": {"output_tokens_details": {"reasoning_tokens": 7}}}},
            ]:
                self.wfile.write(f"event: {event['type']}\ndata: {json.dumps(event)}\n\n".encode())
        else:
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
        assert all(body["chat_template_kwargs"] == {"enable_thinking": False} and body["max_tokens"] == 16
                   and not body["stream"] for body, _ in server.calls)
        assert [row["prompt"] for row in queried] == prompts
        assert all(r["seat"] == 2 for r in rows) and all(r["prompt"].startswith("你是p2") for r in queried)
        assert all(r["legal_count"] > r["index"] and "kind" in r["chosen"] for r in rows)
        traces.append(prompts)
    assert traces[0] == traces[1]

    run = subprocess.run([*game, "exec " + shlex.join([*args, "--base-url", url + "/unavailable"])],
                         capture_output=True, text=True, timeout=30)
    assert run.returncode != 0 and "Strata 请求失败 p2" in run.stderr and "404" in run.stderr
    assert json.loads(run.stdout)["outcome"] == "failed"


def codex_seats(binary, server, tmp, url):
    fake = Path(tmp) / "codex"
    fake.write_text(f"""#!{sys.executable}
import json, os, sys, uuid
from pathlib import Path

prompt = sys.stdin.read()
args = sys.argv[1:]
thread = args[args.index("resume") + 1] if "resume" in args else str(uuid.uuid4())
with Path(__file__).with_suffix(".jsonl").open("a") as log:
    print(json.dumps(dict(args=args, prompt=prompt, thread=thread, cpus=sorted(os.sched_getaffinity(0)))), file=log)
for event in [
    {{"type": "thread.started", "thread_id": thread}},
    {{"type": "item.completed", "item": {{"type": "agent_message", "text": "先考虑 0"}}}},
    {{"type": "item.completed", "item": {{"type": "agent_message", "text": "1"}}}},
    {{"type": "turn.completed", "usage": {{"reasoning_output_tokens": 11}}}},
]:
    print(json.dumps(event))
""")
    fake.chmod(0o755)
    for mode, backends, options, model, effort in (
        ("duel", {0: "codex", 1: "codex"}, ["--backend", "codex"], "gpt-6.2-astra", "low"),
        ("teams", {0: "codex", 2: "codex", 1: "strata"},
         ["--seat-backend", "0=codex,2=codex,1=strata", "--codex-model", "fake-model", "--codex-effort", "medium"],
         "fake-model", "medium"),
    ):
        server.calls = []
        trace = fake.with_suffix(".jsonl")
        trace.write_text("")
        log = Path(tmp) / f"{mode}-backends.jsonl"
        cmd = [sys.executable, str(PLAYER), "--codex-bin", str(fake), "--base-url", url, "--log", str(log),
               "--log-prompts", *options]
        run = subprocess.run([binary, "--mode", mode, "--seed", "42", "--max-steps", "60", "--out", tmp,
                              "--player-cmd", "exec " + shlex.join(cmd)], capture_output=True, text=True,
                             check=True, timeout=60)
        rows = list(map(json.loads, log.read_text().splitlines()))
        assert {(r["seat"], r["backend"]) for r in rows} == set(backends.items())
        assert (len(rows) < json.loads(run.stdout)["steps"]) == (mode == "teams")
        queried = [r for r in rows if r["legal_count"] > 1]
        assert [r["prompt"] for r in queried if r["backend"] == "strata"] == [
            body["messages"][0]["content"] for body, _ in server.calls]
        threads = {}
        for row, call in zip((r for r in queried if r["backend"] == "codex"),
                             map(json.loads, trace.read_text().splitlines()), strict=True):
            seat, args = row["seat"], call["args"]
            assert row["index"] == 1 and row["reasoning_tokens"] == 11
            assert row["thread_id"] == call["thread"] and row["prompt"] == call["prompt"]
            assert call["prompt"].startswith(f"你是p{seat}") and ADAPTER["MEMORY_TITLE"] not in call["prompt"]
            assert set(call["cpus"]) <= {*range(8), *range(16, 24)}
            assert args[0] == "exec" and args[-1] == "-" and "--json" in args
            assert args[args.index("--sandbox") + 1] == "read-only" and args[args.index("--model") + 1] == model
            assert args[args.index("--disable") + 1] == "shell_tool" and f'model_reasoning_effort="{effort}"' in args
            if seat in threads:
                assert args[-3:] == ["resume", threads[seat], "-"]
            else:
                assert "resume" not in args and call["thread"] not in threads.values()
                threads[seat] = call["thread"]
        assert set(threads) == {s for s in backends if backends[s] == "codex"}
        assert all(sum(r.get("thread_id") == t for r in queried) >= 2 for t in threads.values())


def agy_seats(binary, tmp):
    fake = Path(tmp) / "agy"
    fake.write_text(f"""#!{sys.executable}
import json, sys, uuid
from pathlib import Path

args = sys.argv[1:]
conversation = args[args.index("--conversation") + 1] if "--conversation" in args else str(uuid.uuid4())
prompt = json.loads(sys.stdin.read())["message"]["content"]
trace = Path(__file__).with_suffix(".jsonl")
turn = 1 + sum(json.loads(line)[1] == conversation for line in trace.read_text().splitlines())
with trace.open("a") as log:
    print(json.dumps([args, conversation, prompt]), file=log)
reply = "无编号" if "--conversation" not in args else ("999999" if "你是p0" in prompt else "1")
status = "ERROR" if args[args.index("--model") + 1] == "failed-model" else "SUCCESS"
print(json.dumps(dict(event="init")))
print(json.dumps(dict(event="result", result=dict(status=status, response=reply,
                                                  conversation_id=conversation, usage=dict(thinking_tokens=turn * 7)))))
""")
    fake.chmod(0o755)
    trace = fake.with_suffix(".jsonl")
    conversations = set()
    env = {**os.environ, "PATH": tmp + os.pathsep + os.environ["PATH"]}
    for game, options, model, effort in (
        (1, ["--seat-backend", "0=agy,1=agy"], "gemini-4-neon-low", "low"),
        (2, ["--backend", "agy", "--agy-model", "test-model", "--agy-effort", "medium"], "test-model", "medium"),
    ):
        trace.write_text("")
        log = Path(tmp) / f"agy-{game}.jsonl"
        cmd = [sys.executable, str(PLAYER), "--log", str(log), "--log-prompts", *options]
        subprocess.run([binary, "--mode", "duel", "--seed", "42", "--max-steps", "30", "--out", tmp,
                        "--player-cmd", "exec " + shlex.join(cmd)], capture_output=True, text=True, check=True,
                       timeout=30, env=env)
        rows = list(map(json.loads, log.read_text().splitlines()))
        assert any(row["legal_count"] == 1 for row in rows)
        queried = [row for row in rows if row["legal_count"] > 1]
        threads = {}
        for row, (args, conversation, prompt) in zip(queried, map(json.loads, trace.read_text().splitlines()), strict=True):
            seat = row["seat"]
            assert row["backend"] == "agy" and row["thread_id"] == conversation
            assert prompt.startswith(f"你是p{seat}") and prompt == row["prompt"] and "不调用工具" in prompt
            assert row["reasoning_tokens"] == 7 and row["prompt_bytes"] == len(prompt.encode())
            assert args[args.index("--model") + 1] == model and args[args.index("--effort") + 1] == effort
            assert args[args.index("--mode") + 1] == "plan" and "--sandbox" in args and args[-2:] == ["-p", ""]
            assert all(args[args.index(flag) + 1] == "stream-json" for flag in ("--input-format", "--output-format"))
            assert "--dangerously-skip-permissions" not in args
            deny = json.loads(args[args.index("--settings") + 1])["permissions"]["deny"]
            assert {"command(*)", "write_file(*)"} <= set(deny)
            if seat in threads:
                assert args[args.index("--conversation") + 1] == threads[seat] == conversation
            else:
                assert "--conversation" not in args and conversation not in conversations
                threads[seat] = conversation
                conversations.add(conversation)
            assert ("error" in row) == (row["reply"] != "1")
            assert row["index"] == (1 if row["reply"] == "1" else 0)
        assert {row["reply"] for row in queried} == {"无编号", "999999", "1"}
    cmd = [sys.executable, str(PLAYER), "--backend", "agy", "--agy-model", "failed-model"]
    run = subprocess.run([binary, "--mode", "duel", "--seed", "42", "--out", tmp,
                          "--player-cmd", "exec " + shlex.join(cmd)], capture_output=True, text=True, env=env, timeout=30)
    assert run.returncode != 0 and "agy 请求失败 p0：ERROR" in run.stderr


def short_duel(binary):
    with HTTPServer(("127.0.0.1", 0), FakeChat) as server, tempfile.TemporaryDirectory() as tmp:
        server.calls = []
        thread = threading.Thread(target=server.serve_forever)
        thread.start()
        try:
            log = Path(tmp) / "moves.jsonl"
            url = f"http://127.0.0.1:{server.server_port}/v1"
            cmd = shlex.join([sys.executable, str(PLAYER), "--base-url", url,
                              "--model", "fake", "--temperature", "0.25", "--think-tokens", "32",
                              "--timeout", "5", "--log", str(log)])
            game = subprocess.run([binary, "--mode", "duel", "--seed", "2", "--games", "1", "--max-steps", "500",
                                   "--player-cmd", "exec " + cmd, "--out", tmp],
                                  capture_output=True, text=True, timeout=120)
            calls = server.calls
            single_seat(binary, server, tmp, url)
            codex_seats(binary, server, tmp, url)
            agy_seats(binary, tmp)
        finally:
            server.shutdown()
            thread.join()
        assert game.returncode == 0, (game.stdout, game.stderr)
        result = json.loads(game.stdout)
        rows = list(map(json.loads, log.read_text().splitlines()))
        assert result["outcome"] == "finished" and result["steps"] == len(rows), result
        assert {r["seat"] for r in rows} == {0, 1} and any(r["index"] > 0 for r in rows)
        assert len(game.stderr.splitlines()) == 2 and all("固定编号0" in s for s in game.stderr.splitlines())
        opening = [body["input"] for body, _ in calls[:2]]
        for seat, prompt in enumerate(opening):
            hand_ids = re.findall(r"^手牌 [^\n]+?\[(i\d+)\]", prompt, re.M)
            assert len(hand_ids) == 6 and all(f"[{i}]" not in opening[1-seat] for i in hand_ids)
        forced = [r for r in rows if r["legal_count"] == 1]
        assert forced and all(r["index"] == r["reasoning_tokens"] == r["thinking_ms"] == r["prompt_bytes"] == 0
                              and r["reply"] is None for r in forced)
        queried = [r for r in rows if r["legal_count"] > 1]
        past = {0: [], 1: []}
        for n, (row, (body, reply)) in enumerate(zip(queried, calls, strict=True)):
            prompt = body["input"]
            assert body["model"] == "fake" and body["temperature"] == 0.25
            assert body["reasoning_budget_tokens"] == 32 and body["reasoning"] == {"effort": "low"}
            assert body["stream"] and body["max_output_tokens"] >= 32 + 18 + 1
            assert row["prompt_bytes"] == len(prompt.encode()) <= 8192
            assert 0 <= row["thinking_ms"] <= row["elapsed_ms"] and row["reasoning_tokens"] == 7
            assert row["reply"] == f"比较了 9 和 0。\n最终编号：{reply}"
            assert "prompt" not in row
            assert row["index"] == (0 if n < 2 else int(reply))
            assert f"{row['index']}. {row['action']}" in prompt.splitlines()
            assert ("error" in row) == (n < 2)
            decisions = past[row["seat"]]
            history = prompt.partition(ADAPTER["MEMORY_TITLE"] + "\n")[2].partition(ADAPTER["INSTRUCTION"])[0]
            lines = history.splitlines()
            if len(decisions) <= 2:
                assert len(lines) == len(decisions)
            if lines:
                assert len(lines) <= 20
                for entry, (turn, action) in zip(lines, decisions[-len(lines):], strict=True):
                    assert entry.startswith(f"第{turn}回合 ")
                    assert action in entry.partition("；随后新见 ")[0] or "…" in entry
            decisions.append((row["turn"], row["action"]))
        assert all(len(d) >= 3 for d in past.values())
        print(f"duel seed 2: finished in {len(rows)} steps, {len(calls)} thinking calls, 2 invalid replies")
        print("codex: separate starting threads and resumes in duel and mixed teams")
        print("agy: per-seat and per-game conversations, invalid reply fallback and CLI error handling")
        return calls, rows


if __name__ == "__main__":
    prompt_limits()
    inspection_memory()
    invalid_arguments()
    thinking_time()
    short_duel(sys.argv[1])
