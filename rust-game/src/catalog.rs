use crate::model::Icons;
use serde::{Deserialize, Serialize};
use std::sync::OnceLock;

pub const RULES_VERSION: &str = "hegemony-pdf-v1";
pub const POOL_VERSION: &str = "limited-v2.120-sage";
#[cfg(not(feature = "society-fixtures"))]
pub const ENGINE_VERSION: &str = "rust-v0.2.129-sage";
#[cfg(feature = "society-fixtures")]
pub const ENGINE_VERSION: &str = "rust-v0.2.129-sage-fixture";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all="lowercase")]
pub enum CostAppearance { Dash, Absent }

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CardDefinition {
    pub id: String,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subtitle: Option<String>,
    pub kind: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub additional_kinds: Vec<String>,
    #[serde(default)]
    pub r#type: String,
    #[serde(default)]
    pub cost: u32,
    #[serde(default, skip_serializing_if="Option::is_none")]
    pub cost_appearance: Option<CostAppearance>,
    #[serde(default)]
    pub loyalty: Vec<String>,
    #[serde(default)]
    pub color: String,
    #[serde(default)]
    pub magic: String,
    #[serde(default)]
    pub society: String,
    #[serde(default)]
    pub subtypes: Vec<String>,
    #[serde(skip_deserializing)]
    pub magic_icon: crate::rules::MagicIcon,
    #[serde(skip_deserializing)]
    pub rule_traits: crate::rules::Traits,
    #[serde(skip_deserializing)]
    pub abilities: Vec<AbilitySummary>,
    pub text: String,
    #[serde(default)]
    pub permanent_icons: Icons,
    #[serde(default)]
    pub temporary_icons: Icons,
    #[serde(default)]
    pub defense: Option<u32>,
    #[serde(default)]
    pub threshold: Option<u32>,
    #[serde(default)]
    pub points: Option<u32>,
    #[serde(default)]
    pub keywords: Vec<String>,
    #[serde(default)]
    pub unique: bool,
    #[serde(default = "yes")]
    pub supported: bool,
    #[serde(skip_deserializing)]
    pub deck_copy_limit: Option<usize>,
}
impl Default for crate::rules::MagicIcon {
    fn default() -> Self {
        Self::None
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AbilitySummary {
    pub key: String,
    pub label: String,
    pub timing: String,
    pub costs: Vec<crate::rules::Cost>,
    pub triggered: bool,
}
fn yes() -> bool {
    true
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeckEntry {
    pub card_id: String,
    pub count: usize,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeckDefinition {
    pub id: String,
    pub name: String,
    pub description: String,
    pub card_count: usize,
    pub cards: Vec<DeckEntry>,
}
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Catalog {
    pub rules_version: String,
    pub card_pool_version: String,
    pub engine_version: String,
    pub decks: Vec<DeckDefinition>,
    pub cards: Vec<CardDefinition>,
    pub societies: Vec<crate::society::SocietyDefinition>,
    pub deck_build_rules: crate::deck::DeckBuildRules,
    #[serde(skip_serializing)]
    pub world: Vec<DeckEntry>,
}

pub(crate) fn printed_json() -> &'static serde_json::Value {
    static PRINTED: OnceLock<serde_json::Value> = OnceLock::new();
    PRINTED.get_or_init(|| serde_json::from_str(include_str!("../data/cards.json")).unwrap())
}

pub fn catalog() -> &'static Catalog {
    static VALUE: OnceLock<Catalog> = OnceLock::new();
    VALUE.get_or_init(|| {
        let raw = printed_json();
        let list = raw
            .as_array()
            .or_else(|| raw.get("cards").and_then(|x| x.as_array()))
            .unwrap();
        let cards: Vec<CardDefinition> = list
            .iter()
            .map(|v| {
                let mut definition: CardDefinition =
                    serde_json::from_value(v.clone()).unwrap();
                definition.permanent_icons =
                    serde_json::from_value(v["icons"]["permanent"].clone())
                        .unwrap();
                definition.temporary_icons =
                    serde_json::from_value(v["icons"]["temporary"].clone())
                        .unwrap();
                definition.r#type = v["subtypes"]
                    .as_array()
                    .map(|a| {
                        a.iter()
                            .filter_map(|x| x.as_str())
                            .collect::<Vec<_>>()
                            .join("/")
                    })
                    .unwrap_or_default();
                // Preserve old definitions; expose only individually reviewed subtitles.
                if !["LC04", "CQ13", "BQ095", "WM026", "ZHWM026", "BQ044", "BQ045", "BQ052", "BQ046", "BQ086", "CQ09", "CQ10", "BQ034", "CQ15", "BQ057", "CQ18", "CQ19", "BQ092", "BQ093", "CQ24", "XG13", "LC16", "BQ082", "BQ031", "BQ036", "XG18", "XG16", "XQ15", "WM058", "WM060", "CQ07", "BQ037", "WM041", "BQ087", "XQ22", "WM035", "JC051", "JC055", "JZ34", "BQ085", "CQ26", "XG27", "XQ39", "JZ27", "JC096", "JC114", "XQ38", "LC06", "LC30", "JZ02", "WM059", "JC094", "WM023", "JC052", "JC037", "JC095", "JC066", "WM034", "BQ091", "JC068", "BQ094", "JZ52", "WM066", "JC108", "JC109", "JC110", "CQ32", "DQBQ03", "JC039", "JZ28", "BQ059", "CQ17", "CQ30", "XQ51", "DQWM005", "DQBQ06", "DQBQ04", "CQ33", "JZ65", "ZHJZ65", "LC17", "JZ66", "XG31", "DQWM004", "WM080", "WM068", "WM070", "WM071", "XG30", "CQ34", "JC122", "JC123", "BQ003", "BQ007", "BQ008", "BQ015", "DQBQ02", "DQBQ08", "DQBQ09", "JC011", "JC012", "JZ01", "JC010", "DQBQ01", "JC013", "CQ39", "CQ01", "CQ02", "DQCQ02", "LC18", "CQ36", "WM094", "WM006", "MSCQ01", "MSJC10", "MSLC01", "XQ05", "BQ106", "CQ37", "XQ06", "WM010", "XG02", "BQ075", "JC081", "JC079", "JC124", "CQ20", "BQ072", "CQ22", "CQ21", "BQ076", "CQ23", "LC14", "LC15", "JZ71", "WM048", "XG37", "XQ31", "XG38", "XG22", "DQXQ01", "WM050", "WM055", "ZHWM048"]
                    .contains(&definition.id.as_str())
                {
                    definition.subtitle = None;
                }
                definition.magic_icon = match definition.magic.as_str() {
                    "" => crate::rules::MagicIcon::None,
                    "鲜血" | "血" => crate::rules::MagicIcon::Blood,
                    "心灵" => crate::rules::MagicIcon::Mind,
                    "死亡" => crate::rules::MagicIcon::Death,
                    other => crate::rules::MagicIcon::Other(other.into()),
                };
                let rules = crate::rules::definition(&definition.id);
                definition.rule_traits = rules.traits.clone();
                definition.deck_copy_limit = crate::deck::copy_limit(&definition);
                definition.abilities = rules
                    .abilities
                    .iter()
                    .map(|a| AbilitySummary {
                        key: a.key.clone(),
                        label: a.label.clone(),
                        timing: match a.timing {
                            crate::rules::Timing::Standard => "standard",
                            crate::rules::Timing::Fast => "fast",
                            crate::rules::Timing::ActionFast => "actionFast",
                        }
                        .into(),
                        costs: a.costs.clone(),
                        triggered: a.event.is_some(),
                    })
                    .collect();
                definition
            })
            .collect();
        let decks =
            serde_json::from_value(raw["decks"].clone()).unwrap();
        let world: Vec<DeckEntry> =
            serde_json::from_value(raw["world"].clone()).unwrap();
        validate_base_world(&world, &cards).unwrap();
        Catalog {
            rules_version: RULES_VERSION.into(),
            card_pool_version: POOL_VERSION.into(),
            engine_version: ENGINE_VERSION.into(),
            decks,
            cards,
            societies: crate::society::definitions(),
            deck_build_rules: crate::deck::build_rules(),
            world,
        }
    })
}
pub(crate) fn validate_base_world(
    world: &[DeckEntry],
    cards: &[CardDefinition],
) -> Result<(), String> {
    let expected = (107..=116)
        .map(|n| format!("DQJC{n}"))
        .collect::<std::collections::BTreeSet<_>>();
    let mut ids = std::collections::BTreeSet::new();
    let mut names = std::collections::BTreeSet::new();
    for entry in world {
        let definition = cards
            .iter()
            .find(|c| c.id == entry.card_id)
            .ok_or("世界牌未注册")?;
        if entry.count != 1
            || definition.kind != "region"
            || !definition.supported
            || !ids.insert(entry.card_id.clone())
            || !names.insert(definition.name.clone())
        {
            return Err("基础世界必须使用十种原地区各一张，不能重复填充".into());
        }
    }
    if ids != expected {
        return Err("基础世界缺少或替换了原地区".into());
    }
    Ok(())
}
pub fn card(id: &str) -> &'static CardDefinition {
    if id==crate::jc028::FORM {return crate::jc028::form_card();}
    catalog()
        .cards
        .iter()
        .find(|d| d.id == id)
        .or_else(|| {
            catalog()
                .societies
                .iter()
                .find(|d| d.card.id == id)
                .map(|d| &d.card)
        })
        .unwrap_or_else(|| panic!("unsupported card {id}"))
}
pub fn deck(id: &str) -> Option<&'static DeckDefinition> {
    catalog().decks.iter().find(|d| d.id == id)
}

