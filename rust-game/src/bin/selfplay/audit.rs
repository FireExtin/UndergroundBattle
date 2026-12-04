use super::{setup, Result};
use hegemony_server::room::{RoomEnvelope, SessionEvent};
use serde::Deserialize;
use std::io;

#[derive(Deserialize)]
struct Log {
    initial: String,
    journal: Vec<Entry>,
    fixture: Option<u64>,
}
#[derive(Deserialize)]
enum Entry {
    JoinWithDeck { name: String, deck_draft: hegemony_server::deck::DeckDraft },
    SessionEvents { events: Vec<SessionEvent> },
}

pub fn replay() -> Result<()> {
    let log: Log = serde_json::from_reader(io::stdin().lock()).map_err(|e| e.to_string())?;
    let mut room = RoomEnvelope::from_persisted(&log.initial)?;
    for entry in log.journal {
        match entry {
            Entry::JoinWithDeck { name, deck_draft } => {
                room.game.join_with_deck(name, deck_draft)?;
                room.revision = room.game.version;
            }
            Entry::SessionEvents { events } => room = room.replay_events(&events)?,
        }
        if Some(room.revision) == log.fixture {
            setup::mix_world(&mut room.game);
        }
    }
    let views = (0..room.players.len())
        .map(|s| room.view(s, room.pacing.last_server_now_ms))
        .collect::<Vec<_>>();
    println!("{}", serde_json::to_string(&views).unwrap());
    Ok(())
}
