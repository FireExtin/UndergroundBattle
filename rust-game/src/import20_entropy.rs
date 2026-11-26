//! XQ19: printed dash compares as0 by explicit user ruling. Normal face-up
//! play and paid reveal stay forbidden; the hand action places, not plays.
use crate::{engine::RuleResult, model::*, rules::*};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
pub(crate) const HAND: &str = "xq19-hand-entry";
pub(crate) const BATCH20: &[&str] = &[
    "BQ090", "BQ064", "BQ039", "WM028", "WM025", "WM024", "BQ081", "WM057", "XG13", "WM064",
    "CQ24", "BQ092", "BQ093", "CQ18", "CQ19", "XG20", "BQ057", "CQ15", "CQ28", "XQ19",
];
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TimeWitness {
    pub instance: String,
    pub amount: u32,
}
use crate::rules::same;
pub(crate) fn definition() -> Definition {
    let mut hand = ability(
        HAND,
        "手牌行动0：场上至少4时间标志时，将原手牌放置进地区一",
        Timing::Standard,
        vec![Cost::Assets(0)],
        vec![],
        vec![Op::XQ19FromHand { witnesses: None }],
        None,
    );
    hand.activation_only = true;
    let mut d = with_abilities(vec![hand]);
    d.traits.spirit = true;
    d.traits.kill = 3;
    d
}
fn uses(ops: &[Op]) -> bool {
    ops.iter().any(|op| match op {
        Op::XQ19FromHand { .. } => true,
        Op::ForEachLivingPlayer(b) | Op::ForEachLivingPlayerFromActor(b) => uses(b),
        Op::IfTargetExhausted {
            exhausted, ready, ..
        } => uses(std::slice::from_ref(exhausted)) || uses(std::slice::from_ref(ready)),
        _ => false,
    })
}
impl Game {
    fn xq19_time_witnesses(&self) -> Vec<TimeWitness> {
        // Count physical in-play cards exactly once. Inherited host counters are not
        // a second copy; hands/decks/graves/sealed/score/world are outside play.
        let cards = self
            .regions
            .iter()
            .filter(|r| !r.vacant)
            .flat_map(|r| std::iter::once(&r.card).chain(&r.cards))
            .chain(
                self.attachments
                    .iter()
                    .filter(|a| self.attachment_host_valid(a))
                    .map(|a| &a.card),
            )
            .chain(
                self.players
                    .iter()
                    .flat_map(|p| p.assets.iter().chain(p.society_zone.card.iter())),
            );
        let mut seen = BTreeSet::new();
        cards
            .filter(|c| c.time_markers > 0 && seen.insert(c.id.clone()))
            .map(|c| TimeWitness {
                instance: c.id.clone(),
                amount: c.time_markers,
            })
            .collect()
    }
    pub(crate) fn xq19_begin_hand(&mut self, actor: usize, a: &Action) -> RuleResult<()> {
        if *a
            != (Action {
                card_id: a.card_id.clone(),
                ability_id: Some(HAND.into()),
                ..Action::new("activate")
            })
        {
            return Err("熵力化身手牌行动不接受地区、额外目标或费用载荷".into());
        }
        let c = self
            .players
            .get(actor)
            .filter(|p| !p.eliminated)
            .and_then(|p| {
                p.hand.iter().find(|c| {
                    Some(c.id.as_str()) == a.card_id.as_deref()
                        && c.definition == "XQ19"
                        && c.controller == actor
                        && !c.face_down
                })
            })
            .ok_or("须由熵力化身原手牌持有者发动")?
            .clone();
        let source = self.source_snapshot(&c, None);
        let witnesses = self.xq19_time_witnesses();
        if witnesses.iter().map(|w| u64::from(w.amount)).sum::<u64>() < 4 {
            return Err("熵力化身只能在场上有四个或更多时间标志时发动手牌能力".into());
        }
        if !self.region_live(0) {
            return Err("地区一当前没有可放置的地区".into());
        }
        let mut spec = definition().abilities.remove(0);
        spec.ops = vec![Op::XQ19FromHand {
            witnesses: Some(witnesses),
        }];
        self.check_timing(actor, &spec)?;
        let paid = self.pay_ability_costs(actor, &source, &spec, a)?;
        let f = self.make_frame(actor, source, &spec, vec![], paid, None);
        self.dispatch_frame(f, spec.label, None, spec.response_policy);
        Ok(())
    }
    pub(crate) fn xq19_place_hand(&mut self, f: &ResolutionFrame) -> RuleResult<()> {
        if f.ability_key != HAND || f.cursor != 1 || !matches!(f.guard, GuardState::Accepted) {
            return Err("熵力化身必须经过正常响应堆叠".into());
        }
        if self.players[f.actor].eliminated || !self.region_live(0) {
            return Ok(());
        }
        let Some(i) = self.players[f.actor]
            .hand
            .iter()
            .position(|c| c.id == f.source.card.id && c.definition == "XQ19")
        else {
            return Ok(());
        };
        let c = self.players[f.actor].hand.remove(i);
        let mut c = self.reset_zone_card(c);
        c.controller = f.actor;
        let id = c.id.clone();
        self.regions[0].cards.push(c);
        self.enter_triggers(f.actor, "XQ19", &id, false);
        Ok(())
    }
}
