//! Deterministic seat policy shared by both room hosts and native selfplay.
mod policy;
#[cfg(feature = "bot-eval")]
mod legacy;
#[cfg(feature = "bot-eval")]
pub use legacy::action as legacy_action;
use crate::{
    catalog::{self, DeckEntry},
    deck::{self, DeckDraft},
    model::{Action, Game},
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

pub fn action(g: &Game, seat: usize) -> Option<Action> {
    let acting = g.pending.as_ref().map_or_else(
        || g.can_fast(seat) && !g.passed.contains(&seat),
        |p| p.seat == seat,
    );
    if !acting {
        return None;
    }
    policy::choose(&g.view(seat))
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
