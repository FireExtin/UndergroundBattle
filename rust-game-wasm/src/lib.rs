//! Server-only ABI over the same deterministic native kernel.
//! Entire game state crosses JavaScript only as an opaque JSON string.
use hegemony_server::{
    catalog as definitions,
    model::Game,
    room::{QuoteRequest, RoomCommand, RoomEnvelope, RoomView},
};
use serde::Serialize;
use wasm_bindgen::prelude::*;

#[derive(Serialize)]
struct Transition {
    /// Private server storage. NEVER return this string to a browser.
    state: String,
    view: RoomView,
    version: u64,
    seat: usize,
}
fn error(message: impl AsRef<str>) -> JsValue {
    JsValue::from_str(message.as_ref())
}
fn decode(state: &str) -> Result<RoomEnvelope, JsValue> {
    RoomEnvelope::from_persisted(state).map_err(error)
}
fn valid_seat(game: &RoomEnvelope, seat: usize) -> Result<(), JsValue> {
    if seat >= game.players.len() {
        Err(error("Invalid authenticated seat"))
    } else {
        Ok(())
    }
}

#[wasm_bindgen(js_name = assertSupported)]
pub fn assert_supported(state: &str) -> Result<(), JsValue> {
    RoomEnvelope::check_version(state).map_err(error)
}
fn encode(game: RoomEnvelope, seat: usize) -> Result<String, JsValue> {
    valid_seat(&game, seat)?;
    let state = serde_json::to_string(&game).map_err(|_| error("State serialization failed"))?;
    let view = game.view(seat, game.pacing.last_server_now_ms);
    serde_json::to_string(&Transition {
        state,
        view,
        version: game.version,
        seat,
    })
    .map_err(|_| error("Response serialization failed"))
}

#[wasm_bindgen]
pub fn catalog() -> Result<String, JsValue> {
    serde_json::to_string(definitions::catalog()).map_err(|_| error("Catalog serialization failed"))
}
#[wasm_bindgen(js_name = matchDeckImage)]
pub fn match_deck_image(text: &str) -> Option<String> {
    hegemony_server::deck_image::match_output(text).map(|result| serde_json::to_string(&result).unwrap())
}

#[wasm_bindgen(js_name = deckImagePrompt)]
pub fn deck_image_prompt() -> String {
    hegemony_server::deck_image::PROMPT.into()
}

#[wasm_bindgen(js_name = newGame)]
pub fn new_game(
    room_id: &str,
    invite_code: &str,
    mode: &str,
    name: &str,
    deck_id: &str,
    seed_decimal: &str,
) -> Result<String, JsValue> {
    let seed = seed_decimal
        .parse::<u64>()
        .map_err(|_| error("Seed must be a decimal u64 string"))?;
    let game = Game::new(
        room_id.into(),
        invite_code.into(),
        mode.into(),
        name.into(),
        deck_id.into(),
        seed,
    )
    .map_err(error)?;
    encode(RoomEnvelope::from_game(game), 0)
}

#[wasm_bindgen(js_name = joinGame)]
pub fn join_game(state: &str, name: &str, deck_id: &str) -> Result<String, JsValue> {
    let mut game = decode(state)?;
    let seat = game.game.join(name.into(), deck_id.into()).map_err(error)?;
    game.revision = game.game.version;
    encode(game, seat)
}
#[wasm_bindgen(js_name = newGameWithDeck)]
pub fn new_game_with_deck(
    room_id: &str,
    invite_code: &str,
    mode: &str,
    name: &str,
    deck_json: &str,
    seed_decimal: &str,
) -> Result<String, JsValue> {
    let seed = seed_decimal
        .parse::<u64>()
        .map_err(|_| error("Seed must be a decimal u64 string"))?;
    let draft = serde_json::from_str(deck_json).map_err(|_| error("Invalid deck draft JSON"))?;
    let game = Game::new_with_deck(
        room_id.into(),
        invite_code.into(),
        mode.into(),
        name.into(),
        draft,
        seed,
    )
    .map_err(error)?;
    encode(RoomEnvelope::from_game(game), 0)
}
#[wasm_bindgen(js_name = joinGameWithDeck)]
pub fn join_game_with_deck(state: &str, name: &str, deck_json: &str) -> Result<String, JsValue> {
    let mut game = decode(state)?;
    let draft = serde_json::from_str(deck_json).map_err(|_| error("Invalid deck draft JSON"))?;
    let seat = game
        .game
        .join_with_deck(name.into(), draft)
        .map_err(error)?;
    game.revision = game.game.version;
    encode(game, seat)
}
#[wasm_bindgen(js_name = roomCatalog)]
pub fn room_catalog(state: &str, seat: usize) -> Result<String, JsValue> {
    let game = decode(state)?;
    valid_seat(&game, seat)?;
    catalog()
}