/// The reviewed dual print retains both types in every physical zone.
pub fn has_kind(d: &CardDefinition, kind: &str) -> bool {
    d.kind == kind || d.additional_kinds.iter().any(|k| k == kind)
}

/// Snapshot validation admits only this fixed implemented pool. Deck and preset
/// admission deliberately continue to use supported alone during batch work.
pub(crate) fn runtime_implemented(d: &CardDefinition) -> bool {
    if matches!(d.id.as_str(), "BQ058"|"LC04"|"CQ12"|"CQ14"|"CQ13"|"MSJZ03"|"JZ42"|"TK009"|"BQ047"|"MSWM03"|"WM063"|"BQ095"|"WM026"|"ZHWM026"|"BQ044"|"WM031"|"WM036"|"WM027"|"XQ13"|"JC053"|"JC028"|"JC097"|"JZ53"|"CQ27" | "BQ088" | "TK001" | "XG19" | "TK003" | "CQ11" | "TK008" | "BQ062" | "BQ060" | "BQ067" | "BQ065" | "MSJZ04" | "BQ049" | "BQ061" | "BQ045" | "BQ052" | "TK010" | "BQ063" | "BQ050" | "BQ051" | "TEST034" | "MSCQ02" | "MSWM02" | "MSWM01" | "MSJC12" | "MSBQ02" | crate::bq056::ID | crate::bq048::ID | crate::bq055::ID | crate::bq046::ID | crate::xq35::ID | crate::bq084::ID | crate::cq10::ID | crate::cq09::ID | crate::bq086::ID) { return true; }
    if crate::next20_black_wraiths::CARDS.contains(&d.id.as_str()) { return true; }
    if crate::next20_blue_vampires::CARDS.contains(&d.id.as_str()) { return true; }
    if d.id=="XQ19" { return true; }
    if d.id=="CQ28" { return true; }
    if d.id=="CQ15" { return true; }
    if crate::import20_tax_ban::CARDS.contains(&d.id.as_str()) { return true; }
    if crate::import20_industry::CARDS.contains(&d.id.as_str()) { return true; }
    if d.id == crate::import20_carmen::ID || d.id == crate::import20_tattoo::ID || d.id == crate::import20_cultist::ID || crate::import20_broker::CARDS.contains(&d.id.as_str()) || crate::import20_vampires::CARDS.contains(&d.id.as_str()) || crate::import20_contest::CARDS.contains(&d.id.as_str()) || crate::import20_observers::CARDS.contains(&d.id.as_str()) { return true; }
    d.supported || crate::effect_plan::plans().contains_key(&d.id) || matches!(d.id.as_str(), "MSJC13" | "WM043" | "WM044") || crate::batch4_vampires::CARDS.contains(&d.id.as_str()) || crate::batch3::IMPLEMENTING.contains(&d.id.as_str()) || crate::batch4::IMPLEMENTING.contains(&d.id.as_str()) || crate::pack_a_contest::CARDS.contains(&d.id.as_str())
}
