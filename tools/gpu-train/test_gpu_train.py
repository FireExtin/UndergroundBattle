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
import train_gpu

HERE = Path(__file__).resolve().parent
CLEAN = Path(os.environ.get("HWN_CLEAN_JSONL", Path.home() /
                            "Documents/Codex/hidden-world/jobs/master-ai/rick-arena-200/clean-194.jsonl"))
HAS_TORCH = importlib.util.find_spec("torch") is not None


def model_inputs():
    return (
        [(i % 17 - 8) / 256 for i in range(hwn.STATE_BASE)],
        ([0, 14, 14, 750], [], [42, 695]),
        [[(i % 5 - 2) / 4 for i in range(hwn.ACTION_BASE)], [0.0] * hwn.ACTION_BASE],
        [(42, -1), (-1, 750)],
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
                    118305, 118465, 159425, 159553, 159681, 159682, 170882)
        self.assertEqual(hwn.BOUNDARIES, expected)
        self.assertEqual(hwn.WEIGHT_COUNT, 170882)
        self.assertEqual(hwn.HEADER.unpack_from(hwn.WEIGHT_FILE.read_bytes()), (b"HWN4", 170882))
        self.assertEqual(hwn.WEIGHT_FILE.stat().st_size, 341772)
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
        value, logits = hwn.reference_forward(hwn.read_hwn4(hwn.WEIGHT_FILE), *model_inputs())
        # Golden values from nn.rs Model::value and Model::policy_logits.
        self.assertAlmostEqual(value, -0.3842796, places=6)
        self.assertAlmostEqual(logits[0], 0.98602676, places=6)
        self.assertAlmostEqual(logits[1], -0.67863965, places=6)


class DatasetTests(unittest.TestCase):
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
        self.assertEqual(s.value, 1.0)
        self.assertEqual(dataset.sample(trace).value, -0.5)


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
            out = Path(tmp) / "run"
            path.write_text("".join(json.dumps(live_trace(f"game-{i}")) + "\n" for i in range(12)),
                            encoding="utf-8")
            env = dict(os.environ, OMP_NUM_THREADS="1", MKL_NUM_THREADS="1",
                       CUDA_VISIBLE_DEVICES="", HIP_VISIBLE_DEVICES="")
            subprocess.run([
                sys.executable, str(HERE / "train_gpu.py"), "--arch", "hwn4", "--data", str(path),
                "--out-dir", str(out), "--init-hwn4", str(hwn.WEIGHT_FILE), "--batch-size", "3",
                "--epochs", "1", "--val-split", "0.5",
            ], env=env, check=True, capture_output=True, text=True)
            checkpoint = torch.load(out / "best.pt", map_location="cpu", weights_only=True)
            self.assertEqual(checkpoint["epoch"], 1)
            self.assertLess(checkpoint["val_loss"], float("inf"))
            self.assertNotEqual((out / "hwn4.bin").read_bytes(), hwn.WEIGHT_FILE.read_bytes())
            net = HWN4TorchNet()
            net.load_state_dict(checkpoint["model"])
            copied = out / "from-checkpoint.bin"
            net.export_hwn4(copied)
            self.assertEqual(copied.read_bytes(), (out / "hwn4.bin").read_bytes())
