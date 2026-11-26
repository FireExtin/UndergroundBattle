//! Original BQ058 non-task slice. Entry task search is deliberately absent;
//! the card remains closed and must never be described as fully implemented.
use crate::{catalog, engine::RuleResult, model::*, rules::*};
use serde::{Deserialize, Serialize};
pub(crate) const ID: &str = "BQ058";
pub(crate) const KEY: &str = "bq058-core-evacuate";
const TITLE: &str = "控制小组：将本方核心移至相邻地区";
use crate::rules::same;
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
pub(crate) fn validate_ability(id: &str, a: &AbilitySpec) -> RuleResult<()> {
    let mut expected = definition().abilities.remove(0);
    if let [Op::BQ058Evacuate { win }] = a.ops.as_slice() {
        expected.ops = vec![Op::BQ058Evacuate { win: win.clone() }];
    }
    if id != ID || !same(a, &expected) {
        return Err("BQ058仅准入原赢区核心移动程序".into());
    }
    Ok(())
}
pub(crate) fn mobility_ability(p: Grant) -> AbilitySpec {
    let mut a = crate::mobility::ability();
    a.ops = vec![Op::BQ058Move { proof: Box::new(p) }];
    a
}
pub(crate) fn mobility_proof(a: &AbilitySpec) -> Option<&Grant> {
    if let [Op::BQ058Move { proof }] = a.ops.as_slice() {
        Some(proof)
    } else {
        None
    }
}
pub(crate) fn canonical_mobility(a: &AbilitySpec) -> bool {
    mobility_proof(a).is_some_and(|p| same(a, &mobility_ability(p.clone())))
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
    pub(crate) fn bq058_event_ability(
        &self,
        actor: usize,
        s: &SourceSnapshot,
    ) -> Option<AbilitySpec> {
        if self.validate_mobility_source(actor, s).is_ok()
            || self.bq049_event_ability(actor, s).is_some()
            || self.xg12_event_ability(actor, s).is_some()
        {
            return None;
        }
        self.bq058_mobility(&s.card).map(mobility_ability)
    }
    fn bq058_snapshot(&self, actor: usize, s: &SourceSnapshot) -> RuleResult<()> {
        if actor >= self.players.len()
            || s.card.controller != actor
            || s.card.owner >= self.players.len()
            || s.card.face_down
            || !self.mystic_instance_valid(&s.card.id)
            || s.region.is_none_or(|r| r >= self.regions.len())
            || s.source_region_instance
                .as_deref()
                .is_none_or(|id| !self.mystic_instance_valid(id))
            || s.play_source.is_some()
            || s.attachment_host_instance.is_some()
            || s.death_echo.is_some()
            || s.observed_death.is_some()
            || s.observed_exposure.is_some()
            || s.observed_mobility_grant.is_some()
        {
            return Err("BQ058原明置在场观察身份无效".into());
        }
        self.mobility_immutable_identity(&s.card)
    }
    pub(crate) fn validate_bq058_mobility_source(
        &self,
        actor: usize,
        s: &SourceSnapshot,
        p: &Grant,
    ) -> RuleResult<()> {
        self.validate_mobility_recipient(actor, s)?;
        self.bq058_snapshot(actor, &p.observer)?;
        if p.turn != self.turn
            || p.observer.card.definition != ID
            || p.recipient.owner != actor
            || p.recipient.controller != actor
            || p.recipient.face_down
            || !crate::core_zone::is_core(&p.recipient.definition)
            || !self
                .core_zones
                .iter()
                .any(|z| z.owner == actor && z.definition == p.recipient.definition)
            || s.card.id != p.recipient.id
            || s.card.owner != p.recipient.owner
            || s.card.definition != p.recipient.definition
            || s.card.generated != p.recipient.generated
            || s.observed_exposure.is_some()
            || s.observed_mobility_grant.is_some()
        {
            return Err("BQ058机动原核心接收者或回合无效".into());
        }
        self.mobility_immutable_identity(&p.recipient)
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
