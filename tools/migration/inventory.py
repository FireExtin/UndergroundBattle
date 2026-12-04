"""按固定卡面编号整理 P3 清单。用法见 docs/migration/README.md。"""
import argparse
import hashlib
import json
import re
import subprocess
import unicodedata
import xml.etree.ElementTree as ET
from collections import Counter, defaultdict
from pathlib import Path
from urllib.parse import quote

import batches as batch_review
import bell
import current_ir
import hunter
import review
import sage
import throne
import veil

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
DOCS = ROOT / "docs/migration"
FACTIONS = dict(zip("紫黄白绿蓝红灰黑", ("梦境行者", "帷幕守望", "圣贤", "猎魔人", "王座会", "鸣钟教派", "国家机构", "方碑序列")))
FACTIONS.update({"中立": "中立", "无": "未标颜色"})
DISTRICTS = {f"DQ{series}{i:0{width}}": f"DQ{start+n:02}" for series, width, first, last, start in (
    ("JC", 3, 107, 116, 1), ("XQ", 2, 1, 1, 11), ("WM", 3, 1, 5, 12),
    ("CQ", 2, 1, 3, 17), ("BQ", 2, 1, 10, 20),
) for n, i in enumerate(range(first, last + 1))}
DOMAINS = {'mind': '心灵', 'holy': '神圣', 'stars': '星辰', 'death': '死亡', 'blood': '鲜血'}
SYMBOLS = ('黑眼', '黑刀', '黑星', '白眼', '白刀', '白星')
PRO_STATS = ('Investigation', 'Strength', 'Power', 'FirstStrikeInvestigation', 'FirstStrikeStrength', 'FirstStrikePower')


def read_json(path):
    return json.loads(path.read_text())


def roster():
    # Preserve the published batch schedule against its preparation baseline.
    source = subprocess.check_output(["git", "show", "321de63a:docs/STATUS.md"], cwd=ROOT, text=True)
    status = {}
    for state, entries in re.findall(r"^\- \*\*(已实现|未实现|部分实现)（\d+）\*\*　(.+)$",
                                     source, re.M):
        status.update((card, state) for card in re.findall(r"(?:^|、)([A-Z]+\d+) ", entries))
    return status


def canonical_id(card_id, name, batches):
    for batch in batches:
        if any((r["id"], r["name"]) == (card_id, name) for r in batch["retired"]):
            return None
        card_id = next((r["newId"] for r in batch["renumbered"]
                        if (r["oldId"], r["name"]) == (card_id, name)), card_id)
    return card_id


def catalog_nodes(nodes, batches):
    cards = [(n.findtext('prop/hwid'), n.findtext('name').split(maxsplit=1)[1], n) for n in nodes]
    for batch in batches:
        revised = [(canonical_id(k, name, [batch]), name, n) for k, name, n in cards]
        cards = [(k, name, n) for k, name, n in revised if k is not None]
        if len(cards) < len(revised) and all(k != batch['addedId'] for k, _, _ in cards):
            n = ET.fromstring(batch['addedXml'])
            cards.append((batch['addedId'], n.findtext('name').split(maxsplit=1)[1], n))
    return cards


def rules_parts(raw):
    parts = re.split(r"(?i)\bFAQ\s*[：:]", raw, maxsplit=1)
    lines = [line for line in parts[0].splitlines()
             if not re.match(r"(能力图标/防御力|初始手牌|赢取所需势力|赢取所需势力标志|获胜分数)[：:]", line)]
    return "\n".join(lines).strip(), parts[1].strip() if len(parts) > 1 else ""


def underworld(ref, batches):
    data = ref / "data"
    plans = {r["id"]: (kind, r) for kind in ("automation", "environment")
             for r in read_json(data / f"{kind}-manifest.json")}
    audit = {r["id"]: r["implemented"] for r in read_json(data / "card-audit.json")}
    cards = {}
    nodes = ET.parse(data / 'Card.xml').iterfind('.//cards/card')
    for card_id, name, node in catalog_nodes(nodes, batches):
        kind, entry = plans.get(card_id, (None, {}))
        body, faq = rules_parts(entry.get("source", {}).get("text", node.findtext("text") or ""))
        prop = node.find('prop')
        cost, _, loyalty = prop.findtext('manacost', '').partition('/')
        domain = prop.findtext('coloridentity')
        printed = {'费用': int(cost) if cost.isdecimal() else None,
                   '忠诚': ''.join(sorted(loyalty.replace('核', ''))), '领域': '' if domain == '无' else domain}
        if prop.findtext('maintype') in ('角色', '指示物角色'):
            pt = prop.findtext('pt', '')
            printed.update({symbol: pt.count(symbol) for symbol in SYMBOLS})
            printed['防御'] = pt.split('/')[-1]
        cards[card_id] = dict(name=name, type=prop.findtext('type'), printed=printed, body=body, faq=faq or node.findtext("faq", ""),
                              manifest=kind, plan=entry.get("plan"), implemented=audit[card_id],
                              related=[n.text for n in node.findall("related")])
    return cards


def number_key(card_id):
    series, digits = re.fullmatch(r"([A-Z]+)(\d+)", card_id).groups()
    return series, int(digits)


def pro_printed(raw):
    stats = dict(re.findall(r'^(\w+) = (-?\d+)$', raw, re.M))
    if 'Cost' not in stats:
        return {}
    domain_codes = ('心灵', '神圣', '星辰', '死亡', '鲜血')
    domains = json.loads(re.search(r'^MagicDomains = Array\[int\]\((\[.*?\])\)', raw, re.M)[1])
    loyalty = []
    for kind, number, amount in re.findall(r'^(Color|Domain) = (\d+)\nAmount = (\d+)$', raw, re.M):
        labels = '棕黄白绿灰紫蓝黑红' if kind == 'Color' else '心圣星死血'
        loyalty.extend(labels[int(number)] * int(amount))
    return {'费用': int(stats['Cost']) if int(stats['Cost']) >= 0 else None,
            '忠诚': ''.join(sorted(loyalty)), '领域': ''.join(sorted(domain_codes[i] for i in domains if i >= 0)),
            **{s: int(stats[key]) for s, key in zip(SYMBOLS, PRO_STATS) if key in stats}, '防御': stats.get('Defense')}


def pro_cards(ref):
    effects = {p.stem: p for p in (ref / "Cards/Effects/PlayerCards").rglob("*.cs")}
    cards = {}
    for path in sorted((ref / "Cards/Data").rglob("*.tres")):
        raw = path.read_text()
        uid = path.stem
        card_id = uid.split("_", 1)[0]
        text = re.search(r"^Effects = Array\[String\]\((\[.*?\])\)$", raw, re.M | re.S)
        if text:
            body = "\n".join(json.loads(text[1], strict=False))
        else:
            text = re.search(r'^(?:CardText|WinTriggerEffect) = "((?:\\.|[^"\\])*)"', raw, re.M)
            body = text[1] if text else ""
        body, faq = rules_parts(body)
        script = effects.get(uid)
        council = ref / "Cards/Script" / path.relative_to(ref / "Cards/Data").with_suffix(".cs")
        code = script.read_text() if script else council.read_text() if council.is_file() else ""
        code = re.sub(r"//[^\n]*|/\*.*?\*/", "", code, flags=re.S)
        cards[number_key(card_id)] = dict(
            id=card_id, name=re.search(r'^CardName = "(.*)"', raw, re.M)[1],
            body=body, faq=faq, printed=pro_printed(raw), data=str(path.relative_to(ref)),
            subtypes=json.loads(match[1]) if (match := re.search(r'^SubCategories = Array\[String\]\((\[.*?\])\)', raw, re.M)) else [],
            script=str(script.relative_to(ref)) if script else None,
            council=str(council.relative_to(ref)) if council.is_file() else None,
            actions=sorted(set(re.findall(r"Verb\s*=\s*ActionVerb\.(\w+)", code))),
            effectIds=re.findall(r'EffectId\s*=\s*"([^"]+)"', code),
        )
    return cards


def plan_values(node, keys):
    values = set()
    if isinstance(node, dict):
        for key, child in node.items():
            if key in keys and isinstance(child, str):
                values.add(child)
            else:
                values.update(plan_values(child, keys))
    elif isinstance(node, list):
        for child in node:
            values.update(plan_values(child, keys))
    return sorted(values)


def effect_pairs(node):
    if isinstance(node, dict):
        if isinstance(node.get('effect'), str):
            yield node['effect'], node.get('operation')
        for value in node.values():
            yield from effect_pairs(value)
    elif isinstance(node, list):
        for item in node:
            yield from effect_pairs(item)


def rows(block):
    return [line.split("|") for line in block.strip().splitlines()]


SAGE_RULINGS = {f"S{n:02}": f"[裁定 S{n:02}](rulings-圣贤.md#sage-{n}) {row[-1]}"
                for n, row in enumerate(rows(sage.QUESTIONS), 1)}


def dream_review():
    result = {k: [scan, spec, uw, pro, advice, decisions.split()]
              for k, scan, spec, uw, pro, advice, decisions in rows(review.DREAM)}
    for k in review.NIGHTMARE:
        if k in result:
            if k not in {"WM071", "WM095", "XG32"}:
                result[k][4] += " 原图的梦魔类别或称谓与外库“梦魇”按同一印刷身份对齐。"
        else:
            result[k] = ["梦魔（牌名、类别栏或正文）", "", "梦魇", "梦魇",
                         "依原图保留“梦魔”，外库“梦魇”映射为同一类别，具名指示物以 TK005 对齐。", []]
    return result


def clean(text):
    text = unicodedata.normalize("NFKC", text).replace("**", "")
    for graphic, label in zip(('白眼', '黑眼', '白刀', '黑刀', '白星', '黑星'),
                              ('临时调查', '永久调查', '临时战斗', '永久战斗', '临时势力', '永久势力')):
        text = re.sub(label + r'(\d+)', lambda m: graphic * int(m[1]), text).replace(label, graphic)
    return re.sub(r"[\s,.;:，。；：、()（）【】\[\]「」]", "", text)


def grade(body, sources, reason):
    if reason:
        return "规则差异"
    if all(text == body for text in sources):
        return "一致"
    if all(clean(text) == clean(body) for text in sources):
        return "仅格式差异"
    return "措辞差异"


def field_differences(k, fields, uw, pro):
    # 反面区分朝向；秘社、地区特有的卡面栏在逐图裁定中单列。
    if k.startswith('ZH') or fields['basicType'] in ('秘社', '地区'):
        return {}
    letters = dict(zip(DOMAINS, '心圣星死血'))
    ours = {'费用': fields['printedCost'],
            '忠诚': ''.join(sorted(''.join(letters.get(v['value'], v['value']) * v['count'] for v in fields['loyalty']))),
            '领域': ''.join(sorted(DOMAINS.get(v['id'], v['id']) * v['count'] for v in fields['domains']))}
    if '角色' in fields['basicType']:
        for symbol, (group, key) in zip(SYMBOLS, ((g, a) for g in ('permanentIcons', 'temporaryIcons')
                                                  for a in ('investigation', 'combat', 'influence'))):
            ours[symbol] = fields[group][key]
        ours['防御'] = str(fields['defense'])
    result = {}
    for key, value in ours.items():
        versions = {name: c['printed'][key] for name, c in (('underworld', uw), ('underworldPro', pro))
                    if key in c.get('printed', {})}
        if any(v != value for v in versions.values()):
            result[key] = {'specification': value, **versions}
    return result


def revision(directory):
    return subprocess.check_output(["git", "-C", str(directory), "rev-parse", "HEAD"], text=True).strip()


def engine_index(ref):
    index = defaultdict(list)
    for path in sorted((ref / "engine").glob("*.mjs")):
        if path.name.endswith(".test.mjs") or "bot" in path.stem:
            continue
        for value in set(re.findall(r"""['"]([a-z][a-z0-9-]*)['"]""", path.read_text())):
            index[value].append(path.name)
    return index


