//! XG12 keeps its attachment transfer separate from the shared, once-per-turn
//! mobility event. The latter freezes the recipient's personal secrecy grant.
use crate::{catalog, engine::RuleResult, model::*, rules::*};
use serde::{Deserialize, Serialize};
pub(crate) const KEY: &str = "batch4-xg12-transfer";
use crate::rules::same;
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
    let mut d = crate::rules::attachment_definition(host.clone());
    let spec = d.attachment.as_mut().unwrap(); spec.host_icons = Icons { combat: 1, ..Icons::default() };
    spec.host_temporary_icons = Some(Icons { combat: 1, ..Icons::default() });
    d.modifiers.push(StaticModifier::XG12BatAndConditionalMobility);
    host.exclude_attachment_host = true;
    let mut a = ability(KEY, "行动2：转移至另一个吸血鬼角色", Timing::Standard, vec![Cost::Assets(2)],
        vec![host], vec![Op::XG12Reattach], None);
    a.activation_only = true; d.abilities.push(a); d
}
pub(crate) fn validate_action(a: &Action) -> RuleResult<()> {
    let expected = match a.kind.as_str() {
        "play" | "activate" => Action { card_id: a.card_id.clone(), ability_id: a.ability_id.clone(), target_id: a.target_id.clone(), ..Action::new(&a.kind) },
        _ => return Err("兽形变化只能结附或发动转移".into()),
    };
    let key = if a.kind == "play" { "attach" } else { KEY };
    if *a != expected || a.ability_id.as_deref().is_some_and(|k| k != key) { return Err("兽形变化不能夹带其他费用、目标或程序".into()); }
    Ok(())
}
pub(crate) fn mobility_ability(proof: ShapeMobility) -> AbilitySpec {
    let mut a = crate::mobility::ability(); a.ops = vec![Op::XG12GrantedMobility { proof: Box::new(proof) }]; a
}
pub(crate) fn mobility_proof(a: &AbilitySpec) -> Option<&ShapeMobility> {
    if let [Op::XG12GrantedMobility { proof }] = a.ops.as_slice() { Some(proof) } else { None }
}
pub(crate) fn canonical_mobility(a: &AbilitySpec) -> bool {
    mobility_proof(a).is_some_and(|p| same(a, &mobility_ability(p.clone())))
}
impl Game {
    pub(crate) fn xg12_mobility_grant(&self, c: &Card) -> Option<ShapeMobility> {
        if c.face_down || self.players[c.controller].society_zone.secrecy == 0
            || !self.board(&c.id).is_some_and(|(_,live)| live.controller == c.controller) || self.attached_character(&c.id) { return None; }
        let a = self.attachments.iter().filter(|a| a.card.definition == "XG12" && !a.card.face_down && a.host_id == c.id && self.attachment_host_valid(a))
            .min_by_key(|a| &a.card.id)?;
        Some(ShapeMobility { turn: self.turn, secrecy: self.players[c.controller].society_zone.secrecy,
            vampire: true, attachment: a.clone() })
    }
    pub(crate) fn xg12_event_ability(&self, actor: usize, source: &SourceSnapshot) -> Option<AbilitySpec> {
        if self.validate_mobility_source(actor, source).is_ok() { return None; }
        self.xg12_mobility_grant(&source.card).map(mobility_ability)
    }
    pub(crate) fn validate_xg12_mobility_source(&self, actor: usize, s: &SourceSnapshot, p: &ShapeMobility) -> RuleResult<()> {
        self.validate_mobility_recipient(actor,s)?;
        let c = &s.card; let a = &p.attachment;
        let d = catalog::card(&c.definition);
        if s.observed_exposure.is_some() || s.observed_mobility_grant.is_some() || p.turn != self.turn || p.secrecy == 0 || !p.vampire
            || a.card.definition != "XG12" || a.card.id.is_empty() || a.card.id == c.id || a.card.face_down
            || a.card.owner >= self.players.len() || a.card.controller >= self.players.len() || a.host_id != c.id
            || (c.definition != "JC030" && !d.subtypes.iter().any(|s| s == "人类" || s == "吸血鬼"))
            || self.batch3_physical_cards().any(|live| live.id == c.id) && self.board(&c.id).is_none()
        { return Err("兽形变化机动须保留个人隐秘、吸血鬼与原结附事件见证".into()); }
        self.mobility_immutable_identity(&a.card)
    }
}
