#!/usr/bin/env python3
"""Export one record per finished arena room and sync files with Cloudflare R2."""

import argparse
import gzip
import hashlib
import hmac
import http.client
import io
import json
import os
import re
import shutil
import sqlite3
import tempfile
import xml.etree.ElementTree as ET
from contextlib import ExitStack, closing, contextmanager
from datetime import datetime, timezone
from pathlib import Path
from urllib.parse import quote, urlencode, urlsplit

from arena_records import local_decision, redact_bot_trace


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


def json_line(record):
    return json.dumps(record, ensure_ascii=False, separators=(",", ":")) + "\n"


@contextmanager
def jsonl_output(path):
    with output(path) as raw, gzip.GzipFile(fileobj=raw, mode="wb", mtime=0, filename="") as compressed:
        yield lambda row: compressed.write(json_line(row).encode())


def finished_rows(conn, source, decks):
    native = any(row[1] == "revision" for row in conn.execute("PRAGMA table_info(rooms)"))
    revision_column = "revision" if native else "version"
    has_bot_traces = native and conn.execute(
        "SELECT 1 FROM sqlite_master WHERE type='table' AND name='bot_traces'"
    ).fetchone()
    for room_id, revision, updated, state in conn.execute(
        f"SELECT id, {revision_column}, updated_ms, state FROM rooms "
        "WHERE json_extract(state, '$.game.status') = 'finished' AND NOT EXISTS ("
        f"SELECT 1 FROM journal WHERE room_id=rooms.id AND version=rooms.{revision_column} "
        "AND json_type(entry,'$.SessionEvents.arenaFinish')='text') "
        "UNION ALL SELECT room_id, version, NULL, json_extract(entry,'$.SessionEvents.arenaFinish') "
        "FROM journal WHERE json_type(entry,'$.SessionEvents.arenaFinish')='text' ORDER BY 1,2"
    ):
        envelope = json.loads(state)
        game = envelope["game"]
        if updated is None:
            updated = envelope["pacing"]["lastServerNowMs"]
        (start,) = conn.execute(
            "SELECT coalesce(max(j.version),0) FROM journal j, json_each(j.entry,'$.SessionEvents.events') e "
            "WHERE j.room_id=? AND j.version<=? AND json_extract(e.value,'$.Command.command.action.action.kind')='restart'",
            (room_id, revision),
        ).fetchone()
        players = []
        names = {}
        for player in game["players"]:
            seat = player["seat"]
            names[player["name"]] = f"p{seat}"
            kind = player.get("seat_kind", "Human")
            deck_id = player["deck_id"]
            if kind == "Human" and deck_id == "custom":
                draft = player["deck_snapshot"]
                identity = dict(societyId=draft["societyId"], coreCardId=draft.get("coreCardId"),
                                cards=draft["cards"])
                deck_id = "human-" + hashlib.sha256(json_line(identity).encode()).hexdigest()
                decks[deck_id] = dict(identity, id=deck_id, name="Human deck", description="", updatedAt="")
            players.append(dict(seat=seat, kind=kind, deckId=deck_id))
        pattern = re.compile("|".join(map(re.escape, sorted(names, key=len, reverse=True))))
        for entry in game["chronicle"]:
            entry["text"] = pattern.sub(lambda match: names[match[0]], entry["text"])

        if native:
            actions = [dict(commandId=command_id, seat=seat, expectedVersion=version, action=json.loads(action))
                       for command_id, seat, version, action in conn.execute(
                           "SELECT command_id, seat, expected_version, action FROM commands "
                           "WHERE room_id=? AND expected_version>=? AND expected_version<? ORDER BY expected_version, rowid",
                           (room_id, start, revision))]
            traces = [json.loads(row[0]) for row in conn.execute(
                "SELECT traces_json FROM bot_traces WHERE room_id=? AND version>=? AND version<? ORDER BY version",
                (room_id, start, revision))] if has_bot_traces else []
        else:
            actions, traces = [], []
            for (entry,) in conn.execute(
                "SELECT entry FROM journal WHERE room_id=? AND version>? AND version<=? ORDER BY version",
                (room_id, start, revision),
            ):
                events = json.loads(entry).get("SessionEvents", {})
                for event in events.get("events", ()):
                    if command := event.get("Command"):
                        actions.append(dict(command["command"], seat=command["seat"]))
                if trace := events.get("botTrace"):
                    traces.append(trace)
        for command in actions:
            command["action"].get("action", {}).pop("deckDraft", None)
            command["action"].pop("deckDraft", None)
        record = dict(source=source, roomId=room_id, revision=revision, version=game["version"], updatedMs=updated,
                      status=game["status"], mode=game["mode"], seed=str(game["seed"]),
                      versions=game["versions"], firstTeam=game["first_team"], winnerTeam=game["winner_team"],
                      turn=game["turn"], players=players, chronicle=game["chronicle"], commands=actions)
        began = {(int(c["expectedVersion"]), c["seat"]) for c in actions if c["action"]["kind"] == "beginResponse"}
        winner = game["winner_team"]
        decisions = [dict(redact_bot_trace(trace), source=source, roomId=room_id,
                          revision=str(trace["version"]), winnerTeam=winner,
                          outcome=0 if winner is None else 1 if trace["team"] == winner else -1)
                     for trace in traces if trace.get("accepted", True)
                     and (int(trace["version"]), trace["seat"]) not in began]
        yield record, decisions