#[wasm_bindgen(js_name = applyRoom)]
pub fn apply_room(
    state: &str,
    seat: usize,
    command_json: &str,
    server_now_decimal: &str,
    practice_before: Option<String>,
) -> Result<String, JsValue> {
    let room = decode(state)?;
    valid_seat(&room, seat)?;
    let command: RoomCommand =
        serde_json::from_str(command_json).map_err(|_| error("Invalid session command JSON"))?;
    let now = server_now_decimal
        .parse::<u64>()
        .map_err(|_| error("Trusted server time must be a decimal u64 string"))?;
    let transition = room
        .transition_with_checkpoint(seat, Some(command), now, practice_before.as_deref())
        .map_err(error)?;
    serde_json::to_string(&transition).map_err(|_| error("Transition serialization failed"))
}

#[wasm_bindgen(js_name = spectatorView)]
pub fn spectator_view(state: &str, server_now_decimal: &str) -> Result<String, JsValue> {
    let now = server_now_decimal.parse::<u64>().map_err(|_| error("Trusted server time must be a decimal u64 string"))?;
    serde_json::to_string(&decode(state)?.spectator_view(now)).map_err(|_| error("View serialization failed"))
}

#[wasm_bindgen(js_name = pollRoom)]
pub fn poll_room(state: &str, seat: usize, server_now_decimal: &str) -> Result<String, JsValue> {
    let room = decode(state)?;
    valid_seat(&room, seat)?;
    let now = server_now_decimal
        .parse::<u64>()
        .map_err(|_| error("Trusted server time must be a decimal u64 string"))?;
    serde_json::to_string(&room.transition(seat, None, now).map_err(error)?)
        .map_err(|_| error("Poll serialization failed"))
}

#[wasm_bindgen(js_name = quoteRoom)]
pub fn quote_room(state: &str, seat: usize, request_json: &str) -> Result<String, JsValue> {
    let room = decode(state)?;
    valid_seat(&room, seat)?;
    let request: QuoteRequest =
        serde_json::from_str(request_json).map_err(|_| error("Invalid quote JSON"))?;
    serde_json::to_string(&room.quote(seat, request).map_err(error)?)
        .map_err(|_| error("Quote serialization failed"))
}

#[wasm_bindgen]
pub fn view(state: &str, seat: usize) -> Result<String, JsValue> {
    let game = decode(state)?;
    valid_seat(&game, seat)?;
    serde_json::to_string(&game.view(seat, game.pacing.last_server_now_ms))
        .map_err(|_| error("View serialization failed"))
}

#[wasm_bindgen(js_name = botCommand)]
pub fn bot_command(state: &str, seat: usize) -> Result<String, JsValue> {
    let room = decode(state)?;
    valid_seat(&room, seat)?;
    serde_json::to_string(&hegemony_server::bot::command(&room, seat))
        .map_err(|e| error(e.to_string()))
}

#[wasm_bindgen(js_name = matchEntrant)]
pub fn match_entrant(request: &str, seed: &str) -> Result<String, JsValue> {
    let request: hegemony_server::matchmaking::MatchRequest =
        serde_json::from_str(request).map_err(|_| error("排队参数无效"))?;
    let entrant = request
        .entrant(seed.parse().map_err(|_| error("种子格式无效"))?)
        .map_err(error)?;
    serde_json::to_string(&entrant).map_err(|e| error(e.to_string()))
}

#[wasm_bindgen(js_name = matchedRoom)]
pub fn matched_room(
    id: &str,
    invite: &str,
    mode: &str,
    entrants: &str,
    seed: &str,
) -> Result<String, JsValue> {
    let room = hegemony_server::matchmaking::open(
        id.into(),
        invite.into(),
        mode.into(),
        serde_json::from_str(entrants).map_err(|e| error(e.to_string()))?,
        seed.parse().map_err(|_| error("种子格式无效"))?,
    )
    .map_err(error)?;
    encode(room, 0)
}

#[wasm_bindgen(js_name = nextBot)]
pub fn next_bot(state: &str) -> Result<String, JsValue> {
    serde_json::to_string(&hegemony_server::matchmaking::next_bot(&decode(state)?))
        .map_err(|e| error(e.to_string()))
}

#[wasm_bindgen(js_name = nextBotDecision)]
pub fn next_bot_decision(state: &str) -> Result<String, JsValue> {
    serde_json::to_string(&hegemony_server::matchmaking::next_bot_decision(&decode(state)?))
        .map_err(|e| error(e.to_string()))
}

#[wasm_bindgen(js_name = replay)]
pub fn replay(state: &str, initial: &str, journal: Vec<String>) -> Result<String, JsValue> {
    decode(state)?.require_finished().map_err(error)?;
    let frames = hegemony_server::room::replay::frames(initial, journal).map_err(error)?;
    Ok(frames.to_string())
}
