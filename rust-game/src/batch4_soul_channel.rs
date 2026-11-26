//! XQ20 uses two ordered, pre-paid entity targets. Counter writes are one batch;
//! no target, payment or resolution engine is duplicated here.
use crate::{engine::RuleResult, model::*, rules::*};

pub(crate) const KEY: &str = "batch4-xq20-move-markers";
pub(crate) fn definition() -> Definition {
    let mut t = target(Zone::Board, EntityKind::Any, Relation::Any, Range::Anywhere);
    t.predicate = Some(TargetPredicate::XQ20MarkerCarrier);
    let mut a = ability(KEY, "标准行动：移动全部指示物到同一操控者的另一个角色或附属", Timing::Standard,
        vec![], vec![t.clone(), t], vec![Op::XQ20MoveMarkers], None);
    a.play_only = true;
    with_abilities(vec![a])
}
pub(crate) fn validate_action(a: &Action) -> RuleResult<()> {
    if a.kind != "play" || a.ability_id.as_deref().is_some_and(|k| k != KEY)
        || a.selected.as_ref().is_none_or(|ids| ids.len() != 2 || ids[0] == ids[1])
        || *a != (Action { card_id: a.card_id.clone(), ability_id: a.ability_id.clone(), selected: a.selected.clone(), ..Action::new("play") }) {
        return Err("灵魂通道须在打出前按顺序指定两个不同目标，不能追加数量、费用或目标载荷".into());
    }
    Ok(())
}
impl Game {
    pub(crate) fn xq20_target(&self, source: &SourceSnapshot, c: &Card) -> bool {
        source.card.definition == "XQ20" && self.marker_move_carrier(&c.id)
    }
    pub(crate) fn xq20_action_candidates(&self, actor: usize, c: &Card) -> Vec<(Action, String)> {
        let source = self.source_snapshot(c, None);
        let d = definition(); let options = self.binding_options(actor, &source, &d.abilities[0].targets[0]);
        let mut out = vec![];
        for from in &options { for to in &options {
            if self.prepare_marker_move(&from.id, &to.id).is_ok() {
                out.push((Action { card_id: Some(c.id.clone()), ability_id: Some(KEY.into()),
                    selected: Some(vec![from.id.clone(), to.id.clone()]), ..Action::new("play") },
                    format!("灵魂通道：{} [{}] → {} [{}]", from.label, from.id, to.label, to.id)));
            }
        } }
        out
    }
    pub(crate) fn xq20_bind(&self, actor: usize, source: &SourceSnapshot, a: &AbilitySpec, action: &Action) -> RuleResult<Vec<BoundTarget>> {
        validate_action(action)?;
        let ids = action.selected.as_ref().unwrap();
        self.prepare_marker_move(&ids[0], &ids[1])?;
        ids.iter().zip(&a.targets).map(|(id, spec)| {
            if !self.valid_binding(actor, source, spec, id) { return Err("灵魂通道目标不满足当前角色或附属条件".into()); }
            Ok(BoundTarget { id: id.clone(), public: self.public_target(actor, source, spec, id), spec: spec.clone(), region_instance: None })
        }).collect()
    }
    /// A response may change control without changing either UID. The pair
    /// condition must pass before the shared guard consumes any shield.
    pub(crate) fn xq20_pair_current(&self, f: &ResolutionFrame) -> bool {
        f.targets.len() == 2 && self.prepare_marker_move(&f.targets[0].id, &f.targets[1].id).is_ok()
    }
    pub(crate) fn xq20_resolve(&mut self, f: &ResolutionFrame) -> RuleResult<()> {
        let prepared = self.prepare_marker_move(&f.targets[0].id, &f.targets[1].id)?;
        self.commit_marker_move_counters(prepared)
    }
}
