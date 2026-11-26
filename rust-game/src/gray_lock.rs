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
    pub(crate) fn validate_gray_lock_frame(&self, frame: &ResolutionFrame) -> RuleResult<()> {
        if self.validated_cross_card_frame(frame)? { return Ok(()); }
        let printed = matches!(frame.source.card.definition.as_str(), "JC069" | "JZ43")
            .then(|| rules::definition(&frame.source.card.definition).abilities.iter()
                .find(|a| a.key == frame.ability_key)).flatten();
        let relevant = printed.is_some() || frame.steps.iter().any(|s| contains_lock_op(&s.op))
            || frame.targets.iter().any(|t| t.spec.predicate == Some(TargetPredicate::JC069LockedAnchor));
        if !relevant { return Ok(()); }
        let a = printed.ok_or("灰色锁定程序不能移植到其他来源或能力")?;
        let source = &frame.source;
        let valid_paid = if frame.ability_key == "chase-locked" {
            matches!(frame.already_paid.as_slice(), [PaidCost::Assets(ids)]
                if frame.money_units(0) == 2 && ids[0] != ids[1] && ids.iter().all(|id| !id.is_empty()))
        } else { frame.already_paid.is_empty() };
        if frame.actor >= self.players.len() || source.card.owner >= self.players.len()
            || source.card.controller != frame.actor || source.card.face_down || source.card.id.is_empty()
            || source.region.is_none_or(|r| r >= self.regions.len())
            || (source.card.definition == "JZ43" && source.source_region_instance.as_ref().is_none_or(|id| id.is_empty()))
            || frame.frame_id.is_empty() || frame.steps.len() != 1 || frame.cursor > 1
            || frame.steps[0].context != frame.actor
            || serde_json::to_value(&frame.steps[0].op).unwrap() != serde_json::to_value(&a.ops[0]).unwrap()
            || frame.targets.len() != 1 || frame.targets[0].id.is_empty()
            || frame.targets[0].public.instance_id != frame.targets[0].id
            || frame.targets[0].region_instance.is_some()
            || serde_json::to_value(&frame.targets[0].spec).unwrap() != serde_json::to_value(&a.targets[0]).unwrap()
            || !valid_paid
        { return Err("灰色锁定完整程序、实例、目标或冻结行动者不符".into()); }
        Ok(())
    }
}
