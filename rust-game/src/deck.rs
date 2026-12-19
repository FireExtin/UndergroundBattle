//! Printed-name construction rules and immutable per-room deck specifications.
use crate::catalog::{self, CardDefinition, DeckEntry};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const MINIMUM_CARDS: usize = 50;
pub const SERVICE_CARD_CAPACITY: usize = 2048;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeckDraft {
    pub id: String,
    pub name: String,
    pub description: String,
    pub society_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub core_card_id: Option<String>,
    pub cards: Vec<DeckEntry>,
    pub rules_version: String,
    pub card_pool_version: String,
    pub engine_version: String,
    pub updated_at: String,
}
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DeckBuildRules {
    pub minimum_cards: usize,
    pub usual_name_copy_limit: usize,
    pub unique_name_copy_limit: usize,
    pub copy_limit_by_printed_name: bool,
    pub faction_limit: Option<usize>,
    pub society_supported: bool,
    pub service_card_capacity: usize,
    pub capacity_is_service_limit: bool,
}
pub fn build_rules() -> DeckBuildRules {
    DeckBuildRules {
        minimum_cards: MINIMUM_CARDS,
        usual_name_copy_limit: 3,
        unique_name_copy_limit: 1,
        copy_limit_by_printed_name: true,
        faction_limit: None,
        // Do not call catalog() here: it constructs these rules itself.
        society_supported: !crate::society::definitions().is_empty(),
        service_card_capacity: SERVICE_CARD_CAPACITY,
        capacity_is_service_limit: true,
    }
}
pub fn copy_limit(card: &CardDefinition) -> Option<usize> {
    if card.keywords.iter().any(|keyword| keyword == "唯一") {
        Some(1)
    } else if card.rule_traits.unlimited_copies {
        None
    } else {
        Some(3)
    }
}
pub(crate) fn copy_limit_for_society(card: &CardDefinition, society_id: Option<&str>) -> Option<usize> {
    if society_id.is_some() && society_id == card.unlimited_copies_with.as_deref() { None } else { card.deck_copy_limit }
}

pub fn is_player_card(card: &CardDefinition) -> bool {
    card.supported && !card.id.starts_with("TK") && !card.id.starts_with("ZH")
        && (matches!(card.kind.as_str(), "character" | "spell" | "attachment") || catalog::has_kind(card, "task"))
}
pub fn validate(mut draft: DeckDraft) -> Result<DeckDraft, String> {
    let catalog = catalog::catalog();
    let cards = &catalog.cards;
    let societies = &catalog.societies;
    if draft.rules_version != catalog::RULES_VERSION
        || draft.card_pool_version != catalog::POOL_VERSION
        || draft.engine_version != catalog::ENGINE_VERSION
    {
        return Err("卡组规则、卡池或引擎版本不匹配，请按当前目录重新组牌".into());
    }
    let society = draft
        .society_id
        .as_deref()
        .map(|id|societies.iter().find(|s|s.card.id==id).ok_or_else(||format!("未知秘社：{id}")))
        .transpose()?;
    if society.is_some_and(|s| !s.card.supported) { return Err("该秘社尚未开放构筑".into()); }
    if draft.society_id.as_deref()==Some("MSBQ02") {
        let id=draft.core_card_id.as_deref().ok_or("修格斯构筑须另选一张核心（当前支持50+1路径）")?;
        let core=cards.iter().find(|c|c.id==id&&crate::core_zone::eligible_core(c)).ok_or("核心必须是已开放的修格斯副名角色")?;
        if draft.cards.iter().any(|e|cards.iter().any(|c|c.id==e.card_id&&c.name==core.name)){return Err("当前50+1路径的核心独立设置，不得同时加入普通牌堆；49+1尚未支持，未裁定非法".into());}
    } else if draft.core_card_id.is_some(){return Err("该秘社不能指定修格斯核心".into());}
    draft.id = draft.id.trim().into();
    draft.name = draft.name.trim().into();
    if draft.id.is_empty()
        || draft.id.chars().count() > 100
        || draft.name.is_empty()
        || draft.name.chars().count() > 80
        || draft.description.chars().count() > 1000
        || draft.updated_at.chars().count() > 100
    {
        return Err("卡组id/名称不能为空且须符合服务文本长度限制".into());
    }
    if draft.cards.len() > SERVICE_CARD_CAPACITY {
        return Err("卡组条目超过服务容量2048；这不是原作规则的最大牌数".into());
    }
    let mut by_id = BTreeMap::<String, usize>::new();
    let mut by_name = BTreeMap::<String, (usize, Option<usize>)>::new();
    let mut total = 0usize;
    for entry in &draft.cards {
        if entry.count == 0 {
            return Err("每个卡组条目的数量必须大于0".into());
        }
        let card = cards
            .iter()
            .find(|card| card.id == entry.card_id)
            .ok_or_else(|| format!("未知或未开放卡牌：{}", entry.card_id))?;
        if !is_player_card(card) {
            return Err(format!("{}不能加入当前玩家卡组", card.name));
        }
        if card.required_society.as_ref().is_some_and(|faction| !society.is_some_and(|s| s.card.society == *faction)) {
            return Err(format!("{}只能加入印刷派系的秘社", card.name));
        }
        total = total
            .checked_add(entry.count)
            .ok_or("卡组数量溢出，超出服务容量")?;
        let count = by_id.entry(card.id.clone()).or_default();
        *count = count.checked_add(entry.count).ok_or("同一卡牌数量溢出")?;
        let group = by_name
            .entry(card.name.clone())
            .or_insert((0, copy_limit_for_society(card, draft.society_id.as_deref())));
        group.0 = group.0.checked_add(entry.count).ok_or("同名卡牌数量溢出")?;
        group.1 = match (group.1, copy_limit_for_society(card, draft.society_id.as_deref())) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (None, _) | (_, None) => None,
        };
        // A printed Unique applies to the whole name even across card versions.
        if cards
            .iter()
            .any(|c| c.name == card.name && c.keywords.iter().any(|k| k == "唯一"))
        {
            group.1 = Some(1);
        }
    }
    if total > SERVICE_CARD_CAPACITY {
        return Err("卡组超过服务容量2048；这不是原作规则的最大牌数".into());
    }
    if total < MINIMUM_CARDS {
        return Err("卡组至少需要50张牌".into());
    }
    for (name, (count, limit)) in by_name {
        if limit.is_some_and(|limit| count > limit) {
            return Err(format!(
                "同名卡牌{name}合计{count}张，最多{}张",
                limit.unwrap()
            ));
        }
    }
    draft.cards = by_id
        .into_iter()
        .map(|(card_id, count)| DeckEntry { card_id, count })
        .collect();
    if let Some(society) = society {
        crate::society::validate_construction(society, &draft.cards, cards)?;
    }
    Ok(draft)
}
pub fn preset(id: &str) -> Result<DeckDraft, String> {
    let deck = catalog::deck(id).ok_or("未知预组")?;
    validate(DeckDraft {
        id: deck.id.clone(),
        name: deck.name.clone(),
        description: deck.description.clone(),
        society_id: None, core_card_id:None,
        cards: deck.cards.clone(),
        rules_version: catalog::RULES_VERSION.into(),
        card_pool_version: catalog::POOL_VERSION.into(),
        engine_version: catalog::ENGINE_VERSION.into(),
        updated_at: String::new(),
    })
}

