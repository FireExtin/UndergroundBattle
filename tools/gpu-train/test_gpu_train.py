import struct
import gzip
import importlib.util
import json
import os
import subprocess
import sys
import tempfile
import unittest
from itertools import islice
from pathlib import Path

import dataset
import hwn_codec as hwn
import remap_hwn4
import train_gpu

HERE = Path(__file__).resolve().parent
CLEAN = Path(os.environ.get("HWN_CLEAN_JSONL", Path.home() /
                            "Documents/Codex/hidden-world/jobs/master-ai/rick-arena-200/clean-194.jsonl"))
HAS_TORCH = importlib.util.find_spec("torch") is not None


def model_inputs():
    return (
        [((i + 16) % 17 - 8) / 256 for i in range(hwn.STATE_BASE)],
        ([0, 14, 14, 655], [], [42, 692]),
        [[((i + 1) % 5 - 2) / 4 for i in range(hwn.ACTION_BASE)], [0.0] * hwn.ACTION_BASE],
        [(42, -1), (702, 655)],
    )


def live_trace(room="test-room"):
    legal = [{"kind": "pass"}, {"kind": "play", "targetId": "s1"}, {"kind": "privilege"}]
    p0 = dict(id="p0", team=0, score=0, handCount=0, deckCount=40, eliminated=False)
    p1 = dict(p0, id="p1", team=1)
    view = dict(you="p0", players=[p0, p1], firstTeam=0, activeTeam=1, winScore=8, turn=3,
                phase="action", hand=[], assets=[], graveyard=[], regions=[],
                stack=[dict(id="s1", cardId="LC08", controller="p1")], legalActions=legal)
    search = dict(candidate_indices=[1, 0], visit_probs=[0.75, 0.25], rule_scores=[50, -25],
                  root_q=0.5, value_team=1)
    return dict(roomId=room, team=0, view=view, legalActions=legal, chosenIndex=1,
                accepted=True, search=search)


class CodecTests(unittest.TestCase):
    def test_real_binary_round_trip_and_offsets(self):
        expected = (0, 44544, 44800, 77568, 77696, 77824, 77825, 105665, 105825,
                    118305, 118465, 159425, 159553, 159681, 159682, 176066)
        self.assertEqual(hwn.BOUNDARIES, expected)
        self.assertEqual(hwn.MAX_CARDS, 1024)
        self.assertEqual(hwn.WEIGHT_COUNT, 176066)
        self.assertEqual(hwn.HEADER.unpack_from(hwn.WEIGHT_FILE.read_bytes()), (b"HWN4", 176066))
        self.assertEqual(hwn.WEIGHT_FILE.stat().st_size, 352140)
        weights = hwn.read_hwn4(hwn.WEIGHT_FILE)
        for name, (start, end) in hwn.OFFSETS.items():
            self.assertEqual(len(weights[name]), end - start, name)
        self.assertTrue(hwn.round_trip_matches())
        with tempfile.TemporaryDirectory() as tmp:
            output = Path(tmp) / "copy.bin"
            hwn.write_hwn4(output, weights)
            self.assertEqual(output.read_bytes(), hwn.WEIGHT_FILE.read_bytes())

    def test_rust_f16_ties_and_overflow(self):
        self.assertEqual(hwn.rust_half(1.0 + 2 ** -11), 0x3C01)
        self.assertEqual(hwn.rust_half(2 ** -25), 0x0001)
        self.assertEqual(hwn.rust_half(-0.0), 0x8000)
        self.assertEqual(hwn.rust_half(70_000), 0x7BFF)

    def test_reference_against_rust_forward(self):
        flat = [
            struct.unpack("<e", struct.pack("<H", hwn.rust_half(((i % 29) - 14) / 128.0)))[0]
            for i in range(hwn.WEIGHT_COUNT)
        ]
        synthetic = {name: flat[start:end] for name, (start, end) in hwn.OFFSETS.items()}
        value, logits = hwn.reference_forward(synthetic, *model_inputs())
        # Same f32 bits as nn.rs::tests::embedded_forward_fixture (independent of live champion updates).
        bits = [hwn.U32.unpack(hwn.F32.pack(x))[0] for x in (value, *logits)]
        self.assertEqual(bits, [0x3CB698CE, 0x3E2AED6C, 0x3E397D79])

    def test_remap_reorders_embeddings_without_reencoding(self):
        start = hwn.HEADER.size + hwn.OFFSETS["card_emb"][0] * 2
        row_bytes = hwn.EMB_DIM * 2
        source = bytearray(start + 700 * row_bytes)
        hwn.HEADER.pack_into(source, 0, b"HWN4", 170882)
        source[hwn.HEADER.size:start] = b"\x01\x80" * hwn.OFFSETS["card_emb"][0]
        source[start:start + 2 * row_bytes] = b"\x01\x00" * hwn.EMB_DIM + b"\x00\x80" * hwn.EMB_DIM
        with self.assertRaises(ValueError):
            hwn.decode(source)
        result = remap_hwn4.remap(source, ["MSLC06", "MSJC09"])
        self.assertEqual(result[hwn.HEADER.size:start], source[hwn.HEADER.size:start])
        rows = [bytes(row_bytes)] * 1024
        rows[692] = source[start:start + row_bytes]
        rows[655] = source[start + row_bytes:start + 2 * row_bytes]
        self.assertEqual(result[start:], b"".join(rows))


