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
    pub(crate) fn validate_xq37_frame(&self, f: &ResolutionFrame) -> RuleResult<()> {
        if self.validated_cross_card_frame(f)? { return Ok(()); }
        if !relevant(f) {
            return Ok(());
        }
        let c = &f.source.card;
        if c.definition != "XQ37"
            || f.actor >= self.players.len()
            || c.owner >= self.players.len()
            || c.controller != f.actor
            || c.id.is_empty()
            || f.frame_id.is_empty()
            || f.source.region.is_none_or(|r| r >= self.regions.len())
            || f.source
                .source_region_instance
                .as_ref()
                .is_none_or(|id| id.is_empty())
            || f.source.observed_death.is_some()
            || f.source.attachment_host_instance.is_some()
            || !f.targets.is_empty()
            || f.cursor != 0
            || !matches!(f.guard, GuardState::Unchecked)
        {
            return Err("XQ37冻结来源、地区实例或原子执行状态不符".into());
        }
        if matches!(f.ability_key.as_str(), "deploy" | "reveal") {
            if !f.steps.is_empty()
                || f.chosen_region != f.source.region
                || (f.ability_key == "deploy"
                    && (c.face_down || !f.source.valid_character_play()))
                || (f.ability_key == "reveal" && (!c.face_down || f.source.play_source.is_some()))
            {
                return Err("XQ37仅准入真实手牌派遣或付费现身空程序".into());
            }
            return Ok(());
        }
        if c.face_down
            || f.source.play_source.is_some()
            || !f.already_paid.is_empty()
            || f.chosen_region.is_some()
        {
            return Err("XQ37进场声明不能带有暗藏、支付或预声明地区".into());
        }
        let region = f.source.source_region_instance.as_deref().unwrap();
        let a = match f.ability_key.as_str() {
            "entry-existing-influence" => rules::definition("XQ37").abilities[0].clone(),
            "renown" => crate::renown::renown_ability(region),
            "jc089-combat-glory" => rules::jc089_combat_glory_ability(region),
            _ => return Err("XQ37不允许其他程序或能力别名".into()),
        };
        if f.steps.len() != 1
            || f.steps[0].context != f.actor
            || serde_json::to_value(&f.steps[0].op).unwrap()
                != serde_json::to_value(&a.ops[0]).unwrap()
        {
            return Err("XQ37仅准入完整原子进场程序或原获授奖励".into());
        }
        Ok(())
    }
}
