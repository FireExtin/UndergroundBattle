import io
import json
import sys
import tempfile
import unittest
from contextlib import redirect_stdout
from pathlib import Path
from unittest.mock import patch

import hw_arena_client as arena


class ArenaTests(unittest.TestCase):
    def test_cli_pairs_both_modes_and_exports_only_committed_labels(self):
        for mode, opposite in (("duel", 1), ("teams", 2)):
            with self.subTest(mode=mode), tempfile.TemporaryDirectory() as tmp:
                requests = []

                class LocalArena:
                    def __init__(self, _server):
                        self.host, self.port = "arena.invalid", 80

                    def request(self, method, path, body=None, token=None):
                        if method == "POST" and path == "/api/match":
                            requests.append(body)
                            return 200, {"ticket": body["ticket"]}
                        seat = requests[-1]["mySeat"]
                        room = str(len(requests))
                        action = {"kind": "asset", "cardId": "card", "label": "Private player"}
                        view = dict(status="playing", version=11, you=f"p{seat}", inviteCode="private-code",
                                    players=[dict(id=f"p{seat}", seat=seat, team=int(seat != 0),
                                                  name="Private player")],
                                    legalActions=[{"kind": "pass"}, action])
                        if path.startswith("/api/match/"):
                            return 200, dict(status="matched", roomId=room, token="private-token", seat=seat, view=view)
                        self.assert_command(method, path, body, token, room)
                        return 200, dict(view, status="finished", winnerTeam=0, version=12)

                    def assert_command(self, method, path, body, token, room):
                        if (method, path, body["expectedVersion"], token) != (
                            "POST", f"/api/rooms/{room}/commands", 11, "private-token"
                        ) or body["action"] != {"kind": "game", "action": {"kind": "asset", "cardId": "card"}}:
                            raise AssertionError("unexpected command")

                    def close(self):
                        pass

                out = Path(tmp, "decisions.jsonl")
                args = ["arena", "--mode", mode, "--swap-sides", "--game-seed", "19",
                        "--source", "test", "--out", str(out), "--my-deck", "random", "--opp-deck", "random"]
                with patch.object(sys, "argv", args), patch.object(arena, "KeepAliveClient", LocalArena), redirect_stdout(io.StringIO()) as stdout:
                    arena.main()

                self.assertEqual([(r["mode"], r["mySeat"], r["gameSeed"], r["firstTeam"]) for r in requests],
                                 [(mode, 0, 19, 0), (mode, opposite, 19, 0)])
                self.assertEqual((requests[0]["deck"], requests[0]["botDeck"]),
                                 (requests[1]["deck"], requests[1]["botDeck"]))
                self.assertEqual(len({r["ticket"] for r in requests}), 2)
                text = out.read_text()
                self.assertNotIn("private-", text)
                self.assertNotIn("Private player", text)
                self.assertEqual([(r["seat"], r["executedIndex"], r["outcome"]) for r in map(json.loads, text.splitlines())],
                                 [(0, 1, 1), (opposite, 1, -1)])
                self.assertIn(f"{mode}: 1W-1L-0D (50.0%)", stdout.getvalue())

    def test_transport_retries_the_same_command_after_a_lost_reply(self):
        with patch.object(arena.http.client, "HTTPConnection") as connection:
            conn = connection.return_value
            conn.getresponse.side_effect = [arena.http.client.RemoteDisconnected(),
                                            type("Response", (), {"status": 200, "read": lambda _: b'{}'})()]
            client = arena.KeepAliveClient("http://arena.invalid")
            self.assertEqual(client.request("POST", "/command", {"commandId": "move"}), (200, {}))
            self.assertEqual(conn.request.call_count, 2)
            self.assertEqual(*conn.request.call_args_list)
