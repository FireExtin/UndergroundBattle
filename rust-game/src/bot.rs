//! Deterministic seat policy shared by both room hosts and native selfplay.
use crate::rules::{self, Op};
use crate::{
    catalog::{self, card, DeckEntry},
    deck::{self, DeckDraft},
    model::{Action, Card, Choice, ChoiceOption, Game, Icons, Window},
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

/// Bot and "随机双色" decks: the curated two-colour presets where one exists, otherwise a random pair deck.
pub fn deck(seed: u64) -> DeckDraft {
    if let Some(id) = ["rb-sacrifice", "bg-suppression"].get((seed % 4) as usize) {
        return deck::preset(id).unwrap();
    }
    let colors = [["红", "黑"], ["蓝", "灰"], ["黄", "绿"], ["白", "紫"]][(seed % 4) as usize];
    let mut rng = Rng(seed);
    let all = &catalog::catalog().cards;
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
                std::iter::repeat_n(c, c.deck_copy_limit.unwrap_or(3).min(3))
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
    let markers = i64::from(region.influence[team]) - i64::from(region.influence[1 - team]);
    let threshold = i64::from(d.threshold.unwrap_or(3));
    let points = i64::from(
        d.points
            .unwrap_or(0)
            .saturating_sub(u32::from(region.destroyed)),
    );
    let progress = |net: i64| (markers + net).clamp(-threshold, threshold);
    let gain = progress(after) - progress(before);
    let scores = markers + after >= threshold && markers + before < threshold;
    let contested = region.cards.iter().any(|c| g.is_enemy(seat, c));
    let danger = a.kind != "conceal" && combat < 0;
    55 + 22 * i64::from(flips && contested)
        + 14 * i64::from(region.cards.is_empty())
        + (20 * points * gain / threshold)
        + 25 * i64::from(scores)
        + 6 * i64::from(icons.investigation > 0 && strength(0) <= 0)
        + 12 * i64::from(combat > 0 && strength(1) <= 0 && contested)
        + 4 * i64::from(icons.influence)
        + 2 * i64::from(icons.combat)
        - 40 * i64::from(danger)
        - 20 * i64::from(region.skip)
}

fn disaster_payment(g: &Game, seat: usize, markers: usize) -> usize {
    let resources = g.resources(seat);
    g.players[seat]
        .hand
        .iter()
        .filter(|c| rules::CardFilter::JC055Disaster.matches(card(&c.definition)))
        .map(|c| g.effective_cost(seat, c).saturating_sub(resources) as usize)
        .filter(|&needed| needed > 0 && needed <= markers)
        .min()
        .unwrap_or(0)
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
            let economy = match player.assets.len() {
                0..=2 => 130,
                3..=5 if player.hand.len() > 2 => 85,
                _ => 16,
            };
            if player.hand.len() == 1 && d.kind == "character" && !player.assets.is_empty() {
                return None;
            }
            economy + i64::from(d.cost.min(8)) + 10 * i64::from(new_color)
                - 65 * i64::from(d.kind == "character" && !player.assets.is_empty())
        }
        "reveal" => {
            let (r, c) = g.board(a.card_id.as_deref().unwrap()).unwrap();
            let mut shown = c.clone();
            shown.face_down = false;
            let icons = g.current_icons(&shown, r);
            let combat = g.contest_counts(r, 1);
            let investigator = g.contest_counts(r, 0);
            let team = g.team(seat);
            let kills = icons.combat + combat[team] > combat[1 - team]
                && g.regions[r]
                    .cards
                    .iter()
                    .any(|c| !c.face_down && g.is_enemy(seat, c));
            if icons.influence < 2
                && !g.has_renown(&shown)
                && !kills
                && !(icons.influence > 0
                    && icons.investigation + investigator[team] > investigator[1 - team]
                    && investigator[team] <= investigator[1 - team])
            {
                return None;
            }
            45 + i64::from(icons.influence * 6 + icons.combat * 3 + icons.investigation)
        }
        "play" | "activate" => {
            // Keep money and ready characters for the team's deployment and contests.
            let early = matches!(g.window, Some(Window::Prepare | Window::Draw))
                || matches!(g.window,Some(Window::Action(t)) if t == g.first_team && t != g.team(seat));
            if early && a.target_id.is_none() && g.stack.is_empty() {
                return None;
            }
            if a.kind == "activate" && a.target_id.is_none() {
                let source = a
                    .card_id
                    .as_deref()
                    .and_then(|id| g.in_play(id))
                    .map(|(_, c)| c);
                if source.is_none_or(|c| {
                    !crate::rules::definition(&c.definition)
                        .abilities
                        .iter()
                        .any(|ability| {
                            Some(&ability.key) == a.ability_id.as_ref()
                                && match ability.costs.as_slice() {
                                    [] => false,
                                    [rules::Cost::JC055RemoveTime] => {
                                        disaster_payment(g, seat, g.jc055_time_options(seat).len()) > 0
                                    }
                                    _ => true,
                                }
                        })
                }) {
                    return None;
                }
            }
            if a.kind == "play" {
                40
            } else {
                12
            }
        }
        "privilege" => match g.window {
            Some(Window::Before(_, 2)) => 100,
            Some(Window::Before(r, 1))
                if g.regions[r]
                    .cards
                    .iter()
                    .any(|c| !c.face_down && g.is_enemy(seat, c)) =>
            {
                48
            }
            _ => return None,
        },
        "pass" => 0,
        _ => return None,
    };
    if let Some(id) = &a.target_id {
        let source = a.card_id.as_ref().and_then(|id| {
            player
                .hand
                .iter()
                .find(|c| c.id == *id)
                .or_else(|| g.in_play(id).map(|(_, c)| c))
        });
        let helps_target = source.is_some_and(|c| {
            let rules = rules::definition(&c.definition);
            (a.kind == "play"
                && rules.attachment.as_ref().is_some_and(|host| {
                    host.host.equipment_host
                        || host.host_icons != Icons::default()
                        || host.host_barrier
                        || host.host_defense_bonus > 0
                }))
                || rules.abilities.iter().any(|ability| {
                    Some(&ability.key) == a.ability_id.as_ref()
                        && ability.ops.iter().any(|op| {
                            matches!(
                                op,
                                Op::HealWounds(_)
                                    | Op::WM040Heal
                                    | Op::BQ045Shield
                                    | Op::BQ059EntryShield
                            )
                        })
                })
        });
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
        if controller.and_then(|s| g.controller_team(s)).is_some_and(|team| (team == g.team(seat)) != helps_target) {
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
            let (top, bottom): (Vec<_>, Vec<_>) = options.into_iter().partition(|o| {
                o.card.as_ref().is_some_and(|c| c.kind == "character")
                    || cost(o) <= g.resources(seat)
            });
            a.top = Some(top.iter().map(|o| o.id.clone()).collect());
            a.bottom = Some(bottom.iter().map(|o| o.id.clone()).collect());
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
            for o in &options {
                if left == 0 {
                    break;
                }
                let (r, c) = g.board(&o.id).unwrap();
                let lethal = g
                    .defense(c, r)
                    .saturating_sub(c.damage + allocations.get(&o.id).copied().unwrap_or(0));
                let used = left.min(lethal);
                if used > 0 {
                    *allocations.entry(o.id.clone()).or_default() += used;
                    left -= used;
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
                        count = {
                            options.retain(|o| {
                                !o.card
                                    .as_ref()
                                    .is_some_and(|c| c.kind == "character" && cost(o) <= 3)
                            });
                            options.len()
                        };
                    }
                }
                "showHand" => count = options.len(),
                "jc055-time-payment" => count = disaster_payment(g, seat, options.len()),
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
                    if options
                        .first()
                        .is_some_and(|o| rank(o) > 0 || o.id == "accept")
                    {
                        count = count.max(1);
                    }
                }
                _ => options.sort_by_key(|o| {
                    let enemy = g.board(&o.id).filter(|(_, c)| g.is_enemy(seat, c));
                    (
                        std::cmp::Reverse(enemy.map(|(r, c)| target_value(g, c, r))),
                        cost(o),
                    )
                }),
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
        command_id: format!("bot:{seat}:{}", room.revision),
        expected_version: room.revision,
        action,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn independent_encounter_does_not_contest_a_bots_deployment() {
        use crate::unit_support::{field, game, held};
        let mut g = game();
        field(&mut g, "JC125", 0);
        let a = Action { card_id: Some(held(&mut g, "JC125", 0)), region: Some(0), ..Action::new("conceal") };
        let score = deploy_score(&g, 0, &a);
        field(&mut g, "DQXQZY03", crate::encounter::INDEPENDENT);
        assert_eq!(deploy_score(&g, 0, &a), score);
        field(&mut g, "JC125", 2);
        assert!(deploy_score(&g, 0, &a) > score);
    }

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