def export_sqlite(db, out_jsonl, out_decks, out_decisions=None, source="aliyun"):
    paths = [db, out_jsonl, out_decks] + ([out_decisions] if out_decisions else [])
    if len({p.resolve() for p in paths}) != len(paths):
        raise ValueError("database and output paths must be distinct")
    decks = {}
    rooms = commands = decisions = 0
    with ExitStack() as stack:
        conn = stack.enter_context(closing(sqlite3.connect(db.resolve().as_uri() + "?mode=ro", uri=True)))
        conn.execute("BEGIN")
        write_room = stack.enter_context(jsonl_output(out_jsonl))
        write_decision = stack.enter_context(jsonl_output(out_decisions)) if out_decisions else None
        for record, traces in finished_rows(conn, source, decks):
            if write_decision:
                for row in traces:
                    write_decision(row)
            elif traces:
                record["botTraces"] = traces
            write_room(record)
            rooms += 1
            commands += len(record["commands"])
            decisions += len(traces)
    with output(out_decks) as file:
        file.write(json.dumps(list(decks.values()), ensure_ascii=False, indent=2).encode())
    print(f"{rooms} finished rooms, {commands} commands, {decisions} decisions, {len(decks)} human decks")


def queue_sqlite(db, outbox, source):
    decks = {}
    with closing(sqlite3.connect(db.resolve().as_uri() + "?mode=ro", uri=True)) as conn:
        conn.execute("BEGIN")
        for room, decisions in finished_rows(conn, source, decks):
            room_key = hashlib.sha256(room["roomId"].encode()).hexdigest()
            shard = f'{source}/{room_key}/{room["revision"]}.jsonl.gz'
            for prefix, rows in (("live", [room]), ("decisions", decisions)):
                path = outbox / "meta" / prefix / shard
                if rows and not path.is_file():
                    with jsonl_output(path) as write:
                        for row in rows:
                            write(row)
    for deck_id, deck in decks.items():
        path = outbox / "meta" / "decks" / source / f"{deck_id}.json"
        if not path.is_file():
            with output(path) as file:
                file.write(json_line([deck]).encode())


def sync_outbox(r2, outbox, source):
    for kind in ("live", "decisions", "decks"):
        prefix = f"meta/{kind}/{source}/"
        existing = set(r2.keys(prefix))
        suffix = "*.json" if kind == "decks" else "*.jsonl.gz"
        for path in sorted((outbox / prefix).rglob(suffix)):
            if path.is_file():
                key = path.relative_to(outbox).as_posix()
                if key not in existing:
                    r2.push(path, key)


def convert_local(paths, dest):
    count = 0
    with jsonl_output(dest) as emit:
        for path in paths:
            with gzip.open(path, "rt", encoding="utf-8") as file:
                header = json.loads(next(file))
                if header.get("recordFormat") != "UWProLocalArenaEvents-v1":
                    raise ValueError(f"{path}: expected UWProLocalArenaEvents-v1")
                for line in file:
                    if row := local_decision(header, json.loads(line)):
                        row["view"]["log"] = []
                        emit(redact_bot_trace(row))
                        count += 1
    return count


def selfplay_prefix(source, run):
    if not all(re.fullmatch(r"[a-z0-9][a-z0-9-]*", value) for value in (source, run)):
        raise ValueError("self-play source and run must be lowercase identifiers")
    return f"meta/selfplay/{source}/{run}/"


