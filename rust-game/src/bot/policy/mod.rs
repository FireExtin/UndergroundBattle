//! Public-board planning and hand budgeting, inspired by Underworld by SuezKrish
//! and UnderWorldPro (BotCurvePlanner / BotTactics.Economy).
mod choices;
mod field;
mod presets;

use crate::{
    catalog::{card, CardDefinition},
    effect_plan::{Effect as PlanEffect, PlanOp},
    model::{Action, CardView, Icons, PlayerView, RegionView, View},
    rules::{self, AbilitySpec, Cost, Event, Op},
};
use field::{standing, worth};

fn print(c: &CardView) -> Option<&'static CardDefinition> {
    c.card_id.as_deref().map(card)
}
fn price(c: &CardView) -> i32 {
    c.effective_cost.or(c.cost).unwrap_or(0) as i32
}
fn region_id(id: &str) -> Option<usize> {
    id.strip_prefix("region:").and_then(|s| s.parse().ok())
}
fn is_emblem(d: &CardDefinition) -> bool {
    d.subtypes.iter().any(|s| s == "徽章")
}
fn supplies(color: Option<&str>, magic: Option<&str>, symbol: &str) -> bool {
    symbol.strip_suffix('色').is_some_and(|s| color == Some(s)) || magic == Some(symbol)
}
fn discount_matches(op: &Op, d: &CardDefinition) -> Option<u32> {
    match op {
        Op::CostReductionOnFaceUpOrPaidReveal { filter, amount }
        | Op::CostReduction { filter, amount }
            if filter.matches(d) =>
        {
            Some(*amount)
        }
        Op::Plan(p) => match p.op() {
            PlanOp::DiscountNext {
                society: Some(s),
                amount,
                ..
            } if d.society == *s => Some(*amount),
            PlanOp::DiscountNext {
                equipment_host_subtitle: Some(_),
                amount,
                ..
            } if d.subtypes.iter().any(|t| t == "装备") => Some(*amount),
            _ => None,
        },
        _ => None,
    }
}
fn is_discount_op(op: &Op) -> bool {
    match op {
        Op::CostReductionOnFaceUpOrPaidReveal { .. } | Op::CostReduction { .. } => true,
        Op::Plan(p) => matches!(p.op(), PlanOp::DiscountNext { .. }),
        _ => false,
    }
}
fn exhaust_only(ops: &[Op]) -> bool {
    !ops.is_empty()
        && ops.iter().all(|op| match op {
            Op::Plan(p) => matches!(
                p.op(),
                PlanOp::Apply { effects, .. }
                    if !effects.is_empty()
                        && effects
                            .iter()
                            .all(|e| matches!(e, PlanEffect::Exhaust { ready: false, .. }))
            ),
            _ => false,
        })
}

struct Policy<'a> {
    v: &'a View,
    me: &'a PlayerView,
    assets: Vec<&'a CardView>,
    money: i32,
    scores: [u32; 2],
    next_contest: (usize, usize),
    base: Vec<i32>,
}

impl<'a> Policy<'a> {
    fn new(v: &'a View) -> Self {
        let me = v.players.iter().find(|p| p.id == v.you).unwrap();
        let assets: Vec<_> = v.assets.iter().filter(|c| c.controller == v.you).collect();
        let money =
            assets.iter().filter(|c| !c.exhausted).count() as i32 + me.step_resources as i32;
        let mut scores = [0; 2];
        for p in &v.players {
            scores[p.team] += p.score;
        }
        let mut step = v.step.split(':');
        let next_contest = match step.next() {
            Some("region") => {
                let r = step.next().unwrap().parse().unwrap();
                let contest = match step.next().unwrap() {
                    "investigation" => 0,
                    "combat" => 1,
                    "influence" => 2,
                    _ => 3,
                };
                (r, contest + usize::from(step.next() == Some("after")))
            }
            Some("end") => (v.regions.len(), 0),
            _ => (0, 0),
        };
        let mut p = Self {
            v,
            me,
            assets,
            money,
            scores,
            next_contest,
            base: vec![],
        };
        p.base = v.regions.iter().map(|r| p.baseline(r)).collect();
        p
    }

