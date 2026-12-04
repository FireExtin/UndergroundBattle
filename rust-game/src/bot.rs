//! Deterministic seat policy shared by both room hosts and native selfplay.
use crate::{
    catalog::{self, card, DeckEntry},
    deck::{self, DeckDraft},
    model::{Action, Card, Choice, ChoiceOption, Game, Icons},
    room::{Decision, RoomCommand, RoomEnvelope, SessionAction},
};
use std::collections::{BTreeMap, BTreeSet};

// SplitMix64 keeps policy draws independent of the kernel's PRNG.
pub struct Rng(pub u64);

impl Rng {
    pub fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e3779b97f4a7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d049bb133111eb);
        z ^ (z >> 31)
    }
    pub fn index(&mut self, len: usize) -> usize {
        (self.next() % len as u64) as usize
    }
    pub fn shuffle<T>(&mut self, values: &mut [T]) {
        for i in (1..values.len()).rev() {
            values.swap(i, self.index(i + 1));
        }
    }
}

pub fn deck(seed: u64) -> DeckDraft {
    let colors = [["红", "黑"], ["蓝", "灰"], ["黄", "绿"], ["白", "紫"]][(seed % 4) as usize];
    let mut rng = Rng(seed);
    let all = &catalog::catalog().cards;
    let unique: BTreeSet<_> = all.iter().filter(|c| c.unique).map(|c| &c.name).collect();
    let mut names = BTreeSet::new();
    let mut halves = colors.map(|color| {
        let mut pool: Vec<_> = all
            .iter()
            .filter(|c| deck::is_player_card(c) && c.color == color && c.required_society.is_none())
            .collect();
        rng.shuffle(&mut pool);
        let mut copies: Vec<_> = pool
            .into_iter()
            .filter(|c| names.insert(&c.name))
            .flat_map(|c| {
                std::iter::repeat_n(
                    c,
                    if unique.contains(&c.name) {
                        1
                    } else {
                        c.deck_copy_limit.unwrap_or(3).min(3)
                    },
                )
            })
            .collect();
        rng.shuffle(&mut copies);
        copies.into_iter()
    });
    let mut counts = BTreeMap::new();
    for i in 0..deck::MINIMUM_CARDS {
        let c = halves[i % 2]
            .next()
            .or_else(|| halves[1 - i % 2].next())
            .unwrap();
        *counts.entry(c.id.clone()).or_default() += 1;
    }
    DeckDraft {
        id: format!("pair-{seed:x}"),
        name: format!("{}{}联合档案", colors[0], colors[1]),
        cards: counts
            .into_iter()
            .map(|(card_id, count)| DeckEntry { card_id, count })
            .collect(),
        description: String::new(),
        society_id: None,
        core_card_id: None,
        updated_at: String::new(),
        rules_version: catalog::RULES_VERSION.into(),
        card_pool_version: catalog::POOL_VERSION.into(),
        engine_version: catalog::ENGINE_VERSION.into(),
    }
}

fn target_value(g: &Game, c: &Card, region: usize) -> i64 {
    let icons = g.icons(c, region);
    let cost = if c.face_down {
        0
    } else {
        card(&c.definition).cost
    };
    i64::from(2 * cost + 4 * icons.influence + 2 * icons.combat + icons.investigation)
}

fn deploy_score(g: &Game, seat: usize, a: &Action) -> i64 {
    let Some(r) = a.region else { return 55 };
    let region = &g.regions[r];
    let team = g.team(seat);
    let id = a.card_id.as_deref().unwrap();
    let icons = if a.kind == "conceal" {
        Icons {
            influence: 1,
            ..Icons::default()
        }
    } else {
        let (c, _) = g.character_play_source(seat, id, false).unwrap();
        g.current_icons(&c, r)
    };
    let strength = |contest| {
        let counts = g.contest_counts(r, contest);
        i64::from(counts[team]) - i64::from(counts[1 - team])
    };
    let before = strength(2);
    let after = before + i64::from(icons.influence);
    let combat = strength(1) + i64::from(icons.combat);
    let d = card(&region.card.definition);
    let flips = before <= 0 && after > 0;
    let scores = after > 0
        && i64::from(region.influence[team]) + after >= i64::from(d.threshold.unwrap_or(0));
    let contested = region.cards.iter().any(|c| g.team(c.controller) != team);
    let danger = a.kind != "conceal" && combat < 0;
    54 + 26 * i64::from(flips && contested)
        + 18 * i64::from(region.cards.is_empty())
        + 25 * i64::from(scores && icons.influence > 0)
        + 4 * i64::from(d.points.unwrap_or(0))
        + 5 * i64::from(icons.influence)
        + 3 * i64::from(icons.combat)
        + i64::from(icons.investigation)
        + 6 * after.clamp(-3, 2)
        - 33 * i64::from(danger)
        - 12 * i64::from(region.skip)
}

