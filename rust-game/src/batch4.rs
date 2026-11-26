//! Fourth batch is isolated from the frozen ABI94 twenty-card candidate.
//! Only reviewed pilots are executable here; deck construction stays disabled.
use crate::{catalog, engine::RuleResult, model::*, rules::*};
use serde::{Deserialize, Serialize};

pub(crate) const IMPLEMENTING: &[&str] = &["WM037", "LC16", "XQ20", "XQ21", "JZ51", "XG14", "XG15", "JZ39", "XG12", "WM060", "BQ041", "JZ38", "WM045", "WM046", "WM047", "XG17", "XG11", "WM029", "WM058", "BQ053", "XQ15", "JZ40", "JZ36", "XG16", "XG18", "XG21", "JZ56"];
const CHAOS: &[&str] = &["XG14", "XG15"];
const KEY: &str = "batch4-xg14-disaster";
const XG15_KEY: &str = "batch4-xg15-destroy-region";
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DisasterPlay {
    pub event_id: String,
    pub turn: u32,
    pub played: SourceSnapshot,
    pub ability_key: String,
}
use crate::rules::same;
pub(crate) fn definition(id: &str) -> Option<Definition> {
    if id == "WM043" { return Some(crate::wm043::definition()); }
    if id == "WM044" { return Some(crate::batch4_intelligence::definition()); }
    if let Some(d) = crate::batch4_vampires::definition(id) { return Some(d); }
    if let Some(d) = crate::pack_a_contest::definition(id) { return Some(d); }
    if id == "JZ56" { return Some(crate::batch4_night::definition()); }
    if id == "XQ20" { return Some(crate::batch4_soul_channel::definition()); }
    if id == "WM037" { return Some(crate::batch4_clock_spell::definition()); }
    if id == "LC16" { return Some(crate::batch4_jiangyue::definition()); }
    if id == "XQ21" { return Some(crate::batch4_markers::definition()); }
    if id == "JZ51" { return Some(crate::batch4_wendigo::definition()); }
    if id == "XG18" { return Some(crate::batch4_omega::definition()); }
    if id == "XG16" { return Some(crate::batch4_timekeeper::definition()); }
    if id == "JZ36" { return Some(crate::batch4_blood::definition()); }
    if id == "JZ40" { return Some(crate::batch4_skull::definition()); }
    if id == "XQ15" { return Some(crate::batch4_manor::definition()); }
    if id == "BQ053" { return Some(crate::batch4_warden::definition()); }
    if id == "WM058" { return Some(crate::batch4_chance::definition()); }
    if id == "WM029" { return Some(crate::batch4_politician::definition()); }
    if id == "XG11" { return Some(crate::batch4_spectral::definition()); }
    if id == "XG17" { return Some(crate::batch4_conference::definition()); }
    if let Some(d) = crate::batch4_plans::definition(id) { return Some(d); }
    if id == "JZ38" { return Some(crate::batch4_statue::definition()); }
    if id == "BQ041" { return Some(crate::batch4_feast::definition()); }
    if id == "WM060" { return Some(crate::batch4_dahlia::definition()); }
    if id == "XG12" { return Some(crate::batch4_shape::definition()); }
    if id == "JZ39" { return Some(crate::batch4_tattoo::definition()); }
    let mut d = match id {
        "XG14" => {
            let mut t = target(Zone::Region, EntityKind::Any, Relation::Any, Range::Anywhere);
            t.predicate = Some(TargetPredicate::Batch4DestroyedRegion);
            with_abilities(vec![ability(KEY, "打出灾难牌：目标已毁灭地区放置本方势力1", Timing::Fast,
                vec![], vec![t], vec![Op::XG14DisasterInfluence { observation: None }], Some(Event::DisasterPlayed))])
        },
        "XG15" => {
            let mut d = with_abilities(vec![ability(XG15_KEY, "现身：毁灭本地区", Timing::Fast,
                vec![], vec![], vec![Op::XG15DestroyOriginalRegion], Some(Event::Reveal))]);
            d.traits.cannot_be_equipped = true;
            d.modifiers.push(StaticModifier::XG15WaterDoubleIcons);
            d
        },
        _ => return None,
    };
    d.traits.chaos = true;
    Some(d)
}
fn owns(ops: &[Op]) -> bool {
    if crate::batch4_vampires::owns(ops) { return true; }
    ops.iter().any(|op| match op {
        Op::JZ56ChooseUndead | Op::LC16PrepareSearch { .. } | Op::XQ20MoveMarkers | Op::XQ21CopyMarker | Op::JZ51TopEightCorpses | Op::JZ51GraveEntry | Op::XG18RenownPlay { .. } | Op::XG16EntryTime | Op::XG16PrepareTime { .. } | Op::JZ36TimeAndDestroyTargetRegion | Op::JZ40TimeAndDestroyHost | Op::BQ053RemoveLossControl | Op::WM058Tax { .. } | Op::WM058RemoveEnemyInfluence | Op::WM029TurnAura | Op::XG11RevealRaid { .. } | Op::XG17AdvancePlan { .. } | Op::PlanPlayed { .. } | Op::PlanAdvance | Op::PlanComplete | Op::XG21RenownSearch | Op::XG14DisasterInfluence { .. } | Op::XG15DestroyOriginalRegion | Op::JZ39EnemySacrifice | Op::XG12Reattach
            | Op::WM060RevealInfluence | Op::WM060CriminalObservation { .. } | Op::WM060RepressTwo | Op::BQ041BloodDemand { .. } | Op::JZ38RepeatDeath { .. } => true,
        Op::ForEachLivingPlayer(body) | Op::ForEachLivingPlayerFromActor(body) => owns(body),
        Op::IfTargetExhausted { exhausted, ready, .. } => owns(std::slice::from_ref(exhausted)) || owns(std::slice::from_ref(ready)),
        _ => false,
    })
}
pub(crate) fn related(a: &AbilitySpec) -> bool {
    a.key.starts_with("batch4-") || matches!(a.event,Some(Event::BQ031Attachment|Event::BQ038Raid|Event::BQ038MysticStart|Event::DisasterPlayed|Event::WM060CriminalEntered|Event::BQ041BloodAttached|Event::JZ38HostDied))
        || owns(&a.ops) || a.modes.iter().any(|m| owns(&m.ops))
        || a.costs.iter().any(|c| matches!(c, Cost::JZ51SealThreeCorpses | Cost::JZ39SacrificeDemon | Cost::JZ36SacrificeBatch))
        || a.targets.iter().any(|t| matches!(t.predicate, Some(TargetPredicate::XQ20MarkerCarrier | TargetPredicate::XQ21MarkedCarrier | TargetPredicate::XG16CharacterOrAttachment | TargetPredicate::Batch4DestroyedRegion | TargetPredicate::JZ40CharacterOrAttachment | TargetPredicate::JZ36CharacterOrAttachment)))
}
fn canonical(id: &str, a: &AbilitySpec) -> Option<AbilitySpec> {
    if crate::batch4_vampires::CARDS.contains(&id) { return crate::batch4_vampires::canonical(id, a); }
    if id == "LC16" { return crate::batch4_jiangyue::canonical(a); }
    if id == "XG18" { return crate::batch4_omega::canonical(a); }
    if id == "XG16" { return crate::batch4_timekeeper::canonical(a); }
    if id == "JZ36" { return crate::batch4_blood::canonical(a); }
    if id == "WM058" { return crate::batch4_chance::canonical(a); }
    if id == "WM029" { return crate::batch4_politician::canonical(a); }
    if id == "XG11" { return crate::batch4_spectral::canonical(a); }
    if id == "XG17" { return crate::batch4_conference::canonical(a); }
    if crate::batch4_plans::CARDS.contains(&id) { return crate::batch4_plans::canonical(id, a); }
    if id == "JZ38" { return crate::batch4_statue::canonical(a); }
    if id == "BQ041" { return crate::batch4_feast::canonical(a); }
    if id == "WM060" { return crate::batch4_dahlia::canonical(a); }
    let mut expected = definition(id)?.abilities.into_iter().find(|p| p.key == a.key)?;
    if let ("XG14", [Op::XG14DisasterInfluence { observation }]) = (id, a.ops.as_slice()) {
        expected.ops = vec![Op::XG14DisasterInfluence { observation: observation.clone() }];
    }
    Some(expected)
}
pub(crate) fn validate_ability(id: &str, a: &AbilitySpec) -> RuleResult<()> {
    if related(a) && canonical(id, a).is_none_or(|expected| !same(a, &expected)) {
        return Err("第四批能力程序、来源或目标被改写".into());
    }
    Ok(())
}
pub(crate) fn validate_action(id: &str, a: &Action) -> RuleResult<()> {
    if id == crate::import20_carmen::ID { return crate::import20_carmen::validate_action(a); }
    if id == crate::import20_tattoo::ID { return crate::import20_tattoo::validate_action(a); }
    if id == crate::import20_cultist::ID { return crate::import20_cultist::validate_action(a); }
    if crate::import20_broker::CARDS.contains(&id) { return crate::import20_broker::validate_action(id, a); }
    if crate::import20_vampires::CARDS.contains(&id) { return crate::import20_vampires::validate_action(a); }
    crate::batch4_clock::validate_action(id,a)?;
    if id=="WM036" {return crate::wm036::validate_action(a);}
    if id=="WM037" {return crate::batch4_clock_spell::validate_action(a);}
    if crate::batch4_vampires::CARDS.contains(&id) { return crate::batch4_vampires::validate_action(id, a); }
    if crate::pack_a_contest::CARDS.contains(&id) { return crate::pack_a_contest::validate_action(id, a); }
    if id == "JZ56" { return crate::batch4_night::validate_action(a); }
    if id == "XQ20" { return crate::batch4_soul_channel::validate_action(a); }
    if id == "LC16" { return crate::batch4_jiangyue::validate_action(a); }
    if id == "XQ21" { return crate::batch4_markers::validate_action(a); }
    if id == "JZ51" { return crate::batch4_wendigo::validate_action(a); }
    if id == "XG18" { return crate::batch4_omega::validate_action(a); }
    if id == "XG16" { return crate::batch4_timekeeper::validate_action(a); }
    if id == "JZ36" { return crate::batch4_blood::validate_action(a); }
    if id == "JZ40" { return crate::batch4_skull::validate_action(a); }
    if id == "XQ15" { return crate::batch4_manor::validate_action(a); }
    if id == "BQ053" { return crate::batch4_warden::validate_action(a); }
    if id == "WM058" { return crate::batch4_chance::validate_action(a); }
    if id == "WM029" { return crate::batch4_politician::validate_action(a); }
    if id == "XG11" { return crate::batch4_spectral::validate_action(a); }
    if id == "XG17" { return crate::batch4_conference::validate_action(a); }
    if crate::batch4_plans::CARDS.contains(&id) { return crate::batch4_plans::validate_action(a); }
    if id == "JZ38" { return crate::batch4_statue::validate_action(a); }
    if id == "BQ041" { return crate::batch4_feast::validate_action(a); }
    if id == "WM060" { return crate::batch4_dahlia::validate_action(a); }
    if id == "XG12" { return crate::batch4_shape::validate_action(a); }
    if id == "JZ39" { return crate::batch4_tattoo::validate_action(a); }
    if id!="LC04" && !IMPLEMENTING.contains(&id) { return Ok(()); }
    let expected = match a.kind.as_str() {
        "deploy" | "reveal" => Action { card_id: a.card_id.clone(), ..Action::new(&a.kind) },
        "conceal" => Action { card_id: a.card_id.clone(), region: a.region, ..Action::new("conceal") },
        _ => return Err("本批混乱角色只有派遣、秘密派遣与现身操作".into()),
    };
    if *a != expected { return Err("混乱角色不能预选正面进场地区或附带其他载荷".into()); }
    Ok(())
}