class DatasetTests(unittest.TestCase):
    def test_manifest_keeps_societies_and_appends_bh_cards(self):
        slots, _, definitions = dataset.catalog()
        self.assertEqual(sorted(slots.values()), list(range(len(slots))))
        self.assertLessEqual(len(slots), hwn.MAX_CARDS)
        self.assertEqual(slots["MSJC09"], 655)
        self.assertEqual(slots["MSLC06"], 692)
        bh = "BH09 BH12 BH23 BH24 BH27 BH29 BH32 BH36 BH41 BH51".split()
        self.assertEqual([slots[card_id] for card_id in bh], list(range(693, 703)))
        self.assertTrue(definitions.keys() <= slots.keys())

    def test_first_100_clean_decisions(self):
        samples = list(islice(dataset.iter_samples([CLEAN]), 100))
        self.assertEqual(len(samples), 100)
        raw = list(islice(dataset.records(CLEAN), 100))
        for row, s in zip(raw, samples):
            self.assertEqual(len(s.state_base), hwn.STATE_BASE)
            self.assertEqual(len(s.state_ids), 4)
            self.assertEqual(len(s.policy), len(row["legalActions"]))
            self.assertTrue(all(len(a) == hwn.ACTION_BASE for a in s.action_bases))
            self.assertEqual(sum(s.policy), 1.0)
            self.assertEqual(s.policy[row["chosenIndex"]], 1.0)
            self.assertEqual(s.value, row["outcome"])
        slots = dataset.catalog()[0]
        self.assertEqual(samples[0].state_ids[0][0], slots["LC08"])
        self.assertEqual(samples[0].state_ids[1], [slots["MSLC04"]])
        self.assertEqual(samples[0].action_ids[1], (slots["LC08"], -1))
        self.assertAlmostEqual(samples[0].state_base[15], len(raw[0]["view"]["hand"]) / 7)

    def test_gzip_live_trace_with_r2_room_outcome(self):
        trace = live_trace()
        with tempfile.TemporaryDirectory() as tmp:
            live = Path(tmp) / "decisions.jsonl.gz"
            rooms = Path(tmp) / "rooms.jsonl.gz"
            summary = Path(tmp) / "selfplay-games.jsonl"
            summary.write_text('{"seed":"2","outcome":"finished"}\n', encoding="utf-8")
            with gzip.open(live, "wt", encoding="utf-8") as output:
                output.write(json.dumps(trace) + "\n")
            with gzip.open(rooms, "wt", encoding="utf-8") as output:
                output.write(json.dumps(dict(roomId="test-room", winnerTeam=0, commands=[])) + "\n")
            paths, winners = dataset.sources(dataset.data_files(tmp))
            self.assertEqual(paths, [live])
            [s] = dataset.iter_samples(paths, winners=winners)
        self.assertEqual(s.policy, [0.75, 0.25])
        self.assertEqual([a[8] for a in s.action_bases], [1.0, -0.5])
        self.assertEqual(s.action_ids, [(-1, 512), (-1, -1)])
        self.assertEqual(s.state_ids[3], [512])
        self.assertAlmostEqual(s.value, 0.4)
        self.assertEqual(dataset.sample(trace).value, -0.5)

    def test_flat_and_nested_traces_preserve_scores_and_share_outcomes(self):
        flat = dict(live_trace("flat"), version=123, seat=0, search=None, executedIndex=0,
                    rule_scores=[-75, 25, 0])
        nested = dict(live_trace("nested"), version=124, seat=0)
        del nested["roomId"]
        with tempfile.TemporaryDirectory() as tmp:
            shard = Path(tmp) / "shard.jsonl"
            rooms = Path(tmp) / "rooms.jsonl.gz"
            api = Path(tmp) / "live-api.json"
            shard.write_text(json.dumps(flat) + "\n", encoding="utf-8")
            api.write_text(json.dumps([live_trace("api")], indent=2), encoding="utf-8")
            with gzip.open(rooms, "wt", encoding="utf-8") as output:
                output.write(json.dumps(dict(roomId="flat", winnerTeam=1, botTraces=[flat])) + "\n")
                output.write(json.dumps(dict(roomId="nested", winnerTeam=None, botTraces=[nested])) + "\n")
            paths, winners = dataset.sources(dataset.data_files(tmp))
            self.assertEqual(paths, [shard, rooms])
            first, second = dataset.iter_samples(paths, winners=winners)
            [api_sample] = dataset.iter_samples(dataset.data_files(api))
        self.assertEqual(first.game, ("", "flat"))
        self.assertEqual(first.policy, [1.0, 0.0, 0.0])
        self.assertEqual([a[8] for a in first.action_bases], [-1.5, 0.5, 0.0])
        self.assertEqual(first.value, -1.0)
        self.assertEqual(second.game, ("", "nested"))
        self.assertEqual([a[8] for a in second.action_bases], [1.0, -0.5])
        self.assertAlmostEqual(second.value, -0.2)
        self.assertEqual(api_sample.game, ("", "api"))
        flat["search"] = dict(candidate_indices=[1, 0], visit_probs=[0.75, 0.25])
        self.assertEqual([a[8] for a in dataset.sample(flat).action_bases], [0.5, -1.5])

    def test_source_scopes_winners_and_replayed_revisions(self):
        a = dict(live_trace(), source="aliyun", seat=0)
        a["view"]["version"] = 123
        retry = dict(a, revision="123", gameIndex=7)
        b = dict(a, source="sites")
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            (root / "decisions.jsonl").write_text("\n".join(map(json.dumps, (a, retry, b))))
            rooms = [dict(source=row["source"], roomId=row["roomId"], winnerTeam=team, commands=[])
                     for row, team in ((a, 0), (b, 1))]
            (root / "rooms.jsonl").write_text("\n".join(map(json.dumps, rooms)))
            paths, winners = dataset.sources(dataset.data_files(root))
            samples = list(dataset.iter_samples(paths, winners=winners))
        self.assertEqual([s.game for s in samples], [('aliyun', 'test-room'), ('sites', 'test-room')])
        self.assertAlmostEqual(samples[0].value, 0.4)
        self.assertAlmostEqual(samples[1].value, -0.8)

    def test_local_arena_header_and_committed_action(self):
        view = live_trace()["view"]
        view.update(you="p1", version=7)
        view["players"][1]["seat"] = 1
        chosen = dict(kind="play", targetId="s1")
        command = dict(action=dict(kind="game", action=chosen))
        event = dict(view=view, chosen=chosen, receipt=command, sent=command)
        header = dict(recordFormat="UWProLocalArenaEvents-v1", roomId="room", winnerTeam=0)
        rows = [header, dict(event, receipt=None), dict(event, chosen=dict(kind="pass")),
                dict(event, view=dict(view, legalActions=[chosen])), event, dict(end=True)]
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "game.jsonl.gz"
            with gzip.open(path, "wt") as file:
                for row in rows:
                    print(json.dumps(row), file=file)
            paths, _ = dataset.sources([path])
            record, = dataset.records(path)
            self.assertEqual((record["roomId"], record["seat"], record["winnerTeam"]), ("room", 1, 0))
            sample, = dataset.iter_samples(paths)
            self.assertEqual((sample.policy, sample.value), ([0, 1, 0], -1))

    def test_behavior_uses_executed_action_but_parameterized_menu_stays_untrained(self):
        row = dict(live_trace(), search=None, executedIndex=0, outcome=-1, supervision="behavior")
        self.assertEqual(dataset.sample(row).policy, [1.0, 0.0, 0.0])
        row["supervision"] = "menu"
        self.assertIsNone(dataset.sample(row))