fn priority(g: &Game, seat: usize, a: &Action) -> Option<i64> {
    let player = &g.players[seat];
    let mut score = match a.kind.as_str() {
        "deploy" | "conceal" => deploy_score(g, seat, a),
        "asset" => {
            let c = player
                .hand
                .iter()
                .find(|c| Some(&c.id) == a.card_id.as_ref())
                .unwrap();
            let d = card(&c.definition);
            let new_color = !player
                .assets
                .iter()
                .any(|c| card(&c.definition).color == d.color);
            150 + i64::from(d.cost.min(8)) + 5 * i64::from(new_color)
                - 5 * i64::from(d.kind == "character")
        }
        "reveal" => {
            let (r, c) = g.board(a.card_id.as_deref().unwrap()).unwrap();
            let d = card(&c.definition);
            let icons = d.permanent_icons.add(d.temporary_icons);
            let combat = g.contest_counts(r, 1);
            if icons.influence == 0
                && icons.combat + combat[g.team(seat)] < combat[1 - g.team(seat)]
            {
                return None;
            }
            45 + i64::from(icons.influence * 6 + icons.combat * 3 + icons.investigation)
        }
        "play" => 56,
        "activate" => 34,
        "privilege" => 28,
        "pass" => 0,
        _ => return None,
    };
    // Unclassified targeted abilities are spent only on opposing public objects.
    if let Some(id) = &a.target_id {
        let controller = if let Some((r, c)) = g.board(id) {
            score += target_value(g, c, r);
            Some(c.controller)
        } else {
            g.in_play(id)
                .map(|(_, c)| c.controller)
                .or_else(|| g.stack.iter().find(|s| s.id == *id).map(|s| s.controller))
                .or_else(|| {
                    g.players
                        .iter()
                        .find(|p| {
                            id == &format!("p{}", p.seat)
                                || id == &format!("society:p{}", p.seat)
                                || p.assets.iter().any(|c| c.id == *id)
                        })
                        .map(|p| p.seat)
                })
        };
        if controller.is_some_and(|s| g.team(s) == g.team(seat)) {
            return None;
        }
    }
    if let Some(costs) = &a.cost_selected {
        for id in costs {
            if let Some(c) = player
                .hand
                .iter()
                .find(|c| c.id == *id)
                .or_else(|| g.in_play(id).map(|(_, c)| c))
            {
                score -= i64::from(card(&c.definition).cost.min(8));
            }
        }
    }
    Some(score)
}

fn choice(g: &Game, seat: usize, ch: &Choice) -> Action {
    let mut a = Action {
        choice_id: Some(ch.id.clone()),
        ..Action::new("choose")
    };
    let mut options: Vec<_> = ch.options.iter().collect();
    let cost = |o: &ChoiceOption| {
        o.card
            .as_ref()
            .and_then(|c| c.effective_cost.or(c.cost))
            .unwrap_or(0)
    };
    let mut count = ch.min.unwrap_or(0);
    match ch.kind.as_str() {
        "guessCost" => a.option = Some("1".into()),
        "import20-xg20-number" => a.amount = Some(1),
        "order" | "investigation" => {
            options.sort_by_key(|o| cost(o));
            a.top = Some(options.iter().map(|o| o.id.clone()).collect());
            a.bottom = Some(vec![]);
        }
        "damage" => {
            options.sort_by_key(|o| {
                let (r, c) = g.board(&o.id).unwrap();
                std::cmp::Reverse(target_value(g, c, r))
            });
            let mut left = ch.amount.unwrap();
            let mut allocations = BTreeMap::new();
            for o in &options {
                let guard = left.min(g.current_guard(g.board(&o.id).unwrap().1));
                if guard > 0 {
                    allocations.insert(o.id.clone(), guard);
                    left -= guard;
                }
            }
            if left > 0 {
                *allocations.entry(options[0].id.clone()).or_default() += left;
            }
            a.allocations = Some(allocations);
        }
        _ => {
            match ch.kind.as_str() {
                "mulligan" | "discard" => {
                    options.sort_by_key(|o| std::cmp::Reverse(cost(o)));
                    if ch.kind == "mulligan" {
                        count = options.iter().take_while(|o| cost(o) > 2).count();
                    }
                }
                "showHand" => count = options.len(),
                "target" | "trigger" => {
                    let rank = |o: &ChoiceOption| {
                        g.board(&o.id).map_or(0, |(r, c)| {
                            if g.is_enemy(seat, c) {
                                1 + target_value(g, c, r)
                            } else {
                                -1 - target_value(g, c, r)
                            }
                        })
                    };
                    options.sort_by_key(|o| std::cmp::Reverse(rank(o)));
                    if options.first().is_some_and(|o| rank(o) > 0) {
                        count = count.max(1);
                    }
                }
                _ => options.sort_by_key(|o| cost(o)),
            }
            a.selected = Some(options.iter().take(count).map(|o| o.id.clone()).collect());
        }
    }
    a
}

