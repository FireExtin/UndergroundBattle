//! The red Clockmakers dependency: fixed construction and both paid actions.
//! Uses the shared target guard, cost receipts and simultaneous departure wave.
use crate::{catalog, engine::RuleResult, model::*, rules::*};
use std::collections::BTreeSet;

pub(crate) const ADD: &str = "clock-msjc13-add-time";
pub(crate) const SWEEP: &str = "clock-msjc13-time-sweep";
pub(crate) fn time_target() -> TargetSlotSpec {
    let mut t = target(Zone::Board, EntityKind::Any, Relation::Any, Range::Anywhere);
    t.predicate = Some(TargetPredicate::ClockCharacterOrAttachment);
    t
}
pub(crate) fn society_definition() -> Definition {
    let mut add = ability(ADD, "行动2，横置：目标角色或附属放时间1", Timing::Standard,
        vec![Cost::Assets(2), Cost::ExhaustSource], vec![time_target()], vec![Op::ClockAddTime], None);
    let mut sweep = ability(SWEEP, "行动3，横置：消灭所有时间至少3的公开角色或附属，每个直接消灭抓1", Timing::Standard,
        vec![Cost::Assets(3), Cost::ExhaustSource], vec![], vec![Op::ClockSweep], None);
    add.activation_only = true;
    sweep.activation_only = true;
    with_abilities(vec![add, sweep])
}
pub(crate) fn society() -> crate::society::SocietyDefinition {
    let mut card: catalog::CardDefinition = serde_json::from_value(serde_json::json!({
        "id":"MSJC13", "name":"计时者", "kind":"society", "type":"秘社/秘密教派/分支",
        "subtypes":["秘密教派","分支"], "color":"红", "society":"计时者", "unique":true,
        "supported":false,
        "text":"持续：构筑时你的牌组中，非红且非中立派系的牌不能超过12张。行动2，横置：在目标角色或附属上放置一个时间标志。行动3，横置：消灭所有其上有三个或更多时间标志的角色和附属，然后每有一个角色或附属因此法被消灭，就抓一张牌。"
    })).expect("pinned complete MSJC13 original");
    card.abilities = society_definition().abilities.iter().map(|a| catalog::AbilitySummary {
        key:a.key.clone(), label:a.label.clone(), timing:"standard".into(), costs:a.costs.clone(), triggered:false,
    }).collect();
    crate::society::SocietyDefinition {
        card, subtitle:"终末的阴谋家".into(), printed_cost:None, starting_hand:6,
        deck_constraints:vec![crate::society::SocietyDeckConstraint::ClockmakersOffColorMaximum],
        unresolved_abilities:Default::default(),
    }
}
pub(crate) fn validate_action(id: &str, a: &Action) -> RuleResult<()> {
    if id != "MSJC13" { return Ok(()); }
    let expected = Action { card_id:a.card_id.clone(), ability_id:a.ability_id.clone(), target_id:a.target_id.clone(), ..Action::new("activate") };
    if *a != expected || !matches!(a.ability_id.as_deref(),Some(ADD|SWEEP))
        || (a.ability_id.as_deref()==Some(SWEEP) && a.target_id.is_some()) {
        return Err("计时者行动只能提交原秘社、能力及所需目标".into());
    }
    Ok(())
}
impl Game {
    pub(crate) fn clock_time_target(&self, s:&SourceSnapshot, c:&Card) -> bool {
        matches!(s.card.definition.as_str(),"MSJC13"|"WM037"|"WM036") && (!c.face_down || crate::batch4_plans::secret(c))
            && self.marker_move_carrier(&c.id)
    }
    pub(crate) fn clock_add_time(&mut self, f:&ResolutionFrame) {
        if let Some(t)=f.targets.first() {
            self.place_board_markers(&t.id, crate::batch4_markers::MarkerKind::Time, 1);
        }
    }
    pub(crate) fn clock_sweep(&mut self, f:&ResolutionFrame) -> RuleResult<()> {
        // Freeze qualifying physical instances before any host leaves. Only
        // qualifying objects count; an unqualified collateral child does not.
        let deaths=self.in_play_cards().into_iter().filter(|(_,c)| self.marker_move_carrier(&c.id) && self.effective_time_markers(c)>=3)
            .map(|(r,c)|(c.id.clone(),RemovalCause::Destroy,self.source_snapshot(c,r))).collect::<Vec<_>>();
        let ids=deaths.iter().map(|(id,_,_)|id.clone()).collect::<BTreeSet<_>>();
        self.destroy_wave_as(f.actor,deaths);
        let destroyed=ids.iter().filter(|id|self.in_play(id).is_none()).count();
        self.draw(f.actor,destroyed)
    }
}
