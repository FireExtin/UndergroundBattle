//! BQ044's command-invoked core, retaining the original paid command frame.
use crate::{engine::RuleResult, model::*};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct State<P = Phase> {
    pub core: Box<SourceSnapshot>,
    pub phase: P,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum AfterSacrifice {
    After { victim: Box<SourceSnapshot> },
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum Phase {
    Sacrifice,
    Opponent { victim: Box<SourceSnapshot> },
    Repress { victim: Box<SourceSnapshot>, seat: usize, regions: Vec<(usize, String, u32)> },
}

impl Game {
    pub(crate) fn bq044_core_offer(&mut self, frame: ResolutionFrame, state: State) {
        let (seat, kind, title, amount, options) = match &state.phase {
            Phase::Sacrifice => {
                let options = self.regions.iter().enumerate().filter(|(_, r)| !r.vacant)
                    .flat_map(|(i, r)| r.cards.iter().map(move |c| (i, c)))
                    .filter(|(_, c)| c.controller == frame.actor && !c.face_down && crate::catalog::card(&c.definition).kind == "character")
                    .map(|(i, c)| self.option(c, frame.actor, Some(i), None)).collect();
                (frame.actor, "bq044-core-sacrifice", "核心：牺牲一个本方角色", None, options)
            }
            Phase::Opponent { .. } => {
                let options = self.players.iter().filter(|p| !p.eliminated && self.team(p.seat) != self.team(frame.actor))
                    .map(|p| ChoiceOption { id: player_id(p.seat), label: p.name.clone(), card: None }).collect();
                (frame.actor, "bq044-core-opponent", "核心：选择遏制的敌方玩家", None, options)
            }
            Phase::Repress { seat, regions, .. } => (*seat, "bq044-core-repress", "核心：移除1个本方势力",
                Some(1), self.batch20_repress_options(regions, 1)),
        };
        if options.is_empty() {
            self.effects.push_front(Effect::Frame { frame: Box::new(frame) });
        } else {
            self.choice(seat, kind, title.into(), options, 1, 1, amount,
                ChoiceResolution::Frame { frame: Box::new(frame), choice: FrameChoice::BQ044Core(state) });
        }
    }

    pub(crate) fn bq044_core_start(&mut self, frame: ResolutionFrame) -> RuleResult<()> {
        let core = Box::new(self.selected_core_source(frame.actor)?);
        self.bq044_core_offer(frame, State { core, phase: Phase::Sacrifice });
        Ok(())
    }

    pub(crate) fn bq044_core_after(&mut self, frame: ResolutionFrame, state: State<AfterSacrifice>) -> RuleResult<()> {
        let AfterSacrifice::After { victim } = state.phase;
        let next = State { core: state.core, phase: Phase::Opponent { victim } };
        if !self.draw_before(frame.actor, 1, false, || Some(Effect::BQ044CoreOpponent {
            frame: Box::new(frame.clone()), state: next.clone(),
        })) && !self.players[frame.actor].eliminated {
            self.bq044_core_offer(frame, next);
        }
        Ok(())
    }

    pub(crate) fn bq044_core_choose(&mut self, frame: ResolutionFrame, state: State, action: &Action, ids: &[String]) -> RuleResult<()> {
        if *action != (Action { choice_id: action.choice_id.clone(), selected: action.selected.clone(), ..Action::new("choose") }) {
            return Err("BQ044核心选择不合法".into());
        }
        match state.phase {
            Phase::Sacrifice => {
                let (r, card) = self.board(&ids[0]).unwrap();
                let mut victim = self.source_snapshot(card, Some(r));
                victim.source_region_instance = Some(self.regions[r].card.id.clone());
                let state = State { core: state.core, phase: AfterSacrifice::After { victim: Box::new(victim) } };
                let before = self.death_instances();
                let tail = std::mem::take(&mut self.effects);
                self.remove_dead(&ids[0], RemovalCause::Sacrifice);
                if !self.defer_death_caller(frame.clone(), crate::death_continuation::DeathCallerKind::BQ044Core { state: state.clone() }, &before) {
                    self.effects.push_back(Effect::BQ044CoreResume { frame: Box::new(frame), state });
                }
                self.effects.extend(tail);
            }
            Phase::Opponent { victim } => {
                let seat = ids[0][1..].parse().unwrap();
                let regions = self.batch20_repress_regions(seat);
                self.bq044_core_offer(frame, State { core: state.core, phase: Phase::Repress { victim, seat, regions } });
            }
            Phase::Repress { seat, regions, .. } => {
                self.wm040_repress_complete(seat, &regions, ids)?;
                self.effects.push_front(Effect::Frame { frame: Box::new(frame) });
            }
        }
        Ok(())
    }
}
