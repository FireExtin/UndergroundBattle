//! Original BQ058 non-task slice. Entry task search is deliberately absent;
//! the card remains closed and must never be described as fully implemented.
use crate::{catalog, engine::RuleResult, model::*, rules::*};
use serde::{Deserialize, Serialize};
pub(crate) const ID: &str = "BQ058";
pub(crate) const KEY: &str = "bq058-core-evacuate";
const TITLE: &str = "控制小组：将本方核心移至相邻地区";
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Grant {
    pub observer: SourceSnapshot,
    pub recipient: Card,
    pub turn: u32,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Win {
    pub core: SourceSnapshot,
    pub region: usize,
    pub region_instance: String,
    pub event_id: String,
    pub turn: u32,
}
pub(crate) fn definition() -> Definition {
    let mut d = with_abilities(vec![ability(
        KEY,
        "赢得地区：移动本方核心",
        Timing::Fast,
        vec![],
        vec![],
        vec![Op::BQ058Evacuate { win: None }],
        Some(Event::BQ058RegionWon),
    )]);
    d.modifiers.push(StaticModifier::BQ058CoreSupport);
    d
}
pub(crate) fn mobility_ability(p: Grant) -> AbilitySpec {
    let mut a = crate::mobility::ability();
    a.ops = vec![Op::BQ058Move { proof: Box::new(p) }];
    a
}
impl Game {
    fn bq058_recipient(&self, c: &Card) -> bool {
        !c.face_down
            && c.owner == c.controller
            && self.selected_core_card(c)
            && self
                .board(&c.id)
                .is_some_and(|(r, live)| self.region_live(r) && live == c)
    }
    fn bq058_observers(&self, actor: usize) -> Vec<SourceSnapshot> {
        self.regions
            .iter()
            .enumerate()
            .filter(|(_, r)| !r.vacant)
            .flat_map(|(r, region)| region.cards.iter().map(move |c| (r, c)))
            .filter(|(_, c)| c.definition == ID && !c.face_down && c.controller == actor)
            .map(|(r, c)| self.source_snapshot(c, Some(r)))
            .collect()
    }
    pub(crate) fn bq058_bonus(&self, c: &Card, region: usize) -> u32 {
        if self.bq058_recipient(c) && self.board(&c.id).is_some_and(|(r, _)| r == region) {
            self.bq058_observers(c.controller).len() as u32
        } else {
            0
        }
    }
    pub(crate) fn bq058_mobility(&self, c: &Card) -> Option<Grant> {
        if !self.bq058_recipient(c) {
            return None;
        }
        self.bq058_observers(c.controller)
            .into_iter()
            .next()
            .map(|observer| Grant {
                observer,
                recipient: c.clone(),
                turn: self.turn,
            })
    }
    // Called at the existing Win-window close, before the return batch is frozen.
    pub(crate) fn observe_bq058_win(&mut self, seat: usize, region: usize) {
        let Some(core) = self.regions[region]
            .cards
            .iter()
            .find(|c| c.owner == seat && self.bq058_recipient(c))
            .cloned()
        else {
            return;
        };
        let observers = self.bq058_observers(seat);
        if observers.is_empty() {
            return;
        }
        let win = Win {
            core: self.source_snapshot(&core, Some(region)),
            region,
            region_instance: self.regions[region].card.id.clone(),
            event_id: self.id(),
            turn: self.turn,
        };
        for source in observers {
            let mut ability = definition().abilities.remove(0);
            ability.ops = vec![Op::BQ058Evacuate {
                win: Some(Box::new(win.clone())),
            }];
            self.effects.push_back(Effect::Declare {
                declaration: Declaration {
                    actor: seat,
                    source,
                    ability,
                },
            });
        }
    }
    fn bq058_destinations(&self, actor: usize, w: &Win) -> Vec<ChoiceOption> {
        let Some((r, c)) = self.board(&w.core.card.id) else {
            return vec![];
        };
        if r != w.region
            || !self.region_live(r)
            || self.regions[r].card.id != w.region_instance
            || c.owner != actor
            || !self.bq058_recipient(c)
            || self.players[actor].eliminated
        {
            return vec![];
        }
        (0..self.regions.len())
            .filter(|&to| {
                self.region_live(to)
                    && self.regions_adjacent(r, to)
                    && !self.jc064_blocks_character(c, to)
            })
            .map(|to| ChoiceOption {
                id: format!("region:{to}"),
                label: catalog::card(&self.regions[to].card.definition)
                    .name
                    .clone(),
                card: None,
            })
            .collect()
    }
    pub(crate) fn bq058_evacuate(&mut self, f: ResolutionFrame, win: &Win) -> RuleResult<()> {
        let options = self.bq058_destinations(f.actor, win);
        if !options.is_empty() {
            self.choice(
                f.actor,
                "bq058-destination",
                TITLE.into(),
                options,
                0,
                1,
                None,
                ChoiceResolution::Frame {
                    frame: Box::new(f),
                    choice: FrameChoice::BQ058Destination,
                },
            );
        }
        Ok(())
    }
    pub(crate) fn bq058_finish(
        &mut self,
        f: &ResolutionFrame,
        seat: usize,
        a: &Action,
        ids: &[String],
    ) -> RuleResult<()> {
        let Some(Step { op: Op::BQ058Evacuate { win: Some(w) }, .. }) = f.steps.first() else {
            return Err("BQ058缺少原赢区观察".into());
        };
        if f.cursor != 1
            || seat != f.actor
            || ids.len() > 1
            || *a
                != (Action {
                    choice_id: a.choice_id.clone(),
                    selected: Some(ids.to_vec()),
                    ..Action::new("choose")
                })
            || ids
                .first()
                .is_some_and(|id| !self.bq058_destinations(seat, w).iter().any(|o| &o.id == id))
        {
            return Err("BQ058只接受原核心的当前相邻地区或放弃".into());
        }
        if let Some(id) = ids.first() {
            let to = id
                .strip_prefix("region:")
                .and_then(|x| x.parse().ok())
                .ok_or("BQ058地区无效")?;
            let core = w.core.card.id.clone();
            self.move_on_board_instance(&core, to);
        }
        Ok(())
    }
}