    fn team_of(&self, id: &str) -> Option<usize> {
        self.v.players.iter().find(|p| p.id == id).map(|p| p.team)
    }

    fn enemy(&self, c: &CardView) -> bool {
        self.team_of(&c.controller) == Some(1 - self.me.team)
    }

    fn is_teams(&self) -> bool {
        self.v.players.len() > 2
    }

    fn is_teammate(&self, c: &CardView) -> bool {
        self.team_of(&c.controller) == Some(self.me.team) && c.controller != self.v.you
    }

    fn hand_limit(&self) -> usize {
        self.v
            .society_zones
            .iter()
            .find(|z| z.player_id == self.v.you)
            .map_or(7, |z| z.hand_limit)
    }

    fn hand_room(&self) -> usize {
        self.hand_limit().saturating_sub(self.v.hand.len())
    }

    fn meets_loyalty(&self, d: &CardDefinition) -> bool {
        d.loyalty.iter().all(|s| {
            d.loyalty.iter().filter(|l| *l == s).count()
                <= self
                    .assets
                    .iter()
                    .filter(|a| supplies(a.color.as_deref(), a.magic.as_deref(), s))
                    .count()
        })
    }

    fn owns_emblem(&self, id: &str) -> bool {
        self.v
            .attachments
            .iter()
            .any(|a| a.card.controller == self.v.you && a.card.card_id.as_deref() == Some(id))
    }

    fn emblem_discount_amount(&self, emblem: &CardDefinition, target: &CardDefinition) -> u32 {
        rules::definition(&emblem.id)
            .abilities
            .iter()
            .flat_map(|b| &b.ops)
            .filter_map(|op| discount_matches(op, target))
            .max()
            .unwrap_or(0)
    }

    fn emblem_matches(&self, emblem: &CardDefinition) -> i32 {
        self.v
            .hand
            .iter()
            .chain(
                self.field()
                    .filter(|x| x.face_down && x.controller == self.v.you),
            )
            .filter(|h| {
                print(h).is_some_and(|p| {
                    !is_emblem(p) && self.emblem_discount_amount(emblem, p) > 0 && price(h) > 0
                })
            })
            .count() as i32
    }

    fn emblem_ongoing_value(&self, d: &CardDefinition) -> i32 {
        let spare = self
            .v
            .hand
            .iter()
            .any(|h| h.card_id.as_deref() == Some(d.id.as_str()));
        if spare || self.assets.len() >= 7 {
            16
        } else {
            32 + 6 * self.emblem_matches(d).min(3)
        }
    }