def dependencies(k, body, fields, uw, reverse, spec):
    ids = set(review.EXPLICIT_DEPS.get(k, "").split())
    hints = set()
    other_names = body.replace(fields['name'], '')
    for phrase, targets in rows(review.NAMED):
        if phrase in other_names and (phrase != '鲜血' or '为鲜血' in other_names):
            ids.update(targets.split())
    for label in uw.get("related", []):
        rid = label.split()[0]
        ids.add(reverse.get(rid, rid))
    for rid in plan_values(uw.get("plan"), {"toFace", "catalogId", "tokenId"}):
        ids.add(reverse.get(rid, rid))
    for token, token_id in review.GENERATED.items():
        if (token == '触手' and '触手角色' in body or
                '生成' in body and re.search(re.escape(token) + r'(?:斗士)?(?:独有)?(?:附属|角色)?指示物', body)):
            ids.add(token_id)
    for phrase, subset in (("副名为圣甲虫产业", "圣甲虫产业"), ("副名为修格斯", "修格斯"),
                           ("副名称为修格斯", "修格斯"), ("本方核心角色", "修格斯")):
        if phrase in body:
            hints.add("副名为" + subset)
            ids.update(cid for cid, card in spec.items() if card["fields"]["subtitle"] == subset)
    if "任务牌" in body or "任务地区" in body:
        hints.add("任务/地区")
        ids.update(cid for cid, card in spec.items() if card["fields"]["basicType"] == "任务/地区")
    if "饮血" in body:
        ids.update(("BQ040", "XQ14"))
    if '梦魔牌' in body or '梦魇牌' in body or '梦魔角色' in body or '梦魇角色' in body or k == 'WM095':
        hints.add('梦魔／梦魇类别（含 TK005）')
        ids.add('TK005')
    ids.discard(k)
    return {"cardIds": sorted(ids), "groups": sorted(hints)}


def ir_vocabulary():
    source = (ROOT / "rust-game/src/effect_plan.rs").read_text()
    enums = re.findall(r"^pub enum (\w+) \{", source, re.M)
    result = {}
    for enum in enums:
        body = source.split(f"pub enum {enum} {{", 1)[1]
        if body.startswith("\n"):
            result[enum] = re.findall(r"^    ([A-Z]\w*)\b", body.split("\n}", 1)[0], re.M)
        else:
            result[enum] = re.findall(r"(?:^|, )\s*([A-Z]\w*)", body.splitlines()[0])
    return result



def historical_tier(card):
    gaps = batch_review.families(card)
    return review.TIERS[max((1 if gap in review.PARAMETERS.get(card, ()) else review.PRIMITIVES[gap][1]
                             for gap in gaps), default=0)]


def make_inventory(ref):
    spec = read_json(ROOT / "docs/factions/card-specifications.json")["cards"]
    status = roster()
    own = read_json(ROOT / "rust-game/data/cards.json")
    in_catalog = {r["id"] for r in own["cards"]} | {r["cardId"] for r in own["world"]}
    ir = {r["id"]: {"file": p.name, "abilities": [a["key"] for a in r.get("abilities", [])],
                    "traits": r.get("traits", []), "vanilla": r.get("vanilla", False),
                    **{key: r[key] for key in ("attachTo", "hostSubtype", "hostDefense", "grants", "captureRegion", "continuous", "fragment") if key in r}}
          for p in sorted((ROOT / "rust-game/data/effects").glob("*.json")) for r in read_json(p)}
    translated = {}
    for k, plan in ir.items():
        if plan["file"] in ("handwritten.json", "keyword-event.json"):
            gaps, note = review.NATIVE_REMAINDER.get(k, ([], "全部印刷能力由 JSON 与通用规则承担。"))
            translated[k] = {"phase": "2a" if plan["file"] == "keyword-event.json" else "2b",
                             "status": status[k], "implementation": "部分 JSON" if gaps else "整卡 JSON",
                             "effectPlan": plan, "directlyExpressible": not gaps, "missingPrimitives": gaps,
                             "tier": review.TIERS[max((review.PRIMITIVES[p][1] for p in gaps), default=0)], "note": note}
        shard = Path(plan["file"]).stem
        numbered = re.fullmatch(r"(?:dreamwalker|veil|sage)-(0[2-9])", shard)
        if numbered or shard == "dreamwalker" or k == "JZ62":
            phase = "P3-" + (numbered[1] if numbered else "01")
            translated[k] = {"phase": phase, "status": status[k], "implementation": "私有内核已完成",
                             "effectPlan": plan, "directlyExpressible": True, "missingPrimitives": [],
                             "tier": review.TIERS[0], "note": f"整卡及通用规则见 {plan['file']}。"}
        elif k in translated and k in current_ir.CARDS:
            note, needs, tier = current_ir.CARDS[k]
            translated[k].update(note=note, missingPrimitives=list(needs), directlyExpressible=not needs,
                                 tier=review.TIERS[tier])
    uwref, pref = ref / "Underworld", ref / "UnderWorldPro"
    batches = read_json(uwref / "data/catalog-renumberings.json")
    uwcards, procards = underworld(uwref, batches), pro_cards(pref)
    aliases = {k: canonical_id(DISTRICTS.get(k, k), c["fields"]["name"], batches) for k, c in spec.items()}
    reverse = {v: k for k, v in aliases.items() if v}
    index = engine_index(uwref)
    classification = {k: prims for k, *prims in (line.split() for line in review.CARDS.splitlines() if line.strip())}
    reasons = {k: msg for ids, msg in rows(review.DIFFERENCES) for k in ids.split()}
    dream = dream_review()
    reasons.update({k: r[4] for k, r in dream.items()})
    for cards in (veil.CARDS, sage.CARDS, hunter.CARDS, throne.CARDS, bell.CARDS):
        reasons.update({k: "；".join(v[-1]) for k, v in cards.items()})
    neutral = {k: {"faction": faction, "anchor": anchor, "reason": why}
               for faction, anchor, why, ids in rows(review.COMPANIONS) for k in ids.split()}
    records, scoped = [], {}
    families = {**batch_review.FAMILY, **{k: family for k, (family, _) in current_ir.PARAMETERS.items()}}
    for k, c in sorted(spec.items()):
        f = c["fields"]
        family_color = f["colorKey"] or "无"
        deep = family_color == "紫" or k in review.FIRST_BATCH
        if status[k] == "已实现" and not deep:
            continue
        mapped = aliases[k]
        uw = uwcards.get(mapped, {})
        pro = procards.get(number_key(mapped), {}) if mapped else {}
        photo = c["sourceVerification"]
        path = ROOT / photo["imagePath"]
        body = "\n".join(f["printedRuleTextLines"])
        comparison = [r["body"] for r in (uw, pro) if r.get("body")]
        stats = field_differences(k, f, uw, pro)
        reason = reasons.get(k, '')
        if stats:
            reason += ' 数值栏另见 ' + '、'.join(stats) + ' 的逐源值。'
        difference = grade(body, comparison, reason)
        image = {"path": photo["imagePath"], "present": path.is_file(),
                 "sha256": hashlib.sha256(path.read_bytes()).hexdigest() if path.is_file() else None}
        if deep:
            scoped[k] = dict(name=f["name"], status=status[k], fields=f, image=image["path"],
                             grade=difference, uw=uw, pro=pro, refId=mapped)
        if status[k] == "已实现":
            continue
        prims = list(dict.fromkeys(classification[k] + review.ADDITIONAL.get(k, [])))
        family = review.PRIMITIVES[prims[0]][0]
        if k in current_ir.CARDS:
            ir_note, needs, level = current_ir.CARDS[k]
            missing = list(dict.fromkeys(families.get(g, g) for g in needs))
            tier = review.TIERS[level]
        else:
            plan_status = translated[k]
            ir_note, needs = plan_status["note"], ()
            missing, tier = plan_status["missingPrimitives"], plan_status["tier"]
        prims = list(dict.fromkeys(prims + missing))
        plan = uw.get("plan") or {}
        effects = plan_values(plan, {"effect"})
        kinds = plan_values({key: child for key, child in plan.items() if key != 'kind'}, {'kind'})
        operations = plan_values(plan, {"operation"})
        statics = plan_values(plan, {"static", "shoggothStatic"})
        selectors = set(effects + operations + kinds + statics)
        # 上层 effect 常是分发名；定位时优先找具体 operation，再给出其余词的命中。
        paths = sorted({p for key in (operations or selectors) for p in index.get(key, [])})
        terms = [name for name, (pattern, _, _) in review.TERMS.items() if re.search(pattern, f['basicType'] + '\n' + body)]
        record = dict(
            id=k, name=f["name"], faction=FACTIONS[family_color], color=f["colorKey"], type=f["basicType"],
            subtypes=f["subtypes"], status=status[k], printedText=body,
            sources={"ours": {"specification": True, "image": image, "inCatalog": k in in_catalog,
                              "effectPlan": ir.get(k)},
                     "underworld": {"exists": bool(uw), "id": mapped if uw else None, "name": uw.get("name"), "type": uw.get('type'),
                                    "text": uw.get("body"), "faq": uw.get("faq"), "manifest": uw.get("manifest"),
                                    "implemented": uw.get("implemented")},
                     "underworldPro": {"exists": bool(pro), "id": pro.get("id"), "name": pro.get("name"),
                                       "text": pro.get("body"), "faq": pro.get("faq"), "dataFile": pro.get("data"),
                                       "playerEffect": pro.get("script"), "councilScript": pro.get("council"),
                                       "subtypes": pro.get('subtypes', []), "effectIds": pro.get('effectIds', []),
                                       "actionVerbs": pro.get("actions", [])}},
            textDifference=difference, differenceNote=reason.strip() or None, printedFieldDifferences=stats,
            comparisonScope="规格／原图与可用外库正文" if comparison else "仅规格／原图，无可比外库正文",
            underworldEffects=effects, underworldOperations=operations, underworldKinds=kinds, underworldStatics=statics,
            underworldPlanFields=sorted(plan), underworldKeywords=plan.get("keywords", []),
            underworldConditionalKeywords=plan.get("conditionalKeywords", {}), underworldEngineFiles=paths,
            family=family, primaryPrimitive=prims[0], primitives=prims,
            directlyExpressible=not missing, missingPrimitives=missing,
            irNote=ir_note, longTailMechanics=[p for p in prims if review.PRIMITIVES[p][0] == review.OTHER],
            tier=tier,
            has2v2Terms=bool(terms), terms2v2=terms, dependencies=dependencies(k, body, f, uw, reverse, spec),
            firstUse=neutral.get(k), specificationQuestions=c.get("openQuestionIds", []),
        )
        covered = [part for part, ids in review.S2A_PARTS.items() if k in ids]
        if covered:
            record["s2aCoverage"] = covered
        record["requiredCapabilities"] = list(needs)
        if k in translated:
            record["implementation"] = translated[k]["implementation"]
        records.append(record)
    player_plans = [u['plan'] for u in uwcards.values() if u['manifest'] == 'automation']
    all_effects = Counter(e for plan in player_plans for e in plan_values(plan, {'effect'}))
    pairs = Counter(pair for plan in player_plans for pair in set(effect_pairs(plan)))
    spec_keys = {number_key(i) for i in reverse}
    ordinary_keys = {number_key(r['id']) for r in own['cards']}
    meta = {
        "credits": {"Underworld": "SuezKrish/Underworld", "UnderWorldPro": "RETORETO/UnderWorldPro"},
        "underworldCommit": revision(uwref), "underworldProCommit": revision(pref),
        "specificationCount": len(spec), "statusCounts": dict(Counter(status.values())),
        "underworldCatalogSize": len(uwcards), "underworldManifests": dict(Counter(x["manifest"] for x in uwcards.values())),
        "underworldPlayerEffectNames": len(all_effects), "underworldSingleCardEffects": sum(v == 1 for v in all_effects.values()),
        "underworldProPlayerScripts": sum(bool(x["script"]) for x in procards.values()),
        "underworldOperationsCount": len(plan_values(player_plans, {'operation'})),
        "underworldEffectOperationPairs": len(pairs), "underworldSingleCardPairs": sum(n == 1 for n in pairs.values()),
        "underworldProPlayerScriptsOutsideSpec": sum(bool(x["script"]) and k not in spec_keys for k, x in procards.items()),
        "underworldProScriptsOutsideOrdinaryCatalog": sum(bool(x['script']) and k not in ordinary_keys for k, x in procards.items()),
        "irBaseline": "321de63a", "renumberingBatches": len(batches), "districtAliases": DISTRICTS, "irVocabulary": ir_vocabulary(),
        "rulingStatus": review.DECISION_STATUS, "batch01Rulings": {review.BATCH01_DECISION_STATUS: review.BATCH01_DECISIONS}, "translatedCards": translated,
        "generatedTokens": dict(re.findall(r'Self::(\w+) => "(TK\d+)"', (ROOT / "rust-game/src/generated.rs").read_text())),
        "irFieldExamples": {"attachTo": "TK002", "grants": "JC109", "apply.optionalAssets": "JC100",
                            "generate.region.target": "WM066", "move.entity": "DQBQ03",
                            "observed.host": "WM066", "targets.range": "JC099"},
        "primitives": {p: {"family": fam, "tier": review.TIERS[t], "parameters": params, "existingMechanism": base}
                       for p, (fam, t, params, base) in review.PRIMITIVES.items()},
    }
    return meta, records, scoped


