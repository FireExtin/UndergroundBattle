"""用编目身份、公开的逐卡名单和计划批次检查迁移清单。"""
import unittest
from collections import Counter
from itertools import combinations
from xml.etree import ElementTree as ET

import batches as batch_review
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
        translated = [r["id"] for r in self.records if r.get("s2aCoverage") and r["directlyExpressible"]
                      and r.get("implementation") != "私有内核已完成"]
        self.assertEqual(translated, ["BQ021", "CQ11", "JZ12", "JZ47", "LC27", "TEST034", "XG37", "ZHWM026"])
        self.assertNotIn("s2aCoverage", self.by_id["BQ006"])
        self.assertEqual(self.by_id["WM083"]["requiredCapabilities"], [])
        self.assertEqual(self.by_id["WM066"]["s2aCoverage"], ["在场角色观察封印"])

    def test_published_and_closed_plans_track_real_shards(self):
        plans = self.data["metadata"]["translatedCards"]
        self.assertEqual({k for k, v in plans.items() if v["phase"] == "2a"}, {"TK005", "CQ30", "JZ60", "JZ64"})
        for k, v in plans.items():
            self.assertEqual(v["status"], inv.roster()[k])
        self.assertEqual(plans["TK003"]["implementation"], "整卡 JSON")
        self.assertEqual(self.by_id["CQ11"]["implementation"], "整卡 JSON")
        self.assertEqual(plans["JC067"]["missingPrimitives"], ["地区对抗"])
        self.assertEqual(self.by_id["JZ53"]["missingPrimitives"], ["事件"])
        self.assertTrue(plans["JC086"]["directlyExpressible"])
        self.assertIn("fragment", self.by_id["CQ27"]["sources"]["ours"]["effectPlan"])
        self.assertEqual(self.by_id["WM066"]["implementation"], "私有内核已完成")
        self.assertNotIn("封印", self.by_id["WM066"]["missingPrimitives"])
        self.assertIn("事件", self.by_id["BQ056"]["missingPrimitives"])
        self.assertNotIn("事件", self.by_id["WM060"]["missingPrimitives"])
        self.assertEqual(self.by_id["BQ058"]["tier"], "需定制钩子")

    def test_each_batch_capability_has_its_rule_parameters(self):
        gaps = {g for _, needs, _ in batch_review.CARDS.values() for g in needs}
        self.assertEqual(gaps | set(batch_review.FIRST_IR), set(batch_review.CAPABILITY_PARAMETERS))
        self.assertIn("宿主", batch_review.CAPABILITY_PARAMETERS["非检索封印"])

    def test_first_batch_completion_counts_whole_cards(self):
        order = inv.schedule(self.records)[0][1]
        frontier = batch_review.priorities(order)
        self.assertEqual(frontier, [(0, (), tuple(order))])
        self.assertEqual(len(order), 15)
        for k in order:
            self.assertEqual(self.by_id[k]["implementation"], "私有内核已完成")
            self.assertEqual(self.by_id[k]["status"], inv.roster()[k])
            self.assertEqual(self.by_id[k]["missingPrimitives"], [])
        vocab = self.data["metadata"]["irVocabulary"]
        self.assertEqual(vocab, inv.ir_vocabulary())
        self.assertIn("SourceSeal", vocab["SealFrom"])
        self.assertIn("EachPlayer", vocab["PlanOp"])
        self.assertIn("OwnDraw", vocab["Activation"])
        self.assertIn("GraveTarget", vocab["PlaceFrom"])

    def test_completed_schedule_tracks_provider_and_public_status(self):
        batches = inv.schedule(self.records)
        for _, order in batches[:9]:
            for k in order:
                r = self.by_id[k]
                self.assertEqual(r["implementation"], "私有内核已完成", k)
                self.assertEqual((r["status"], r["tier"], r["requiredCapabilities"], r["missingPrimitives"]),
                                 (inv.roster()[k], "纯 JSON", [], []), k)
                shard = r["sources"]["ours"]["effectPlan"]["file"]
                self.assertIn(k, [p["id"] for p in inv.read_json(inv.ROOT / "rust-game/data/effects" / shard)])
        self.assertIn("ZHJZ65", batches[3][1])
        self.assertEqual(self.data["metadata"]["translatedCards"]["ZHJZ65"]["phase"], "P3-03")
        self.assertCountEqual(inv.current_ir.CARDS, [k for _, group in batches[9:] for k in group])

    def test_current_scope_includes_subject_zone_and_cost(self):
        for k in ("LC27", "LC05", "LC08", "XQ28", "LC25", "TEST034", "TK001"):
            self.assertTrue(self.by_id[k]["directlyExpressible"], k)
        for k, gap in (("LC07", "受到伤害事件"), ("JC120", "观察赢取本地区"),
                       ("XQ10", "从场外放置进场"), ("JC135", "已付X筛选"),
                       ("BQ058", "修格斯"), ("JZ51", "费用")):
            self.assertIn(gap, self.by_id[k]["requiredCapabilities"], k)
        for r in self.records:
            self.assertEqual(bool(r["requiredCapabilities"]), bool(r["missingPrimitives"]), r["id"])
            self.assertEqual(r["directlyExpressible"], r["tier"] == "纯 JSON", r["id"])
            self.assertLessEqual(set(r["missingPrimitives"]), review.PRIMITIVES.keys())

    def test_veil_ranking_counts_each_card_and_matches_dream_batches(self):
        batches = inv.schedule(self.records)
        lines = inv.faction_priorities(self.records, batches, 5).splitlines()
        veil = [k for _, group in batches[4:8] for k in group]
        for gap, ids in batch_review.participation(veil):
            counts = [sum(k in ids for k in batch) for _, batch in batches[4:8]]
            earlier = [f"[{n:02}](batch-{n:02}.md)" for n, (_, batch) in enumerate(batches[:4], 1)
                       if any(gap in batch_review.CARDS[k][1] for k in batch)]
            self.assertIn("| " + " | ".join([gap, *map(str, counts), str(len(set(ids))),
                                             "、".join(earlier) or "—", batch_review.FIRST_IR.get(gap, "—"), " ".join(ids)]) + " |", lines)
        self.assertIn("模式及各自目标", batch_review.CARDS["JZ07"][1])
        self.assertNotIn("结附宿主", batch_review.CARDS["JZ07"][1])

    def test_frontier_against_capability_combinations(self):
        cards = ["XQ51", "JZ75", "JZ62", "XG34", "JC098"]
        gaps = sorted({g for k in cards for g in batch_review.CARDS[k][1]})
        expected = []
        for budget in range(len(gaps) + 1):
            choices = [(package, tuple(k for k in cards if set(batch_review.CARDS[k][1]) <= set(package)))
                       for package in combinations(gaps, budget)]
            package, done = min(choices, key=lambda pair: (-len(pair[1]), pair[0]))
            if not expected or len(done) > len(expected[-1][2]):
                expected.append((budget, package, done))
        self.assertEqual(batch_review.priorities(cards), expected)

    def test_veil_review_covers_scheduled_cards_and_available_sources(self):
        order = [k for _, batch in inv.schedule(self.records)[4:8] for k in batch]
        self.assertCountEqual(inv.veil.CARDS, order)
        doc = (inv.DOCS / "rulings-帷幕守望.md").read_text()
        for k in order:
            self.assertEqual(doc.count(f"| [{k} "), 1)
            self.assertIn(f"| {k} |", doc)
        self.assertIn("有数据资源，正文为空", next(line for line in doc.splitlines() if line.startswith("| DQBQ08 |")))
        self.assertIn("缺本卡", next(line for line in doc.splitlines() if line.startswith("| MSLC01 |")))
        self.assertIsNone(self.by_id["WM004"]["differenceNote"])
        self.assertEqual(len(inv.veil.CARDS["WM010"][-1]), 2)
        self.assertIn("费用下限3写成5", self.by_id["WM010"]["differenceNote"])
        self.assertIn("响应", self.by_id["JC117"]["differenceNote"])

    def test_accepted_decisions_keep_original_numbers_and_cross_batch_ids(self):
        scopes = inv.schedule(self.records)
        all_decisions = inv.decisions_for(self.by_id)
        self.assertEqual([int(row[0]) for row in all_decisions], list(range(1, 26)))
        for n, expected in [(2, ["1", "2", "10"]), (3, ["3", "4", "5", "6", "7"]), (4, ["8", "9"])]:
            self.assertEqual([row[0] for row in inv.decisions_for(scopes[n - 1][1])], expected)
        shield, = inv.decisions_for(["BQ007"])
        self.assertEqual(shield[1], "BQ099 BQ007 BQ106")
        terms = inv.glossary(self.records).split("### 已裁定的四席用词")[1].split("## ")[0]
        for _, ids, title, _, _, _, ruling in all_decisions:
            if title in inv.veil.TEAM_TERMS:
                self.assertIn(f"| {inv.veil.TEAM_TERMS[title]} | {ids} | {title} | {ruling} |", terms)

    def test_sage_review_covers_each_original_and_distinguishes_absent_sources(self):
        batches = inv.schedule(self.records)
        order = [k for _, group in batches[8:12] for k in group]
        self.assertEqual(list(inv.sage.CARDS), order)
        doc = (inv.DOCS / "rulings-圣贤.md").read_text()
        for k in order:
            self.assertEqual(doc.count(f"| [{k} "), 1)
            source, = [line for line in doc.splitlines() if line.startswith(f"| {k} |")
                       and line.count(" |") == 4]
            pro = self.by_id[k]["sources"]["underworldPro"]
            if not pro["exists"]:
                self.assertIn("缺本卡", source)
            elif not pro["text"]:
                self.assertIn("有数据资源，正文为空", source)
            self.assertIn("计划](", source)
        self.assertEqual(len(inv.sage.CARDS["LC05"][-1]), 4)
        self.assertIn("或", self.by_id["XQ33"]["differenceNote"])
        self.assertIn("Pro 将减门槛2登记为地区固定分值2", self.by_id["DQWM001"]["differenceNote"])

    def test_sage_gaps_and_priorities_keep_the_rulings(self):
        batches = inv.schedule(self.records)
        rank = inv.faction_priorities(self.records, batches, 9)
        order = [k for _, group in batches[8:12] for k in group]
        self.assertEqual(rank, (inv.DOCS / "sage-09-12.md").read_text())
        for gap, ids in batch_review.participation(order):
            row, = [line for line in rank.splitlines() if line.startswith(f"| {gap} |") and line.count(" |") == 10]
            self.assertEqual(row.split(" | ")[5], str(len(set(ids))))
        for n, (_, group) in enumerate(batches[8:12], 9):
            doc = (inv.DOCS / f"batch-{n:02}.md").read_text()
            for k in group:
                card, = [line for line in doc.splitlines() if line.startswith(f"| [{k} ")]
                for j, (ids, _, _, _, _, _, advice) in enumerate(inv.rows(inv.sage.QUESTIONS), 1):
                    if k in ids.split():
                        self.assertIn(f"[裁定 S{j:02}](rulings-圣贤.md#sage-{j}) {advice}", card)
        self.assertEqual(self.by_id["XG37"]["requiredCapabilities"], [])
        self.assertEqual(self.by_id["XQ28"]["requiredCapabilities"], [])
        self.assertNotIn("声明地区生成", self.by_id["MSLC05"]["requiredCapabilities"])

    def test_sage_terms_point_to_the_same_rulings(self):
        terms = (inv.DOCS / "2v2-terms.md").read_text().split("### 圣贤已裁定的四席用词")[1]
        doc = (inv.DOCS / "rulings-圣贤.md").read_text().split(f"## 已裁定\n\n{review.P3_DECISION_STATUS}")[1]
        questions = inv.rows(inv.sage.QUESTIONS)
        for n, (ids, title, official, uw, pro, choices, advice) in enumerate(questions, 1):
            self.assertLessEqual(set(ids.split()), inv.sage.CARDS.keys())
            self.assertIn(f'<a id="sage-{n}"></a>S{n:02} | {ids} | {title} | {official} | {uw} | {pro} | {choices} | {advice} |', doc)
            if title in inv.sage.TEAM_TERMS:
                self.assertIn(f"[{title}](rulings-圣贤.md#sage-{n}) | {advice}", terms)
        self.assertEqual(terms.count("](rulings-圣贤.md#sage-"), len(inv.sage.TEAM_TERMS))

    def test_hunter_review_covers_the_schedule_and_distinguishes_missing_sources(self):
        groups = inv.schedule(self.records)
        order = [k for _, batch in groups[12:17] for k in batch]
        self.assertEqual(list(inv.hunter.CARDS), order)
        doc = inv.hunter_rulings(self.data["metadata"], self.records, groups)
        self.assertEqual(doc, (inv.DOCS / "rulings-猎魔人.md").read_text())
        for k in order:
            scan, meaning, script, _, differences = inv.hunter.CARDS[k]
            original, = [line for line in doc.splitlines() if line.startswith(f"| [{k} ")]
            self.assertIn(f"| {scan} | {len(differences)} |", original)
            source, = [line for line in doc.splitlines() if line.startswith(f"| {k} |") and line.count(" |") == 4]
            record = self.by_id[k]["sources"]
            self.assertEqual(bool(meaning), record["underworld"]["exists"])
            self.assertEqual("计划](" in source, record["underworld"]["exists"])
            self.assertEqual(bool(script) and bool(record["underworldPro"]["text"]), bool(record["underworldPro"]["playerEffect"]))
            self.assertEqual("缺本卡，无可比的正文或专属执行" in source, not record["underworldPro"]["exists"])
        self.assertIn("有数据资源，正文为空", next(line for line in doc.splitlines() if line.startswith("| DQBQ10 |")))
        self.assertEqual(inv.hunter.CARDS["WM016"][-1], ["规格把白眼写成黑眼", "规格漏传闻的月形条件"])

    def test_hunter_rulings_link_to_cards_and_four_seat_terms(self):
        doc = (inv.DOCS / "rulings-猎魔人.md").read_text()
        readings, decisions = doc.split(f"## 已裁定\n\n{review.P3_DECISION_STATUS}")
        terms = (inv.DOCS / "2v2-terms.md").read_text().split("### 猎魔人已裁定的四席用词")[1]
        for n, (ids, title, *evidence, options, advice) in enumerate(inv.rows(inv.hunter.QUESTIONS), 1):
            self.assertEqual(len(evidence), 4)
            self.assertIn(f'<a id="hunter-{n}"></a>H{n:02} | ' + ' | '.join([ids, title, *evidence, options, advice]), decisions)
            for k in ids.split():
                card, = [line for line in readings.splitlines() if line.startswith(f"| [{k} ")]
                self.assertIn(f"[H{n:02}](#hunter-{n})", card)
            if title in inv.hunter.TEAM_TERMS:
                self.assertIn(f"[{title}](rulings-猎魔人.md#hunter-{n}) | {advice}", terms)
        self.assertEqual(terms.count("](rulings-猎魔人.md#hunter-"), len(inv.hunter.TEAM_TERMS))

    def test_hunter_frontiers_and_sage_overlap_use_current_card_gaps(self):
        groups = inv.schedule(self.records)
        cards = inv.current_ir.CARDS
        rank = inv.hunter_priorities(self.records, groups)
        self.assertEqual(rank, (inv.DOCS / "hunter-13-17.md").read_text())
        order = [k for _, group in groups[12:17] for k in group]
        for gap, ids in batch_review.participation(order, cards):
            row, = [line.split(" | ") for line in rank.splitlines() if line.startswith(f"| {gap} |")]
            self.assertEqual(list(map(int, row[1:6])), [len(set(ids).intersection(group)) for _, group in groups[12:17]])
            self.assertEqual(int(row[6]), len(set(ids)))
            for n, (_, group) in enumerate(groups[9:12], 10):
                self.assertEqual(f"[{n}]" in row[7], any(gap in cards[k][1] for k in group))
        for n, (_, group) in enumerate(groups[12:17], 13):
            doc = inv.batch_document(n, self.data["metadata"], self.records, group)
            self.assertEqual(doc, (inv.DOCS / f"batch-{n}.md").read_text())
            self.assertEqual(batch_review.priorities(group, cards)[0][2], tuple(k for k in group if not cards[k][1]))
            self.assertEqual(batch_review.priorities(group, cards)[-1][2], tuple(group))
            for k in group:
                row, = [line for line in doc.splitlines() if line.startswith(f"| [{k} ")]
                self.assertEqual(row.split(" | ")[2], "、".join(self.by_id[k]["requiredCapabilities"]) or "已能纯 JSON 表达")
                for j, (ids, *_, advice) in enumerate(inv.rows(inv.hunter.QUESTIONS), 1):
                    if k in ids.split():
                        self.assertIn(f"(rulings-猎魔人.md#hunter-{j})", row)
                        self.assertIn(advice, row)

    def test_first_round_sources_cover_both_parts_of_the_shared_batch(self):
        groups = inv.schedule(self.records)
        audited = []
        for entry in inv.FIRST_ROUNDS:
            name, _, first, last, data = entry
            doc = inv.first_round(self.data["metadata"], self.records, groups, *entry)
            self.assertEqual(doc, (inv.DOCS / f"rulings-{name}.md").read_text())
            order = [k for _, group in groups[first - 1:last] for k in group
                     if (self.by_id[k]["firstUse"] or self.by_id[k])["faction"] == name]
            self.assertEqual(list(data.CARDS), order)
            for k in order:
                scan, meaning, script, _, differences = data.CARDS[k]
                original, = [line for line in doc.splitlines() if line.startswith(f"| [{k} ")]
                self.assertIn(f"| {scan} | {len(differences)} |", original)
                source, = [line for line in doc.splitlines() if line.startswith(f"| {k} |") and line.count(" |") == 4]
                uw, pro = (self.by_id[k]["sources"][key] for key in ("underworld", "underworldPro"))
                self.assertEqual(bool(meaning), uw["exists"])
                self.assertEqual("计划](" in source, uw["exists"])
                self.assertEqual("缺本卡，无可比的正文或专属执行" in source, not pro["exists"])
                self.assertEqual(bool(script), bool(pro["playerEffect"] or pro["councilScript"]))
                self.assertEqual("[C#](" in source, bool(script))
            audited.extend(order)
        self.assertEqual(audited, [k for _, group in groups[17:21] for k in group])

    def test_first_round_questions_link_each_card_and_pending_team_term(self):
        glossary = (inv.DOCS / "2v2-terms.md").read_text()
        self.assertEqual(glossary, inv.glossary(self.records))
        pending = glossary.split("### 王座会、鸣钟教派待裁定的四席用词")[1]
        for name, anchor, _, _, data in inv.FIRST_ROUNDS:
            reading, decisions = (inv.DOCS / f"rulings-{name}.md").read_text().split("## 需要用户拍板")
            for n, (ids, title, *sources, options, advice) in enumerate(inv.rows(data.QUESTIONS), 1):
                self.assertEqual(len(sources), 4)
                self.assertTrue(all(sources))
                self.assertIn(f'<a id="{anchor}-{n}">', decisions)
                self.assertIn(f"| {options} | {advice} |", decisions)
                for k in ids.split():
                    row, = [line for line in reading.splitlines() if line.startswith(f"| [{k} ")]
                    self.assertIn(f"](#{anchor}-{n})", row)
                if title in data.TEAM_TERMS:
                    self.assertIn(f"[{title}](rulings-{name}.md#{anchor}-{n}) | {advice} |", pending)
            self.assertEqual(pending.count(f"](rulings-{name}.md#"), len(data.TEAM_TERMS))

    def test_numeric_face_differences_survive_equal_ability_text(self):
        self.assertEqual(self.by_id['LC17']['printedFieldDifferences'], {})
        self.assertEqual(self.by_id['BQ052']['printedFieldDifferences']['忠诚'],
                         {'specification': '红', 'underworld': '红红', 'underworldPro': '红红'})
        self.assertEqual(self.by_id['CQ12']['printedFieldDifferences']['白眼']['specification'], 0)
        self.assertNotIn('黑星', self.by_id['JC119']['printedFieldDifferences'])
        self.assertNotEqual(self.by_id['JC098']['textDifference'], '规则差异')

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