    fn field(&self) -> impl Iterator<Item = &'a CardView> {
        self.v.regions.iter().flat_map(|r| &r.characters)
    }

    fn find(&self, id: &str) -> Option<&'a CardView> {
        self.v
            .hand
            .iter()
            .chain(self.field())
            .chain(&self.v.graveyard)
            .chain(self.v.attachments.iter().map(|a| &a.card))
            .chain(&self.v.assets)
            .chain(self.v.sealed_cards.iter().map(|s| &s.card))
            .chain(self.v.society_zones.iter().filter_map(|z| z.card.as_ref()))
            .chain(self.v.core_zones.iter().filter_map(|z| z.card.as_ref()))
            .chain(self.v.headquarters.iter().flat_map(|z| &z.cards))
            .find(|c| c.instance_id == id)
    }

    fn printed_icons(&self, d: &CardDefinition) -> Icons {
        if self.me.team == self.v.first_team {
            d.permanent_icons.add(d.temporary_icons)
        } else {
            d.permanent_icons
        }
    }

    fn keep(&self, c: &CardView) -> i32 {
        let Some(d) = print(c) else { return 0 };
        let duplicate = self
            .v
            .hand
            .iter()
            .any(|h| h.instance_id != c.instance_id && h.card_id == c.card_id);
        if is_emblem(d) {
            return if self.owns_emblem(&d.id) {
                6
            } else {
                18 + 8 * self.emblem_matches(d).min(4) + self.keep_combo(d)
                    - 7 * i32::from(duplicate)
            };
        }
        let i = d.permanent_icons;
        let t = d.temporary_icons;
        let bodies = self.v.hand.iter().filter(|h| h.kind == "character").count();
        let body = if d.kind == "character" {
            15 + (10 * i.influence
                + 8 * i.investigation
                + 5 * i.combat
                + 4 * t.influence
                + 3 * t.investigation
                + 2 * t.combat) as i32
                + 14 * i32::from(bodies <= 2)
                + 11 * i32::from(d.rule_traits.renown)
        } else {
            14
        };
        body + self.keep_combo(d)
            - 5 * (price(c) - self.assets.len() as i32 - 1).max(0)
            - 7 * i32::from(duplicate)
    }

    fn asset(&self, c: &CardView) -> i32 {
        let helps = self
            .v
            .hand
            .iter()
            .filter(|h| h.instance_id != c.instance_id)
            .filter_map(print)
            .filter(|d| {
                d.loyalty.iter().any(|s| {
                    supplies(c.color.as_deref(), c.magic.as_deref(), s)
                        && d.loyalty.iter().filter(|l| *l == s).count()
                            > self
                                .assets
                                .iter()
                                .filter(|a| supplies(a.color.as_deref(), a.magic.as_deref(), s))
                                .count()
                })
            })
            .map(|d| {
                if d.cost as usize <= self.assets.len() + 2 {
                    12
                } else {
                    4
                }
            })
            .sum::<i32>();
        let n = self.assets.len();
        let economy = match n {
            0..=3 => 165,
            4..=5 => 108,
            6..=7 => 64,
            _ => 30,
        };
        let higher_curve = self
            .v
            .hand
            .iter()
            .filter(|h| price(h) > n as i32 && price(h) <= n as i32 + 2)
            .count();
        let all_affordable = n >= 6 && self.v.hand.iter().all(|h| price(h) <= n as i32);
        let urgent_board = n >= 5
            && self.money >= 2
            && self.v.hand.len() <= 3
            && self
                .v
                .hand
                .iter()
                .any(|h| h.kind == "character" && price(h) <= self.money)
            && self.v.regions.iter().any(|r| {
                !r.skip_confrontation
                    && r.influence[1 - self.me.team] + r.icons_by_team[1 - self.me.team].influence
                        >= r.threshold
            });
        let curve = 10 * i32::from((4..=5).contains(&n) && higher_curve >= 2)
            - 14 * i32::from(all_affordable)
            - 14 * i32::from(urgent_board);
        economy + curve + helps.min(40) + self.asset_combo(c) - self.keep(c)
            - 42 * i32::from(self.v.hand.len() == 1 && n >= 2)
    }

    fn deploy(&self, a: &Action, c: &CardView, d: &CardDefinition, r: &RegionView) -> i32 {
        let hidden = a.kind == "conceal";
        let reveal = a.kind == "reveal";
        let piece = self.entrant(d, hidden);
        let gain = self.change(r, reveal.then_some(c), Some(piece));
        let face = self.printed_icons(d);
        let rough_cost = if hidden {
            1 + self
                .v
                .attachments
                .iter()
                .filter(|x| {
                    x.host_id == r.id
                        && !x.card.exhausted
                        && x.card.card_id.as_deref() == Some("XQ25")
                })
                .count() as i32
        } else {
            price(c)
        };
        let extras = if hidden {
            let wait = (price(c) - self.assets.len() as i32).max(0);
            let ambush = rules::definition(&d.id)
                .abilities
                .iter()
                .any(|a| a.event == Some(Event::Reveal));
            5 + 7 * i32::from(ambush && wait <= 2) - self.keep(c).max(0) / 5
        } else {
            (4 * face.investigation + 4 * face.combat + 3 * face.influence) as i32
                + self.entry_combo(d, r, reveal)
                + 6 * i32::from(d.rule_traits.renown)
                - 36 * i32::from(
                    d.unique
                        && self.field().any(|x| {
                            !x.face_down && x.controller == self.v.you && x.name == d.name
                        }),
                )
        };
        let patience = !self.v.stack.is_empty()
            && reveal
            && !self
                .v
                .stack
                .iter()
                .any(|s| s.targets.contains(&c.instance_id));
        let budget_hold = if hidden && gain < 22 {
            let deficit =
                (self.response_reserve(Some(&c.instance_id)) - (self.money - rough_cost)).max(0);
            14 * deficit
        } else {
            0
        };
        gain + self.teammate_support(r, &piece)
            + extras
            + if hidden {
                5
            } else if reveal {
                -8
            } else {
                12
            }
            - rough_cost * 3
            - budget_hold
            - 10 * i32::from(patience)
    }

    fn response_reserve(&self, excluding: Option<&str>) -> i32 {
        if self.assets.len() < 3 || self.v.phase != "action" || self.v.active_team != self.me.team {
            return 0;
        }
        let enemy_active = self
            .v
            .players
            .iter()
            .any(|p| !p.eliminated && p.team != self.me.team && p.hand_count > 0)
            || self.field().any(|c| self.enemy(c));
        if !enemy_active {
            return 0;
        }
        let has_friendly_body = self
            .field()
            .any(|c| self.team_of(&c.controller) == Some(self.me.team) && !c.face_down);
        let reactive_spell = self
            .v
            .hand
            .iter()
            .filter(|h| excluding != Some(h.instance_id.as_str()) && h.kind == "spell")
            .filter_map(|h| {
                let d = print(h)?;
                let cost = price(h);
                let reactive = rules::definition(&d.id).abilities.iter().any(|b| {
                    b.play_only
                        && b.timing == rules::Timing::Fast
                        && (b.targets.iter().any(|t| {
                            matches!(t.zone, rules::Zone::StackCard | rules::Zone::StackItem)
                        }) || (has_friendly_body
                            && b.ops.iter().any(|op| {
                                matches!(op, Op::PreventTargetDamageUntilTurnEnd { .. })
                            })))
                });
                (reactive
                    && cost > 0
                    && cost <= 2
                    && cost <= self.money
                    && self.meets_loyalty(d))
                .then_some(cost)
            })
            .min();
        let ambush = self
            .field()
            .filter(|x| {
                x.face_down
                    && x.controller == self.v.you
                    && excluding != Some(x.instance_id.as_str())
                    && x.region.is_some_and(|idx| {
                        self.v.regions[idx].characters.iter().any(|e| self.enemy(e))
                    })
            })
            .filter_map(|x| {
                let d = print(x)?;
                let cost = price(x);
                let has_reveal = rules::definition(&d.id)
                    .abilities
                    .iter()
                    .any(|b| b.event == Some(Event::Reveal));
                (has_reveal
                    && cost > 0
                    && cost <= 2
                    && cost <= self.money
                    && self.meets_loyalty(d))
                .then_some(cost)
            })
            .min();
        match (reactive_spell, ambush) {
            (Some(a), Some(b)) => a.min(b),
            (a, b) => a.or(b).unwrap_or(0),
        }
    }

    fn reserve(&self, excluding: Option<&str>) -> i32 {
        let before_action = self.v.phase == "start"
            || self.v.phase == "action"
                && self.v.active_team == self.v.first_team
                && self.me.team != self.v.first_team;
        let base = if before_action {
            self.v
                .hand
                .iter()
                .filter(|c| {
                    excluding != Some(c.instance_id.as_str())
                        && c.kind == "character"
                        && price(c) <= self.money + 1
                })
                .map(price)
                .max()
                .unwrap_or(1)
        } else {
            i32::from(
                self.me.team == self.v.first_team
                    && self.v.regions.iter().any(|r| {
                        let [a, b] = r.icons_by_team;
                        a.influence > 0 && a.influence == b.influence && !r.skip_confrontation
                    }),
            )
        };
        base.max(self.response_reserve(excluding))
    }

    fn interaction(&self, a: &Action, c: &CardView, d: &CardDefinition) -> Option<i32> {
        let target = a.target_id.as_deref();
        let t = target.and_then(|id| self.find(id));
        let def = rules::definition(&d.id);
        let ability = def
            .abilities
            .iter()
            .find(|b| Some(&b.key) == a.ability_id.as_ref())
            .or_else(|| {
                def.abilities
                    .iter()
                    .find(|b| b.play_only && a.kind == "play")
            });
        let costs = ability.map(|b| b.costs.as_slice()).unwrap_or(&[]);
        let cost = if a.kind == "play" {
            price(c)
        } else {
            costs
                .iter()
                .map(|x| {
                    if let Cost::Assets(n) = x {
                        *n as i32
                    } else {
                        0
                    }
                })
                .sum()
        };
        let mut combo_scored = false;
        let score = if let Some(s) = target.and_then(|id| self.v.stack.iter().find(|s| s.id == id))
        {
            if self.team_of(&s.controller) == Some(self.me.team) {
                return None;
            }
            50 + s
                .targets
                .iter()
                .filter_map(|id| self.find(id))
                .map(worth)
                .max()
                .unwrap_or(0)
        } else if let Some(score) = self.tactical_combo(a, c, d, t) {
            combo_scored = true;
            score
        } else if let Some(att) = def.attachment.as_ref().filter(|_| a.kind == "play") {
            if att.host.zone == rules::Zone::Society {
                if is_emblem(d) {
                    if self.owns_emblem(&d.id) {
                        return None;
                    }
                    let matches = self.emblem_matches(d);
                    let remaining = self.money - cost;
                    let immediate = i32::from(
                        self.v.phase == "action"
                            && self.v.active_team == self.me.team
                            && self.v.hand.iter().any(|h| {
                                h.instance_id != c.instance_id
                                    && print(h).is_some_and(|p| {
                                        let amt = self.emblem_discount_amount(d, p) as i32;
                                        amt > 0
                                            && price(h) > 0
                                            && price(h) <= remaining + amt
                                            && self.meets_loyalty(p)
                                    })
                            }),
                    );
                    26 + 12 * matches.min(4) + 14 * immediate
                } else {
                    24
                }
            } else if let Some(host) = t {
                if att.controls_host {
                    self.removal(host) * 2
                } else if att.host.equipment_host
                    || att.host_icons != Icons::default()
                    || att.host_defense_bonus > 0
                    || att.host_barrier
                {
                    if self.enemy(host) {
                        return None;
                    }
                    17 + worth(host) / 3 + 4 * standing(host).combat as i32
                } else {
                    self.removal(host)
                }
            } else {
                15 + self.region_target(a).map_or(0, |r| r.points as i32 * 2)
            }
        } else if let Some(target) = t {
            self.target_score(target, ability)?
        } else if let Some(p) = target.and_then(|id| self.v.players.iter().find(|p| p.id == id)) {
            if p.team == self.me.team {
                return None;
            }
            let pure_info = ability.is_some_and(|b| {
                !b.ops.is_empty()
                    && b.ops.iter().all(|op| match op {
                        Op::JC057InspectTargetHand
                        | Op::WM057Inspect
                        | Op::BQ028InspectTargetHandAttachments => true,
                        Op::Plan(p) => {
                            matches!(p.op(), PlanOp::Inspect { .. } | PlanOp::Shuffle { .. })
                        }
                        _ => false,
                    })
            });
            if pure_info {
                return None;
            }
            10 + p.hand_count.min(6) as i32
        } else if let Some(b) = ability.filter(|_| a.kind == "activate") {
            let sacrifices_self = costs.iter().any(|x| matches!(x, Cost::SacrificeSource));
            if let Some(op) = b.ops.iter().find(|op| is_discount_op(op)) {
                let own_action = self.v.phase == "action"
                    && self.v.active_team == self.me.team
                    && self.v.stack.is_empty();
                if !sacrifices_self && cost == 0 {
                    let best_legal = self
                        .v
                        .legal_actions
                        .iter()
                        .filter(|l| matches!(l.action.kind.as_str(), "deploy" | "reveal" | "play"))
                        .filter_map(|l| {
                            let hc = self.find(l.action.card_id.as_deref()?)?;
                            let hd = print(hc)?;
                            let amt = discount_matches(op, hd)?;
                            (amt > 0 && price(hc) > 0)
                                .then(|| self.rank(&l.action))
                                .flatten()
                        })
                        .max();
                    if let Some(best) = best_legal.filter(|&s| s > 0) {
                        return Some(best + 25);
                    }
                }
                let unlocks = self
                    .v
                    .hand
                    .iter()
                    .filter(|_| own_action)
                    .chain(
                        self.field()
                            .filter(|x| x.face_down && x.controller == self.v.you),
                    )
                    .any(|h| {
                        print(h).is_some_and(|p| {
                            discount_matches(op, p).is_some_and(|amt| {
                                price(h) > self.money
                                    && price(h) <= self.money + amt as i32
                                    && self.meets_loyalty(p)
                                    && (h.kind == "character"
                                        || h.face_down
                                        || rules::definition(&p.id).attachment.is_some())
                            })
                        })
                    });
                if !sacrifices_self && cost == 0 {
                    return unlocks.then_some(85);
                }
                unlocks.then_some(28)?
            } else if costs.iter().any(|x| matches!(x, Cost::JC055RemoveTime)) {
                let markers = self
                    .field()
                    .chain(self.v.attachments.iter().map(|x| &x.card))
                    .filter(|x| x.controller == self.v.you && !x.face_down)
                    .map(|x| x.time_markers.unwrap_or(0) as usize)
                    .sum();
                (self.disaster_discount(markers) > 0).then_some(28)?
            } else {
                let searches = b.ops.iter().any(|op| match op {
                    Op::Search { .. } => true,
                    Op::Plan(p) => matches!(p.op(), PlanOp::Search { .. }),
                    _ => false,
                });
                let draws = b.ops.iter().any(|op| match op {
                    Op::Draw { .. } | Op::MoveActorDeckTopToAsset | Op::JC053Draw => true,
                    Op::Plan(p) => matches!(p.op(), PlanOp::Draw { .. }),
                    _ => false,
                });
                let limited = !costs.is_empty() || b.per_turn_limit.is_some() || b.once_per_game;
                let room = self.hand_room();
                if searches && limited && self.me.deck_count > 2 {
                    if room == 0 {
                        10
                    } else if self.v.hand.len() <= 2
                        && !self.v.hand.iter().any(|h| h.kind == "character")
                    {
                        56
                    } else {
                        30
                    }
                } else if draws && limited && self.me.deck_count > 2 && room > 0 {
                    if room == 1 {
                        14
                    } else {
                        26 + 8 * i32::from(self.v.hand.len() <= 2)
                    }
                } else {
                    return None;
                }
            }
        } else if a.kind == "play" {
            12
        } else {
            return None;
        };
        let double_target = target.is_some_and(|id| {
            self.v.stack.iter().any(|s| {
                self.team_of(&s.controller) == Some(self.me.team)
                    && s.targets.iter().any(|t| t == id)
            })
        });
        let sacrifice: i32 = a
            .cost_selected
            .iter()
            .flatten()
            .filter_map(|id| self.find(id))
            .map(|x| self.payment_value(x))
            .sum();
        let self_sacrifice = if costs.iter().any(|x| matches!(x, Cost::SacrificeSource)) {
            if is_emblem(d) {
                self.emblem_ongoing_value(d)
            } else if !combo_scored && c.region.is_some() {
                self.payment_value(c)
            } else {
                0
            }
        } else {
            0
        };
        let tap = if costs.iter().any(|x| matches!(x, Cost::ExhaustSource)) && c.region.is_some() {
            worth(c) / 3
        } else {
            0
        };
        Some(
            score
                - 4 * cost
                - 9 * (self.reserve(Some(&c.instance_id)) - (self.money - cost)).max(0)
                - sacrifice
                - self_sacrifice
                - tap
                - 60 * i32::from(double_target),
        )
    }

    fn hostile_target(&self, id: &str) -> bool {
        self.v.stack.iter().any(|s| {
            self.team_of(&s.controller) == Some(1 - self.me.team)
                && s.targets.iter().any(|t| t == id)
        })
    }

    fn target_score(&self, c: &CardView, ability: Option<&AbilitySpec>) -> Option<i32> {
        let swing = self.removal(c);
        let ops = ability.map(|b| b.ops.as_slice()).unwrap_or(&[]);
        if exhaust_only(ops) {
            let value = self.exhaust_swing(c);
            return (value > 0).then_some(value);
        }
        for op in ops {
            match op {
                Op::XQ39GraveCharacterToDeckTop => {
                    let value = self.keep(c);
                    return (value >= 24
                        && (self.v.phase == "end" || self.money >= 4 || self.me.deck_count <= 4))
                        .then_some(value - 10);
                }
                Op::Hide(_) => {
                    if !self.enemy(c) {
                        if self.hostile_target(&c.instance_id) {
                            return Some(-swing);
                        }
                        let ambush = print(c).is_some_and(|d| {
                            rules::definition(&d.id)
                                .abilities
                                .iter()
                                .any(|b| b.event == Some(Event::Reveal))
                        });
                        return (ambush && self.money >= 4 && self.v.phase == "end")
                            .then_some(18);
                    }
                    return Some(swing);
                }
                Op::PreventTargetDamageUntilTurnEnd { .. } => {
                    if self.team_of(&c.controller) != Some(self.me.team)
                        || c.current_damage_prevention == Some(true)
                    {
                        return None;
                    }
                    let threatened = self
                        .v
                        .stack
                        .iter()
                        .filter(|s| s.targets.contains(&c.instance_id))
                        .any(|s| {
                            s.card_id.as_deref().is_some_and(|id| {
                                rules::definition(id)
                                    .abilities
                                    .iter()
                                    .filter(|a| Some(&a.key) == s.ability_id.as_ref())
                                    .flat_map(|a| &a.ops)
                                    .any(deals_damage)
                            })
                        });
                    let battle = if c.region.is_some() {
                        self.prevent_battle_damage(c)
                    } else {
                        0
                    };
                    return Some(battle + i32::from(threatened) * worth(c));
                }
                Op::HealWounds(_) | Op::WM040Heal => {
                    return (c.wounds.unwrap_or(0) > 0).then_some(-swing)
                }
                Op::Move(_, rules::Destination::OwnerHand) => {
                    return Some(if c.region.is_none() {
                        self.keep(c)
                    } else if self.hostile_target(&c.instance_id) && !self.enemy(c) {
                        -swing
                    } else {
                        swing
                    })
                }
                op if deals_damage(op)
                    && (c.current_spirit_protection == Some(true)
                        || c.current_damage_prevention == Some(true)) =>
                {
                    return None
                }
                _ => {}
            }
        }
        Some(if ability.is_some_and(helps) {
            -swing
        } else {
            swing
        })
    }

    fn region_target(&self, a: &Action) -> Option<&RegionView> {
        a.region
            .or_else(|| a.target_id.as_deref().and_then(region_id))
            .map(|r| &self.v.regions[r])
    }

    fn payment_value(&self, c: &CardView) -> i32 {
        if c.region.is_some() {
            (-self.removal(c) - self.sacrifice_bonus(c)).max(0)
        } else {
            self.keep(c).max(0) / 2
        }
    }

    fn rank(&self, a: &Action) -> Option<i32> {
        match a.kind.as_str() {
            "pass" => return Some(0),
            "privilege" => {
                if self.v.step.contains("investigation") {
                    if self.me.deck_count <= 2 {
                        return None;
                    }
                    return Some(if self.hand_room() == 0 { 12 } else { 35 });
                }
                if self.v.step.contains("influence") {
                    return Some(60);
                }
                let index = self.v.step.split(':').nth(1)?.parse::<usize>().ok()?;
                return self.v.regions[index]
                    .characters
                    .iter()
                    .any(|c| self.enemy(c) && !c.face_down)
                    .then_some(35);
            }
            _ => {}
        }
        let c = self.find(a.card_id.as_deref()?)?;
        let d = print(c)?;
        match a.kind.as_str() {
            "asset" => Some(self.asset(c)),
            "deploy" | "conceal" | "reveal" => {
                let score = if let Some(i) = a.region.or(c.region) {
                    self.deploy(a, c, d, &self.v.regions[i])
                } else {
                    let regions: Vec<_> = self
                        .v
                        .regions
                        .iter()
                        .filter(|r| !r.card_id.is_empty())
                        .collect();
                    regions.iter().map(|r| self.deploy(a, c, d, r)).sum::<i32>()
                        / regions.len() as i32
                };
                Some(
                    score
                        - a.cost_selected
                            .iter()
                            .flatten()
                            .filter_map(|id| self.find(id))
                            .map(|x| self.payment_value(x))
                            .sum::<i32>(),
                )
            }
            "play" | "activate" => self.interaction(a, c, d),
            _ => None,
        }
    }
}

