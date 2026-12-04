//! Lobby seating and quick-match admission shared by SQLite and D1.
use crate::{
    bot,
    deck::{self, DeckDraft},
    engine::RuleResult,
    model::{Game, Player},
    room::{RoomCommand, RoomEnvelope},
};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SeatKind {
    #[default]
    Human,
    Bot,
    Vacant,
}
impl SeatKind {
    pub fn human(&self) -> bool {
        *self == Self::Human
    }
}

#[derive(Deserialize)]
#[serde(untagged)]
pub enum MatchDeck {
    Id(String),
    Draft(DeckDraft),
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MatchRequest {
    pub mode: String,
    pub deck: MatchDeck,
    pub name: String,
    pub allow_bots: bool,
    pub bot_after_seconds: u32,
    pub ticket: Option<String>,
}

#[derive(Serialize, Deserialize)]
pub struct Entrant {
    name: String,
    deck_id: String,
    deck: DeckDraft,
}
impl MatchRequest {
    pub fn entrant(self, seed: u64) -> RuleResult<Entrant> {
        if !matches!(self.mode.as_str(), "duel" | "teams") {
            return Err("请选择双人或四人模式".into());
        }
        let name = self.name.trim().to_owned();
        if name.is_empty() || name.chars().count() > 40 {
            return Err("昵称长度须为1至40字".into());
        }
        let (deck_id, deck) = match self.deck {
            MatchDeck::Id(id) if id == "random" => {
                ("custom".into(), deck::validate(bot::deck(seed))?)
            }
            MatchDeck::Id(id) => {
                let draft = deck::preset(&id)?;
                (id, draft)
            }
            MatchDeck::Draft(draft) => ("custom".into(), deck::validate(draft)?),
        };
        Ok(Entrant {
            name,
            deck_id,
            deck,
        })
    }
}
fn bot_player(seat: usize, seed: u64) -> RuleResult<Player> {
    let name = ["抄录员·甲", "档案员·乙", "守夜人·丙", "译码员·丁"][seat];
    let mut player = Player::new(seat, name.into(), "custom".into());
    player.seat_kind = SeatKind::Bot;
    player.ready = true;
    player.deck_snapshot = Some(deck::validate(bot::deck(seed.wrapping_add(seat as u64)))?);
    Ok(player)
}
fn vacant(seat: usize) -> Player {
    let mut p = Player::new(seat, String::new(), String::new());
    p.seat_kind = SeatKind::Vacant;
    p
}
impl Game {
    pub(crate) fn next_lobby_seat(&self) -> RuleResult<usize> {
        let seat = self
            .players
            .iter()
            .position(|p| p.seat_kind == SeatKind::Vacant)
            .unwrap_or(self.players.len());
        if self.status != "lobby" || seat == self.capacity() {
            return Err("房间已开始或座位已满".into());
        }
        Ok(seat)
    }
    pub(crate) fn seat_player(&mut self, player: Player) {
        let seat = player.seat;
        while self.players.len() < seat {
            self.players.push(vacant(self.players.len()));
        }
        if seat == self.players.len() {
            self.players.push(player);
        } else {
            self.players[seat] = player;
        }
    }
    pub(crate) fn set_bot(&mut self, host: usize, seat: usize, occupied: bool) -> RuleResult<()> {
        if host != 0 || self.status != "lobby" {
            return Err("仅房主可在等待页安排人机".into());
        }
        if seat >= self.capacity() {
            return Err("座位超出当前人数".into());
        }
        let kind = self
            .players
            .get(seat)
            .map_or(SeatKind::Vacant, |p| p.seat_kind);
        let player = match (occupied, kind) {
            (true, SeatKind::Vacant) => bot_player(seat, self.seed)?,
            (false, SeatKind::Bot) => vacant(seat),
            _ => return Err("请选择空席邀请人机，或选择人机席位请离".into()),
        };
        let message = if occupied {
            format!("{} 入座", player.name)
        } else {
            format!("{} 离席", self.players[seat].name)
        };
        self.seat_player(player);
        self.note(message);
        Ok(())
    }
}
pub fn open(
    id: String,
    invite: String,
    mode: String,
    entrants: Vec<Entrant>,
    seed: u64,
) -> RuleResult<RoomEnvelope> {
    let mut seats = entrants.into_iter().enumerate().map(|(seat, e)| {
        let mut p = Player::new(seat, e.name, e.deck_id);
        p.ready = true;
        p.deck_snapshot = Some(e.deck);
        p
    });
    let mut g = Game::new_lobby(id, invite, mode, seats.next().unwrap(), seed)?;
    g.players.extend(seats);
    for seat in g.players.len()..g.capacity() {
        g.players.push(bot_player(seat, seed)?);
    }
    let decks = g
        .players
        .iter_mut()
        .map(|p| p.deck_snapshot.take().unwrap())
        .collect();
    g.start_validated_decks(decks)?;
    g.drive()?;
    Ok(RoomEnvelope::from_game(g))
}
pub fn next_bot(room: &RoomEnvelope) -> Option<(usize, RoomCommand)> {
    if room.status != "playing" || room.pacing.pause.is_some() {
        return None;
    }
    if let Some(p) = &room.pending {
        return (room.players[p.seat].seat_kind == SeatKind::Bot)
            .then(|| (p.seat, bot::command(room, p.seat).unwrap()));
    }
    let eligible = |p: &&Player| room.can_fast(p.seat) && !room.passed.contains(&p.seat);
    if room
        .players
        .iter()
        .filter(eligible)
        .any(|p| p.seat_kind == SeatKind::Human)
    {
        return None;
    }
    room.players
        .iter()
        .filter(eligible)
        .find_map(|p| bot::command(room, p.seat).map(|cmd| (p.seat, cmd)))
}
