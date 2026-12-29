//! Deterministic seat policy shared by both room hosts and native selfplay.
pub(crate) mod master;
#[cfg(feature = "bot-eval")]
pub mod nn;
#[cfg(not(feature = "bot-eval"))]
pub(crate) mod nn;
mod policy;
#[cfg(feature = "bot-eval")]
mod legacy;
#[cfg(feature = "bot-eval")]
pub use legacy::action as legacy_action;
#[cfg(feature = "bot-eval")]
pub use master::{search as master_search, Budget as MasterBudget, SearchTrace};
#[cfg(feature = "bot-eval")]
pub use nn::{Model as NnModel, train as nn_train};
use crate::{
    catalog::{self, DeckEntry},
    deck::{self, DeckDraft},
    model::{Action, Game},
    room::{Decision, RoomCommand, RoomEnvelope, SessionAction},
};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Difficulty {
    #[default]
    Standard,
    Master,
}

impl Difficulty {
    pub fn standard(&self) -> bool {
        *self == Self::Standard
    }
}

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

/// The four curated presets used by bots and “随机双色”.
pub fn deck(seed: u64) -> DeckDraft {
    let presets = [
        "rb-sacrifice", "bg-suppression", "yg-xeno-hunters", "wp-spirit-renown",
    ];
    deck::preset(presets[(seed % presets.len() as u64) as usize]).unwrap()
}

fn pair_deck(seed: u64, colors: [&str; 2]) -> DeckDraft {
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

fn deck_colors(cards: &[DeckEntry]) -> BTreeSet<&'static str> {
    cards.iter().map(|e| catalog::card(&e.card_id).color.as_str())
        .filter(|&color| color != "中立").collect()
}

pub(crate) fn practice_deck(human: &DeckDraft, rng: &mut Rng) -> DeckDraft {
    const COLORS: [&str; 8] = ["红", "黑", "蓝", "灰", "黄", "绿", "白", "紫"];
    let human = deck_colors(&human.cards);
    let presets: Vec<_> = catalog::catalog().decks.iter()
        .filter(|d| deck_colors(&d.cards) != human).collect();
    let pairs: Vec<_> = COLORS.iter().enumerate().flat_map(|(i, &first)|
        COLORS[i+1..].iter().map(move |&second| [first, second]))
        .filter(|&pair| BTreeSet::from(pair) != human).collect();
    let pick = rng.index(presets.len() + pairs.len());
    if let Some(preset) = presets.get(pick) {
        deck::preset(&preset.id).unwrap()
    } else {
        pair_deck(rng.next(), pairs[pick - presets.len()])
    }
}

pub fn action(g: &Game, seat: usize) -> Option<Action> {
    action_with_difficulty(g, seat, g.players[seat].bot_difficulty)
}

pub fn action_with_difficulty(g: &Game, seat: usize, difficulty: Difficulty) -> Option<Action> {
    action_with_difficulty_and_trace(g, seat, difficulty).map(|(a, _)| a)
}

pub fn action_with_difficulty_and_trace(
    g: &Game,
    seat: usize,
    difficulty: Difficulty,
) -> Option<(Action, Option<master::SearchTrace>)> {
    let acting = g.pending.as_ref().map_or_else(
        || g.can_fast(seat) && !g.passed.contains(&seat),
        |p| p.seat == seat,
    );
    if !acting {
        return None;
    }
    match difficulty {
        Difficulty::Standard => policy::choose(&g.view(seat)).map(|a| (a, None)),
        Difficulty::Master => master::choose_with_trace(g, seat),
    }
}

pub fn command(room: &RoomEnvelope, seat: usize) -> Option<RoomCommand> {
    command_with_trace(room, seat).map(|(c, _, _)| c)
}

pub fn command_with_trace(
    room: &RoomEnvelope,
    seat: usize,
) -> Option<(RoomCommand, Action, Option<master::SearchTrace>)> {
    if room.pacing.pause.is_some() {
        return None;
    }
    let (selected, trace) =
        action_with_difficulty_and_trace(room, seat, room.players[seat].bot_difficulty)?;
    let raw = selected.clone();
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
    Some((
        RoomCommand {
            command_id: format!("bot:{seat}:{}", room.revision),
            expected_version: room.revision,
            action,
        },
        raw,
        trace,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn practice_picks_presets_and_pairs_with_different_non_neutral_colors() {
        let mut human = deck::preset("responders").unwrap();
        human.id = "custom-red-black".into();
        let colors = deck_colors(&human.cards);
        assert_eq!(colors, BTreeSet::from(["红", "黑"]));
        let mut presets = BTreeSet::new();
        let mut pairs = BTreeSet::new();
        let mut rng = Rng(37);
        for _ in 0..128 {
            let pick = practice_deck(&human, &mut rng);
            let picked_colors = deck_colors(&pick.cards);
            assert_ne!(picked_colors, colors);
            if catalog::deck(&pick.id).is_some() {
                presets.insert(pick.id);
            } else {
                assert_eq!(picked_colors.len(), 2);
                deck::validate(pick).unwrap();
                pairs.insert(picked_colors);
            }
        }
        assert!(presets.contains("yg-xeno-hunters") && presets.contains("wp-spirit-renown"));
        assert!(pairs.len() > 4);
    }

    #[test]
    fn practice_room_uses_a_separate_draw_for_every_bot_seat() {
        let seats = |choice: Option<&str>| {
            let request = serde_json::from_value::<crate::matchmaking::MatchRequest>(serde_json::json!({
                "name": "陪练", "mode": "teams", "deck": "responders",
                "botDeck": choice, "allowBots": true, "botAfterSeconds": 0,
            })).unwrap();
            let room = crate::matchmaking::open("practice".into(), "LOCAL".into(), "teams".into(),
                vec![request.entrant(37).unwrap()], 37).unwrap();
            room.players.iter().map(|p| deck_colors(&p.deck_snapshot.as_ref().unwrap().cards)).collect::<Vec<_>>()
        };
        let colors = seats(None);
        assert_eq!(colors, seats(Some("random")));
        assert!(colors[1..].iter().all(|pair| pair != &colors[0]));
        assert!(colors[1..].iter().collect::<BTreeSet<_>>().len() > 1);
    }

    #[test]
    fn hunters_and_spirits_finish_a_bot_duel() {
        let seed = 2;
        let request = serde_json::from_value::<crate::matchmaking::MatchRequest>(serde_json::json!({
            "name": "猎人", "mode": "duel", "deck": "random", "allowBots": true, "botAfterSeconds": 30,
        })).unwrap();
        let mut game = crate::matchmaking::open(
            "presets".into(), "LOCAL".into(), "duel".into(), vec![request.entrant(seed).unwrap()], seed,
        ).unwrap().game;
        assert_eq!(game.players[0].deck_snapshot.as_ref().unwrap().id, "yg-xeno-hunters");
        assert_eq!(game.players[1].deck_snapshot.as_ref().unwrap().id, "wp-spirit-renown");
        for _ in 0..2000 {
            if game.status == "finished" {
                break;
            }
            let seat = game.pending.as_ref().map_or(game.priority_team, |p| p.seat);
            game.apply(seat, action(&game, seat).unwrap()).unwrap();
        }
        assert_eq!(game.status, "finished");
        assert!(game.winner_team.is_some());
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
