import gzip
import hashlib
import hmac
import io
import json
import os
import runpy
import sqlite3
import tempfile
import unittest
import subprocess
import sys
from contextlib import closing
from pathlib import Path
from unittest.mock import patch

sync = runpy.run_path(str(Path(__file__).with_name("r2-arena-sync.py")))


def response(data, status=200, remaining=0):
    stream = io.BytesIO(data)
    stream.status = status
    stream.length = remaining
    return stream


class SelfplayTests(unittest.TestCase):
    def test_whole_games_and_idempotent_publish_with_readback(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            archive = root / "decisions.jsonl.gz"
            outbox = root / "outbox"
            games = [4010000, 4010001]
            records = []
            for gid, version in ((games[0], 1), (games[1], 1), (games[0], 2)):
                row = dict(roomId=f"az-duel-{gid}", gameIndex=gid, version=version, mode="duel", seat=0,
                           team=0, outcome=1, executedIndex=1, root_q=0.25,
                           search=dict(candidate_indices=[1, 0], visit_probs=[0.75, 0.25], root_q=0.25),
                           view=dict(players=[dict(name="Secret name", seat=0)], inviteCode="secret-invite",
                                     legalActions=[dict(kind="pass"), dict(kind="asset")], versions={"engine":"test"}))
                records.append(row)
            with gzip.open(archive, "wt", encoding="utf-8") as file:
                for row in records:
                    file.write(json.dumps(row) + "\n")
            prepare = sync["prepare_selfplay"]
            manifest = prepare(archive, outbox, "hidden-world", "run4", 1)
            self.assertEqual((manifest["games"], manifest["rows"]), (1, 2))
            self.assertEqual(prepare(archive, outbox, "hidden-world", "run4", 1), manifest)
            shard = outbox / manifest["key"]
            with gzip.open(shard, "rt", encoding="utf-8") as file:
                text = file.read()
            self.assertNotIn("secret", text.lower())
            self.assertEqual([json.loads(line)["version"] for line in text.splitlines()], [1, 2])

            class LocalR2:
                objects = {}
                pushes = []

                def keys(self, prefix):
                    return [key for key in self.objects if key.startswith(prefix)]

                def push(self, path, key):
                    self.pushes.append(key)
                    self.objects[key] = path.read_bytes()

                def request(self, method, key):
                    return io.BytesIO(self.objects[key])

            remote = LocalR2()
            marker = shard.with_name(manifest["sha256"] + ".manifest.json")
            sync["sync_selfplay"](remote, outbox, marker)
            sync["sync_selfplay"](remote, outbox, marker)
            self.assertEqual(remote.pushes, [manifest["key"], marker.relative_to(outbox).as_posix()])

            records[0]["executedIndex"] = 5
            with gzip.open(archive, "wt", encoding="utf-8") as file:
                file.write(json.dumps(records[0]) + "\n")
            with self.assertRaisesRegex(ValueError, "executedIndex"):
                prepare(archive, outbox, "hidden-world", "run4", 1)


class ExportTests(unittest.TestCase):
    def test_local_response_pass_uses_header_and_omits_intent(self):
        with tempfile.TemporaryDirectory() as temp:
            path = Path(temp) / "local.jsonl.gz"
            dest = Path(temp) / "out.jsonl.gz"
            view = dict(version=2, you="p0", players=[dict(id="p0", seat=0, team=0, name="secret")],
                        legalActions=[dict(kind="pass", label="Pass"), dict(kind="activate")])
            with gzip.open(path, "wt") as file:
                print(json.dumps(dict(recordFormat="UWProLocalArenaEvents-v1", roomId="a", winnerTeam=0)), file=file)
                for kind in ("beginResponse", "cancelAndPass"):
                    command = dict(action=dict(kind=kind))
                    print(json.dumps(dict(view=view, chosen=dict(kind="pass"), sent=command, receipt=command)), file=file)
            self.assertEqual(sync["convert_local"]([path], dest), 1)
            with gzip.open(dest) as file:
                row = json.load(file)
            self.assertEqual((row["roomId"], row["outcome"], row["executedIndex"]), ("a", 1, 0))
            self.assertNotIn("secret", str(row))


    def test_finished_traces_are_flat_redacted_and_exclude_begin_response(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            db, log, decks, decisions = (root / name for name in
                ("arena.sqlite3", "rooms.jsonl.gz", "decks.json", "decisions.jsonl.gz"))
            with closing(sqlite3.connect(db)) as conn:
                conn.executescript("""
                    CREATE TABLE rooms(id, revision, updated_ms, state);
                    CREATE TABLE commands(room_id, command_id, seat, expected_version, action);
                    CREATE TABLE journal(room_id, version, entry);
                """)
                player_name = "私人昵称"
                game = dict(players=[dict(seat=0, name=player_name, deck_id="watchers")],
                            chronicle=[dict(text=f"{player_name} 让过")], version=5, mode="duel",
                            seed=(1 << 64) - 1, versions={}, first_team=0, winner_team=1, turn=2)
                for room_id, status in (("finished", "finished"), ("without-traces", "finished"), ("unfinished", "playing")):
                    conn.execute("INSERT INTO rooms VALUES (?, 5, 1, ?)",
                                 (room_id, json.dumps(dict(game=dict(game, status=status)))))
                conn.commit()
                sync["export_sqlite"](db, log, decks)
                with gzip.open(log, "rt", encoding="utf-8") as file:
                    legacy = [json.loads(line) for line in file]
                self.assertEqual([record["roomId"] for record in legacy], ["finished", "without-traces"])
                self.assertEqual(legacy[0]["seed"], str((1 << 64) - 1))
                self.assertEqual(legacy[0]["chronicle"], [{"text": "p0 让过"}])
                self.assertTrue(all("botTraces" not in record for record in legacy))

                conn.execute("CREATE TABLE bot_traces(room_id, version, traces_json, updated_at, PRIMARY KEY(room_id, version))")
                private = os.urandom(12).hex()
                view = dict(inviteCode=private, players=[dict(name=player_name, seat=0, deckName="私人牌组")],
                            yourDeck=dict(id=private, name="私人牌组", description=private, updatedAt="today", cards=[]),
                            pendingChoice=dict(options=[dict(label=f"选择 {player_name}")]),
                            log=[dict(text=f"{player_name} 使用 私人牌组")])
                for room_id, version in (("finished", 2), ("unfinished", 1), ("finished", 1)):
                    trace = dict(version=version, seat=0, team=1, accepted=True, executedIndex=0,
                                 view=view, chosenAction=dict(kind="choose", token=private),
                                 legalActions=[dict(kind="choose", label=f"选择 {player_name}")], search=dict(visits=3))
                    conn.execute("INSERT INTO bot_traces VALUES (?, ?, ?, 1)", (room_id, version, json.dumps(trace)))
                conn.execute("INSERT INTO commands VALUES ('finished','open-response',0,1,?)",
                             (json.dumps(dict(kind="beginResponse")),))
                conn.commit()
            subprocess.run([sys.executable, str(Path(__file__).with_name("r2-arena-sync.py")),
                            "export-sqlite", "--db", str(db), "--out-jsonl", str(log),
                            "--out-decks", str(decks), "--out-decisions", str(decisions),
                            "--source", "aliyun"], check=True, capture_output=True)
            with gzip.open(decisions, "rt", encoding="utf-8") as file:
                exported = file.read()
            for value in (private, player_name, "私人牌组", '"inviteCode"', '"token"'):
                self.assertNotIn(value, exported)
            with gzip.open(log, "rt", encoding="utf-8") as file:
                records = [json.loads(line) for line in file]
            self.assertEqual(records[1:], legacy[1:])
            self.assertTrue(all("botTraces" not in record for record in records))
            traces = [json.loads(line) for line in exported.splitlines()]
            self.assertEqual([(row["source"], row["roomId"], row["revision"], row["seat"], row["outcome"])
                              for row in traces], [("aliyun", "finished", "2", 0, 1)])
            self.assertEqual(traces[0]["chosenAction"], {"kind": "choose"})
            self.assertEqual(traces[0]["search"], {"visits": 3})
            self.assertEqual(traces[0]["view"]["yourDeck"], {"cards": []})
            self.assertEqual(traces[0]["view"]["log"], [{"text": "p0 使用 牌组"}])
            self.assertEqual(traces[0]["legalActions"][0]["label"], "选择 p0")

    def test_sites_journal_shards_survive_an_interrupted_upload(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            db, outbox = root / "sites.sqlite3", root / "outbox"
            with closing(sqlite3.connect(db)) as conn:
                conn.executescript("""
                    CREATE TABLE rooms(id, version, updated_ms, state);
                    CREATE TABLE journal(room_id, version, entry);
                """)
                game = dict(status="finished", version=8, mode="duel", seed=1, versions={}, first_team=0,
                            winner_team=None, turn=2, chronicle=[],
                            players=[dict(name="Guest", seat=0, deck_id="watchers")])
                conn.execute("INSERT INTO rooms VALUES ('same-room',9,200,?)",
                             (json.dumps(dict(game=dict(game, status="playing", version=9))),))
                trace = dict(version=7, seat=0, team=0, accepted=True, executedIndex=0,
                             view=dict(players=[dict(name="Guest", seat=0)]))
                entry = dict(SessionEvents=dict(events=[dict(Command=dict(seat=0, command=dict(
                    commandId="bot:0:7", expectedVersion=7, action=dict(kind="passResponse"))))], botTrace=trace,
                    arenaFinish=json.dumps(dict(game=game, pacing=dict(lastServerNowMs=100)))))
                conn.execute("INSERT INTO journal VALUES ('same-room',8,?)", (json.dumps(entry),))
                restart = dict(SessionEvents=dict(events=[dict(Command=dict(seat=0, command=dict(
                    commandId="restart", expectedVersion=8, action=dict(kind="game", action=dict(kind="restart")))))]))
                conn.execute("INSERT INTO journal VALUES ('same-room',9,?)", (json.dumps(restart),))
                conn.commit()

            sync["queue_sqlite"](db, outbox, "sites")
            [shard] = list((outbox / "meta/decisions").rglob("*.jsonl.gz"))
            with gzip.open(shard, "rt", encoding="utf-8") as file:
                row = json.loads(file.readline())
            self.assertEqual((row["source"], row["revision"], row["outcome"]), ("sites", "7", 0))
            self.assertNotIn("Guest", json.dumps(row))
            self.assertEqual(len(list((outbox / "meta/live").rglob("*.jsonl.gz"))), 1)

            remote, attempts = set(), []

            class InterruptedR2:
                def keys(self, prefix):
                    return [key for key in remote if key.startswith(prefix)]

                def push(self, path, key):
                    attempts.append(key)
                    if len(attempts) == 2:
                        raise OSError("connection lost")
                    remote.add(key)

            r2 = InterruptedR2()
            with self.assertRaises(OSError):
                sync["sync_outbox"](r2, outbox, "sites")
            sync["queue_sqlite"](db, outbox, "sites")
            sync["sync_outbox"](r2, outbox, "sites")
            sync["sync_outbox"](r2, outbox, "sites")
            self.assertEqual(len(remote), 2)
            self.assertEqual(attempts, [attempts[0], attempts[1], attempts[1]])


class SyncTests(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.dest = Path(temp.name)
        self.secret = os.urandom(32).hex()
        self.access = os.urandom(16).hex()
        env = self.dest / ".env"
        env.write_text(f"R2_ENDPOINT=https://storage.invalid\nR2_BUCKET=arena\n"
                       f"R2_ACCESS_KEY_ID={self.access}\nR2_SECRET_ACCESS_KEY='{self.secret}'\n")
        with patch.dict(os.environ, clear=True):
            self.r2 = sync["R2"](sync["settings"](env))
        self.http = self.enterContext(patch("http.client.HTTPSConnection")).return_value

    def test_signed_conditional_put(self):
        path = self.dest / "data"
        path.write_bytes(b"game")
        self.http.getresponse.return_value = response(b"", 412)
        self.r2.push(path, "a b/c+")
        args, kwargs = self.http.request.call_args
        self.assertEqual(args, ("PUT", "/arena/a%20b/c%2B"))
        headers = kwargs["headers"]
        now = headers["x-amz-date"]
        scope = f"{now[:8]}/auto/s3/aws4_request"
        digest = hashlib.sha256(b"game").hexdigest()
        signed = "content-length;host;if-none-match;x-amz-content-sha256;x-amz-date"
        request = (f"PUT\n/arena/a%20b/c%2B\n\ncontent-length:4\nhost:storage.invalid\n"
                   f"if-none-match:*\nx-amz-content-sha256:{digest}\nx-amz-date:{now}\n\n{signed}\n{digest}")
        value = f"AWS4-HMAC-SHA256\n{now}\n{scope}\n{hashlib.sha256(request.encode()).hexdigest()}"
        key = b"AWS4" + self.secret.encode()
        for part in [now[:8].encode(), b"auto", b"s3", b"aws4_request", value.encode()]:
            key = hmac.digest(key, part, "sha256")
        self.assertEqual(headers["Authorization"],
                         f"AWS4-HMAC-SHA256 Credential={self.access}/{scope}, SignedHeaders={signed}, Signature={key.hex()}")

    def test_pages_skip_existing_and_escape_keys(self):
        (self.dest / "old").write_bytes(b"keep")
        self.http.getresponse.side_effect = [
            response(b'<ListBucketResult xmlns="urn:s3"><Contents><Key>old</Key></Contents>'
                     b'<NextContinuationToken>a+/=</NextContinuationToken></ListBucketResult>'),
            response(b'<ListBucketResult><Contents><Key>a b/c</Key></Contents></ListBucketResult>'),
            response(b"new"),
        ]
        self.r2.pull("", self.dest)
        self.assertEqual((self.dest / "old").read_bytes(), b"keep")
        self.assertEqual((self.dest / "a b/c").read_bytes(), b"new")
        self.assertEqual([c.args[1] for c in self.http.request.call_args_list], [
            "/arena?list-type=2&prefix=", "/arena?continuation-token=a%2B%2F%3D&list-type=2&prefix=",
            "/arena/a%20b/c",
        ])

    def test_unsafe_or_interrupted_download_does_not_leave_a_file(self):
        with patch.object(self.r2, "keys", return_value=["../outside"]), self.assertRaises(ValueError):
            self.r2.pull("", self.dest)
        self.http.getresponse.return_value = response(b"partial", remaining=5)
        with patch.object(self.r2, "keys", return_value=["data"]), self.assertRaises(OSError):
            self.r2.pull("", self.dest)
        self.assertFalse((self.dest / "data").exists())


if __name__ == "__main__":
    unittest.main()