fn deals_damage(op: &Op) -> bool {
    match op {
        Op::DamageTarget { .. } | Op::DamageMatching { .. } => true,
        Op::Plan(p) => matches!(p.op(), PlanOp::Apply { effects, .. }
            if effects.iter().any(|e| matches!(e, PlanEffect::Damage { .. }))),
        _ => false,
    }
}

fn helps(b: &AbilitySpec) -> bool {
    b.ops.iter().any(|op| {
        matches!(
            op,
            Op::HealWounds(_)
                | Op::WM040Heal
                | Op::BQ045Shield
                | Op::BQ059EntryShield
                | Op::ModifyTargetUntilTurnEnd { .. }
                | Op::PreventTargetDamageUntilTurnEnd { .. }
                | Op::GrantTargetKillUntilTurnEnd { .. }
        )
    })
}

pub(super) fn choose(v: &View) -> Option<Action> {
    if v.pending_choice.is_none() && v.legal_actions.len() == 1 {
        return Some(v.legal_actions[0].action.clone());
    }
    let p = Policy::new(v);
    if let Some(ch) = &v.pending_choice {
        return Some(p.choice(ch));
    }
    v.legal_actions
        .iter()
        .filter_map(|l| Some((p.rank(&l.action)?, &l.action)))
        .max_by_key(|(score, a)| (*score, a.kind == "pass"))
        .map(|(_, a)| a.clone())
}

