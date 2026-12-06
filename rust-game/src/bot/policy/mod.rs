//! Public-board planning and hand budgeting, inspired by Underworld by SuezKrish.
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
        let duplicate = self
            .v
            .hand
            .iter()
            .any(|h| h.instance_id != c.instance_id && h.card_id == c.card_id);
        body + self.keep_combo(d)
            - 5 * (price(c) - self.assets.len() as i32 - 1).max(0)
            - 7 * i32::from(duplicate)
    }

    fn asset(&self, c: &CardView) -> i32 {
        let supplies = |color: Option<&str>, magic: Option<&str>, symbol: &str| {
            symbol.strip_suffix('色').is_some_and(|s| color == Some(s)) || magic == Some(symbol)
        };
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
        economy + helps.min(40) + self.asset_combo(c) - self.keep(c)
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
        gain + extras
            + if hidden {
                5
            } else if reveal {
                -8
            } else {
                12
            }
            - rough_cost * 3
            - 10 * i32::from(patience)
    }

    fn reserve(&self) -> i32 {
        let before_action = self.v.phase == "start"
            || self.v.phase == "action"
                && self.v.active_team == self.v.first_team
                && self.me.team != self.v.first_team;
        if before_action {
            self.v
                .hand
                .iter()
                .filter(|c| c.kind == "character" && price(c) <= self.money + 1)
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
        }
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
            score
        } else if let Some(att) = def.attachment.as_ref().filter(|_| a.kind == "play") {
            if let Some(host) = t {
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
            10 + p.hand_count.min(6) as i32
        } else if let Some(b) = ability.filter(|_| a.kind == "activate") {
            let budget = b.ops.iter().find_map(|op| match op {
                Op::CostReductionOnFaceUpOrPaidReveal { filter, amount }
                | Op::CostReduction { filter, amount } => Some(
                    self.v
                        .hand
                        .iter()
                        .chain(
                            self.field()
                                .filter(|x| x.face_down && x.controller == self.v.you),
                        )
                        .any(|h| {
                            print(h).is_some_and(|p| {
                                filter.matches(p)
                                    && price(h) > 0
                                    && price(h) <= self.money + *amount as i32
                            })
                        }),
                ),
                _ => None,
            });
            if let Some(usable) = budget {
                usable.then_some(24)?
            } else if costs.iter().any(|x| matches!(x, Cost::JC055RemoveTime)) {
                let markers = self
                    .field()
                    .chain(self.v.attachments.iter().map(|x| &x.card))
                    .filter(|x| x.controller == self.v.you && !x.face_down)
                    .map(|x| x.time_markers.unwrap_or(0) as usize)
                    .sum();
                (self.disaster_discount(markers) > 0).then_some(28)?
            } else {
                let replenishes = b.ops.iter().any(|op| match op {
                    Op::Draw { .. }
                    | Op::Search { .. }
                    | Op::MoveActorDeckTopToAsset
                    | Op::JC053Draw => true,
                    Op::Plan(p) => matches!(p.op(), PlanOp::Draw { .. } | PlanOp::Search { .. }),
                    _ => false,
                });
                let limited = !costs.is_empty() || b.per_turn_limit.is_some() || b.once_per_game;
                (replenishes && limited && self.me.deck_count > 2).then_some(26)?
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
        let tap = if costs.iter().any(|x| matches!(x, Cost::ExhaustSource)) && c.region.is_some() {
            worth(c) / 3
        } else {
            0
        };
        Some(
            score
                - 4 * cost
                - 9 * (self.reserve() - (self.money - cost)).max(0)
                - sacrifice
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
        for op in ops {
            match op {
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
                    return (self.me.deck_count > 2).then_some(35);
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

#[cfg(test)]
mod tests;
