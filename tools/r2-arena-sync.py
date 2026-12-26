#!/usr/bin/env python3
"""Export one record per finished arena room and sync files with Cloudflare R2."""

import argparse
import gzip
import hashlib
import hmac
import http.client
import json
import os
import re
import shutil
import sqlite3
import tempfile
import xml.etree.ElementTree as ET
from contextlib import closing, contextmanager
from datetime import datetime, timezone
from pathlib import Path
from urllib.parse import quote, urlencode, urlsplit


@contextmanager
def output(path):
    path.parent.mkdir(parents=True, exist_ok=True)
    temp = tempfile.NamedTemporaryFile(dir=path.parent, delete=False)
    try:
        with temp:
            yield temp
        os.replace(temp.name, path)
    finally:
        Path(temp.name).unlink(missing_ok=True)


def redact_bot_trace(trace):
    view = trace["view"]
    names = {player["name"]: f"p{player['seat']}" for player in view["players"]}
    for player in view["players"]:
        player["name"] = f"p{player['seat']}"
        deck_name = player.pop("deckName", "")
        if deck_name:
            names.setdefault(deck_name, "牌组")
    if view.get("yourDeck") is not None:
        for key in ("id", "name", "description", "updatedAt"):
            view["yourDeck"].pop(key, None)
    pattern = re.compile("|".join(map(re.escape, sorted(names, key=len, reverse=True)))) if names else None

    def redact(value):
        if isinstance(value, dict):
            for key in ("inviteCode", "token", "tokenHash", "authorization", "deckDraft"):
                value.pop(key, None)
            for key, item in value.items():
                if pattern and key in ("text", "title", "label", "description", "playerName", "invalidReason") and isinstance(item, str):
                    value[key] = pattern.sub(lambda match: names[match[0]], item)
                else:
                    redact(item)
        elif isinstance(value, list):
            for item in value:
                redact(item)

    redact(trace)
    return trace


def export_sqlite(db, out_jsonl, out_decks):
    if len({p.resolve() for p in (db, out_jsonl, out_decks)}) != 3:
        raise ValueError("database and output paths must be distinct")
    decks = {}
    rooms = commands = 0
    with closing(sqlite3.connect(db.resolve().as_uri() + "?mode=ro", uri=True)) as conn, \
            output(out_jsonl) as raw, gzip.open(raw, "wt", encoding="utf-8") as log:
        has_bot_traces = conn.execute(
            "SELECT 1 FROM sqlite_master WHERE type='table' AND name='bot_traces'"
        ).fetchone()
        for room_id, revision, updated, state in conn.execute(
            "SELECT id, revision, updated_ms, state FROM rooms "
            "WHERE json_extract(state, '$.game.status') = 'finished' ORDER BY id"
        ):
            game = json.loads(state)["game"]
            players = []
            names = {}
            for player in game["players"]:
                seat = player["seat"]
                names[player["name"]] = f"p{seat}"
                kind = player.get("seat_kind", "Human")
                deck_id = player["deck_id"]
                # The kernel stores the admitted, sorted DeckDraft at game start.
                if kind == "Human" and deck_id == "custom":
                    draft = player["deck_snapshot"]
                    key = (draft["societyId"], draft.get("coreCardId"),
                           tuple((e["cardId"], e["count"]) for e in draft["cards"]))
                    if key not in decks:
                        number = len(decks) + 1
                        decks[key] = dict(draft, id=f"human-{number}", name=f"Human {number}",
                                          description="", updatedAt="")
                    deck_id = decks[key]["id"]
                players.append(dict(seat=seat, kind=kind, deckId=deck_id))
            pattern = re.compile("|".join(map(re.escape, sorted(names, key=len, reverse=True))))
            for entry in game["chronicle"]:
                entry["text"] = pattern.sub(lambda match: names[match[0]], entry["text"])
            actions = []
            for command_id, seat, version, action in conn.execute(
                "SELECT command_id, seat, expected_version, action FROM commands "
                "WHERE room_id = ? ORDER BY expected_version, rowid", (room_id,)
            ):
                action = json.loads(action)
                action.get("action", {}).pop("deckDraft", None)
                actions.append(dict(commandId=command_id, seat=seat, expectedVersion=version, action=action))
            record = dict(roomId=room_id, revision=revision, version=game["version"], updatedMs=updated,
                          status=game["status"], mode=game["mode"], seed=str(game["seed"]),
                          versions=game["versions"],
                          firstTeam=game["first_team"], winnerTeam=game["winner_team"], turn=game["turn"],
                          players=players, chronicle=game["chronicle"], commands=actions)
            if has_bot_traces:
                traces = [redact_bot_trace(json.loads(row[0])) for row in conn.execute(
                    "SELECT traces_json FROM bot_traces WHERE room_id=? AND version<? ORDER BY version",
                    (room_id, revision),
                )]
                if traces:
                    record["botTraces"] = traces
            log.write(json.dumps(record, ensure_ascii=False, separators=(",", ":")) + "\n")
            rooms += 1
            commands += len(actions)
    with output(out_decks) as file:
        file.write(json.dumps(list(decks.values()), ensure_ascii=False, indent=2).encode())
    print(f"{rooms} finished rooms, {commands} commands, {len(decks)} human decks")


