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
from contextlib import closing
from pathlib import Path
from unittest.mock import patch

sync = runpy.run_path(str(Path(__file__).with_name("r2-arena-sync.py")))


def response(data, status=200, remaining=0):
    stream = io.BytesIO(data)
    stream.status = status
    stream.length = remaining
    return stream


class ExportTests(unittest.TestCase):
    def test_finished_traces_are_ordered_and_redacted_and_old_databases_still_export(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            db, log, decks = (root / name for name in ("arena.sqlite3", "rooms.jsonl.gz", "decks.json"))
            with closing(sqlite3.connect(db)) as conn:
                conn.executescript("""
                    CREATE TABLE rooms(id, revision, updated_ms, state);
                    CREATE TABLE commands(room_id, command_id, seat, expected_version, action);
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
                    trace = dict(version=version, view=view, chosenAction=dict(kind="choose", token=private),
                                 legalActions=[dict(kind="choose", label=f"选择 {player_name}")], search=dict(visits=3))
                    conn.execute("INSERT INTO bot_traces VALUES (?, ?, ?, 1)", (room_id, version, json.dumps(trace)))
                conn.commit()
            sync["export_sqlite"](db, log, decks)
            with gzip.open(log, "rt", encoding="utf-8") as file:
                exported = file.read()
            for value in (private, player_name, "私人牌组", '"inviteCode"', '"token"'):
                self.assertNotIn(value, exported)
            records = [json.loads(line) for line in exported.splitlines()]
            self.assertEqual(records[1:], legacy[1:])
            traces = records[0].pop("botTraces")
            self.assertEqual(records[0], legacy[0])
            self.assertEqual([trace["version"] for trace in traces], [1, 2])
            self.assertEqual(traces[0]["chosenAction"], {"kind": "choose"})
            self.assertEqual(traces[0]["search"], {"visits": 3})
            self.assertEqual(traces[0]["view"]["yourDeck"], {"cards": []})
            self.assertEqual(traces[0]["view"]["log"], [{"text": "p0 使用 牌组"}])
            self.assertEqual(traces[0]["legalActions"][0]["label"], "选择 p0")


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