def partition(groups):
    remaining = list(groups)
    count = sum(map(len, groups))
    batches = (count + 19) // 20
    base, extra = divmod(count, batches)
    for i in range(batches):
        batch = []
        size = base + (i < extra)
        while len(batch) < size:
            j = next(j for j, group in enumerate(remaining) if len(group) <= size - len(batch))
            batch.extend(remaining.pop(j))
        yield batch


def schedule(records):
    by_id = {r["id"]: r for r in records}
    at = defaultdict(list)
    for r in records:
        if r["firstUse"]:
            at[r["firstUse"]["anchor"]].append(r["id"])
    by_faction = defaultdict(list)
    for r in records:
        k = r["id"]
        if r["firstUse"]:
            continue
        if k not in review.FIRST_BATCH:
            by_faction[r["faction"]].append(sorted(at[k]) + [k])
    batches = [("梦境行者", [k for k in review.FIRST_BATCH if k in by_id])]
    tail = []
    for i, faction in enumerate(list(FACTIONS.values())[:8]):
        cards = by_faction[faction]
        if i < 4:
            batches.extend((faction, b) for b in partition(cards))
        else:
            tail.extend(cards)
    for b in partition(tail):
        factions = dict.fromkeys((by_id[k]["firstUse"] or by_id[k])["faction"] for k in b)
        batches.append(("、".join(factions), b))
    return batches


def table(headers, records):
    return "\n".join("| " + " | ".join(str(cell).replace("|", "／").replace("\n", " ") for cell in row) + " |"
                     for row in [headers, ["---"] * len(headers), *records])


def links(meta):
    u = "https://github.com/SuezKrish/Underworld/blob/" + meta["underworldCommit"]
    p = "https://github.com/RETORETO/UnderWorldPro/blob/" + meta["underworldProCommit"]
    return u, p


def credited(meta):
    u, p = links(meta)
    return (f"参考作者已授权使用。Underworld 由 SuezKrish 维护，卡文、FAQ、计划和双人语义取自 "
            f"[Underworld {meta['underworldCommit'][:7]}]({u}/README.md)。"
            f"UnderWorldPro 由 RETORETO 维护，卡文及 C# 裁定取自 "
            f"[UnderWorldPro {meta['underworldProCommit'][:7]}]({p}/README.md)。")


def mechanism_links(base):
    return re.sub(r'\b(\w+\.rs)\b', r'[\1](../../rust-game/src/\1)', base)


def readme(meta, records, batches):
    n = len(records)
    states = meta["statusCounts"]
    by_id = {r["id"]: r for r in records}
    families = Counter((r["faction"], r["family"]) for r in records)
    tiers = Counter((r["tier"], r["status"]) for r in records)
    cover = {p: sorted(r["id"] for r in records if p in r["primitives"]) for p in review.PRIMITIVES}
    uw = Counter((r["sources"]["underworld"]["manifest"], r["status"]) for r in records)
    pros = [r["sources"]["underworldPro"] for r in records]
    missing = [r["id"] for r in records if not r["sources"]["underworld"]["exists"]]
    old_world = meta["districtAliases"]
    by_diff = Counter(r["textDifference"] for r in records)
    out = ["# P3 卡牌翻译清单", f"规格共 {meta['specificationCount']} 张。已实现 {states['已实现']} 张，"
           f"本清单收录未实现 {states['未实现']} 张和部分实现 {states['部分实现']} 张，共 **{n} 张**。"
           "状态按 STATUS 的逐卡名单，地区、秘社、指示物和转变背面沿用规格的独立 ID。"
           f"第 01–09 批共 {sum(len(batch) for _, batch in batches[:9])} 张已在私有内核完成，保留原批次与公开状态。"
           "第 04 批的反面 ZHJZ65 与正面同在 dreamwalker-03.json。各阶段的分片见 translatedCards。",
           " · ".join(f"[第 {n:02} 批](batch-{n:02}.md)" for n in range(1, 18)) + " · [梦境行者三批原语排序](dreamwalker-02-04.md) · [帷幕守望四批原语排序](veil-05-08.md) · [圣贤四批原语排序](sage-09-12.md) · [猎魔人五批原语排序](hunter-13-17.md) · [逐卡 JSON](inventory.json) · [四人局用词](2v2-terms.md) · [梦境行者及通用裁定](rulings-梦境行者.md) · [帷幕守望首轮裁定](rulings-帷幕守望.md) · [圣贤首轮裁定](rulings-圣贤.md) · [猎魔人首轮裁定](rulings-猎魔人.md) · [王座会首轮裁定](rulings-王座会.md) · [鸣钟教派首轮裁定](rulings-鸣钟教派.md)",
           "## 离线复现", "从任务副本根目录运行。参考库参数指向同时包含两个参考仓库的目录。",
           "~~~bash\n. ~/Documents/Codex/hidden-world/toolchains/env.sh\npython3 -B tools/migration/inventory.py "
           "~/Documents/Codex/hidden-world/references\n(cd tools/migration && python3 -B -m unittest test_inventory)\n~~~",
           "脚本读取规格、原图字节、STATUS、我方卡表和效果分片、IR 枚举、参考库目录和效果源码。"
           f"逐图判断、逐卡原语归属及中立联测场景见 tools/migration/review.py，第 01–12 批历史能力与猎魔人预算算法见 batches.py，逐图读数与分歧见对应阵营的审读文件。默认命令重建当前清单、猎魔人缺口表、王座会与鸣钟教派首轮裁定和四席词表。用 python3 -B tools/migration/batches.py 可从清单单独生成猎魔人五表及总排序，第 01–12 批原备料表及此前已裁定的阵营文档保留编写时的规格。{review.DECISION_STATUS}，共 {len(review.DECISIONS)} 项。{review.BATCH01_DECISION_STATUS}另定 WM066、JC101 两项。第 02–08 批的 25 项裁定见 review.py。"
           "当前 IR 包含四项 2a 关键词、持续禁止、自身死亡、进场／封印观察、原地区生成和库底入手。2b 可以按实际子类观察、引用部分原生能力步骤、选择库底数量或地区角色集合。"
           "当前清单以 321de63a 为基线。第 01–12 批的既有备料表保留其编写时的基线。"
           "第 10–24 批在 current_ir.py 逐卡登记现有片段与整卡剩余工作。"
           "例如 BQ074 已支持博弈2，BQ075 的 firstRegion 只会结附地区，JC133 的墓地角色正面进入指定地区。"
           "这三种操作分别影响后续手牌发动、附属返场与角色返场的预算。",
           credited(meta), "## 来源对账",
           table(["对齐范围", "未实现", "部分实现", "合计"],
                 [(label, a, b, a + b) for label, a, b in (
                     ("Underworld 的玩家牌计划", uw["automation", "未实现"], uw["automation", "部分实现"]),
                     ("Underworld 的地区、秘社计划", uw["environment", "未实现"], uw["environment", "部分实现"]),
                     ("Underworld 缺条目", uw[None, "未实现"], uw[None, "部分实现"]))]),
           f"Underworld 有 {meta['underworldCatalogSize']} 个编目实体，其中玩家计划 "
           f"{meta['underworldManifests']['automation']} 份、环境计划 {meta['underworldManifests']['environment']} 份。"
           f"在玩家计划内递归读取名为 effect 的字段，每张卡每个名字计一次，得到 {meta['underworldPlayerEffectNames']} 个名字，"
           f"{meta['underworldSingleCardEffects']} 个只出现在一张牌上。operation 另有 {meta['underworldOperationsCount']} 个名字；"
           f"以同一对象的 (effect, operation) 为单位有 {meta['underworldEffectOperationPairs']} 组，其中 "
           f"{meta['underworldSingleCardPairs']} 组只见于一张牌。清单分别保留分发名、子操作、静态名、环境操作和关键词。"
           "engine 文件是对应字面量的定位线索；规则分歧还须读分支和 FAQ。",
           f"{sum(r['sources']['ours']['image']['present'] for r in records)} 张都有规格所固定的原图，其中 "
           f"{sum(r['sources']['ours']['image']['path'].startswith('docs/factions/recovered-originals/') for r in records)} 张使用 "
           "docs/factions/recovered-originals 的恢复原图。inCatalog 只表示出现在 cards.json 的普通卡或世界牌条目，秘社公开状态以 STATUS 为准。"
           f"两个外库都缺源的 {len(missing)} 张为 {'、'.join(missing)}。"
           f"Pro 在清单中有 {sum(bool(p['exists']) for p in pros)} 份数据资源，"
           f"{sum(bool(p['text']) for p in pros)} 份带可比较的正文，"
           f"{sum(bool(p['playerEffect']) for p in pros)} 份有 PlayerCards 效果脚本，另有 "
           f"{sum(bool(p['councilScript']) for p in pros)} 份有独立秘社脚本。全库 {meta['underworldProPlayerScripts']} "
           f"份玩家牌效果脚本都能对上我方规格，其中 {meta['underworldProScriptsOutsideOrdinaryCatalog']} 张在我方普通卡目录之外。"
           "空白地区提示字段仍算资源存在。",
           f"地区按系列与印刷顺序对齐全部 {len(old_world)} 个编号（映射保存在 JSON 的 districtAliases）。"
           "例如 DQJC107–DQJC116 对应 DQ01–DQ10；洛杉矶 DQWM005 对应 DQ16，DQBQ01 对应 DQ20。"
           f"本次 Underworld 改号表有 {meta['renumberingBatches']} 批；有历史批次时按旧 ID 和名称共同迁移，"
           "撤销身份与复用旧号的新牌分别处理。Pro 的数字补零只在同系列内消去。",
           "## 全量统计", "每张卡按最能说明其迁移工作的一个主族入表。次要能力参与原语覆盖和档位估算，"
           "例如 CQ33 的主族是批量触发，同时需要封印、事件与计分。",
           table(["阵营", *review.FAMILIES, "合计"],
                 [[f, *[families[f, p] for p in review.FAMILIES], sum(families[f, p] for p in review.FAMILIES)]
                  for f in FACTIONS.values()] + [["合计", *[sum(r["family"] == p for r in records)
                                                         for p in review.FAMILIES], n]]),
           table(["整卡翻译档位", "未实现", "部分实现", "合计"],
                 [[p, tiers[p, "未实现"], tiers[p, "部分实现"], sum(tiers[p, s] for s in states)] for p in review.TIERS]),
           "纯 JSON 可用当前私有内核的 IR 词汇表达全部印刷能力；补参数沿已有操作增加词条、谓词或可选值；"
           "新原语需要新的可复用效果；定制钩子涉及卡或子系统特有的跨区、战役或胜利语义。"
           "档位按整卡剩余工作取最高档。部分实现卡可已有专属逻辑，或只差公开验收。"
           "JZ62 可作已存在的纯 JSON 样本；JZ51 和 BQ036 已各有检索分片，其余能力另计。"
           "BQ058 的公开实现只差任务检索；将整卡译成 JSON 还需核心身份、持续授予、赢区后的移动替代。",
           table(["卡文差异等级", "张数"], [(s, by_diff[s]) for s in ("一致", "仅格式差异", "措辞差异", "规则差异")]),
           "逐卡保留规格原文和可用外库正文。逐字相同记一致，全半角、排版、标点或等值图标记法归一后相同记仅格式差异。"
           "其余用语变化在不改变受益者、数量、时点等规则时记措辞差异。原图、FAQ 或脚本揭示的实质冲突优先记规则差异。"
           f"其中 {sum(bool(r['printedFieldDifferences']) for r in records)} 张在费用、忠诚、领域、能力图标或防御等可比栏位存在不同，"
           "printedFieldDifferences 保留每方的值，空领域表示牌面无该图标。反面及地区、秘社的专用栏按原图另读。"
           "缺外库正文时仅报告规格与原图关系，comparisonScope 标明比较范围；归类不构成其余阵营的最终裁定。",
           "## 已翻译的效果分片（含私有内核）",
           table(["卡", "阶段", "公开清单状态", "印刷能力", "剩余工作"],
                 [(k, v["phase"], v["status"], v["implementation"], v["note"])
                  for k, v in sorted(meta["translatedCards"].items(), key=lambda e: (e[1]["phase"], e[0]))]),
           "## 阶段 2 原语清单", f"{len(cover)} 项按能参与翻译的卡数排序，同一张卡可命中多行。每族先取两张可形成对照的牌。"
           "“已有”指内核里可延伸的机制或已有 IR 入口。参数是要明确的规则选择；具体接口由 Claude 定。",
           table(["原语（主族）", "涉及", "整卡仍缺", "参数草案", "已有机制／延伸位置", "涉及的卡 ID"],
                 [(f"{p}（{review.PRIMITIVES[p][0]}）", len(cover[p]), sum(p in r["missingPrimitives"] for r in records), review.PRIMITIVES[p][2],
                   mechanism_links(review.PRIMITIVES[p][3]), " ".join(cover[p])) for p in sorted(cover, key=lambda p: (-len(cover[p]), p))]),
           "当前 IR 的操作为 " + "、".join(meta["irVocabulary"]["PlanOp"]) + "，apply 的效果为 "
           + "、".join(meta["irVocabulary"]["Effect"]) + "。完整枚举快照见 JSON 的 irVocabulary。"
           "检索的顶 N／全库、声明宿主、原地区、公开展示和剩余洗牌均有实例。",
           "阶段 2a 的 TK005、CQ30、JZ60、JZ64 已开放。逐卡 s2aCoverage 标记可复用的具体片段，missingPrimitives 保留同类中尚缺的条件或动作。后续逐卡审读覆盖 TK003／JZ47 的印刷词条，JZ62／XQ28 对比封印与洗后置顶，"
           "JC106／BQ098 对比场上图标与逐人展示值，JC101／XQ42 对比角色与地区宿主，"
           "JZ60／CQ33 对比单次死亡与全席封印，JZ65／WM071 对比翻面和跨区洗回。",
           "### 留给 Claude 的设计选择",
           table(["原语族", "选项及取舍"], [
               ("结附", "三类常见宿主共用关系与离场规则可复用目标合法性；分角色、地区、秘社列入口可显式约束权限。XG24 的附属宿主另列。"),
               ("批量触发", "按席依次选并执行可以复用 JC046；先选齐再执行可表达同时选择与共同结算。先遵循各卡裁定，再确定是否共用参数。"),
               ("检索与替代", "预先声明宿主可复用 JZ62 的原对象语义；检索后选宿主会改变信息和响应。失效后按整效取消或只跳过对应段，取决于卡文与裁定。"),
               ("点数与隐秘", "按展示牌加减可表达所有权、公开牌、个人胜利条件；队伍总值修正更简洁，却无法保留逐张附带效果。"),
               ("跨区长尾", "转生、转变与普通进场可沿既有事件扩展；会改变入墓观察者、原实例或专用牌区的牌保留专属入口。")]),
           "## 阶段 3 批次", f"共 {len(batches)} 批。前四个阵营严格按既定顺序，随后排王座会、鸣钟教派、国家机构、方碑序列。"
           "补遗允许相邻阵营同一批，以满足每批 15–20 张。批次是私有翻译／联测顺序，公开仍按整组验收。"
           "每批列齐所需原语，已有 IR 也注明；跨批的异名、印次、生成物以逐卡 dependencies 为准。",
           table(["批次", "阵营", "张数", "卡 ID", "前置原语"],
                 [(f"{i:02}", label, len(batch), " ".join(batch),
                   "、".join(p for p in cover if any(p in by_id[k]["primitives"] for k in batch)))
                  for i, (label, batch) in enumerate(batches, 1)]),
           "### 中立与未标颜色牌的首次联测", "具名依赖按 ID 登记；通用中立牌以首个具体联测场景分配。"
           "首批的 WM083 提供隐秘对抗，DQBQ03 给地区角色灵体，WM095 检查拥有者与梦魔类别。"
           "部分地区在规格按“未标颜色”统计，同样随搭配阵营入批。",
           table(["首用阵营", "联测牌", "场景", "随批卡 ID"], rows(review.COMPANIONS))]
    return "\n\n".join(out) + "\n"


