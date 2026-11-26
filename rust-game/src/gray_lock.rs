//! Restore/execute guards for only the two admitted gray lock cards.
use crate::{engine::RuleResult, model::*, rules::{self, Op, TargetPredicate}};

fn contains_lock_op(op: &Op) -> bool {
    match op {
        Op::JC069LockTarget | Op::JC069ChaseLockedTarget | Op::JZ43LockOrDamageLocalTarget => true,
        Op::ForEachLivingPlayer(body) | Op::ForEachLivingPlayerFromActor(body) => body.iter().any(contains_lock_op),
        Op::IfTargetExhausted { exhausted, ready, .. } => contains_lock_op(exhausted) || contains_lock_op(ready),
        _ => false,
    }
}
impl Game {
}
