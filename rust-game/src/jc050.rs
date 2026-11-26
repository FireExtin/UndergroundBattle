//! The complete JC050 transaction reuses region choice and simultaneous removal.
use crate::{engine::RuleResult, model::*, rules::Op};

pub(crate) fn contains_jc050_op(ops: &[Op]) -> bool {
    ops.iter().any(|op| match op {
        Op::JC050DestroyChosenRegionCharacters => true,
        Op::ForEachLivingPlayer(body) | Op::ForEachLivingPlayerFromActor(body) => {
            contains_jc050_op(body)
        }
        Op::IfTargetExhausted {
            exhausted, ready, ..
        } => {
            contains_jc050_op(std::slice::from_ref(exhausted))
                || contains_jc050_op(std::slice::from_ref(ready))
        }
        _ => false,
    })
}
fn relevant(f: &ResolutionFrame) -> bool {
    f.source.card.definition == "JC050"
        || f.ability_key == "region-destruction"
        || f.steps
            .iter()
            .any(|s| contains_jc050_op(std::slice::from_ref(&s.op)))
}
impl Game {
}