def tier_counts(records, order, historical=False):
    counts = Counter(historical_tier(k) if historical else records[k]["tier"] for k in order)
    return "、".join(f"{tier} {counts[tier]}" for tier in review.TIERS)


def decisions_for(order):
    ids = set(order)
    return [row for row in rows(review.P3_DECISIONS) if ids.intersection(row[1].split())]


def decision_table(decisions):
    return table(["项", "卡 ID", "裁定事项", "原图／官方 FAQ", "Underworld 正文／FAQ／语义", "UnderWorldPro 文本／口径", "定法"],
                 [(f'<a id="ruling-{n}"></a>{n}', *fields) for n, *fields in decisions])


def reuse_table(order, first=None):
    entries = batch_review.participation(order)
    if first is not None:
        return table(["原语", "需要张数", "第 01 批已实装的范围", "涉及的卡", "参数与规则选择"],
                     [(gap, len(ids), first.get(gap, "—"), " ".join(ids), batch_review.CAPABILITY_PARAMETERS[gap])
                      for gap, ids in entries])
    return table(["能力", "涉及张数", "只补本项即可新增的整卡", "涉及的卡", "参数与规则选择"],
                 [(gap, len(ids), " ".join(k for k in ids if len(batch_review.CARDS[k][1]) == 1) or "—",
                   " ".join(ids), re.sub(r"(S\d{2})。?", lambda m: SAGE_RULINGS[m[1]], batch_review.CAPABILITY_PARAMETERS[gap]))
                  for gap, ids in entries])


def batch_document(number, meta, records, order):
    by_id = {r["id"]: r for r in records}
    u, p = links(meta)
    faction = "梦境行者" if number <= 4 else "帷幕守望" if number <= 8 else "圣贤"
    summary = "[三批汇总](dreamwalker-02-04.md)" if number <= 4 else (
        "[四批汇总](veil-05-08.md)" if number <= 8 else "[圣贤四批汇总](sage-09-12.md)")
    cards = batch_review.CARDS
    if number >= 13:
        faction = "猎魔人"
        summary = "[猎魔人五批汇总](hunter-13-17.md)"
        cards = current_ir.CARDS
    decisions = decisions_for(order)
    details = []
    for k in order:
        r = by_id[k]
        have, gaps, rules = cards[k]
        if number >= 13:
            scan, _, _, advice, _ = hunter.CARDS[k]
            rules = scan + advice
            for n, (ids, *_, ruling) in enumerate(rows(hunter.QUESTIONS), 1):
                if k in ids.split():
                    rules = rules.replace(f"[H{n:02}](#hunter-{n})", f"[裁定 H{n:02}](rulings-猎魔人.md#hunter-{n})")
                    rules += " " + ruling
        elif number >= 9:
            for n, (ids, *_) in enumerate(rows(sage.QUESTIONS), 1):
                if k in ids.split():
                    mark = f"S{n:02}"
                    local = f"[{mark}](#sage-{n})"
                    if local in rules:
                        rules = rules.replace(local + "。", SAGE_RULINGS[mark]).replace(local, SAGE_RULINGS[mark])
                    else:
                        rules += " " + SAGE_RULINGS[mark]
        elif number >= 5:
            rules += "".join(f" [裁定 {n}](rulings-帷幕守望.md#ruling-{n})"
                              for n, ids, *_ in decisions if k in ids.split())
        scan = quote(r["sources"]["ours"]["image"]["path"], safe="/")
        details.append((f"[{k} {r['name']}](../../{scan})", have, "、".join(gaps) or r.get("implementation", "已能纯 JSON 表达"), rules))
    frontier = batch_review.priorities(order, cards)
    if number >= 13:
        parameters = {**batch_review.CAPABILITY_PARAMETERS, **batch_review.HUNTER_PARAMETERS,
                      **{g: param for g, (_, param) in current_ir.PARAMETERS.items()}}
        single = table(["能力", "涉及张数", "只补本项即可新增的整卡", "涉及的卡", "参数与规则选择"],
                       [(g, len(ids), " ".join(k for k in ids if len(cards[k][1]) == 1) or "—",
                         " ".join(ids), parameters[g]) for g, ids in batch_review.participation(order, cards)])
    else:
        single = reuse_table(order)
    out = [f"# 第 {number:02} 批 · {faction}（{len(order)} 张）",
           "顺序沿阶段 3 批次表，包含同批中立牌。整卡须能表达全部印刷能力，公开验收与构筑资格沿 STATUS。"
           "逐项缺口对应 inventory.json 的 requiredCapabilities。",
           tier_counts(by_id, order, historical=number <= 12),
           table(["卡／原图", "现在可复用", "整卡尚缺", "参数、作用对象与规则选择"], details),
           "## 补哪些能力能完成最多张",
           "以一项可验收能力为一个预算单位，枚举本批整卡缺口的并集。表中列每次能多完成整卡的最小预算，"
           f"同预算、同收益按能力名称取一组代表。预算从 {meta['irBaseline'] if number >= 13 else 'acd2da7e'} 的剩余缺口起算。"
           "结附仅计各卡仍需的宿主限制或选择。",
           table(["能力预算", "最多整卡数", "一组最优组合", "该组合完成的卡"],
                 [(size, len(complete), "、".join(package) or "无需增补", " ".join(complete) or "—")
                  for size, package, complete in frontier]),
           "### 单项复用顺序", single]
    if number != 1:
        out.extend(["## 裁定依据",
                    "原图见首表。原图及官方 FAQ 优先，其次采 Underworld FAQ，再参考 UnderWorldPro。"
                    "两库只有正文或缺卡时在争点中注明。已有用户裁定继续适用。"
                    " [官方 V1.1](../../resource/ymsj-fun.github.io/public/docs/隐秘世界勘误及释疑.pdf)"
                    " · [逐卡清单及参考库路径](inventory.json) · [梦境行者通用裁定](rulings-梦境行者.md)"
                    f" · [四席用词](2v2-terms.md) · {summary}", credited(meta)])
        if number >= 13:
            out.extend(["## 已裁定", review.P3_DECISION_STATUS,
                        "五批沿用用户于 2026-11-28 采纳的建议。 [猎魔人逐卡裁定及 H01–H10](rulings-猎魔人.md#已裁定)"])
        elif number >= 9:
            out.extend(["## 已裁定", review.P3_DECISION_STATUS, "逐卡参数见[圣贤 S01–S12](rulings-圣贤.md#已裁定)。"])
        else:
            out.extend(["## 已裁定", review.P3_DECISION_STATUS, decision_table(decisions)])
        return "\n\n".join(out) + "\n"
    out.extend([
           "## 裁定依据与已定边界",
           "原图和官方 FAQ 优先，其次为 Underworld 本卡 FAQ，最后参考 UnderWorldPro。"
           "两项已有官方答复：JC100 支付在效果中，防御为1时消灭宿主并还回尖牙幻象；JC110 手牌行动的原目标失效，来源入墓。"
           "JC098 的黑刀、JC109 每张封印牌所给的黑刀及 CQ32 的星辰领域依原图。"
           " [官方勘误及释疑，印刷第4–5页](../../resource/ymsj-fun.github.io/public/docs/隐秘世界勘误及释疑.pdf#page=4)"
           " · [已裁定逐图差异](rulings-梦境行者.md)",
           table(["卡", "原图／官方 FAQ", "下级来源", review.BATCH01_DECISION_STATUS], [
               ("WM066", "“当……被封印……时，若你的资产区具有紫色图标”。未找到明确规定响应期间失去紫图标的本卡官方释疑。",
                f"[Underworld 计划]({u}/data/automation-manifest.json) 对自身和观察各放一次 purple-assets 条件，本卡 FAQ 为空。"
                f" [Pro 卡文]({p}/{by_id['WM066']['sources']['underworldPro']['dataFile']}) 无专属脚本。",
                review.BATCH01_DECISIONS["WM066"]),
               ("JC101", "仅写宿主的印刷文本框空白，明确保留能力栏图标；本卡官方 FAQ 未见外部授予能力的例子。",
                f"[Underworld 计划]({u}/data/automation-manifest.json) 为 blank-host-text，本卡 FAQ 为空。"
                f" [Pro 效果]({p}/{by_id['JC101']['sources']['underworldPro']['playerEffect']}) 关闭印刷能力，已入栈者照常结算。",
                review.BATCH01_DECISIONS["JC101"])]),
           f"DQBQ03 的其他地区以赢取的原地区为排除项。 [Underworld 地区结算]({u}/engine/environment.mjs#L425)"])
    return "\n\n".join(out) + "\n"


