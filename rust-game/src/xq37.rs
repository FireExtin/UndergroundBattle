//! Closed XQ37 entry qualification and same-source current-region influence program.
use crate::{
    engine::RuleResult,
    model::*,
    rules::{self, Op},
};
pub(crate) fn contains_xq37_op(ops: &[Op]) -> bool {
    ops.iter().any(|op| match op {
        Op::XQ37EntryInfluenceIfPresent => true,
        Op::ForEachLivingPlayer(body) | Op::ForEachLivingPlayerFromActor(body) => {
            contains_xq37_op(body)
        }
        Op::IfTargetExhausted {
            exhausted, ready, ..
        } => {
            contains_xq37_op(std::slice::from_ref(exhausted))
                || contains_xq37_op(std::slice::from_ref(ready))
        }
        _ => false,
    })
}
fn relevant(f: &ResolutionFrame) -> bool {
    f.source.card.definition == "XQ37"
        || f.ability_key == "entry-existing-influence"
        || f.steps
            .iter()
            .any(|s| contains_xq37_op(std::slice::from_ref(&s.op)))
}
impl Game {
    pub(crate) fn xq37_entry_influence(&mut self, f: &ResolutionFrame) {
        // Entry qualification was checked when Enter was emitted. At resolution
        // use the same current character, retaining the trigger actor's team.
        // Leaving or hiding creates a different instance; the old ability still resolves.
        if let Some((r, _)) = self
            .board(&f.source.card.id)
            .filter(|(_, c)| !c.face_down && c.definition == "XQ37")
        {
            if self.regions[r].influence[self.team(f.actor)] > 0 {
                self.place_influence(f.actor, r, 1);
            }
        }
    }
}