pub fn action(g: &Game, seat: usize) -> Option<Action> {
    if g.status != "playing" {
        return None;
    }
    if let Some(p) = &g.pending {
        return (p.seat == seat).then(|| choice(g, seat, &p.choice));
    }
    if !g.can_fast(seat) || g.passed.contains(&seat) {
        return None;
    }
    let mut rng = Rng(g.seed ^ g.version.wrapping_mul(0xd1342543de82ef95));
    g.legal_actions(seat)
        .into_iter()
        .filter_map(|candidate| {
            let a = candidate.action;
            Some(((priority(g, seat, &a)?, rng.next()), a))
        })
        .max_by_key(|(rank, _)| *rank)
        .map(|(_, a)| a)
}

pub fn command(room: &RoomEnvelope, seat: usize) -> Option<RoomCommand> {
    if room.pacing.pause.is_some() {
        return None;
    }
    let selected = action(room, seat)?;
    let action = if let Some(w) = &room.pacing.window {
        let window_id = w.id.clone();
        match (w.members.get(&seat)?, selected.kind.as_str()) {
            (Decision::Undecided { .. }, "pass") => SessionAction::PassResponse { window_id },
            (Decision::Undecided { .. }, _) => SessionAction::BeginResponse {
                window_id,
                intent_id: format!("bot-{}", room.revision),
            },
            (Decision::Composing { intent_id }, "pass") => SessionAction::CancelAndPass {
                window_id,
                intent_id: intent_id.clone(),
            },
            (Decision::Composing { intent_id }, _) => SessionAction::SubmitResponse {
                window_id,
                intent_id: intent_id.clone(),
                action: selected,
            },
            (Decision::Passed, _) => return None,
        }
    } else {
        selected.into()
    };
    Some(RoomCommand {
        command_id: format!("bot-{seat}-{}", room.revision),
        expected_version: room.revision,
        action,
    })
}

#[cfg(all(test, not(feature = "society-fixtures")))]
mod tests {
    use super::*;

    #[test]
    fn seeded_seats_submit_deterministic_legal_room_commands() {
        let mut game = Game::new_with_deck(
            "bot".into(),
            "TEST".into(),
            "teams".into(),
            "甲".into(),
            deck(0),
            0xfeed,
        )
        .unwrap();
        for seat in 1..4 {
            game.join_with_deck(seat.to_string(), deck(seat)).unwrap();
        }
        for seat in 0..4 {
            game.apply(seat, Action::new("ready")).unwrap();
        }
        game.apply(0, Action::new("start")).unwrap();
        let mut room = RoomEnvelope::from_game(game);
        for _ in 0..160 {
            if room.status == "finished" {
                break;
            }
            let (seat, cmd) = (0..4)
                .find_map(|seat| command(&room, seat).map(|c| (seat, c)))
                .unwrap();
            assert_eq!(Some(&cmd), command(&room, seat).as_ref());
            let next = room.transition(seat, Some(cmd), 0).unwrap();
            assert_eq!(next.outcome, "accepted", "{:?}", next.error_message);
            room = serde_json::from_str(&next.state).unwrap();
        }
    }
}