def remaining_dream(meta, records, batches):
    by_id = {r["id"]: r for r in records}
    order = [k for _, batch in batches[1:4] for k in batch]
    first = batch_review.FIRST_IR
    out = ["# 梦境行者第 02–04 批原语总排序",
           f"共 {len(order)} 张，含三批的中立联测牌。按需要该原语的不同卡数降序，同数按名称排序。"
           "同族原语旁列第 01 批已实装的具体范围。该行张数只计仍需扩展的卡。",
           table(["批次及整卡最优组合", "张数", "当前 IR 档位"],
                 [(f"[第 {n:02} 批](batch-{n:02}.md)", len(batch), tier_counts(by_id, batch, historical=True))
                  for n, (_, batch) in enumerate(batches[1:4], 2)]),
           "## 原语按复用张数排序", reuse_table(order, first),
           "## 已裁定", review.P3_DECISION_STATUS, decision_table(decisions_for(order)),
           "已定事项见 [11 月 27 日用户裁定](../rules/project-rulings.md) 和 [第 01 批两项新裁定](batch-01.md)。",
           credited(meta)]
    return "\n\n".join(out) + "\n"


def faction_priorities(records, batches, first):
    by_id = {r["id"]: r for r in records}
    groups = batches[first-1:first+3]
    faction = groups[0][0]
    order = [k for _, batch in groups for k in batch]
    earlier = [dict(batch_review.participation(batch)) for _, batch in batches[1:first-1]]
    entries = batch_review.participation(order)
    headers = ["梦境行者 02–04"] + (["帷幕守望 05–08"] if first == 9 else [])
    rank = []
    for gap, ids in entries:
        previous = [f"[{n:02}](batch-{n:02}.md)" if gap in needs else ""
                    for n, needs in enumerate(earlier, 2)]
        overlap = ["、".join(filter(None, group)) or "—" for group in (previous[:3], previous[3:])][:len(headers)]
        rank.append([gap, *(sum(k in ids for k in group) for _, group in groups), len(ids),
                     *overlap, batch_review.FIRST_IR.get(gap, "—"), " ".join(ids)])
    out = [f"# {faction}第 {first:02}–{first+3:02} 批原语总排序",
           f"以 main `acd2da7e` 的 IR 为基线，四批 {len(order)} 张共需 {len(entries)} 项能力。"
           "第 01 批列实装对象和作用域。第 02 批以后的批号表示按该批卡文将要补的能力，具体参数见逐卡行。",
           table(["批次", "张数", "整卡档位"], [(f"[第 {n:02} 批](batch-{n:02}.md)", len(batch), tier_counts(by_id, batch, historical=True))
                                          for n, (_, batch) in enumerate(groups, first)]),
           "## 原语按复用张数排序",
           "每张卡每项计一次，按合计降序，同数按原语名排序。",
           table(["原语", *(f"{n:02}" for n in range(first, first+4)), "合计", *headers,
                  "第 01 批实装范围", f"{faction}卡 ID"], rank)]
    if first == 9:
        out.extend(["## 已裁定", review.P3_DECISION_STATUS, "[圣贤 S01–S12 逐项定法](rulings-圣贤.md#已裁定)",
                    "## 第 01 批可直接复用或延伸的片段",
                    "可直接复用的片段从预算扣除。另列语义相近的已实装操作供对照：LC05 查资产领域，现有 assetColor 只查框色；LC11 要跳战斗，现有禁令只跳调查；XG24 抑制三类能力，现有操作只空白印刷框；XQ33 洗回指定地区的角色，现有批量回手取其他地区。后四类差异均保留在逐卡预算。",
                    table(["原语", "已落地的具体行为", "圣贤批次中的对照卡"],
                          [(gap, batch_review.FIRST_IR[gap], ids) for gap, ids in batch_review.SAGE_FIRST_USE.items()])])
    out.append(f"[当前 IR](../../rust-game/src/effect_plan.rs) · [首批分片](../../rust-game/data/effects/dreamwalker.json) · [{faction}逐卡裁定](rulings-{faction}.md)")
    return "\n\n".join(out) + "\n"


def hunter_priorities(records, batches):
    by_id = {r["id"]: r for r in records}
    groups = batches[12:17]
    order = [k for _, group in groups for k in group]
    cards = current_ir.CARDS
    entries = batch_review.participation(order, cards)
    sage_needs = [(n, dict(batch_review.participation(group, cards)))
                  for n, (_, group) in enumerate(batches[9:12], 10)]
    rank = []
    for gap, ids in entries:
        planned = [f"[{n}](batch-{n}.md) {' '.join(needs[gap])}" for n, needs in sage_needs if gap in needs]
        rank.append([gap, *(sum(k in ids for k in group) for _, group in groups), len(ids),
                     "；".join(planned) or "—", " ".join(ids)])
    return "\n\n".join([
        "# 猎魔人第 13–17 批原语总排序",
        f"按 321de63a 与第 01–09 批实际分片重算。五批共 {len(order)} 张，"
        f"{sum(not cards[k][1] for k in order)} 张现在就能用纯 JSON 表达，其余整卡共缺 {len(entries)} 项能力。",
        table(["批次", "张数", "整卡档位"],
              [(f"[第 {n} 批](batch-{n}.md)", len(group), tier_counts(by_id, group))
               for n, (_, group) in enumerate(groups, 13)]),
        "## 原语按复用张数排序",
        "每张卡在每项中只计一次，按合计降序，同数按能力名排序。圣贤栏列 10–12 批重算后仍要补的同项及卡 ID。"
        "例如 JC115 和 WM011 都要即时获得1费。JZ71 减式神费用，JZ15 另有盛夏、仙灵和只限正面打出的条件。"
        "JZ73 限本地区至回合末，WM082 的屏障压制覆盖全场并由来源维持。"
        "这些对象和时限仍计入猎魔人预算。完整覆盖须看各批的整卡组合表。",
        table(["能力", "13", "14", "15", "16", "17", "合计", "圣贤 10–12 批待补（同项及适用卡）", "猎魔人卡 ID"], rank),
        "## 已裁定", review.P3_DECISION_STATUS,
        "[猎魔人 H01–H10](rulings-猎魔人.md#已裁定) · [圣贤 S01–S12](rulings-圣贤.md#已裁定) · [四席用词](2v2-terms.md) · [IR](../../rust-game/src/effect_plan.rs) · [效果分片](../../rust-game/data/effects)"
    ]) + "\n"


def write_hunter(meta, records, groups, directory):
    for n, (_, order) in enumerate(groups[12:17], 13):
        (directory / f"batch-{n:02}.md").write_text(batch_document(n, meta, records, order))
    (directory / "hunter-13-17.md").write_text(hunter_priorities(records, groups))


def source_link(position):
    name, line = position.split(":")
    return f"[{name} 第 {line} 行](../../rust-game/src/{name}#L{line})"


