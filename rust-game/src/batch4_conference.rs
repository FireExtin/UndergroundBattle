//! XG17: personal, global Renown defence and event-time entry observations.
use crate::{catalog, engine::RuleResult, model::*, rules::*};
use serde::{Deserialize, Serialize};
pub(crate) const KEY: &str = "batch4-xg17-renown-entry";
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "kind", deny_unknown_fields)]
pub enum RenownBasis {
    Printed,
    Exposure { count: u32 },
    DestroyedRegion { instance: String },
    Alpha { source: Box<SourceSnapshot>, exposure: u32 },
    TurnGrant { grant: TurnAttributeModifier },
    Politician { proof: Box<crate::batch4_politician::MarkerRenown> },
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RenownEntry { pub event_id: String, pub turn: u32, pub entered: SourceSnapshot, pub basis: RenownBasis }
pub(crate) fn definition() -> Definition {
    let mut slot = target(Zone::Board, EntityKind::Attachment, Relation::ControlledByActor, Range::Anywhere);
    slot.predicate = Some(TargetPredicate::XG17PersonalPlan);
    let mut d = with_abilities(vec![ability(KEY, "本方声望角色进场：目标本方计划推进1", Timing::Fast, vec![], vec![slot], vec![Op::XG17AdvancePlan { observation: None }], Some(Event::XG17RenownEntered))]);
    d.traits.public = true;
    d.modifiers.push(StaticModifier::XG17RenownDefense);
    d
}
pub(crate) fn canonical(a: &AbilitySpec) -> Option<AbilitySpec> {
    let mut expected = definition().abilities.into_iter().find(|b| b.key == a.key)?;
    if let [Op::XG17AdvancePlan { observation }] = a.ops.as_slice() { expected.ops = vec![Op::XG17AdvancePlan { observation: observation.clone() }]; }
    Some(expected)
}
pub(crate) fn validate_action(a: &Action) -> RuleResult<()> {
    let expected = match a.kind.as_str() {
        "deploy" | "conceal" => Action { card_id: a.card_id.clone(), region: a.region, ..Action::new(&a.kind) },
        "reveal" => Action { card_id: a.card_id.clone(), ..Action::new("reveal") },
        _ => return Err("专家研讨会只有正常派遣与现身操作".into()),
    };
    if *a != expected { return Err("专家研讨会不能添加目标、额外支付或私有载荷".into()); } Ok(())
}
pub(crate) fn validate_choice_action(p: &Pending, a: &Action) -> RuleResult<()> {
    if matches!(&p.resolution, ChoiceResolution::Declare { declaration: d, .. } if d.source.card.definition == "XG17")
        && *a != (Action { choice_id: a.choice_id.clone(), selected: a.selected.clone(), ..Action::new("choose") }) {
        return Err("研讨会触发待选只接受原选择，不接受额外费用或载荷".into());
    } Ok(())
}
impl Game {
    pub(crate) fn xg17_conditional_renown(&self, c: &Card) -> bool { c.definition == "XG17" && self.society_exposure(c.controller) > 0 }
    pub(crate) fn xg17_defense_bonus(&self, c: &Card) -> u32 {
        let sources = self.regions.iter().filter(|r| !r.vacant).flat_map(|r| &r.cards)
            .filter(|s| s.definition == "XG17" && !s.face_down && s.id != c.id && s.controller == c.controller && !self.players[s.controller].eliminated).count() as u32;
        if sources == 0 || !self.has_renown(c) || !self.board(&c.id).is_some_and(|(_, live)| live == c) { 0 } else { sources }
    }
    fn xg17_renown_basis(&self, c: &Card) -> Option<RenownBasis> {
        if !self.has_renown(c) { return None; }
        if crate::rules::definition(&c.definition).traits.renown { return Some(RenownBasis::Printed); }
        let exposure = self.society_exposure(c.controller);
        if matches!(c.definition.as_str(), "WM041" | "XG17") && exposure > 0 { return Some(RenownBasis::Exposure { count: exposure }); }
        if self.jz32_destroyed(c) { return Some(RenownBasis::DestroyedRegion { instance: self.regions[self.board(&c.id)?.0].card.id.clone() }); }
        if let Some(proof) = self.wm029_renown_basis(c) { return Some(RenownBasis::Politician { proof: Box::new(proof) }); }
        if self.current_public(c, c.controller) {
            if let Some((r, s)) = self.regions.iter().enumerate().filter(|(_, r)| !r.vacant).flat_map(|(r, region)| region.cards.iter().map(move |s| (r, s)))
                .find(|(_, s)| s.definition == "WM041" && !s.face_down && s.controller == c.controller && !self.players[s.controller].eliminated) {
                return Some(RenownBasis::Alpha { source: Box::new(self.source_snapshot(s, Some(r))), exposure });
            }
        }
        self.turn_attribute_modifiers.iter().find(|m| m.target_instance == c.id && m.expires_turn == self.turn && m.grants_renown).cloned().map(|grant| RenownBasis::TurnGrant { grant })
    }
    pub(crate) fn xg17_observe_entry(&mut self, id: &str) {
        let Some((r, c)) = self.board(id).filter(|(_, c)| !c.face_down && catalog::card(&c.definition).kind == "character") else { return; };
        let sources = self.regions.iter().enumerate().filter(|(_, r)| !r.vacant).flat_map(|(r, region)| region.cards.iter().map(move |s| (r, s)))
            .filter(|(_, s)| s.definition == "XG17" && !s.face_down && s.controller == c.controller && !self.players[s.controller].eliminated)
            .map(|(r, s)| self.source_snapshot(s, Some(r))).collect::<Vec<_>>();
        if sources.is_empty() { return; }
        let Some(basis) = self.xg17_renown_basis(c) else { return; };
        let mut entered = self.source_snapshot(c, Some(r)); entered.source_region_instance = Some(self.regions[r].card.id.clone());
        let observation = RenownEntry { event_id: self.id(), turn: self.turn, entered, basis };
        for source in sources {
            let mut a = definition().abilities.remove(0); a.ops = vec![Op::XG17AdvancePlan { observation: Some(Box::new(observation.clone())) }];
            self.effects.push_back(Effect::Declare { declaration: Declaration { actor: source.card.controller, source, ability: a } });
        }
    }
    pub(crate) fn xg17_advance_target(&mut self, f: &ResolutionFrame) {
        if let Some(t) = f.targets.first().filter(|t| self.valid_bound_target(f.actor, &f.source, t)) { let id = t.id.clone(); self.advance_plan_instance(f.actor, &id); }
    }
}
