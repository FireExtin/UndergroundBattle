"""用编目身份、公开的逐卡名单和计划批次检查迁移清单。"""
import unittest
from collections import Counter
from xml.etree import ElementTree as ET

import batch01
import inventory as inv
import review


class InventoryTests(unittest.TestCase):
    def test_renumber_by_old_identity_and_reuse_vacated_number(self):
        def card(code, name):
            return f"<card><name>{code} {name}</name><prop><hwid>{code}</hwid></prop></card>"

        nodes = [ET.fromstring(card("DQ01", "甲地区")), ET.fromstring(card("DQ02", "旧地区"))]
        batches = [{"retired": [{"id": "DQ02", "name": "旧地区"}],
                    "renumbered": [{"oldId": "DQ01", "name": "甲地区", "newId": "DQ02"}],
                    "addedId": "DQ01", "addedXml": card("DQ01", "新地区")}]
        results = [(k, name) for k, name, _ in inv.catalog_nodes(nodes, batches)]
        self.assertEqual(results, [("DQ02", "甲地区"), ("DQ01", "新地区")])
        self.assertEqual(inv.canonical_id("DQ01", "新地区", batches), "DQ01")

    def test_formatting_retains_costs_signs_and_values(self):
        self.assertEqual(inv.grade("快速行动①：获得永久战斗2", ["**快速行动**1，获得［黑刀］［黑刀］。"], None), "仅格式差异")
        self.assertNotEqual(inv.clean("隐秘+2"), inv.clean("隐秘-2"))
        self.assertNotEqual(inv.clean("永久战斗2"), inv.clean("临时战斗2"))
        self.assertEqual(inv.grade("灵体", ["灵体"], "原图在词前印月形"), "规则差异")

    def test_nested_effect_names_are_per_card(self):
        plan = {"watch": [{"effect": "draw"}, {"effect": "batch", "operation": "seal", "then": {"effect": "draw"}}]}
        self.assertEqual(inv.plan_values(plan, {"effect"}), ["batch", "draw"])
        self.assertEqual(set(inv.effect_pairs(plan)), {("batch", "seal"), ("draw", None)})

    @classmethod
    def setUpClass(cls):
        cls.data = inv.read_json(inv.DOCS / "inventory.json")
        cls.records = cls.data["cards"]
        cls.by_id = {r["id"]: r for r in cls.records}

    def test_each_pending_id_once(self):
        expected = {k: v for k, v in inv.roster().items() if v != "已实现"}
        self.assertEqual(Counter(r["id"] for r in self.records), Counter(expected.keys()))
        self.assertEqual({k: r["status"] for k, r in self.by_id.items()}, expected)
        self.assertEqual(set(review.PRIMITIVES), {p for r in self.records for p in r["primitives"]})

    def test_district_editions_and_missing_reference(self):
        western = self.by_id["DQBQ01"]
        veil = self.by_id["DQWM005"]
        self.assertEqual(western["name"], veil["name"])
        self.assertEqual([c["sources"]["underworld"]["id"] for c in (western, veil)], ["DQ20", "DQ16"])
        self.assertEqual(inv.number_key(western["sources"]["underworldPro"]["id"]), ("DQ", 20))
        self.assertTrue(western["sources"]["underworldPro"]["exists"])
        self.assertFalse(western["sources"]["underworldPro"]["playerEffect"])
        self.assertFalse(self.by_id["TEST043"]["sources"]["underworld"]["exists"])
        self.assertEqual(self.by_id["TEST043"]["textDifference"], "规则差异")
        self.assertEqual(self.data["metadata"]["districtAliases"]["DQJC116"], "DQ10")

    def test_ir_and_dependencies(self):
        self.assertTrue(self.by_id["JZ62"]["directlyExpressible"])
        self.assertIn("检索扩展", self.by_id["BQ058"]["missingPrimitives"])
        self.assertEqual(self.by_id["WM066"]["dependencies"]["cardIds"], ["TK005"])
        self.assertIn("外", self.by_id["TEST043"]["comparisonScope"])
        self.assertIn("TK011", self.by_id["MSBQ02"]["dependencies"]["cardIds"])
        self.assertIn("JC078", self.by_id["XG22"]["dependencies"]["cardIds"])

    def test_keyword_event_reuse_respects_printed_conditions(self):
        translated = [r["id"] for r in self.records if r.get("s2aCoverage") and r["directlyExpressible"]]
        self.assertEqual(translated, ["BQ021", "CQ11", "XG37"])
        self.assertNotIn("s2aCoverage", self.by_id["BQ006"])
        self.assertIn("隐秘", self.by_id["WM083"]["missingPrimitives"])
        self.assertEqual(self.by_id["WM066"]["s2aCoverage"], ["在场角色观察封印"])

    def test_published_and_closed_plans_track_real_shards(self):
        plans = self.data["metadata"]["translatedCards"]
        self.assertEqual({k for k, v in plans.items() if v["phase"] == "2a"}, {"TK005", "CQ30", "JZ60", "JZ64"})
        for k, v in plans.items():
            self.assertEqual(v["status"], inv.roster()[k])
        self.assertEqual(plans["TK003"]["implementation"], "整卡 JSON")
        self.assertEqual(self.by_id["CQ11"]["implementation"], "整卡 JSON")
        self.assertEqual(plans["JC067"]["missingPrimitives"], ["地区对抗"])
        self.assertEqual(self.by_id["JZ53"]["missingPrimitives"], ["事件", "生成"])
        self.assertTrue(plans["JC086"]["directlyExpressible"])
        self.assertIn("fragment", self.by_id["CQ27"]["sources"]["ours"]["effectPlan"])
        self.assertIn("生成", self.by_id["WM066"]["missingPrimitives"])
        self.assertNotIn("封印", self.by_id["WM066"]["missingPrimitives"])
        self.assertIn("事件", self.by_id["BQ056"]["missingPrimitives"])
        self.assertNotIn("事件", self.by_id["WM060"]["missingPrimitives"])
        self.assertEqual(self.by_id["BQ058"]["tier"], "需定制钩子")

    def test_first_batch_completion_counts_whole_cards(self):
        self.assertEqual(list(batch01.CARDS), inv.schedule(self.records)[0][1])
        frontier = batch01.priorities()
        self.assertEqual(frontier[0], (0, (), ("JZ62",)))
        self.assertEqual(set(frontier[2][2]), {"JZ62", "JC098", "WM083"})
        self.assertEqual(len(frontier[-1][2]), 15)
        for size, package, completed in frontier:
            self.assertEqual(size, len(package))
            self.assertEqual(set(completed), {k for k, (_, gaps, _) in batch01.CARDS.items() if set(gaps) <= set(package)})

    def test_numeric_face_differences_survive_equal_ability_text(self):
        cost = self.by_id['LC17']['printedFieldDifferences']['费用']
        self.assertEqual(cost, {'specification': 5, 'underworld': 6, 'underworldPro': 6})
        self.assertEqual(self.by_id['JC098']['printedFieldDifferences']['黑刀']['underworld'], 1)
        self.assertEqual(self.by_id['JC098']['textDifference'], '规则差异')

    def test_batches_and_first_use(self):
        batches = inv.schedule(self.records)
        indices = {k: n for n, (_, batch) in enumerate(batches) for k in batch}
        self.assertEqual(Counter(k for _, batch in batches for k in batch), Counter(self.by_id.keys()))
        self.assertTrue(all(15 <= len(batch) <= 20 for _, batch in batches))
        self.assertEqual(batches[0][1], [k for k in review.FIRST_BATCH if k in self.by_id])
        order = list(inv.FACTIONS.values())
        for r in self.records:
            use = r["firstUse"]
            if use:
                anchor = use["anchor"]
                if anchor in self.by_id:
                    self.assertEqual(indices[r["id"]], indices[anchor])
                    self.assertEqual(use["faction"], self.by_id[anchor]["faction"])
                else:
                    self.assertEqual(inv.roster()[anchor], "已实现")
            faction = (use or r)["faction"]
            for k in r["dependencies"]["cardIds"]:
                dependency = self.by_id.get(k, {}).get("firstUse")
                if dependency:
                    self.assertLessEqual(order.index(dependency["faction"]), order.index(faction))
