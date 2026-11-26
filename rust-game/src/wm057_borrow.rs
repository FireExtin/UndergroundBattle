//! The user's personal-marker ruling, on the existing broker payment/frame.
//! Borrowing the printed action never changes control or lends its win trigger.
use crate::{
    engine::RuleResult, import20_broker as b, model::*, rules::*,
};
use serde::{Deserialize, Serialize};
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BorrowPermission {
    pub source_instance: String,
    pub source_controller: usize,
    pub actor: usize,
    pub turn: u32,
    pub personal_secrecy: u32,
}
pub(crate) fn permission(f: &ResolutionFrame) -> Option<BorrowPermission> {
    f.already_paid.last().and_then(|p| {
        if let PaidCost::WM057Borrowed(p) = p {
            Some(p.clone())
        } else {
            None
        }
    })
}
impl Game {
    pub(crate) fn wm057_borrow_available(&self, actor: usize, c: &Card) -> bool {
        c.definition == "WM057"
            && !c.face_down
            && !c.exhausted
            && self
                .players
                .get(actor)
                .is_some_and(|p| !p.eliminated && p.society_zone.secrecy > 0)
            && self
                .players
                .get(c.controller)
                .is_some_and(|p| !p.eliminated)
            && self.team(actor) != self.team(c.controller)
            && self.board(&c.id).is_some_and(|(_, live)| live == c)
    }
    pub(crate) fn wm057_borrow_command(&self, actor: usize, c: &Card, a: &Action) -> bool {
        a.kind == "activate"
            && a.card_id.as_deref() == Some(c.id.as_str())
            && a.ability_id.as_deref().is_none_or(|k| k == b::ACT)
            && self.wm057_borrow_available(actor, c)
    }
    pub(crate) fn wm057_capture_borrow(
        &self,
        actor: usize,
        s: &SourceSnapshot,
        spec: &AbilitySpec,
        a: &Action,
    ) -> RuleResult<Option<BorrowPermission>> {
        if s.card.definition != "WM057" || spec.key != b::ACT || s.card.controller == actor {
            return Ok(None);
        }
        b::validate_action("WM057", a)?;
        b::validate_ability("WM057", spec)?;
        if !self.wm057_borrow_command(actor, &s.card, a) {
            return Err("借用信息掮客须由发动者本人秘社持有隐秘标志".into());
        }
        Ok(Some(BorrowPermission {
            source_instance: s.card.id.clone(),
            source_controller: s.card.controller,
            actor,
            turn: self.turn,
            personal_secrecy: self.players[actor].society_zone.secrecy,
        }))
    }
}