pub(super) fn ranked_actions(v: &View) -> Vec<(i32, Action)> {
    let p = Policy::new(v);
    let mut items: Vec<_> = v
        .legal_actions
        .iter()
        .filter_map(|l| Some((p.rank(&l.action)?, l.action.clone())))
        .collect();
    items.sort_by(|(sa, aa), (sb, ab)| {
        sb.cmp(sa)
            .then_with(|| (ab.kind == "pass").cmp(&(aa.kind == "pass")))
    });
    items
}

pub(super) fn state_value(v: &View) -> f32 {
    let p = Policy::new(v);
    let team = p.me.team;
    let thresholds = v.team_win_scores.unwrap_or([v.win_score; 2]);
    let score_diff = (p.scores[team] as f32 / thresholds[team].max(1) as f32)
        - (p.scores[1 - team] as f32 / thresholds[1 - team].max(1) as f32);
    let board: i32 = p.base.iter().sum();
    let my_cnt = v
        .players
        .iter()
        .filter(|x| !x.eliminated && x.team == team)
        .count()
        .max(1) as f32;
    let op_cnt = v
        .players
        .iter()
        .filter(|x| !x.eliminated && x.team != team)
        .count()
        .max(1) as f32;
    let my_assets = v
        .assets
        .iter()
        .filter(|c| p.team_of(&c.controller) == Some(team))
        .count() as f32
        / my_cnt;
    let enemy_assets = v
        .assets
        .iter()
        .filter(|c| p.team_of(&c.controller) == Some(1 - team))
        .count() as f32
        / op_cnt;
    let my_hand = v
        .players
        .iter()
        .filter(|x| !x.eliminated && x.team == team)
        .map(|x| x.hand_count as f32)
        .sum::<f32>()
        / my_cnt;
    let enemy_hand = v
        .players
        .iter()
        .filter(|x| !x.eliminated && x.team != team)
        .map(|x| x.hand_count as f32)
        .sum::<f32>()
        / op_cnt;
    let emblem_diff = v
        .attachments
        .iter()
        .filter(|a| print(&a.card).is_some_and(is_emblem))
        .map(|a| {
            if p.team_of(&a.card.controller) == Some(team) {
                1.0f32
            } else {
                -1.0f32
            }
        })
        .sum::<f32>()
        / my_cnt;
    let deck_risk = if p.me.deck_count <= 2 { -0.25 } else { 0.0 };
    let raw = 2.6 * score_diff
        + (board as f32 / 130.0)
        + 0.14 * (my_assets - enemy_assets)
        + 0.06 * (my_hand - enemy_hand)
        + 0.12 * emblem_diff
        + deck_risk;
    raw.tanh()
}

#[cfg(test)]
mod tests;
