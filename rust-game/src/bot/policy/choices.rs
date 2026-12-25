use super::*;
use crate::model::{Choice, ChoiceContext, ChoiceOption};
use std::{cmp::Reverse, collections::BTreeMap};

impl Policy<'_> {
    fn damage(&self, ch: &Choice) -> BTreeMap<String, u32> {
        let mut left = ch.amount.unwrap();
        let mut targets: Vec<_> = ch
            .options
            .iter()
            .map(|o| o.card.as_ref().unwrap())
            .collect();
        let mut paid = BTreeMap::new();
        let mut assign = |c: &CardView, n| {
            if n > 0 {
                *paid.entry(c.instance_id.clone()).or_default() += n;
            }
        };
        let wounds = ch.title.contains("创伤");
        targets.sort_by_key(|c| Reverse(self.removal(c)));
        for c in &targets {
            let n = c.current_guard.unwrap_or(0).min(left);
            assign(c, n);
            left -= n;
        }
        // Prefer a kill we can finish with the remaining budget to spreading nonlethal damage.
        targets.sort_by_key(|c| {
            let need =
                field::health(c).saturating_sub(paid.get(&c.instance_id).copied().unwrap_or(0));
            let protected = !wounds
                && (c.current_damage_prevention == Some(true)
                    || c.current_spirit_protection == Some(true));
            (
                protected,
                need == 0,
                need > left,
                Reverse(self.removal(c) * 4 / need.max(1) as i32),
            )
        });
        for c in &targets {
            let allocated = paid.get(&c.instance_id).copied().unwrap_or(0);
            let n = left.min(field::health(c).saturating_sub(allocated));
            if n > 0 {
                *paid.entry(c.instance_id.clone()).or_default() += n;
                left -= n;
            }
        }
        if left > 0 {
            *paid.entry(targets[0].instance_id.clone()).or_default() += left;
        }
        paid
    }

    fn option(&self, ch: &Choice, o: &ChoiceOption) -> i32 {
        let c = o.card.as_ref().or_else(|| self.find(&o.id));
        if let Some(ChoiceContext::ActionDeclaration { action }) = &self.v.choice_context {
            if action.ability_id.as_deref() == Some("batch20-jc065-interrogate") {
                if let Some(r) = region_id(&o.id) { return self.interrogate_region(&self.v.regions[r], None); }
                if action.target_id.is_none() {
                    return self.interrogate_region(&self.v.regions[action.region.unwrap()], Some(&o.id));
                }
            }
        }
        if let Some(r) = region_id(&o.id).map(|r| &self.v.regions[r]) {
            if let Some(ChoiceContext::Move { instance_id }) = &self.v.choice_context {
                let mover = self.find(instance_id).unwrap();
                return self.movement(mover, r) + self.move_combo(mover, r);
            }
            if self
                .v
                .stack
                .last()
                .is_some_and(|s| s.card_id.as_deref() == Some("JC050"))
            {
                return self.sweep(r);
            }
            let probe = field::Piece::hidden(self.me.team);
            return self.change(r, None, Some(probe));
        }
        if ch.kind == "recipient" {
            let p = self.v.players.iter().find(|p| p.id == o.id).unwrap();
            return if p.deck_count <= 2 {
                -80
            } else {
                16 - p.hand_count as i32
            };
        }
        if let Some(p) = self.v.players.iter().find(|p| p.id == o.id) {
            return if p.team == self.me.team {
                -30
            } else {
                12 + p.hand_count.min(6) as i32
            };
        }
        if ch.kind == "payment" {
            if o.id == "pay" {
                return 8;
            }
            let price: i32 = o.id.parse().unwrap();
            let target = self
                .v
                .stack
                .last()
                .and_then(|s| s.target_id.as_deref())
                .and_then(|id| self.find(id));
            return target.map_or(12, |c| self.removal(c)) - 4 * price;
        }
        let Some(c) = c else {
            return match o.id.as_str() {
                "draw" if self.me.deck_count > 2 && self.hand_room() > 0 => 12,
                "accept" | "secrecy" => 6,
                _ => 0,
            };
        };
        match ch.kind.as_str() {
            "jz50_death_search" => {
                if c.card_id.as_deref() == Some("JC085") {
                    80
                } else if self
                    .v
                    .hand
                    .iter()
                    .any(|x| matches!(x.card_id.as_deref(), Some("JC086" | "JC092")))
                {
                    self.keep(c)
                } else {
                    0
                }
            }
            "mystic-commit" => {
                print(c).map_or(0, |d| (d.cost + d.rule_traits.mystic_bonus) as i32 * 10)
            }
            "unique" | "sacrifice" | "sacrificeCharacters" | "sacrificeAsset" | "cost" => {
                -self.payment_value(c)
            }
            "discard" | "mulligan" => -self.keep(c),
            "trigger" | "target" | "copyTarget" if c.region.is_some() => {
                let friendly = match &self.v.choice_context {
                    Some(ChoiceContext::Trigger {
                        instance_id,
                        ability_id,
                    }) => self
                        .find(instance_id)
                        .and_then(print)
                        .and_then(|d| {
                            rules::definition(&d.id)
                                .abilities
                                .iter()
                                .find(|b| b.key == *ability_id)
                        })
                        .is_some_and(helps),
                    _ => self
                        .v
                        .stack
                        .last()
                        .is_some_and(|s| s.card_id.as_deref() == Some("DQJC108")),
                };
                if friendly {
                    -self.removal(c)
                } else {
                    self.removal(c)
                }
            }
            "trigger" | "target" | "graveTarget"
                if self
                    .v
                    .graveyard
                    .iter()
                    .any(|x| x.instance_id == c.instance_id) =>
            {
                if c.owner == self.v.you {
                    self.keep(c).max(2)
                } else {
                    0
                }
            }
            _ if c.region.is_some() => self.removal(c),
            _ => self.keep(c),
        }
    }

    pub(super) fn choice(&self, ch: &Choice) -> Action {
        let mut a = Action {
            choice_id: Some(ch.id.clone()),
            ..Action::new("choose")
        };
        let mut options: Vec<_> = ch.options.iter().collect();
        match ch.kind.as_str() {
            "guessCost" => a.option = Some("2".into()),
            "import20-xg20-number" => a.amount = Some(2),
            "damage" => a.allocations = Some(self.damage(ch)),
            "investigation" | "order" => {
                options.sort_by_cached_key(|o| Reverse(self.keep(o.card.as_ref().unwrap())));
                let (top, bottom) = options
                    .into_iter()
                    .partition::<Vec<_>, _>(|o| self.keep(o.card.as_ref().unwrap()) >= 20);
                a.top = Some(top.into_iter().map(|o| o.id.clone()).collect());
                a.bottom = Some(bottom.into_iter().map(|o| o.id.clone()).collect());
            }
            _ => {
                let min = ch.min.unwrap_or(0);
                let max = ch.max.unwrap_or(options.len());
                options.sort_by_cached_key(|o| Reverse(self.option(ch, o)));
                let count = match ch.kind.as_str() {
                    "showHand" => max,
                    "mulligan" => {
                        options.retain(|o| {
                            let c = o.card.as_ref().unwrap();
                            self.keep(c) < 19
                                || price(c) > 4
                                || (price(c) > 2 && c.kind != "character")
                        });
                        options.len()
                    }
                    "jc055-time-payment" => self.disaster_discount(max),
                    "actionDeclaration" | "trigger" | "target" | "search" | "graveTarget" | "freeReveal"
                    | "mystic-reward" | "jz50_death_search" | "jc053-draw" | "payment" => options
                        .iter()
                        .take_while(|o| self.option(ch, o) > 0)
                        .count(),
                    "discard" if min == 0 => options
                        .iter()
                        .take_while(|o| self.option(ch, o) > -12)
                        .count(),
                    _ => min,
                };
                a.selected = Some(
                    options
                        .into_iter()
                        .take(count.clamp(min, max))
                        .map(|o| o.id.clone())
                        .collect(),
                );
            }
        }
        a
    }

    pub(super) fn disaster_discount(&self, markers: usize) -> usize {
        self.v
            .hand
            .iter()
            .filter(|c| print(c).is_some_and(|d| rules::CardFilter::JC055Disaster.matches(d)))
            .map(|c| (price(c) - self.money).max(0) as usize)
            .filter(|&n| n > 0 && n <= markers)
            .min()
            .unwrap_or(0)
    }
}