def glossary(records):
    count = sum(r["has2v2Terms"] for r in records)
    order = ["敌方展示减值", "血肉之屋的选择顺序", "对手手牌比较", "共用附属的限次", "战役角色归属"]
    out = ["# 四人局的卡面用词",
           f"清单 {len(records)} 张中有 **{count} 张**的卡文或牌型命中下表。词条交叠，一张牌可以同时列在多行。"
           "席位 0、1 同队，2、3 同队。隐私按席，队友可以讨论，私有手牌和检视结果各归其席。"
           f" {source_link('engine.rs:123')} · [《霸权说明书》团队规则](../../organized_content/rules/霸权说明书.md#其他注意事项)",
           "## 词义与逐卡索引",
           table(["词面", "四席含义", "代码证据", "命中的清单卡"],
                 [(term, desc, source_link(position) if position else "已裁定，见下表",
                   " ".join(r["id"] for r in records if term in r["terms2v2"]) or "本次卡面无直接用词")
                  for term, (_, desc, position) in review.TERMS.items()]),
           "两名敌人各持一张手牌时，指定其中一名玩家只访问被指定者。CQ24 的隐秘等级比较读取每个敌人的个人数值。"
           "XG19 检查的是任一敌方秘社是否达到暴露门槛；普通隐秘对抗奖励另查对位。"
           f" {source_link('import20_carmen.rs:62')} · {source_link('xg19.rs:11')} · {source_link('mystic_contest.rs:343')}",
           "“你赢得”需要该席实际参加且其队获胜；若首次胜利与展示牌类别都有限制，还要看这一席展示的卡。"
           "结算通常将展示牌按各自拥有者洗回。地区或秘社效果若要改去向，须保留个人归属。"
           f" {source_link('mystic_contest.rs:166')} · {source_link('mystic_contest.rs:314')} · {source_link('wm027.rs:11')}",
           "“各发动一次”的 DQCQ03、DQWM003 已由文面限定为各席一次；WM093 的开启权限属于双方，行动本身另须横置。"
           "XG46 原图有“各”，规格漏字；已定每名存活玩家每回合各一次。WM050 的“双方秘社”可沿 XG18 的全场存活秘社口径累计。"
           f" {source_link('batch4_omega.rs:140')} · [XG18 已有项目裁定](../rules/XG18_ASSET_PLAY_AND_RENOWN_2026-10-22.md)",
           "## 已裁定", review.DECISION_STATUS,
           table(["问题", "涉及的卡", "定法"], [(key, *review.DECISIONS[key]) for key in order]),
           "逐席牺牲有独立项目先例。CQ33 的动作是封印，参考库让双方同时秘密选择；可见信息和后续可选对象都会因顺序而改变。"
           f" {source_link('resolution.rs:1158')} · [WM036 项目裁定](../rules/project-rulings.md)"]
    out.extend(["## 第 02–08 批新增用词",
                table(["原图用词", "有明文或既有裁定的四席读法", "卡 ID"], [
                    ("你在隐秘对抗时获得 +X", "每个效果给实际参与的发动席一次个人加值，再和队友合计。印有「你所展示的牌」时加给该席展示牌。", "WM006、WM092；对照 BQ001、CQ37"),
                    ("每位玩家自他的牌库／双方玩家不能从自己的牌库寻找牌", "所有在局席分别使用各自的库、展示要求和私密选择。只禁止搜自己库时仍可按明文搜敌库。", "DQBQ02、DQBQ08、DQBQ09、JZ72"),
                    ("遏制 X，选择目标玩家", "基本手册印刷第3页允许选择一名玩家，由该席决定从地区移除其队共有势力。", "BQ009、JC009、XQ02")]),
                "[《霸权》印刷第21页（团队加值、计分及用词）](../../resource/ymsj-fun.github.io/public/docs/霸权说明书.pdf#page=22)"
                " · [基本手册印刷第3页（遏制）](../../resource/ymsj-fun.github.io/public/docs/隐秘世界规则手册.pdf#page=5)",
                "### 已裁定的四席用词", review.P3_DECISION_STATUS,
                table(["原图用词", "卡 ID", "裁定事项", "定法"],
                      [(veil.TEAM_TERMS[title], ids, title, ruling)
                       for _, ids, title, _, _, _, ruling in decisions_for(r["id"] for r in records)
                       if title in veil.TEAM_TERMS]),
                "[第 02–04 批逐源依据](dreamwalker-02-04.md#已裁定) · [第 05–08 批逐源依据](rulings-帷幕守望.md#已裁定)"])
    out.extend(["## 第 09–12 批新增用词",
                table(["原图用词", "卡 ID", "有手册或既有裁定的四席读法"], [
                    ("你赢取本地区／你的计分区或资产区", "JC079、JC120", "本方势力按队共用，达到地区门槛的放置者是赢取席。只在其本人操控本牌时触发，去向也是该席。"),
                    ("在敌方秘社上／放置于地区一", "XG45、BQ075", "沿 WM027 单数敌方选择一名在局敌人。全场共用五个编号地区，地区一按桌面编号；效果放置距离依《霸权》第21页。"),
                    ("移回场上／所有本回合死亡的圣贤角色", "BQ071、LC09、WM087、XQ30", "返场按拥有者操控，明确另有指定时按卡文；全体死亡清单可含四席，回手去各牌拥有者。")]),
                f"{source_link('renown.rs:62')} · [WM027 项目裁定](../rules/project-rulings.md) · [基本手册「拥有者」](../../organized_content/rules/隐秘世界规则手册.md) · [《霸权》第21页](../../resource/ymsj-fun.github.io/public/docs/霸权说明书.pdf#page=22)",
                "### 圣贤已裁定的四席用词", review.P3_DECISION_STATUS,
                table(["原图用词", "卡 ID", "裁定事项", "定法"],
                      [(sage.TEAM_TERMS[title], ids, f"[{title}](rulings-圣贤.md#sage-{n})", advice)
                       for n, (ids, title, _, _, _, _, advice) in enumerate(rows(sage.QUESTIONS), 1)
                       if title in sage.TEAM_TERMS])])
    out.extend(["## 第 13–17 批新增用词",
                table(["原图用词", "卡 ID", "有依据的四席读法"], [
                    ("由赢取地区的玩家开始，每位玩家可以各……", "DQBQ10", "从达到势力门槛的席起逐席处理各自手牌及合法宿主。"),
                    ("回收至你的手／移回其拥有者手，宿主获得死亡触发", "BQ110、BQ111、TEST027、CQ38", "回手分别读附属操控席或拥有者。授给宿主的死亡能力由宿主操控席处理。"),
                    ("被敌方玩家检视或消灭，该玩家选择其操控的角色", "JZ68；对照 LC02", "选实际执行检视或消灭的敌席，只能选它本人在该地区的角色。LC02 的「将被」是执行前窗口，详见 H04。"),
                    ("双方玩家都能发动，且每回合各只能发动一次", "XG46", "原图有「各」，已定每个存活席各一次。胜利触发的枚数另见 H02。"),
                    ("你具有先手标志／你操控四个仙灵", "JZ21、MSJZ02", "先手由整队共有；四个仙灵仅数该席本人操控的角色。")]),
                "[《霸权》团队规则](../../resource/ymsj-fun.github.io/public/docs/霸权说明书.pdf#page=22) · [既有通用裁定](rulings-梦境行者.md#通用裁定)",
                "### 猎魔人已裁定的四席用词", review.P3_DECISION_STATUS,
                table(["原图用词", "卡 ID", "裁定事项", "定法"],
                      [(hunter.TEAM_TERMS[title], ids, f"[{title}](rulings-猎魔人.md#hunter-{n})", advice)
                       for n, (ids, title, *_, advice) in enumerate(rows(hunter.QUESTIONS), 1)
                       if title in hunter.TEAM_TERMS])])
    out.extend(["## 第 18–21 批新增用词",
                table(["原图用词", "卡 ID", "有依据的四席读法"], [
                    ("令目标吸血鬼饮血／目标本方吸血鬼饮血", "BQ027", "快速行动的宿主可属任何席，饮血者的操控席提供鲜血。展示后那一项只选本方吸血鬼。"),
                    ("比所有其他玩家都多／若有敌方玩家不超过三张", "CQ10、ZHWM026", "前者与每个其他存活席逐一比，包含队友；后者只需任一存活敌席达标。"),
                    ("你赢得任务地区／在本方计分区中", "BQ043、BQ113、BQ114、BQ115、BQ116", "赢取席是放置达标势力的玩家。任务进其个人计分区，取本人核心、秘社或展示牌。"),
                    ("由相同玩家操控的另一个目标", "XQ20", "两张不同牌的当前操控者必须是同一席，可同属一名敌人或队友。")]),
                "[《霸权》饮血与团队规则](../../organized_content/rules/霸权说明书.md) · [前批既定术语](#已裁定)",
                "### 王座会、鸣钟教派待裁定的四席用词",
                table(["原图用词", "卡 ID", "待拍板的问题", "建议"], [
                    (data.TEAM_TERMS[title], ids, f"[{title}](rulings-{name}.md#{anchor}-{n})", advice)
                    for name, anchor, _, _, data in FIRST_ROUNDS
                    for n, (ids, title, *_, advice) in enumerate(rows(data.QUESTIONS), 1)
                    if title in data.TEAM_TERMS])])
    return "\n\n".join(out) + "\n"


def rulings(meta, scoped):
    dream = dream_review()
    u, p = links(meta)
    first = [k for k in review.FIRST_BATCH if scoped[k]["fields"]["colorKey"] != "紫"]
    decisions = {name for v in dream.values() for name in v[5]} | {"多目标部分失效"}
    out = ["# 梦境行者首轮裁定",
           f"逐卡范围为 {len(scoped)-len(first)} 张梦境行者（含已实现、秘社、指示物和转变背面），"
           f"加首批同测的 {len(first)} 张中立卡 {'、'.join(first)}。共 {len(scoped)} 张，"
           f"其中 {len(dream)} 张记录规则或印刷身份差异。文末保留逐卡原图、参考正文和 FAQ 的查阅入口。"
           "通用裁定另列，便于其他阵营复用。",
           "优先级依次为原图及官方 FAQ、Underworld FAQ、UnderWorldPro 口径。"
           "下表“原图”把图形写作黑刀、白星、月形或日形；“规格”指本仓库转写。"
           "Underworld 的 plan 和 Pro 的 C# 注释分别注明，只有 .tres 的卡按卡文比较。",
           "常态图标取黑底，临时图标取白底、只在有先手时有效。永久／临时说的是图标如何计数，"
           "JC106 的“本回合中”规定该替换效果的结束时间。官方 V1.1 使用旧印刷编号，按牌名及原图对齐。"
           " [规则手册印刷第6–7页](../../resource/ymsj-fun.github.io/public/docs/隐秘世界规则手册.pdf#page=8)"
           " · [官方勘误及释疑 V1.1](../../resource/ymsj-fun.github.io/public/docs/隐秘世界勘误及释疑.pdf)"
           " · [帷幕之后原说明书](../../resource/ymsj-fun.github.io/public/docs/帷幕之后说明书.jpg)",
           credited(meta), "第 01 批已把 JC098 的能力栏、JC109 的按封印加刀统一为黑刀，CQ32 的规格领域改为星辰，WM066 也已补两处月形并采用梦魔牌名。当前规格以下表为准。", "## 逐卡差异"]
    details = []
    for k in sorted(dream):
        scan, spec, uw, pro, advice, questions = dream[k]
        c = scoped[k]
        f = c["fields"]
        if not spec:
            quote_spec = next((line for line in f["printedRuleTextLines"] if "梦魔" in line or "梦魇" in line), "")
            match = re.search(r".{0,6}梦[魔魇].{0,8}", quote_spec)
            spec = match[0] if match else f["name"] + " / " + "、".join(f["subtypes"])
        if not c["pro"]:
            pro = "缺卡"
        if k in {"JC105", "TK005"}:
            advice += " 规格另将灵体解释为不能参加战斗，与正式手册冲突，见通用裁定。"
        details.append((k, scan, spec, uw, pro, advice, "、".join(questions) or "否"))
    out.extend([table(["卡 ID", "原图", "我方规格", "Underworld 正文／FAQ／语义", "UnderWorldPro 文本／口径",
                       "差异与建议（含有针对性的官方 FAQ）", "关联裁定"], details),
                "“梦魔”见 TK005 牌名及类别、CQ32 正文与 WM071 副名。Underworld 与 Pro 多处写“梦魇”。"
                "生成、构筑与卡名检索按固定卡 ID 和原卡类别相连。"
                "同一牌多项差异在一行内合并；未在本地官方 FAQ 找到对应条目的牌，建议依据该牌原图或明确标注的下级来源。",
                "## 通用裁定",
                table(["牌／范围", "原始依据", "参考实现的差别", "建议", "关联裁定"],
                      [[k, origin, other, advice, q or "否"] for k, origin, other, advice, q in rows(review.GENERAL)] +
                      [["JC105、TK005（灵体）", "卡面均印“灵体”；两张规格的结构化能力写 doesNotParticipateInCombatConfrontation。",
                        "原规则手册印刷第6页按本地区魔法领域图标比较防止伤害；Underworld 的 spiritPreventsDamage 与 Pro 的 DamageRules 也比较图标。",
                        "沿现行 attributes.rs 按地区双方领域值判断伤害防止。有合法战斗图标的灵体可以参加战斗。", "否"]]),
                f"JC062 的过滤和剩余目标处理可定位至 [Underworld automation.mjs]({u}/engine/automation.mjs#L1029) 和 "
                f"[Pro TurnManager.cs]({p}/Script/Manager/TurnManager.cs#L2591)，"
                "本地对照保存了手册、官方 FAQ 页码和零目标用例。"
                " [JC062 对照](../rules/JC062_TARGET_INVALIDATION_COMPARISON_2026-10-22.md) · "
                f"{source_link('resolution.rs:1657')} · [现有项目裁定](../rules/project-rulings.md)",
                f"使用的双人语义包括 [CQ33 同时选择]({u}/engine/cq-effects.mjs#L73)、"
                f"[BQ098 指定对席]({u}/engine/veiled-status-effects.mjs#L28)、[转生入区]({u}/engine/zone-entry-rules.mjs#L4)、"
                f"[WM071 检索]({u}/engine/late-non-qs-effects.mjs#L79)、[先手条件]({u}/engine/environment.mjs#L265)、"
                f"[再调度]({u}/engine/rounds.mjs#L1045)。"
                f" Pro 的 [A11 逐席牺牲]({p}/Cards/Effects/PlayerCards/JC/JC046_wumiantuluzhe.cs#L12) 和 "
                f"[A12 无角色时的选择]({p}/Cards/Effects/PlayerCards/JC/JC128_tizuiyang.cs#L11) 分开采用。",
                "## 已裁定", f"{review.DECISION_STATUS}。本表与通用裁定合计 {len(decisions)} 项。与四人局词表的重复项目按同一标题计一次。",
                table(["问题", "涉及卡", "定法"],
                      [(k, *v) for k, v in review.DECISIONS.items() if k in decisions]),
                "## 逐卡审读索引", "每行链接到锁定原图和对应版本参考文件。Underworld 按本表所列 ID 在目录或计划内检索。"
                "官方 FAQ 的针对性条文已并入上表；下列 FAQ 一栏记录 Underworld 本卡所附的全部释疑。"
                "符号“—”表示该来源没有该项。"])
    audit = []
    for k, c in sorted(scoped.items()):
        uw, pro = c["uw"], c["pro"]
        image = f"[{k} {c['name']}](../../{quote(c['image'], safe='/')})"
        ulink = f"[{c['refId']}]({u}/data/{uw['manifest']}-manifest.json)" if uw else "—"
        plinks = " ".join(f"[{label}]({p}/{pro[key]})" for label, key in (
            ("正文" if pro.get("body") else "数据・空正文", "data"), ("效果", "script"), ("秘社脚本", "council"))
                          if pro.get(key)) or "—"
        audit.append((image, c["status"], c["grade"], ulink, uw.get("faq") or "—", plinks))
    out.append(table(["我方 ID／原图", "我方状态", "卡文", "Underworld ID", "Underworld FAQ", "UnderWorldPro"], audit))
    return "\n\n".join(out) + "\n"