// 构筑思路参考 UnderWorldPro 的黄白法术、绿黑速攻、纯蓝龙之欢宴、纯红隐修会 BOT 牌表。
pub(crate) fn emblem_decks() -> [catalog::DeckDefinition; 4] {
    let build = |id: &str, name: &str, description: &str, entries: &[(&str, usize)]| catalog::DeckDefinition {
        id: id.into(), name: name.into(), description: description.into(), card_count: 50,
        cards: entries.iter().map(|&(card_id, count)| DeckEntry { card_id: card_id.into(), count }).collect(),
    };
    [
        build("veil-sanctuary", "黄白·帷幕圣盾",
            "常春藤派学者找低费法术，光能盾保护调查者。帷幕守望徽记和巨石阵看护人横置对手，再用力场法师或青手费南迪尔解场。", &[
            ("JC001",3), ("JC002",3), ("JC003",3), ("JC004",3), ("JC007",3), ("JC072",3),
            ("XG22",3), ("LC11",3), ("JC078",3), ("BQ073",3), ("JC006",3), ("JC012",3),
            ("JC010",2), ("JC005",2), ("WM008",2), ("BQ010",2), ("JZ05",2), ("JC070",2), ("JC076",2),
        ]),
        build("hunters-return", "绿黑·不死猎团",
            "公路骑士抢空区，洛特尼科夫找镇魔枪。猎手论坛徽记调度猎手，方碑印记回收驱魔人，用火力压制维持手牌。", &[
            ("JC014",3), ("JC016",3), ("JC015",3), ("JC026",3), ("WM011",3), ("WM015",3),
            ("WM019",3), ("JC019",3), ("JC084",3), ("JC085",3), ("JC086",3), ("JC091",3),
            ("JC017",2), ("JC021",2), ("JC020",2), ("JC088",2), ("JC089",2), ("XQ39",2), ("JC025",2),
        ]),
        build("mist-court", "蓝紫·雾羽夜宴",
            "领地巡查使找鲜血，配合裁定官抓牌、雾羽千军弃牌。王座会徽记让新生血族再次潜伏，妖火补足袭击伤害。", &[
            ("JC028",3), ("JC029",3), ("BQ026",3), ("BQ030",3), ("BQ031",3), ("BQ034",3),
            ("XG10",3), ("BQ040",3), ("BQ039",3), ("JC039",3), ("JC102",3), ("JC104",3),
            ("JC036",2), ("BQ035",2), ("JC034",2), ("JC040",2), ("JC101",2), ("JC111",2), ("JC107",2),
        ]),
        build("clock-watch", "红灰·午夜戒严",
            "灾难使者消耗时间标志，审问嫌疑人清理暗藏者，两者都能遏制对手并为鸣钟教派徽记创造抓牌机会。钟楼怪客回收灾难。", &[
            ("JC042",3), ("JC043",3), ("JC044",3), ("JC045",3), ("JC055",3), ("JZ32",3),
            ("WM033",3), ("JC048",3), ("JC053",3), ("JC056",3), ("JC058",3), ("JC065",3),
            ("JC051",2), ("JC050",2), ("JC047",2), ("JC049",2), ("JC063",2), ("JC057",2), ("JC069",2),
        ]),
    ]
}