def settings(env_file):
    values = {}
    if env_file:
        for line in env_file.read_text(encoding="utf-8").splitlines():
            line = line.strip()
            if line and not line.startswith("#"):
                key, value = line.removeprefix("export ").split("=", 1)
                values[key.strip()] = value.strip().strip("\"'")
    values.update(os.environ)
    for name in ("R2_ENDPOINT", "R2_BUCKET", "R2_ACCESS_KEY_ID", "R2_SECRET_ACCESS_KEY"):
        if not values.get(name):
            raise ValueError(f"missing {name}")
    return values


class R2:
    def __init__(self, env):
        endpoint = urlsplit(env["R2_ENDPOINT"])
        if endpoint.scheme != "https" or not endpoint.hostname or endpoint.username is not None:
            raise ValueError("R2_ENDPOINT must be an HTTPS endpoint")
        self.host = endpoint.netloc
        self.base = endpoint.path.rstrip("/") + "/" + env["R2_BUCKET"]
        self.access = env["R2_ACCESS_KEY_ID"]
        self.secret = env["R2_SECRET_ACCESS_KEY"]

    def request(self, method, key="", params=None, file=None):
        path = quote(self.base + ("/" + key if key else ""))
        query = urlencode(sorted((params or {}).items()), quote_via=quote)
        now = datetime.now(timezone.utc).strftime("%Y%m%dT%H%M%SZ")
        digest = hashlib.sha256()
        headers = {"host": self.host, "x-amz-date": now}
        if file is not None:
            for chunk in iter(lambda: file.read(1024 * 1024), b""):
                digest.update(chunk)
            headers["content-length"] = str(file.tell())
            headers["if-none-match"] = "*"
            file.seek(0)
        payload = digest.hexdigest()
        headers["x-amz-content-sha256"] = payload
        signed = ";".join(sorted(headers))
        canonical = "".join(f"{k}:{headers[k]}\n" for k in sorted(headers))
        request = "\n".join((method, path, query, canonical, signed, payload))
        scope = now[:8] + "/auto/s3/aws4_request"
        algorithm = "AWS4-HMAC-SHA256"
        message = "\n".join((algorithm, now, scope, hashlib.sha256(request.encode()).hexdigest()))
        signing_key = ("AWS4" + self.secret).encode()
        for part in scope.split("/"):
            signing_key = hmac.digest(signing_key, part.encode(), "sha256")
        signature = hmac.new(signing_key, message.encode(), "sha256").hexdigest()
        headers["Authorization"] = (f"{algorithm} Credential={self.access}/{scope}, "
                                    f"SignedHeaders={signed}, Signature={signature}")
        conn = http.client.HTTPSConnection(self.host, timeout=60)
        conn.request(method, path + ("?" + query if query else ""), body=file, headers=headers)
        response = conn.getresponse()
        if response.status >= 300 and not (method == "PUT" and response.status == 412):
            response.close()
            raise OSError(f"R2 {method} failed with HTTP {response.status}")
        return response

    def push(self, file, key):
        with file.open("rb") as src, self.request("PUT", key, file=src) as response:
            print("skipped existing" if response.status == 412 else "uploaded", key)

    def keys(self, prefix):
        params = {"list-type": "2", "prefix": prefix}
        while True:
            with self.request("GET", params=params) as response:
                page = ET.parse(response)
            for key in page.findall("{*}Contents/{*}Key"):
                yield key.text
            token = page.findtext("{*}NextContinuationToken")
            if not token:
                return
            params["continuation-token"] = token

    def pull(self, prefix, dest):
        root = dest.resolve()
        for key in self.keys(prefix):
            if key.endswith("/"):
                continue
            if any(part in ("", ".", "..") for part in key.split("/")):
                raise ValueError("unsafe object key")
            path = root / key
            if not path.resolve().is_relative_to(root):
                raise ValueError("object path outside destination")
            if path.is_file():
                continue
            with self.request("GET", key) as response, output(path) as file:
                shutil.copyfileobj(response, file)
                if response.length:
                    raise OSError(f"incomplete download of {key}")
            print("downloaded", key)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--env-file", type=Path)
    commands = parser.add_subparsers(dest="command", required=True)
    export = commands.add_parser("export-sqlite")
    for flag in ("--db", "--out-jsonl", "--out-decks"):
        export.add_argument(flag, type=Path, required=True)
    push = commands.add_parser("push", help="Upload a new object, skipping an existing key")
    push.add_argument("--file", type=Path, required=True)
    push.add_argument("--key", required=True)
    pull = commands.add_parser("pull", help="Download missing files under DEST/<full key>")
    pull.add_argument("--prefix", required=True)
    pull.add_argument("--dest", type=Path, required=True)
    for sub in (push, pull):
        sub.add_argument("--env-file", type=Path, default=argparse.SUPPRESS)
    args = parser.parse_args()
    try:
        if args.command == "export-sqlite":
            export_sqlite(args.db, args.out_jsonl, args.out_decks)
        elif args.command == "push":
            R2(settings(args.env_file)).push(args.file, args.key)
        else:
            R2(settings(args.env_file)).pull(args.prefix, args.dest)
    except (ValueError, OSError, sqlite3.Error, ET.ParseError, http.client.HTTPException) as error:
        parser.exit(1, f"{error}\n")


if __name__ == "__main__":
    main()
