//! Lobby seating and quick-match admission shared by SQLite and D1.
use crate::{
    bot, catalog,
    deck::{self, DeckDraft},
    engine::RuleResult,
    model::{Game, Player},
    room::{RoomCommand, RoomEnvelope, SessionAction},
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
    pub bot_deck: Option<MatchDeck>,
    #[serde(default)]
    pub bot_difficulty: Option<bot::Difficulty>,
    pub name: String,
    pub allow_bots: bool,
    pub bot_after_seconds: u32,
    pub ticket: Option<String>,
    #[serde(default)]
    pub game_seed: Option<u64>,
    #[serde(default)]
    pub my_seat: Option<usize>,
    #[serde(default)]
    pub first_team: Option<usize>,
}

#[derive(Serialize, Deserialize)]
pub struct Entrant {
    name: String,
    deck_id: String,
    deck: DeckDraft,
    #[serde(skip_serializing_if = "Option::is_none")]
    bot_deck: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    bot_deck_draft: Option<DeckDraft>,
    #[serde(default, skip_serializing_if = "bot::Difficulty::standard")]
    bot_difficulty: bot::Difficulty,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub game_seed: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub my_seat: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub first_team: Option<usize>,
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
                ("custom".into(), bot::deck(seed))
            }
            MatchDeck::Id(id) => {
                let draft = deck::preset(&id)?;
                (id, draft)
            }
            MatchDeck::Draft(draft) => ("custom".into(), deck::validate(draft)?),
        };
        let (bot_deck, bot_deck_draft) = if self.allow_bots && self.bot_after_seconds == 0 {
            match self.bot_deck {
                None => (Some("random".into()), None),
                Some(MatchDeck::Id(id)) => {
                    if id != "random" && catalog::deck(&id).is_none() {
                        return Err("未知人机预组".into());
                    }
                    (Some(id), None)
                }
                Some(MatchDeck::Draft(draft)) => {
                    (Some("custom".into()), Some(deck::validate(draft)?))
                }
            }
        } else {
            (None, None)
        };
        let bot_difficulty = self.bot_difficulty.unwrap_or_default();
        let capacity = if self.mode == "duel" { 2 } else { 4 };
        if let Some(seat) = self.my_seat {
            if seat >= capacity {
                return Err("指定座位超出模式人数上限".into());
            }
        }
        if let Some(ft) = self.first_team {
            if ft > 1 {
                return Err("指定先手队伍须为 0 或 1".into());
            }
        }
        Ok(Entrant {
            name,
            deck_id,
            deck,
            bot_deck,
            bot_deck_draft,
            bot_difficulty,
            game_seed: self.game_seed,
            my_seat: self.my_seat,
            first_team: self.first_team,
        })
    }
}
fn bot_player(seat: usize, deck_id: &str, deck: DeckDraft, difficulty: bot::Difficulty) -> Player {
    let name = match difficulty {
        bot::Difficulty::Standard => ["抄录员·甲", "档案员·乙", "守夜人·丙", "译码员·丁"][seat],
        bot::Difficulty::Master => ["大师·甲", "大师·乙", "大师·丙", "大师·丁"][seat],
    };
    let mut player = Player::new(seat, name.into(), deck_id.into());
    player.seat_kind = SeatKind::Bot;
    player.bot_difficulty = difficulty;
    player.ready = true;
    player.deck_snapshot = Some(deck);
    player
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
            (true, SeatKind::Vacant) => bot_player(
                seat,
                "custom",
                bot::deck(self.seed.wrapping_add(seat as u64)),
                bot::Difficulty::Standard,
            ),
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
pub fn entrant_seat(entrants: &[Entrant], idx: usize) -> usize {
    if entrants.len() == 1 {
        entrants[0].my_seat.unwrap_or(0)
    } else {
        idx
    }
}
pub fn open(
    id: String,
    invite: String,
    mode: String,
    entrants: Vec<Entrant>,
    seed: u64,
) -> RuleResult<RoomEnvelope> {
    let practice = entrants[0].bot_deck.clone();
    let practice_draft = entrants[0].bot_deck_draft.clone();
    let bot_difficulty = entrants
        .iter()
        .map(|e| e.bot_difficulty)
        .find(|d| *d == bot::Difficulty::Master)
        .unwrap_or(bot::Difficulty::Standard);
    let solo_practice = entrants.len() == 1 && practice.is_some();
    let seed = if solo_practice {
        entrants[0].game_seed.unwrap_or(seed)
    } else {
        seed
    };
    let first_team_override = if solo_practice {
        entrants[0].first_team
    } else {
        None
    };
    let target_seat = if solo_practice {
        entrants[0].my_seat.unwrap_or(0)
    } else {
        0
    };
    let mut g = if solo_practice && target_seat > 0 {
        let e = entrants.into_iter().next().unwrap();
        let human_deck = e.deck.clone();
        let mut rng = bot::Rng(seed);
        let make_bot = |seat: usize, rng: &mut bot::Rng| -> RuleResult<Player> {
            Ok(match (practice.as_deref(), practice_draft.as_ref()) {
                (_, Some(draft)) => bot_player(seat, "custom", draft.clone(), bot_difficulty),
                (Some("random"), None) => {
                    let deck = bot::practice_deck(&human_deck, rng);
                    let id = catalog::deck(&deck.id).map_or("custom", |d| d.id.as_str());
                    bot_player(seat, id, deck, bot_difficulty)
                }
                (Some(id), None) => bot_player(seat, id, deck::preset(id)?, bot_difficulty),
                (None, None) => bot_player(
                    seat,
                    "custom",
                    bot::deck(seed.wrapping_add(seat as u64)),
                    bot_difficulty,
                ),
            })
        };
        let p0 = make_bot(0, &mut rng)?;
        let mut g = Game::new_lobby(id, invite, mode, p0, seed)?;
        let cap = g.capacity();
        for seat in 1..cap {
            if seat == target_seat {
                let mut p = Player::new(seat, e.name.clone(), e.deck_id.clone());
                p.ready = true;
                p.deck_snapshot = Some(e.deck.clone());
                g.players.push(p);
            } else {
                g.players.push(make_bot(seat, &mut rng)?);
            }
        }
        g
    } else {
        let mut seats = entrants.into_iter().enumerate().map(|(seat, e)| {
            let mut p = Player::new(seat, e.name, e.deck_id);
            p.ready = true;
            p.deck_snapshot = Some(e.deck);
            p
        });
        let mut g = Game::new_lobby(id, invite, mode, seats.next().unwrap(), seed)?;
        g.players.extend(seats);
        let mut rng = bot::Rng(seed);
        for seat in g.players.len()..g.capacity() {
            let player = match (practice.as_deref(), practice_draft.as_ref()) {
                (_, Some(draft)) => bot_player(seat, "custom", draft.clone(), bot_difficulty),
                (Some("random"), None) => {
                    let deck = bot::practice_deck(g.players[0].deck_snapshot.as_ref().unwrap(), &mut rng);
                    let id = catalog::deck(&deck.id).map_or("custom", |d| d.id.as_str());
                    bot_player(seat, id, deck, bot_difficulty)
                }
                (Some(id), None) => bot_player(seat, id, deck::preset(id)?, bot_difficulty),
                (None, None) => bot_player(
                    seat,
                    "custom",
                    bot::deck(seed.wrapping_add(seat as u64)),
                    bot_difficulty,
                ),
            };
            g.players.push(player);
        }
        g
    };
    let decks = g
        .players
        .iter_mut()
        .map(|p| p.deck_snapshot.take().unwrap())
        .collect();
    g.start_validated_decks_with_first_team(decks, first_team_override)?;
    g.drive()?;
    let mut room = RoomEnvelope::from_game(g);
    if solo_practice { room.practice = Some(Default::default()); }
    Ok(room)
}
pub fn next_bot(room: &RoomEnvelope) -> Option<(usize, RoomCommand)> {
    next_bot_with_trace(room).map(|(s, c, _, _)| (s, c))
}

pub fn next_bot_decision(room: &RoomEnvelope) -> Option<(usize, RoomCommand, Option<serde_json::Value>)> {
    let (seat, command, action, search) = next_bot_with_trace(room)?;
    let trace = (!matches!(&command.action, SessionAction::BeginResponse { .. })
        && room.players[seat].bot_difficulty == bot::Difficulty::Master).then(|| {
        let view = room.game.view(seat);
        let decision_type = if view.pending_choice.is_some() {
            "choice"
        } else if room.pacing.window.is_some() {
            "response"
        } else {
            "action"
        };
        let index = view.legal_actions.iter().position(|legal| legal.action == action);
        serde_json::json!({
            "roomId": room.game.room_id,
            "version": room.revision,
            "seat": seat,
            "team": room.game.team(seat),
            "decisionType": decision_type,
            "view": view,
            "legalActions": view.legal_actions,
            "chosenAction": action,
            "chosenIndex": index,
            "executedIndex": index,
            "accepted": true,
            "fallback": false,
            "search": search,
        })
    });
    Some((seat, command, trace))
}

fn next_bot_with_trace(
    room: &RoomEnvelope,
) -> Option<(usize, RoomCommand, crate::model::Action, Option<bot::master::SearchTrace>)> {
    if let Some(p) = &room.pending {
        return match room.players[p.seat].seat_kind {
            SeatKind::Bot => bot::command_with_trace(room, p.seat).map(|(c, a, t)| (p.seat, c, a, t)),
            _ => None,
        };
    }
    if room.players.iter().any(|p| {
        p.seat_kind == SeatKind::Human && room.can_fast(p.seat) && !room.passed.contains(&p.seat)
    }) {
        return None;
    }
    room.players
        .iter()
        .filter(|p| p.seat_kind == SeatKind::Bot)
        .find_map(|p| bot::command_with_trace(room, p.seat).map(|(c, a, t)| (p.seat, c, a, t)))
}
