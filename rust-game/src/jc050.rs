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
    pub(crate) fn validate_jc050_frame(&self, f: &ResolutionFrame) -> RuleResult<()> {
        if self.validated_cross_card_frame(f)? { return Ok(()); }
        if !relevant(f) {
            return Ok(());
        }
        let c = &f.source.card;
        if c.definition != "JC050"
            || f.actor >= self.players.len()
            || c.controller != f.actor
            || c.owner >= self.players.len()
            || c.id.is_empty()
            || !f.targets.is_empty()
        {
            return Err("JC050必须是原事务的无目标帧".into());
        }
        // A transaction cannot use character deployment. Its genuine paid
        // hidden reveal is the existing empty program in its original region.
        if f.ability_key == "reveal"
            && f.steps.is_empty()
            && f.cursor == 0
            && matches!(f.guard, GuardState::Unchecked)
            && c.face_down
            && f.source.region.is_some_and(|r| r < self.regions.len())
            && f.chosen_region == f.source.region
            && f.source.source_region_instance.is_none()
            && f.source.play_source.is_none()
            && f.source.observed_death.is_none()
            && f.source.attachment_host_instance.is_none()
        {
            return Ok(());
        }
        if f.ability_key != "region-destruction"
            || c.face_down
            || f.cursor > 1
            || f.steps.len() != 2
            || !matches!(f.steps[0].op, Op::ChooseRegion)
            || !matches!(f.steps[1].op, Op::JC050DestroyChosenRegionCharacters)
            || f.steps.iter().any(|s| s.context != f.actor)
            || (f.cursor == 0
                && (!matches!(f.guard, GuardState::Unchecked) || f.chosen_region.is_some()))
            || (f.cursor == 1 && !matches!(f.guard, GuardState::Accepted))
            || f.chosen_region.is_some_and(|r| r >= self.regions.len())
        {
            return Err("JC050原地区选择/消灭程序或游标不符".into());
        }
        Ok(())
    }
}
