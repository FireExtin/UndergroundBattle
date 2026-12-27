use super::*;
use serde_json::{Map, Value};

#[derive(Serialize, Deserialize)]
pub enum Journal {
    Join {
        name: String,
        deck_id: String,
    },
    JoinWithDeck {
        name: String,
        deck_draft: crate::deck::DeckDraft,
    },
    SessionEvents {
        events: Vec<SessionEvent>,
        #[serde(rename = "practiceBefore", skip_serializing_if = "Option::is_none")]
        practice_before: Option<String>,
        #[serde(rename = "arenaFinish", skip_serializing_if = "Option::is_none")]
        arena_finish: Option<String>,
    },
}

impl RoomEnvelope {
    pub fn require_finished(&self) -> RuleResult<()> {
        if self.status != "finished" {
            return Err("对局结束后才可回放".into());
        }
        Ok(())
    }

    pub fn replay_entry(mut self, entry: Journal) -> RuleResult<Self> {
        match entry {
            Journal::Join { name, deck_id } => {
                self.game.join(name, deck_id)?;
            }
            Journal::JoinWithDeck { name, deck_draft } => {
                self.game.join_with_deck(name, deck_draft)?;
            }
            Journal::SessionEvents { events, .. } => return self.replay_events(&events),
        }
        self.revision = self.game.version;
        Ok(self)
    }

    fn replay_board(&self) -> Map<String, Value> {
        let mut view = self.spectator_view(self.pacing.last_server_now_ms);
        view.game.invite_code.clear();
        view.game.log.clear();
        view.game.chronicle = None;
        view.game.revealed_hands = self
            .players
            .iter()
            .map(|p| RevealedHandView {
                player_id: player_id(p.seat),
                cards: p
                    .hand
                    .iter()
                    .map(|c| self.game.card_view(c, p.seat, None, None))
                    .collect(),
            })
            .collect();
        let hidden = self
            .regions
            .iter()
            .flat_map(|r| &r.cards)
            .chain(self.attachments.iter().map(|a| &a.card))
            .chain(self.sealed_cards.iter().map(|s| &s.card))
            .chain(self.bq095_headquarters.iter().flat_map(|h| &h.cards))
            .chain(self.core_zones.iter().flat_map(|z| &z.card))
            .filter(|c| c.face_down)
            .chain(self.players.iter().flat_map(|p| &p.assets));
        let faces: Vec<_> = hidden
            .map(|c| {
                self.game
                    .card_view(&c.revealed_face(), c.controller, None, None)
            })
            .collect();
        let mut board = std::mem::take(serde_json::json!(view).as_object_mut().unwrap());
        board.insert("faces".into(), serde_json::json!(faces));
        board
    }
}

// Store changes to top-level view fields. The chronicle is shared across all steps.
pub fn frames(initial: &str, entries: Vec<String>) -> RuleResult<Value> {
    let mut room = RoomEnvelope::from_persisted(initial)?;
    let mut frames = Vec::new();
    let mut previous = Map::new();
    for entry in std::iter::once(None).chain(entries.into_iter().map(Some)) {
        if let Some(entry) = entry {
            if room.status == "finished" {
                previous.clear();
                frames.clear();
            }
            room = room.replay_entry(serde_json::from_str(&entry).map_err(|e| e.to_string())?)?;
        }
        if room.status == "lobby" {
            continue;
        }
        let board = room.replay_board();
        let mut changes = Map::new();
        for (key, value) in &board {
            if previous.get(key) != Some(value) {
                changes.insert(key.clone(), value.clone());
            }
        }
        for key in previous.keys().filter(|key| !board.contains_key(*key)) {
            changes.insert(key.clone(), Value::Null);
        }
        frames.push(Value::Object(changes));
        previous = board;
    }
    let mut result = serde_json::json!({"chronicle":room.chronicle});
    result["frames"] = Value::Array(frames);
    Ok(result)
}