def printed_lines(text):
    return text.replace("**", "").replace("\n", "<br>")


def faction_counts(batches, first, cards):
    return table(["批次", "逐图张数", "有实质差异的卡", "独立差异（逐卡相加）"],
                 [(f"{n:02}", len(batch), sum(bool(cards[k][-1]) for k in batch),
                   sum(len(cards[k][-1]) for k in batch)) for n, (_, batch) in enumerate(batches, first)])


def faction_tables(meta, records, batches, first, cards, engines):
    by_id = {r["id"]: r for r in records}
    u, p = links(meta)
    out = []
    for n, (_, batch) in enumerate(batches, first):
        rulings, sources = [], []
        for k in batch:
            r = by_id[k]
            scan, meaning, script, advice, differences = cards[k]
            ours, uw, pro = (r["sources"][name] for name in ("ours", "underworld", "underworldPro"))
            original = f"[{k} {r['name']}](../../{quote(ours['image']['path'], safe='/')})"
            rulings.append((original, scan, len(differences), "；".join(differences) or "—", advice))
            spec = printed_lines(r["printedText"])
            for label, values in r["printedFieldDifferences"].items():
                spec += "<br>" + label + "（" + "，".join(
                    f"{name} {values[key] if values[key] != '' else '无'}"
                    for key, name in (("specification", "规格"), ("underworld", "UW"), ("underworldPro", "Pro"))
                    if key in values) + "）"
            if uw["exists"]:
                uw_ref = f"[{uw['id']} 计划]({u}/data/{uw['manifest']}-manifest.json)"
                engine = " ".join(f"[{pos.split('#')[0]}]({u}/engine/{pos})" for pos in engines.get(k, "").split())
                uw_text = (f"{printed_lines(uw['text'])}<br>FAQ · {printed_lines(uw['faq']) or '无本卡条目'}"
                           f"<br>执行 · {meaning} {uw_ref} {engine}").strip()
            else:
                uw_text = "缺本卡，无可比的正文、FAQ 或执行计划。"
            if pro["exists"]:
                pro_text = printed_lines(pro["text"] or "有数据资源，正文为空") + "<br>FAQ · " + printed_lines(pro["faq"] or "无本卡条目")
                pro_text += f"<br>{script or '本印次仅有卡表。'} [卡表]({p}/{quote(pro['dataFile'])})"
                code = pro["playerEffect"] or pro["councilScript"]
                if code:
                    pro_text += f" [C#]({p}/{quote(code)})"
            else:
                pro_text = "缺本卡，无可比的正文或专属执行。"
            sources.append((k, spec, uw_text, pro_text))
        out.extend([f"## 第 {n:02} 批（{len(batch)} 张）",
                    table(["卡／原图", "逐图读数", "差异数", "独立差异", "建议／四席含义"], rulings),
                    f"### 第 {n:02} 批逐源对照",
                    table(["卡 ID", "我方规格", "Underworld 正文、FAQ 及双人执行", "UnderWorldPro 正文、FAQ 及专属执行"], sources)])
    return out


def veil_rulings(meta, records, batches):
    order = [k for _, batch in batches[4:8] for k in batch]
    decisions = decisions_for(order)
    out = ["# 帷幕守望首轮裁定",
           f"范围为既定第 05–08 批的 {len(order)} 张，含同批中立、地区、秘社和指示物。"
           "裁定依原图及官方 FAQ、Underworld FAQ、UnderWorldPro 口径的优先级。两库的执行计划可定位分歧，不能替代印刷证据。",
           "每张牌分别列原图读数、建议与各来源正文。差异数按独立规则或印刷字段计；多方重复同一误读算一项，"
           "同一黑白图标对调算一项。缺卡、空正文、标点差异和没有相反来源的待定问题不计入差异数。"
           "双人范例只给两个席位，本身也不算与四席规则冲突。", credited(meta),
           "我方规格按固定 ID 查原始字段。官方 V1.1 用旧编号，以牌名对照。护盾、闪烁、秘密计划及四席用词均核对印刷手册。"
           " [我方规格](../factions/card-specifications.json) · [基本规则手册](../../resource/ymsj-fun.github.io/public/docs/隐秘世界规则手册.pdf)"
           " · [官方 V1.1](../../resource/ymsj-fun.github.io/public/docs/隐秘世界勘误及释疑.pdf)"
           " · [《霸权》关键词，第18页](../../resource/ymsj-fun.github.io/public/docs/霸权说明书.pdf#page=19)"
           " · [计划及护盾，第19页](../../resource/ymsj-fun.github.io/public/docs/霸权说明书.pdf#page=20)"
           " · [四席规则，第21页](../../resource/ymsj-fun.github.io/public/docs/霸权说明书.pdf#page=22)",
           "## 逐批差异数",
           faction_counts(batches[4:8], 5, veil.CARDS),
           "## 直接沿用的通用裁定",
           table(["批内卡", "适用的既有结论", "出处"], [
               ("JC122、JC123、JC010、JC117、CQ04、MSJC10", "先声明合法目标，再付费。响应后原目标不合法，已付费用不退；多目标沿 JC062。", "[目标及费用](../rules/project-rulings.md#已据原规则澄清msjc16费用与目标重叠) · [JC062](rulings-梦境行者.md#通用裁定)"),
               ("JZ01、JZ03、WM009", "效果中的可选支付由发动席在结算时决定。", "[JC100／JC105](../rules/project-rulings.md#梦境行者及四人局用词2026-11-27-用户裁定)"),
               ("JC012、CQ36、LC18、TK004", "读印刷徽记、框色、领域各自的条件。棕色框不会覆盖牌上的特定徽记。", "[JC103／JC105／BQ096](rulings-梦境行者.md#已裁定)"),
               ("BQ007、BQ010、WM001、WM005、CQ37", "展示牌默认回各自拥有者牌库；替代去向或个人获胜收益各归卡文点名的席位。", "[展示清理](rulings-梦境行者.md#通用裁定) · [个人胜利](2v2-terms.md)"),
               ("MSJC10、JZ05、JZ06、CQ37、TK004", "显式引用可读封印牌印刷类别。生成物普通离场消失，翻暗或封印保留实体。", "[封印例外及生成物](../rules/project-rulings.md)"),
               ("MSLC01、CQ02、XG04、DQBQ01／02／08／09", "只在战役指定危机方。隐秘等级逐敌比较；每位玩家各用自己的牌区。", "[四席用词与已决事项](2v2-terms.md)"),
               ("XQ04、WM094", "受命免费现身时，MSWM04 仍有正常现身响应窗口。", "[免费打出与现身](rulings-梦境行者.md#已裁定)"),
               ("WM094、XG05、XQ01", "红色费用圈记录为印刷特征，行动时机依明文。", "[WM027／WM036](../rules/project-rulings.md)")]),
           "《霸权》第18页区分护盾进场和被敌方指定后强制耗盾，第19页确认背面计划仍是附属。"
           "第21页给出个人计分区、队伍总分、五地区及本方／友方／敌方。四席相邻取当前连续槽位，端点不相连。"
           f" {source_link('model.rs:1197')} · [四席词表](2v2-terms.md)"]
    out.extend(faction_tables(meta, records, batches[4:8], 5, veil.CARDS, veil.ENGINE))
    out.extend(["## 已裁定", review.P3_DECISION_STATUS,
                f"本批组涉及 {len(decisions)} 项。第 10 项同时适用于第 02 批 BQ099。",
                decision_table(decisions)])
    return "\n\n".join(out) + "\n"



def sage_rulings(meta, records, batches):
    groups = batches[8:12]
    questions = rows(sage.QUESTIONS)
    out = ["# 圣贤首轮裁定",
           f"第 09–12 批共 {sum(len(batch) for _, batch in groups)} 张，含各批中立牌、地区、秘社和转变面。"
           "每张有两行可交叉查阅：首表给原图、独立差异及建议，次表列我方规格、参考正文、FAQ、实际计划及已有专属代码。"
           "以原图和官方 FAQ 优先，其次是 Underworld FAQ、UnderWorldPro。卡面转写与实际执行有出入时分别记载。",
           credited(meta),
           "四批均有 Underworld 正文及计划。Pro 缺 MSLC04、MSLC05、ZHWM048 这三个独立条目。"
           "DQBQ07、DQWM002、DQWM001、DQXQ01 有地区数据而赢取正文为空；数值仍可比对。"
           "同一误读跨多个来源只计一次，独立图标和数值字段分别计数。空正文、缺源、同义改写、数值占位及只有四席才出现的选择不计差异。",
           "[我方逐卡规格和原问题](../factions/card-specifications.json) · [官方勘误及释疑 V1.1，旧卡号以牌名对照](../../resource/ymsj-fun.github.io/public/docs/隐秘世界勘误及释疑.pdf)"
           " · [基本规则手册](../../resource/ymsj-fun.github.io/public/docs/隐秘世界规则手册.pdf) · [《间奏》原说明书](../../resource/ymsj-fun.github.io/public/docs/间奏说明书.jpg)"
           " · [《霸权》关键词，第18页](../../resource/ymsj-fun.github.io/public/docs/霸权说明书.pdf#page=19)"
           " · [名誉点，第20页](../../resource/ymsj-fun.github.io/public/docs/霸权说明书.pdf#page=21) · [团队规则，第21页](../../resource/ymsj-fun.github.io/public/docs/霸权说明书.pdf#page=22)",
           "## 逐批差异数", faction_counts(groups, 9, sage.CARDS),
           "## 直接沿用的通用裁定",
           table(["卡 ID", "本次适用范围", "裁定或原文"], [
               ("BQ069、JC133、WM051、XQ29、WM048／ZHWM048", "先声明目标再付费用；已声明的目标在响应后失效按 JC062 处理。没有声明可选目标和声明后失效是不同情况。", "[费用和目标](../rules/project-rulings.md) · [JC062](rulings-梦境行者.md#通用裁定)"),
               ("JC081、LC14、XQ30；对照 BQ072、CQ22", "圣贤读组织徽记，白／黑读框色，神圣读领域；同一张展示牌只减一次。", "[徽记、框色与领域](rulings-梦境行者.md#已裁定) · [亚洛尔官方释疑](../../organized_content/rules/隐秘世界勘误及释疑.md)"),
               ("BQ070、JC081、JC121、JC077、LC07、LC14", "灵体按地区领域比较处理伤害防止，能以合法图标参战；创伤另计。", "[灵体](rulings-梦境行者.md#通用裁定)"),
               ("BQ070、BQ076、LC15、WM051、WM055", "锚点付费数实际卡，闪烁的操控及现身按既定；封印保留实体，按写明的名字和类别读取。效果指定入手方时保留拥有者。", "[4](dreamwalker-02-04.md#ruling-4) · [12](rulings-帷幕守望.md#ruling-12) · [15](rulings-帷幕守望.md#ruling-15) · [23](rulings-帷幕守望.md#ruling-23) · [封印例外](../rules/project-rulings.md)"),
               ("LC09、MSLC04、MSJC15、MSLC05、WM055", "结算中的可选牺牲留到效果处理；待处理的附属可保留到触发。要求实际横置时须改变姿态，冒号后的「若」按结算处理。", "[JC100](../rules/project-rulings.md) · [7](dreamwalker-02-04.md#ruling-7) · [14](rulings-帷幕守望.md#ruling-14) · [16](rulings-帷幕守望.md#ruling-16) · [17](rulings-帷幕守望.md#ruling-17) · [18](rulings-帷幕守望.md#ruling-18)"),
               ("LC15、WM055、XG24", "免费打出免额外费，可选额外费视为已付，X 及实际牺牲数为0。复制法术与原件是否结算分开。抑制三类能力按明文，与清空印刷文本框区分。", "[2](dreamwalker-02-04.md#ruling-2) · [24](rulings-帷幕守望.md#ruling-24) · [JC101](batch-01.md#裁定依据与已定边界)"),
               ("BQ068、BQ072、CQ21、JC072、JC080、LC11、MSLC05、WM049、WM050、XG38、XG45、XG23", "具体席展示、抓牌和手牌数量均属个人。比较隐秘或 MSLC05 的手牌须逐敌严格大于；双方秘社按全部存活席。两队分别共用势力。", "[四席用词及既定裁定](2v2-terms.md) · [22](rulings-帷幕守望.md#ruling-22) · [WM027](../rules/project-rulings.md)"),
               ("JC079、JC120、XQ32、BQ071、LC09、WM087", "地区奖归使势力达到门槛的席位。个人计分区、资产区按本人归属。除非卡牌特别指定，角色从墓地重新进场由拥有者操控。", f"{source_link('renown.rs:62')} · {source_link('engine.rs:1480')} · [13](rulings-帷幕守望.md#ruling-13) · [基本手册「拥有者」](../../organized_content/rules/隐秘世界规则手册.md)"),
               ("LC13、MSLC04、JZ73、XG37", "威胁进度依战役模块处理；红色费用圈保留印刷记录，时机看卡文。", "[四席战役角色](2v2-terms.md#已裁定) · [WM027、WM036](../rules/project-rulings.md)")]),
           "### 印刷身份",
           "WM048 的原图为 48/98，ZHWM048 的原图为 19/22；两幅都在单张卡上印人、鸟两个朝向。"
           "建议两份资料分别按自己的印号追溯，按人／鸟转换引用同一对规则。DQWM001 左上为门槛3，正文的2属胜利门槛减值；"
           "副名中间字缺乏独立印证。Pro 所用地区照片与我方原图逐字节相同，UW 的副名栏为空，保留我方规格的未填项。"]
    out.extend(faction_tables(meta, records, groups, 9, sage.CARDS, sage.ENGINE))
    out.extend(["## 已裁定", review.P3_DECISION_STATUS,
                table(["项", "卡 ID", "问题", "原图／官方规则", "Underworld 正文／FAQ／语义", "UnderWorldPro 文本／口径", "选项", "定法"],
                      [(f'<a id="sage-{n}"></a>S{n:02}', *row) for n, row in enumerate(questions, 1)])])
    return "\n\n".join(out) + "\n"


