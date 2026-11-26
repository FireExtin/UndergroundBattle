//! Printed programs. Entity instances, controllers and original regions belong
//! to the existing resolution frame. Only reusable rule parameters live here.
use crate::rules::{EntityKind, Relation, Timing, Zone};
use serde::Deserialize;
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::OnceLock,
};

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CardPlan {
    pub id: String,
    #[serde(default)]
    pub vanilla: bool,
    #[serde(default)]
    pub traits: Vec<Keyword>,
    #[serde(default)]
    pub capture_region: bool,
    pub character_input_error: Option<String>,
    #[serde(default)]
    pub abilities: Vec<AbilityPlan>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub enum Keyword {
    Public,
    Retreat,
    Renown,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AbilityPlan {
    pub key: String,
    pub label: String,
    pub activation: Activation,
    pub timing: Timing,
    pub condition: Option<PlanCondition>,
    #[serde(default)]
    pub costs: Vec<PlanCost>,
    #[serde(default)]
    pub targets: Vec<PlanTarget>,
    pub input: Option<InputShape>,
    pub ops: Vec<PlanOp>,
}
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub enum Activation {
    Play,
    Activate,
    Enter,
    Reveal,
}
#[derive(Debug, Deserialize)]
#[serde(tag = "op", rename_all = "camelCase", deny_unknown_fields)]
pub enum InputShape {
    NoDeclaredTarget { error: String },
    SingleTarget { error: String },
}
#[derive(Debug, Deserialize)]
#[serde(tag = "op", rename_all = "camelCase", deny_unknown_fields)]
pub enum PlanCost {
    Assets { count: u32 },
    ExhaustSource {},
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PlanTarget {
    pub zone: Zone,
    pub kind: EntityKind,
    pub relation: Relation,
    pub filter: Option<PlanFilter>,
    pub wire: Option<String>,
}
#[derive(Debug, Deserialize)]
#[serde(tag = "op", rename_all = "camelCase", deny_unknown_fields)]
pub enum PlanFilter {
    All { items: Vec<PlanFilter> },
    Any { items: Vec<PlanFilter> },
    Not { item: Box<PlanFilter> },
    Kind { value: PrintedKind },
    Subtype { value: String },
    Name { value: String },
    Id { value: String },
    Domain { value: Domain },
    CostAtMost { value: u32 },
    Hidden {},
    ActorAsset {},
}
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub enum PrintedKind {
    Character,
    Spell,
}
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub enum Domain {
    Death,
}
#[derive(Debug, Deserialize)]
#[serde(tag = "op", rename_all = "camelCase", deny_unknown_fields)]
pub enum PlanCondition {
    ResourcesAtLeast { count: u32 },
    SourceReady {},
    RegionHasInfluence { region: Region, minimum: u32 },
    EnemyHandAtMost { count: usize },
    SourceAlive {},
}
#[derive(Debug, Deserialize)]
#[serde(tag = "op", rename_all = "camelCase", deny_unknown_fields)]
pub enum PlanQuantity {
    Const { value: u32 },
    RegionInfluence { region: Region },
}
#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub enum Region {
    Original,
    CurrentSource,
    Chosen,
}
#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(tag = "op", rename_all = "camelCase", deny_unknown_fields)]
pub enum Entity {
    Source {},
    Target { slot: usize },
}

#[derive(Debug, Deserialize)]
#[serde(
    tag = "op",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum PlanOp {
    ChooseRegion {
        choice_meta: ChoiceMeta,
    },
    Apply {
        wire: Option<String>,
        effects: Vec<Effect>,
    },
    Search {
        wire: Option<String>,
        spec: SearchSpec,
    },
}
#[derive(Debug, Deserialize)]
#[serde(tag = "op", rename_all = "camelCase", deny_unknown_fields)]
pub enum Effect {
    If {
        condition: PlanCondition,
        then: Vec<Effect>,
    },
    DestroyMatching {
        filter: PlanFilter,
        region: Option<Region>,
    },
    PlaceInfluence {
        region: Region,
        amount: PlanQuantity,
    },
    Move {
        entity: Entity,
        to: MoveDestination,
        journal: String,
    },
}
#[derive(Debug, Deserialize)]
#[serde(tag = "op", rename_all = "camelCase", deny_unknown_fields)]
pub enum MoveDestination {
    OwnerHand {},
    ActorAsset { exhausted: bool },
}
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChoiceMeta {
    pub kind: String,
    pub title: String,
}
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SearchSpec {
    pub filter: PlanFilter,
    pub min: usize,
    pub max: usize,
    #[serde(default)]
    pub fixed_max: bool,
    pub destination: SearchDestination,
    pub choice_meta: ChoiceMeta,
    pub choice_wire: Option<String>,
    pub selection_error: String,
    pub stale_error: Option<String>,
}
#[derive(Debug, Deserialize)]
#[serde(
    tag = "op",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum SearchDestination {
    OwnerGrave {},
    OriginalRegion {
        hidden: bool,
        reveal: bool,
        missing: MissingRegion,
    },
    Sealed {
        host: Entity,
        missing: MissingHost,
    },
}
#[derive(Debug, Deserialize)]
#[serde(tag = "op", rename_all = "camelCase", deny_unknown_fields)]
pub enum MissingRegion {
    KeepInDeck {},
    SkipAndShuffle { journal: String },
}
#[derive(Debug, Deserialize)]
#[serde(tag = "op", rename_all = "camelCase", deny_unknown_fields)]
pub enum MissingHost {
    Cancel {},
    SkipAndShuffle { journal: String },
}

impl Entity {
    fn fits(self, slots: usize) -> bool {
        match self {
            Self::Source {} => true,
            Self::Target { slot } => slot < slots,
        }
    }
}
impl Effect {
    fn fits(&self, slots: usize) -> bool {
        match self {
            Self::Move { entity, .. } => entity.fits(slots),
            Self::If { then, .. } => then.iter().all(|effect| effect.fits(slots)),
            Self::DestroyMatching { .. } | Self::PlaceInfluence { .. } => true,
        }
    }
}

fn load(
    shards: &[&str],
    printed: &BTreeSet<&str>,
    handwritten: &BTreeSet<&str>,
) -> Result<BTreeMap<String, CardPlan>, String> {
    let mut plans = BTreeMap::new();
    for shard in shards {
        let list: Vec<CardPlan> = serde_json::from_str(shard).map_err(|e| e.to_string())?;
        for plan in list {
            let id = plan.id.as_str();
            if !printed.contains(id) {
                return Err(format!("unknown printed card {id}"));
            }
            if handwritten.contains(id) || plans.contains_key(id) {
                return Err(format!("duplicate rule provider for {id}"));
            }
            if plan.vanilla != (plan.abilities.is_empty() && plan.traits.is_empty()) {
                return Err(format!(
                    "{id}: empty rules require an explicit vanilla marker"
                ));
            }
            let mut keys = BTreeSet::new();
            for a in &plan.abilities {
                if !keys.insert(&a.key) || a.ops.is_empty() {
                    return Err(format!("{id}: duplicate or empty ability {}", a.key));
                }
                for op in &a.ops {
                    let slots = a.targets.len();
                    let fits = match op {
                        PlanOp::Apply { effects, .. } => {
                            !effects.is_empty() && effects.iter().all(|e| e.fits(slots))
                        }
                        PlanOp::Search { spec, .. } => {
                            spec.min <= spec.max
                                && match spec.destination {
                                    SearchDestination::Sealed { host, .. } => host.fits(slots),
                                    SearchDestination::OwnerGrave {}
                                    | SearchDestination::OriginalRegion { .. } => true,
                                }
                        }
                        PlanOp::ChooseRegion { .. } => true,
                    };
                    if !fits {
                        return Err(format!(
                            "{id}/{}: invalid slot, effect or quantity bounds",
                            a.key
                        ));
                    }
                }
            }
            plans.insert(plan.id.clone(), plan);
        }
    }
    Ok(plans)
}

// catalog() itself asks for rule summaries. Read the shared printed JSON before
// projecting those summaries so registry initialization cannot recurse.
static PLANS: OnceLock<BTreeMap<String, CardPlan>> = OnceLock::new();

pub(crate) fn plans() -> &'static BTreeMap<String, CardPlan> {
    // from_persisted may deserialize a program before the first catalog() call.
    crate::rules::definitions();
    PLANS.get().unwrap()
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlanRef {
    pub card: String,
    pub ability: usize,
    pub slot: usize,
}

impl PlanRef {
    pub(crate) fn ability(&self) -> &'static AbilityPlan {
        &plans()[&self.card].abilities[self.ability]
    }
    pub(crate) fn op(&self) -> &'static PlanOp {
        &self.ability().ops[self.slot]
    }
    pub(crate) fn search(&self) -> &'static SearchSpec {
        match self.op() {
            PlanOp::Search { spec, .. } => spec,
            _ => unreachable!(),
        }
    }
    pub(crate) fn filter(&self) -> &'static PlanFilter {
        self.ability().targets[self.slot].filter.as_ref().unwrap()
    }
}

pub(crate) fn register_plans(handwritten: &BTreeSet<&str>) -> &'static BTreeMap<String, CardPlan> {
    PLANS.get_or_init(|| {
        let printed = crate::catalog::printed_json()["cards"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v["id"].as_str().unwrap())
            .collect();
        load(
            include!(concat!(env!("OUT_DIR"), "/effect_shards.rs")),
            &printed,
            handwritten,
        )
        .expect("effect plans")
    })
}

#[cfg(test)]
#[path = "effect_plan_tests.rs"]
mod tests;
