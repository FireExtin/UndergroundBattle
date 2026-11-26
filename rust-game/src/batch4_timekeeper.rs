//! XG16: optional entry time, current destroyed-region Prepare count, and
//! personal/enemy time defence. Ally scope follows Hegemony printed16/21.
use crate::{catalog, engine::RuleResult, model::*, rules::*};

pub(crate) const ENTRY: &str = "batch4-xg16-entry-time";
pub(crate) const PREPARE: &str = "batch4-xg16-prepare-time";
pub(crate) fn definition() -> Definition {
    let mut t = target(Zone::Board, EntityKind::Any, Relation::Any, Range::Anywhere);
    t.predicate = Some(TargetPredicate::XG16CharacterOrAttachment);
    let mut d = with_abilities(vec![
        ability(ENTRY, "进场：时间1", Timing::Fast, vec![], vec![],
            vec![Op::XG16EntryTime], Some(Event::Enter)),
        ability(PREPARE, "准备：目标角色或附属放置已毁灭地区数量的时间", Timing::Fast,
            vec![], vec![t], vec![Op::XG16PrepareTime { event_id: None }], Some(Event::Prepare)),
    ]);
    d.traits.public = true;
    d.modifiers.push(StaticModifier::XG16TimeDefense);
    d
}
pub(crate) fn canonical(a: &AbilitySpec) -> Option<AbilitySpec> {
    let mut expected = definition().abilities.into_iter().find(|b| b.key == a.key)?;
    if a.key == PREPARE { if let [Op::XG16PrepareTime { event_id }] = a.ops.as_slice() { expected.ops = vec![Op::XG16PrepareTime { event_id: event_id.clone() }]; } }
    Some(expected)
}
pub(crate) fn validate_action(a: &Action) -> RuleResult<()> {
    let expected = match a.kind.as_str() {
        "deploy" | "conceal" => Action { card_id: a.card_id.clone(), region: a.region, ..Action::new(&a.kind) },
        "reveal" => Action { card_id: a.card_id.clone(), ..Action::new("reveal") },
        _ => return Err("计时人戴森只有派遣与现身操作".into()),
    };
    if *a != expected { return Err("计时人戴森不能附带额外费用、数量或载荷".into()); }
    Ok(())
}
pub(crate) fn validate_choice_action(p: &Pending, a: &Action) -> RuleResult<()> {
    if matches!(&p.resolution, ChoiceResolution::Declare { declaration: d, .. } if d.source.card.definition == "XG16")
        && *a != (Action { choice_id: a.choice_id.clone(), selected: a.selected.clone(), ..Action::new("choose") }) {
        return Err("计时人戴森触发只接受原待选，不接受额外费用或数量".into());
    }
    Ok(())
}
impl Game {
    pub(crate) fn xg16_time_target(&self, source: &SourceSnapshot, c: &Card) -> bool {
        source.card.definition == "XG16"
            && ((!c.face_down && catalog::card(&c.definition).kind == "character")
                || self.attachments.iter().any(|a| a.card.id == c.id
                    && (!c.face_down || crate::batch4_plans::secret(c))
                    && catalog::card(&c.definition).kind == "attachment" && self.attachment_host_valid(a)))
    }
    pub(crate) fn xg16_time_defense(&self, c: &Card) -> (u32, u32) {
        if c.face_down || catalog::card(&c.definition).kind != "character" { return (0, 0); }
        let n = self.effective_time_markers(c);
        // The normal no-time path does not scan the board for aura sources.
        if n == 0 || !self.in_play(&c.id).is_some_and(|(_, live)| live == c) { return (0, 0); }
        self.regions.iter().filter(|r| !r.vacant).flat_map(|r| &r.cards)
            .filter(|s| s.definition == "XG16" && !s.face_down && !self.players[s.controller].eliminated)
            .fold((0u32, 0u32), |(bonus, penalty), s| {
                if s.controller == c.controller { (bonus.saturating_add(n), penalty) }
                else if self.team(s.controller) != self.team(c.controller) { (bonus, penalty.saturating_add(n)) }
                else { (bonus, penalty) }
            })
    }
    pub(crate) fn xg16_entry_time(&mut self, f: &ResolutionFrame) {
        if let Some(c) = self.board_mut(&f.source.card.id).filter(|c| c.definition == "XG16" && !c.face_down) {
            let placement_before = c.time_markers; let placement_id = c.id.clone(); c.time_markers = c.time_markers.saturating_add(1); self.record_board_marker_write(&placement_id, crate::batch4_markers::MarkerKind::Time, placement_before);
        }
    }
    pub(crate) fn xg16_prepare_time(&mut self, f: &ResolutionFrame) {
        let n = self.regions.iter().filter(|r| !r.vacant && r.destroyed).count() as u32;
        if let Some(c) = f.targets.first().and_then(|t| self.board_mut(&t.id)) {
            let placement_before = c.time_markers; let placement_id = c.id.clone(); c.time_markers = c.time_markers.saturating_add(n); self.record_board_marker_write(&placement_id, crate::batch4_markers::MarkerKind::Time, placement_before);
        }
    }
}