def prepare_selfplay(path, outbox, source, run, games):
    prefix = selfplay_prefix(source, run)
    before = path.stat()
    selected = {}
    with gzip.open(path, "rt", encoding="utf-8") as file:
        for line in file:
            row = json.loads(line)
            gid, mode = row["gameIndex"], row["mode"]
            base = f"az-{mode}-{gid}"
            if (row.get("source") not in (None, "selfplay") or mode not in ("duel", "teams")
                    or row["roomId"] not in (base, f"{run}:{base}") or row.get("outcome") not in (-1, 0, 1)):
                raise ValueError("expected an export of finished local self-play games for this run")
            if gid not in selected and len(selected) == games:
                continue
            view = row["view"]
            legal = view["legalActions"]
            executed = row.get("executedIndex")
            if executed is not None and (type(executed) is not int or not 0 <= executed < len(legal)):
                raise ValueError("executedIndex must index the legal menu")
            search = row.get("search")
            if search is not None:
                indexes, probs = search["candidate_indices"], search["visit_probs"]
                if (len(indexes) != len(probs) or not indexes or len(set(indexes)) != len(indexes)
                        or any(type(i) is not int or not 0 <= i < len(legal) for i in indexes)
                        or executed not in indexes or any(not 0 <= p <= 1 for p in probs)
                        or abs(sum(probs) - 1) > 1e-5 or not -1 <= search["root_q"] <= 1):
                    raise ValueError("search candidates, visits or root value do not match the legal menu")
            elif row.get("root_q") is not None or row.get("visits") is not None:
                raise ValueError("an unsearched decision cannot have search labels")
            row = {k: row[k] for k in ("gameIndex", "version", "mode", "seat", "team", "executedIndex",
                   "menuIndex", "view", "search", "visits", "root_q", "features", "outcome", "winnerTeam",
                   "chosenAction", "decisionType", "supervision", "difficulty", "generation") if k in row}
            if "chosenAction" not in row:
                row["chosenAction"] = {k: v for k, v in legal[executed].items()
                                       if k not in ("id", "label", "description", "amountRange", "sourceZoneId")}
            row.setdefault("generation", (gid - 4_000_000) // 10_000)
            row.setdefault("decisionType", "response" if view.get("stack") else "action")
            row.setdefault("supervision", "search" if search is not None else "behavior")
            row.update(source=source, run=run, roomId=f"{run}:{base}", search_performed=search is not None)
            view["roomId"] = row["roomId"]
            view["log"] = []
            view.pop("chronicle", None)
            view.pop("yourDeck", None)
            selected.setdefault(gid, {})[(row["version"], row["seat"])] = redact_bot_trace(row)
    after = path.stat()
    if (before.st_size, before.st_mtime_ns) != (after.st_size, after.st_mtime_ns) or not selected:
        raise ValueError("self-play input must be a nonempty, completed gzip export")

    payload = io.BytesIO()
    versions, coverage, pending_kinds = {}, {}, {}
    rows = 0
    with gzip.GzipFile(fileobj=payload, mode="wb", mtime=0) as compressed:
        for _, game in sorted(selected.items()):
            for _, row in sorted(game.items()):
                compressed.write(json_line(row).encode())
                versions[json.dumps(row["view"]["versions"], sort_keys=True)] = row["view"]["versions"]
                label = f'{row["supervision"]}/{row["decisionType"]}'
                coverage[label] = coverage.get(label, 0) + 1
                if choice := row["view"].get("pendingChoice"):
                    kind = choice["kind"]
                    pending_kinds[kind] = pending_kinds.get(kind, 0) + 1
                rows += 1
    data = payload.getbuffer()
    digest = hashlib.sha256(data).hexdigest()
    key = prefix + digest + ".jsonl.gz"
    manifest = dict(schema=1, source=source, run=run, key=key, sha256=digest,
                    bytes=len(data), rows=rows, games=len(selected), coverage=coverage, pendingKinds=pending_kinds,
                    versions=list(versions.values()))
    with output(outbox / key) as file:
        file.write(data)
    path = outbox / (prefix + digest + ".manifest.json")
    with output(path) as file:
        file.write(json_line(manifest).encode())
    return manifest


def verify_selfplay(outbox, path):
    manifest = json.loads(path.read_text())
    prefix = selfplay_prefix(manifest["source"], manifest["run"])
    digest = manifest["sha256"]
    if not re.fullmatch(r"[0-9a-f]{64}", digest) or manifest["key"] != prefix + digest + ".jsonl.gz":
        raise ValueError("self-play object key must match the manifest digest")
    shard = outbox / manifest["key"]
    with shard.open("rb") as file:
        actual = hashlib.file_digest(file, "sha256").hexdigest()
    if actual != digest or shard.stat().st_size != manifest["bytes"]:
        raise ValueError("self-play shard differs from the manifest")
    rooms, rows = set(), 0
    with gzip.open(shard, "rt", encoding="utf-8") as file:
        for line in file:
            row = json.loads(line)
            expected = f'{manifest["run"]}:az-{row["mode"]}-{row["gameIndex"]}'
            if (row["source"] != manifest["source"] or row["run"] != manifest["run"]
                    or row["roomId"] != expected or row["outcome"] not in (-1, 0, 1)):
                raise ValueError("self-play row does not match the manifest run")
            rooms.add(row["roomId"])
            rows += 1
    if (len(rooms), rows) != (manifest["games"], manifest["rows"]):
        raise ValueError("self-play counts differ from the manifest")
    return manifest, shard


def sync_selfplay(r2, outbox, path):
    manifest, shard = verify_selfplay(outbox, path)
    key = manifest["key"]
    marker = key.removesuffix(".jsonl.gz") + ".manifest.json"
    existing = set(r2.keys(key.rsplit("/", 1)[0] + "/"))
    for item, object_key in ((shard, key), (path, marker)):
        if object_key not in existing:
            r2.push(item, object_key)
        with r2.request("GET", object_key) as body, item.open("rb") as local:
            remote = hashlib.sha256()
            for chunk in iter(lambda: body.read(1024 * 1024), b""):
                remote.update(chunk)
            if remote.digest() != hashlib.file_digest(local, "sha256").digest():
                raise OSError(f"R2 readback differs for {object_key}")
    return manifest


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
    export.add_argument("--out-decisions", type=Path)
    export.add_argument("--source", default="aliyun")
    sync = commands.add_parser("sync-sqlite", help="Queue finished shards and upload missing R2 objects")
    sync.add_argument("--db", required=True, type=Path)
    sync.add_argument("--outbox", required=True, type=Path)
    sync.add_argument("--source", required=True)
    local = commands.add_parser("convert-local", help="Convert UWPro arena games to a local training shard")
    local.add_argument("paths", nargs="+", type=Path)
    local.add_argument("--out-decisions", required=True, type=Path)
    prepare = commands.add_parser("prepare-selfplay", help="Stage completed games and a manifest locally")
    prepare.add_argument("--file", required=True, type=Path)
    prepare.add_argument("--outbox", required=True, type=Path)
    prepare.add_argument("--source", required=True)
    prepare.add_argument("--run", required=True)
    prepare.add_argument("--games", type=int, default=8)
    verify = commands.add_parser("verify-selfplay")
    sync_training = commands.add_parser("sync-selfplay")
    for sub in (verify, sync_training):
        sub.add_argument("--outbox", required=True, type=Path)
        sub.add_argument("--manifest", required=True, type=Path)
    push = commands.add_parser("push", help="Upload a new object, skipping an existing key")
    push.add_argument("--file", type=Path, required=True)
    push.add_argument("--key", required=True)
    pull = commands.add_parser("pull", help="Download missing files under DEST/<full key>")
    pull.add_argument("--prefix", required=True)
    pull.add_argument("--dest", type=Path, required=True)
    for sub in (push, pull, sync, sync_training):
        sub.add_argument("--env-file", type=Path, default=argparse.SUPPRESS)
    args = parser.parse_args()
    try:
        if hasattr(args, "source") and not re.fullmatch(r"[a-z0-9][a-z0-9-]*", args.source):
            raise ValueError("source must contain lowercase letters, digits or hyphens")
        if args.command == "export-sqlite":
            export_sqlite(args.db, args.out_jsonl, args.out_decks, args.out_decisions, args.source)
        elif args.command == "sync-sqlite":
            queue_sqlite(args.db, args.outbox, args.source)
            sync_outbox(R2(settings(args.env_file)), args.outbox, args.source)
        elif args.command == "convert-local":
            print(f"{convert_local(args.paths, args.out_decisions)} decisions")
        elif args.command == "prepare-selfplay":
            if args.games < 1:
                raise ValueError("--games must be positive")
            print(json_line(prepare_selfplay(args.file, args.outbox, args.source, args.run, args.games)), end="")
        elif args.command == "verify-selfplay":
            print(json_line(verify_selfplay(args.outbox, args.manifest)[0]), end="")
        elif args.command == "sync-selfplay":
            print(json_line(sync_selfplay(R2(settings(args.env_file)), args.outbox, args.manifest)), end="")
        elif args.command == "push":
            R2(settings(args.env_file)).push(args.file, args.key)
        else:
            R2(settings(args.env_file)).pull(args.prefix, args.dest)
    except (ValueError, KeyError, EOFError, OSError, sqlite3.Error, ET.ParseError, http.client.HTTPException) as error:
        parser.exit(1, f"{error}\n")


if __name__ == "__main__":
    main()