def hunter_rulings(meta, records, batches):
    groups = batches[12:17]
    questions = rows(hunter.QUESTIONS)
    out = ["# 猎魔人首轮裁定",
           f"第 13–17 批共 {sum(len(batch) for _, batch in groups)} 张，含同批中立牌、地区、遭遇、秘社、指示物和转变面。"
           "每批首表给原图、差异数及建议，次表给我方规格、两库卡文、FAQ、双人计划和可用专属脚本。"
           "以本印次原图和官方 FAQ 为先，其次是 Underworld FAQ，再参考 UnderWorldPro。",
           credited(meta),
           "[我方逐卡规格](../factions/card-specifications.json) · [官方勘误及释疑 V1.1，旧卡号按牌名对照](../../resource/ymsj-fun.github.io/public/docs/隐秘世界勘误及释疑.pdf)"
           " · [基本规则手册](../../resource/ymsj-fun.github.io/public/docs/隐秘世界规则手册.pdf) · [玩家指南](../../resource/ymsj-fun.github.io/public/docs/隐秘世界玩家指南.pdf)"
           " · [《序曲》遭遇、利用与恐怖](../../resource/ymsj-fun.github.io/public/docs/序曲说明书.jpg) · [《星光俱乐部》附属上的势力](../../resource/ymsj-fun.github.io/public/docs/星光俱乐部说明书.jpg)"
           " · [《霸权》四席用词及奖励，印刷第21页](../../resource/ymsj-fun.github.io/public/docs/霸权说明书.pdf#page=22)",
           "TEST027、DQXQZY02、DQXQZY03 在两库都缺。Pro 还缺 MSJZ01、MSJZ02、MSLC02、ZHMSJZ02；"
           "DQBQ10 有地区资源及门槛、分数，赢取正文为空。数字统计按一张卡的独立规则分歧计，"
           "同一误读跨来源只计一次。缺卡、空栏、同义转写、动态数值占位、纯四席待选口径不计。",
           "## 逐批差异数", faction_counts(groups, 13, hunter.CARDS),
           "## 直接沿用的裁定",
           table(["适用卡", "已定读法", "依据"], [
               ("LC26、WM086、JC017、JC021、JZ19、JZ21、XQ11", "先声明目标再付费用；响应后任一已声明目标失效，整效取消。要求实际横置才继续时，横置必须成功。", "[JC062 通用裁定](rulings-梦境行者.md#通用裁定) · [裁定7](dreamwalker-02-04.md#ruling-7) · [裁定14](rulings-帷幕守望.md#ruling-14)"),
               ("BQ110、BQ111、BQ025、CQ38、JZ11、XG07", "入手方按印刷的你或拥有者；原宿主及待处理附属依现有离场规则；明写「改为」的入墓去向适用替代定法。", "[取回及入墓替代](rulings-梦境行者.md#已裁定) · [裁定4](dreamwalker-02-04.md#ruling-4) · [裁定16](rulings-帷幕守望.md#ruling-16)"),
               ("BQ108、JC113、JC134、ZHMSJZ02；DQBQ10", "每位玩家牺牲按存活席从0逐席完成；华盛顿印有起点，改从赢取席起逐席放置。JC128 只询问被指定的一席，沿无角色的官方例外。", "[JC046／WM036、JC128](rulings-梦境行者.md#通用裁定) · [每位玩家及赢取席](2v2-terms.md)"),
               ("JC025、JC026、JZ14、JZ20、MSJZ02、LC02", "组织徽记、框色、子类分别判读。查找放置、免费打出、免付现身各按牌文；可变额外费用沿用已定X的处理。", "[徽记及免费现身](rulings-梦境行者.md#已裁定) · [裁定2](dreamwalker-02-04.md#ruling-2) · [徽记与洛特尼科夫官方释疑](../../organized_content/rules/隐秘世界勘误及释疑.md)"),
               ("XG46、XG48、JZ13、JZ76、WM012、WM014、WM019、JZ69", "行动限次归席；展示牌加值归本人；逐敌及合计按措辞。势力归队、角色归席，遏制向一席执行。", "[四席用词及已裁定事项](2v2-terms.md#已裁定) · [裁定20](rulings-帷幕守望.md#ruling-20) · [裁定22](rulings-帷幕守望.md#ruling-22)"),
               ("MSJZ02、ZHMSJZ02、TK006、DQXQZY02、DQXQZY03、MSLC02", "转变保留实体并改读当前面；生成物沿本局指示物规则。战役支线、危机方与支援牌库沿既定专用身份处理。", "[转变及生成物](../rules/project-rulings.md) · [战役角色归属](2v2-terms.md#已裁定)")]),
           "第 02–08 批的 25 项已定裁定保留原编号，本表只列本轮用到的定法。"
           " [第 02–04 批已定原文](dreamwalker-02-04.md#已裁定) · [第 05–08 批已定原文](rulings-帷幕守望.md#已裁定)"]
    out.extend(faction_tables(meta, records, groups, 13, hunter.CARDS, hunter.ENGINE))
    out.extend(["## 已裁定", review.P3_DECISION_STATUS,
                table(["项", "卡 ID", "问题", "原图／官方规则", "我方规格", "Underworld 正文／FAQ／语义", "UnderWorldPro 文本／口径", "选项", "定法"],
                      [(f'<a id="hunter-{n}"></a>H{n:02}', *row) for n, row in enumerate(questions, 1)])])
    return "\n\n".join(out) + "\n"


# 阵营、裁定锚点、首末批次、逐源审读。
FIRST_ROUNDS = (("王座会", "throne", 18, 19, throne), ("鸣钟教派", "bell", 19, 21, bell))


def first_round(meta, records, batches, name, anchor, first, last, data):
    faction = {r["id"]: (r["firstUse"] or r)["faction"] for r in records}
    groups = [(name, [k for k in order if faction[k] == name]) for _, order in batches[first - 1:last]]
    count = sum(len(order) for _, order in groups)
    questions = rows(data.QUESTIONS)
    out = [f"# {name}首轮裁定", f"{data.SCOPE}逐卡核对 {count} 张，文末 {len(questions)} 项建议待用户拍板。",
           "首表链接本印次原图，差异按独立规则影响逐卡计数。次表保留我方规格、两库正文与本卡 FAQ，列明双人执行和可用的专属脚本。"
           "缺卡、空栏、同义转写和未决的纯四席选择不计入实质差异。原图和官方 FAQ 优先，其次为 Underworld FAQ，再参考 UnderWorldPro。",
           credited(meta),
           "[我方规格](../factions/card-specifications.json) · [恢复原图](../factions/recovered-originals/) · [官方勘误及释疑 V1.1，按牌名对照](../../resource/ymsj-fun.github.io/public/docs/隐秘世界勘误及释疑.pdf)"
           " · [基本手册](../../resource/ymsj-fun.github.io/public/docs/隐秘世界规则手册.pdf) · [《霸权》四席用词](../../resource/ymsj-fun.github.io/public/docs/霸权说明书.pdf#page=22) · [四席词表](2v2-terms.md)",
           "## 逐批差异数", faction_counts(groups, first, data.CARDS),
           "## 直接沿用的裁定", table(["适用卡", "已定读法", "依据"], data.PRIOR)]
    out.extend(faction_tables(meta, records, groups, first, data.CARDS, data.ENGINE))
    prefix = "T" if data is throne else "M"
    out.extend(["## 需要用户拍板",
                table(["项", "卡 ID", "问题", "原图／官方规则", "我方规格与既有处理", "Underworld 正文／FAQ／语义",
                       "UnderWorldPro 文本／口径", "选项", "建议"],
                      [(f'<a id="{anchor}-{n}"></a>{prefix}{n:02}', *row) for n, row in enumerate(questions, 1)])])
    return "\n\n".join(out) + "\n"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("references", type=Path, help="含 Underworld 和 UnderWorldPro 的本地目录")
    parser.add_argument("--batch", type=int, choices=range(1, 18), help="只重写指定批次的逐卡缺口表")
    args = parser.parse_args()
    meta, records, _ = make_inventory(args.references.expanduser().resolve())
    batches = schedule(records)
    DOCS.mkdir(exist_ok=True)
    if args.batch:
        n = args.batch
        (DOCS / f"batch-{n:02}.md").write_text(batch_document(n, meta, records, batches[n - 1][1]))
        return
    outputs = {
        "inventory.json": json.dumps({"metadata": meta, "cards": records}, ensure_ascii=False, indent=2) + "\n",
        "README.md": readme(meta, records, batches), "2v2-terms.md": glossary(records),
    }
    for entry in FIRST_ROUNDS:
        outputs[f"rulings-{entry[0]}.md"] = first_round(meta, records, batches, *entry)
    write_hunter(meta, records, batches, DOCS)
    for filename, content in outputs.items():
        (DOCS / filename).write_text(content)
    print(f"{len(records)} 张卡，{len(batches)} 批。")


if __name__ == "__main__":
    main()
