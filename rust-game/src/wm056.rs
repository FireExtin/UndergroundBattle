//! Complete WM056: a paid, once-per-turn, untargeted adjacent influence move.
use crate::{
    catalog,
    engine::RuleResult,
    model::*,
    rules::{self, *},
};
use std::collections::BTreeSet;
const KEY: &str = "wm056-adjacent-influence";
const TITLE: &str = "选择赃物贩子移走势力标志的相邻地区";
use crate::rules::same;
pub(crate) fn definition() -> Definition {
    let mut a = rules::ability(
        KEY,
        "标准行动②：移动相邻地区一个本方势力至本地区（每回合一次）",
        Timing::Standard,
        vec![Cost::Assets(2)],
        vec![],
        vec![Op::WM056MoveOneAdjacentInfluence],
        None,
    );
    a.activation_only = true;
    a.per_turn_limit = Some(1);
    rules::with_abilities(vec![a])
}
fn uses(ops: &[Op]) -> bool {
    ops.iter().any(|op| match op {
        Op::WM056MoveOneAdjacentInfluence => true,
        Op::ForEachLivingPlayer(body) | Op::ForEachLivingPlayerFromActor(body) => uses(body),
        Op::IfTargetExhausted {
            exhausted, ready, ..
        } => uses(std::slice::from_ref(exhausted)) || uses(std::slice::from_ref(ready)),
        _ => false,
    })
}
fn relevant(a: &AbilitySpec) -> bool {
    a.key == KEY || uses(&a.ops) || a.modes.iter().any(|m| uses(&m.ops))
}
fn related(f: &ResolutionFrame) -> bool {
    f.source.card.definition == "WM056"
        || f.ability_key == KEY
        || f.steps.iter().any(|s| uses(std::slice::from_ref(&s.op)))
}
impl Game {
    pub(crate) fn validate_wm056_frame(&self, f: &ResolutionFrame) -> RuleResult<()> {
        if self.validated_cross_card_frame(f)? { return Ok(()); }
        if !related(f) {
            return Ok(());
        }
        if f.source.card.definition == "WM056"
            && matches!(f.ability_key.as_str(), "renown" | "jc089-combat-glory")
            && !f.steps.iter().any(|s| uses(std::slice::from_ref(&s.op)))
        {
            return Ok(());
        }
        let c = &f.source.card;
        if c.definition != "WM056"
            || c.id.is_empty()
            || f.actor >= self.players.len()
            || c.owner >= self.players.len()
            || c.controller != f.actor
            || f.frame_id.is_empty()
            || f.source.region.is_none_or(|r| r >= self.regions.len())
            || f.source
                .source_region_instance
                .as_ref()
                .is_none_or(|id| id.is_empty())
            || f.source.observed_death.is_some()
            || f.source.attachment_host_instance.is_some()
        {
            return Err("WM056冻结来源、行动者或原地区实例无效".into());
        }
        let paid = |max: usize| {
            matches!(f.already_paid.as_slice(),[PaidCost::Assets(ids)]
            if f.money_units(0)<=max&&ids.iter().all(|id|!id.is_empty())&&ids.iter().collect::<BTreeSet<_>>().len()==ids.len())
        };
        if matches!(f.ability_key.as_str(), "deploy" | "reveal") {
            let origin = if f.ability_key == "deploy" {
                !c.face_down && f.source.valid_character_play()
            } else {
                c.face_down && f.source.play_source.is_none()
            };
            if !origin
                || !f.steps.is_empty()
                || !f.targets.is_empty()
                || f.cursor != 0
                || !matches!(f.guard, GuardState::Unchecked)
                || f.chosen_region != f.source.region
                || !paid(1)
            {
                return Err("WM056派遣或现身帧无效".into());
            }
            return Ok(());
        }
        if f.ability_key != KEY
            || c.face_down
            || f.source.play_source.is_some()
            || f.chosen_region.is_some()
            || self
                .turn_ability_usage
                .iter()
                .filter(|u| {
                    u.source_instance == c.id
                        && u.ability_key == KEY
                        && u.turn == self.turn
                        && u.uses == 1
                })
                .count()
                != 1
            || !matches!(f.already_paid.as_slice(),[PaidCost::Assets(_)] if f.money_units(0)==2&&paid(2))
            || !f.targets.is_empty()
            || !matches!(f.steps.as_slice(),[Step{context,op:Op::WM056MoveOneAdjacentInfluence}] if *context==f.actor)
            || !((f.cursor == 0 && matches!(f.guard, GuardState::Unchecked))
                || (f.cursor == 1 && matches!(f.guard, GuardState::Accepted)))
        {
            return Err("WM056支付、次数程序、冻结目标或游标无效".into());
        }
        Ok(())
    }
    fn wm056_origins(&self, f: &ResolutionFrame) -> Vec<(usize, String)> {
        let Some(dest) = f.source.region.filter(|&r| {
            self.region_live(r)
                && f.source.source_region_instance.as_ref() == Some(&self.regions[r].card.id)
        }) else {
            return vec![];
        };
        let team = self.team(f.actor);
        self.regions
            .iter()
            .enumerate()
            .filter(|(r, v)| !v.vacant && self.regions_adjacent(*r, dest) && v.influence[team] > 0)
            .map(|(r, v)| (r, v.card.id.clone()))
            .collect()
    }
    fn wm056_options(&self, regions: &[(usize, String)]) -> Vec<ChoiceOption> {
        regions
            .iter()
            .map(|(r, _)| ChoiceOption {
                id: format!("region:{r}"),
                label: format!(
                    "地区{} {}",
                    r + 1,
                    catalog::card(&self.regions[*r].card.definition).name
                ),
                card: None,
            })
            .collect()
    }
    pub(crate) fn wm056_start(&mut self, f: ResolutionFrame) -> RuleResult<()> {
        self.validate_wm056_frame(&f)?;
        let regions = self.wm056_origins(&f);
        if regions.is_empty() {
            return Ok(());
        }
        self.choice(
            f.actor,
            "wm056-influence-origin",
            TITLE.into(),
            self.wm056_options(&regions),
            1,
            1,
            Some(1),
            ChoiceResolution::Frame {
                frame: Box::new(f),
                choice: FrameChoice::WM056InfluenceOrigin { regions },
            },
        );
        Ok(())
    }
    pub(crate) fn wm056_move(
        &mut self,
        f: &ResolutionFrame,
        chooser: usize,
        regions: &[(usize, String)],
        selected: &[String],
    ) -> RuleResult<()> {
        self.validate_wm056_frame(f)?;
        let origin = selected
            .first()
            .and_then(|id| id.strip_prefix("region:"))
            .and_then(|n| n.parse::<usize>().ok());
        if chooser != f.actor
            || selected.len() != 1
            || regions != self.wm056_origins(f).as_slice()
            || origin.is_none_or(|r| !regions.iter().any(|(n, _)| *n == r))
        {
            return Err("WM056选择者、原地区或势力标志已失效".into());
        }
        let origin = origin.unwrap();
        let dest = f.source.region.unwrap();
        let team = self.team(f.actor);
        self.regions[origin].influence[team] -= 1;
        self.place_influence(f.actor, dest, 1);
        self.note(format!(
            "{} 将地区{}的一个本方势力标志移至地区{}",
            self.players[f.actor].name,
            origin + 1,
            dest + 1
        ));
        Ok(())
    }
}