class ModuleTests(unittest.TestCase):
    def test_syntax_and_imports_without_site_packages(self):
        for path in HERE.glob("*.py"):
            compile(path.read_bytes(), str(path), "exec")
        code = """\
import dataset, hwn_codec, train_gpu
try:
    import models
except ModuleNotFoundError as error:
    if error.name != "torch":
        raise
"""
        subprocess.run([sys.executable, "-S", "-c", code], cwd=HERE, check=True)
        result = subprocess.run([sys.executable, "-S", str(HERE / "train_gpu.py"), "--help"],
                                check=True, capture_output=True, text=True)
        self.assertIn("--init-hwn4", result.stdout)
        self.assertIn("--distill-from", result.stdout)


@unittest.skipUnless(HAS_TORCH, "PyTorch is optional")
class TorchTests(unittest.TestCase):
    def test_hwn4_forward_backward_and_export(self):
        import torch
        from models import HWN4TorchNet

        torch.set_num_threads(1)
        net = HWN4TorchNet()
        net.load_hwn4(hwn.WEIGHT_FILE)
        state, slots, actions, ids = model_inputs()
        s = dataset.Sample(("test", 0), state, (*slots, []), actions, ids, [0.75, 0.25], 0.4)
        value, logits = net(*train_gpu.collate([s])[:4])
        expected_value, expected_logits = hwn.reference_forward(hwn.read_hwn4(hwn.WEIGHT_FILE), *model_inputs())
        torch.testing.assert_close(value, torch.tensor([expected_value]), atol=2e-5, rtol=2e-5)
        torch.testing.assert_close(logits, torch.tensor([expected_logits]), atol=2e-5, rtol=2e-5)
        (value.square().sum() + logits.square().sum()).backward()
        self.assertGreater(net.card_emb.grad.abs().sum().item(), 0)
        self.assertGreater(net.pol_h_w.grad.abs().sum().item(), 0)
        self.assertGreater(net.val_w1.grad.abs().sum().item(), 0)
        with tempfile.TemporaryDirectory() as tmp:
            output = Path(tmp) / "model.bin"
            net.export_hwn4(output)
            self.assertEqual(output.read_bytes(), hwn.WEIGHT_FILE.read_bytes())

    def test_hwn5_attention_and_backward(self):
        import torch
        from models import HWN5ResAttentionNet

        torch.set_num_threads(1)
        net = HWN5ResAttentionNet()
        params = sum(p.numel() for p in net.parameters())
        self.assertTrue(2_000_000 <= params <= 4_000_000)
        s = dataset.sample(live_trace())
        empty = dataset.Sample(("empty", 0), s.state_base, ([], [], [], []),
                               s.action_bases[:1], s.action_ids[:1], [1.0], None)
        batch = train_gpu.collate([s, empty])
        self.assertEqual(batch[4].tolist(), [[True, True], [True, False]])
        value, logits = net(*batch[:4])
        self.assertTrue(torch.isfinite(value).all())
        self.assertTrue(torch.isfinite(logits).all())
        (value.square().sum() + logits.square().sum()).backward()
        self.assertGreater(net.attention.in_proj_weight.grad.abs().sum().item(), 0)

    def test_training_cli_saves_best_hwn4(self):
        import torch
        from models import HWN4TorchNet

        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "decisions.jsonl"
            cache = Path(tmp) / "batches.pt"
            out = Path(tmp) / "run"
            rows = [live_trace(f"game-{i}") for i in range(12)]
            rows[0]["search"] = None
            rows[0]["view"]["legalActions"] = rows[0]["legalActions"] = [{"kind": "pass"}]
            rows[0]["chosenIndex"] = 0
            path.write_text("".join(json.dumps(row) + "\n" for row in rows), encoding="utf-8")
            env = dict(os.environ, OMP_NUM_THREADS="1", MKL_NUM_THREADS="1",
                       CUDA_VISIBLE_DEVICES="", HIP_VISIBLE_DEVICES="")
            command = [
                sys.executable, str(HERE / "train_gpu.py"), "--arch", "hwn4", "--data", str(path),
                "--out-dir", str(out), "--init-hwn4", str(hwn.WEIGHT_FILE), "--batch-size", "3",
                "--epochs", "1", "--val-split", "0.5", "--tensor-cache", str(cache),
            ]
            failed = subprocess.run(command + ["--require-gpu"], env=env, capture_output=True, text=True)
            self.assertNotEqual(failed.returncode, 0)
            self.assertIn("PyTorch cannot access", failed.stderr)
            self.assertFalse(out.exists())
            built = subprocess.run(command, env=env, check=True, capture_output=True, text=True)
            self.assertIn("tensor cache built", built.stdout)
            original = (out / "hwn4.bin").read_bytes()
            teacher = Path(tmp) / "teacher"
            subprocess.run([sys.executable, str(HERE / "train_gpu.py"), "--arch", "hwn5", "--data", str(path),
                            "--out-dir", str(teacher), "--batch-size", "3", "--epochs", "1", "--val-split", "0.5"],
                           env=env, check=True, capture_output=True, text=True)
            teacher = teacher / "best.pt"
            run = subprocess.run(command + ["--distill-from", str(teacher)], env=env, check=True,
                                 capture_output=True, text=True)
            self.assertIn("tensor cache hit", run.stdout)
            self.assertRegex(run.stdout, r"load=\d+\.\d+s featurize=\d+\.\d+s fit=\d+\.\d+s eval=\d+\.\d+s")
            checkpoint = torch.load(out / "best.pt", map_location="cpu", weights_only=True)
            self.assertEqual(checkpoint["epoch"], 1)
            self.assertLess(checkpoint["val_loss"], float("inf"))
            self.assertNotEqual((out / "hwn4.bin").read_bytes(), hwn.WEIGHT_FILE.read_bytes())
            self.assertNotEqual((out / "hwn4.bin").read_bytes(), original)
            self.assertTrue(hwn.round_trip_matches(out / "hwn4.bin"))
            net = HWN4TorchNet()
            net.load_state_dict(checkpoint["model"])
            copied = out / "from-checkpoint.bin"
            net.export_hwn4(copied)
            self.assertEqual(copied.read_bytes(), (out / "hwn4.bin").read_bytes())