impl Game {
    pub(crate) fn observe_batch4_disaster(&mut self, f: &ResolutionFrame) {
        if !catalog::card(&f.source.card.definition).subtypes.iter().any(|s| s == "灾难") { return; }
        let sources = self.regions.iter().enumerate().filter(|(_, r)| !r.vacant)
            .flat_map(|(r, region)| region.cards.iter().map(move |c| (r, c)))
            .filter(|(_, c)| c.definition == "XG14" && !c.face_down && c.controller == f.actor && !self.players[c.controller].eliminated)
            .map(|(r, c)| self.source_snapshot(c, Some(r))).collect::<Vec<_>>();
        for source in sources {
            let mut a = definition("XG14").unwrap().abilities.remove(0);
            a.ops = vec![Op::XG14DisasterInfluence { observation: Some(DisasterPlay {
                event_id: f.frame_id.clone(), turn: self.turn, played: f.source.clone(), ability_key: f.ability_key.clone(),
            }) }];
            self.effects.push_back(Effect::Declare { declaration: Declaration { actor: f.actor, source, ability: a } });
        }
    }
    pub(crate) fn xg14_influence(&mut self, f: &ResolutionFrame) {
        if let Some(t) = f.targets.first().filter(|t| self.valid_bound_target(f.actor, &f.source, t)) {
            let r = t.id.strip_prefix("region:").unwrap().parse::<usize>().unwrap();
            let team = self.team(f.actor); self.regions[r].influence[team] = self.regions[r].influence[team].saturating_add(1);
        }
    }
    pub(crate) fn xg15_destroy_region(&mut self, f: &ResolutionFrame) {
        if let Some(r) = self.original_region(&f.source) { self.regions[r].destroyed = true; }
    }
    pub(crate) fn xg15_double_icons(&self, c: &Card, region: usize, parts: (Icons, Icons, Icons)) -> (Icons, Icons, Icons) {
        if c.definition != "XG15" || c.face_down || !self.region_live(region)
            || !self.board(&c.id).is_some_and(|(r,_)| r == region)
            || !catalog::card(&self.regions[region].card.definition).subtypes.iter().any(|s| s == "水域")
        { return parts; }
        let double = |i: Icons| Icons { combat: i.combat.saturating_mul(2), investigation: i.investigation.saturating_mul(2), influence: i.influence.saturating_mul(2) };
        (double(parts.0), double(parts.1), double(parts.2))
    }
}
