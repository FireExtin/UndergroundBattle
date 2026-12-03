//! XQ15 is an ownership rule, including non-board character cards. Printed
//! definitions and their owner never change when control is transferred.
use crate::{catalog, engine::RuleResult, model::*, rules::*};
pub(crate) fn definition() -> Definition {
    let mut d = crate::rules::attachment_definition(target(Zone::Society, EntityKind::Any, Relation::ControlledByActor, Range::Anywhere));
    d.modifiers.push(StaticModifier::XQ15OwnerVampireSlave);
    d
}
pub(crate) fn validate_action(a: &Action) -> RuleResult<()> {
    if a.kind != "play" || a.ability_id.as_deref().is_some_and(|id| id != "attach")
        || *a != (Action { card_id: a.card_id.clone(), ability_id: a.ability_id.clone(), target_id: a.target_id.clone(), ..Action::new("play") }) {
        return Err("爱弗罗德庄园只可结附于本方秘社".into());
    }
    Ok(())
}
impl Game {
    pub(crate) fn xq15_owner_aura(&self, c: &Card) -> bool {
        !c.face_down && c.owner < self.players.len() && catalog::card(&c.definition).kind == "character"
            && !self.players.iter().any(|p| p.assets.iter().any(|a| a.id == c.id))
            && !self.sealed_cards.iter().any(|s| s.card.id == c.id)
            && self.attachments.iter().any(|a| self.printed_as(&a.card, "XQ15") && !a.card.face_down
                && a.card.controller == c.owner && self.society_host_seat(&a.host_id) == Some(c.owner)
                && self.attachment_host_valid(a))
    }
    pub(crate) fn xq15_owner_subtypes(&self, c: &Card, result: &mut Vec<String>) {
        if !self.xq15_owner_aura(c) { return; }
        let human = result.iter().any(|s| s == "人类");
        if human {
            result.retain(|s| s != "人类");
            if !result.iter().any(|s| s == "吸血鬼") { result.push("吸血鬼".into()); }
        } else if !result.iter().any(|s| s == "吸血鬼" || s == "奴仆") {
            result.push("奴仆".into());
        }
    }
}
