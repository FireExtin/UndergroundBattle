//! JZ40 keeps the attached region's physical identity after paying sacrifice.
//! Time placement targets a character/attachment; destruction tests that original
//! host region, including markers physically on its card and nested attachments.
use crate::{catalog, engine::RuleResult, model::*, rules::*};

pub(crate) const KEY: &str = "batch4-jz40-time-destroy-host";
pub(crate) fn definition() -> Definition {
    let mut d = attachment_definition(target(Zone::Region, EntityKind::Any, Relation::Any, Range::Anywhere));
    let mut t = target(Zone::Board, EntityKind::Any, Relation::Any, Range::Anywhere);
    t.predicate = Some(TargetPredicate::JZ40CharacterOrAttachment);
    let mut a = ability(KEY, "牺牲：目标角色或附属时间1，原宿主地区时间至少4则毁灭", Timing::Standard,
        vec![Cost::SacrificeSource], vec![t], vec![Op::JZ40TimeAndDestroyHost], None);
    a.activation_only = true;
    d.abilities.push(a);
    d
}
pub(crate) fn validate_action(a: &Action) -> RuleResult<()> {
    let expected = match a.kind.as_str() {
        "play" if a.ability_id.as_deref().is_none_or(|k| k == "attach") =>
            Action { card_id:a.card_id.clone(), region:a.region, ability_id:a.ability_id.clone(), ..Action::new("play") },
        "activate" if a.ability_id.as_deref() == Some(KEY) =>
            Action { card_id:a.card_id.clone(), target_id:a.target_id.clone(), ability_id:a.ability_id.clone(), ..Action::new("activate") },
        _ => return Err("蚀刻头骨只有结附与固定标准牺牲能力".into()),
    };
    if *a != expected { return Err("蚀刻头骨不能重选原宿主、数量或追加费用载荷".into()); }
    Ok(())
}
impl Game {
    pub(crate) fn jz40_target(&self, source: &SourceSnapshot, c: &Card) -> bool {
        source.card.definition == "JZ40"
            && ((!c.face_down && catalog::card(&c.definition).kind == "character")
                || self.attachments.iter().any(|a| a.card.id == c.id && self.attachment_host_valid(a)
                    && (!c.face_down || crate::batch4_plans::secret(c)) && catalog::card(&c.definition).kind == "attachment"))
    }
    pub(crate) fn jz40_resolve(&mut self, f: &ResolutionFrame) {
        if let Some(c) = self.board_mut(&f.targets[0].id) {
            let placement_before = c.time_markers; let placement_id = c.id.clone(); c.time_markers = c.time_markers.saturating_add(1); self.record_board_marker_write(&placement_id, crate::batch4_markers::MarkerKind::Time, placement_before);
        }
        if let Some(r) = self.original_region(&f.source) {
            if self.physical_region_time_markers(r) >= 4 { self.regions[r].destroyed = true; }
        }
    }
}
