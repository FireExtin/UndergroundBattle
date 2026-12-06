//! XG12 keeps its attachment transfer separate from the shared, once-per-turn
//! mobility event. The latter freezes the recipient's personal secrecy grant.
use crate::{engine::RuleResult, model::*, rules::*};
use serde::{Deserialize, Serialize};
pub(crate) const KEY: &str = "batch4-xg12-transfer";
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ShapeMobility {
    pub turn: u32,
    pub secrecy: u32,
    pub vampire: bool,
    pub attachment: Attachment,
}
pub(crate) fn definition() -> Definition {
    let mut host = target(Zone::Board, EntityKind::Character, Relation::Any, Range::Anywhere);
    host.subtype = Some("吸血鬼".into());
    let mut d = crate::rules::attachment_definition(host);
    let spec = d.attachment.as_mut().unwrap(); spec.host_icons = Icons { combat: 1, ..Icons::default() };
    spec.host_temporary_icons = Some(Icons { combat: 1, ..Icons::default() });
    d.modifiers.push(StaticModifier::XG12BatAndConditionalMobility);
    let mut a = ability(KEY, "行动2：转移至另一个吸血鬼角色", Timing::Standard, vec![Cost::Assets(2)],
        vec![], vec![Op::XG12Reattach], None);
    a.activation_only = true; d.abilities.push(a); d
}
pub(crate) fn validate_action(a: &Action) -> RuleResult<()> {
    let expected = match a.kind.as_str() {
        "activate" => Action { card_id: a.card_id.clone(), ability_id: a.ability_id.clone(), ..Action::new("activate") },
        "play" => Action { card_id: a.card_id.clone(), ability_id: a.ability_id.clone(), target_id: a.target_id.clone(), ..Action::new(&a.kind) },
        _ => return Err("兽形变化只能结附或发动转移".into()),
    };
    let key = if a.kind == "play" { "attach" } else { KEY };
    if *a != expected || a.ability_id.as_deref().is_some_and(|k| k != key) { return Err("兽形变化不能夹带其他费用、目标或程序".into()); }
    Ok(())
}
pub(crate) fn mobility_ability(proof: ShapeMobility) -> AbilitySpec {
    let mut a = crate::mobility::ability(); a.ops = vec![Op::XG12GrantedMobility { proof: Box::new(proof) }]; a
}
impl Game {
    pub(crate) fn xg12_mobility_grant(&self, c: &Card) -> Option<ShapeMobility> {
        if c.face_down || self.players.get(c.controller)?.society_zone.secrecy == 0
            || !self.board(&c.id).is_some_and(|(_,live)| live.controller == c.controller) || self.attached_character(&c.id) { return None; }
        let a = self.attachments.iter().filter(|a| a.card.definition == "XG12" && !a.card.face_down && a.host_id == c.id && self.attachment_host_valid(a))
            .min_by_key(|a| &a.card.id)?;
        Some(ShapeMobility { turn: self.turn, secrecy: self.players[c.controller].society_zone.secrecy,
            vampire: true, attachment: a.clone() })
    }
}
