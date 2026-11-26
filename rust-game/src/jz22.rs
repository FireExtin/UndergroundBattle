//! One closed entry program; no new persistent binding or choice mechanism.
use crate::{
    engine::RuleResult,
    model::*,
    rules::{self, Op},
};

pub(crate) fn contains_jz22_op(ops: &[Op]) -> bool {
    ops.iter().any(|op| match op {
        Op::JZ22LowHandInfluenceInSourceRegion => true,
        Op::ForEachLivingPlayer(body) | Op::ForEachLivingPlayerFromActor(body) => {
            contains_jz22_op(body)
        }
        Op::IfTargetExhausted {
            exhausted, ready, ..
        } => {
            contains_jz22_op(std::slice::from_ref(exhausted))
                || contains_jz22_op(std::slice::from_ref(ready))
        }
        _ => false,
    })
}
// Only the two existing exact granted reward programs are runtime exceptions.
// A key string alone never admits a program or changes its original region.
pub(crate) fn runtime_ability_is_admitted(a: &rules::AbilitySpec) -> bool {
    let [Op::PlaceInfluence {
        region_instance,
        amount: 1,
    }] = a.ops.as_slice()
    else {
        return false;
    };
    if region_instance.is_empty() {
        return false;
    }
    let expected = match a.key.as_str() {
        "renown" => crate::renown::renown_ability(region_instance),
        "jc089-combat-glory" => rules::jc089_combat_glory_ability(region_instance),
        _ => return false,
    };
    serde_json::to_value(a).unwrap() == serde_json::to_value(expected).unwrap()
}
fn jz22_source(g: &Game, actor: usize, source: &SourceSnapshot) -> RuleResult<()> {
    if actor >= g.players.len()
        || source.card.owner >= g.players.len()
        || source.card.controller != actor
        || source.card.definition != "JZ22"
        || source.card.face_down
        || source.card.id.is_empty()
        || source.region.is_none_or(|r| r >= g.regions.len())
        || source
            .source_region_instance
            .as_ref()
            .is_none_or(|id| id.is_empty())
        || source.observed_death.is_some()
        || source.attachment_host_instance.is_some()
        || source.play_source.is_some()
    {
        return Err("JZ22进场来源、冻结行动者或原地区实例不符".into());
    }
    Ok(())
}
impl Game {
    pub(crate) fn jz22_low_hand_influence(&mut self, frame: &ResolutionFrame) {
        // Same living enemy-team predicate as JZ24, evaluated after responses.
        let qualifying = self.players.iter().any(|p| {
            !p.eliminated && self.team(p.seat) != self.team(frame.actor) && p.hand.len() <= 3
        });
        if qualifying {
            if let Some(r) = self.blue_original_region(frame) {
                self.place_influence(frame.actor, r, 1);
            }
        }
    }
    pub(crate) fn validate_jz22_frame(&self, frame: &ResolutionFrame) -> RuleResult<()> {
        if self.validated_cross_card_frame(frame)? { return Ok(()); }
        if frame.source.card.definition != "JZ22" {
            if frame.ability_key == "entry-low-hand-influence"
                || frame
                    .steps
                    .iter()
                    .any(|s| contains_jz22_op(std::slice::from_ref(&s.op)))
            {
                return Err("JZ22进场程序不能移植到其他来源或能力".into());
            }
            return Ok(());
        }
        if matches!(frame.ability_key.as_str(), "deploy" | "reveal") {
            if !frame.steps.is_empty()
                || !frame.targets.is_empty()
                || frame.cursor != 0
                || !matches!(frame.guard, GuardState::Unchecked)
                || frame.actor >= self.players.len()
                || frame.source.card.owner >= self.players.len()
                || frame.source.card.controller != frame.actor
                || frame.source.card.id.is_empty()
                || frame.source.region.is_none_or(|r| r >= self.regions.len())
                || frame.chosen_region != frame.source.region
                || frame
                    .source
                    .source_region_instance
                    .as_ref()
                    .is_none_or(|id| id.is_empty())
                || frame.source.observed_death.is_some()
                || frame.source.attachment_host_instance.is_some()
            {
                return Err("JZ22派遣或现身空程序与来源不符".into());
            }
            let origin_matches = if frame.ability_key == "deploy" {
                !frame.source.card.face_down
                    && (frame.source.valid_character_play()
                        || frame.source.play_source == Some(PlaySource::Graveyard)
                            && rules::definition("JZ22").graveyard_face_up)
            } else {
                frame.source.card.face_down && frame.source.play_source.is_none()
            };
            if !origin_matches {
                return Err("JZ22派遣或现身的原来源标记不符".into());
            }
            return Ok(());
        }
        jz22_source(self, frame.actor, &frame.source)?;
        let region = frame.source.source_region_instance.as_deref().unwrap();
        let a = match frame.ability_key.as_str() {
            "entry-low-hand-influence" => rules::definition("JZ22").abilities[0].clone(),
            "renown" => crate::renown::renown_ability(region),
            "jc089-combat-glory" => rules::jc089_combat_glory_ability(region),
            _ => return Err("JZ22来源不允许其他程序或能力别名".into()),
        };
        if frame.frame_id.is_empty()
            || frame.cursor > 1
            || frame.steps.len() != 1
            || frame.steps[0].context != frame.actor
            || !frame.targets.is_empty()
            || !frame.already_paid.is_empty()
            || serde_json::to_value(&frame.steps[0].op).unwrap()
                != serde_json::to_value(&a.ops[0]).unwrap()
        {
            return Err("JZ22完整原子程序、游标或支付记录不符".into());
        }
        Ok(())
    }
}
