use super::*;
use crate::matchmaking::{self, MatchRequest};
use rusqlite::{Row, TransactionBehavior};
use serde_json::{json, Value};

fn problem(status: StatusCode, message: &str) -> ApiError {
    ApiError {
        status,
        error: "match_error".into(),
        message: message.into(),
        view: None,
    }
}
struct Ticket {
    hash: String,
    mode: String,
    entrant: String,
    bots: bool,
    delay: u32,
    created: u64,
    room_id: Option<String>,
    seat: Option<usize>,
    token_hash: String,
}
impl Ticket {
    fn read(r: &Row) -> rusqlite::Result<Self> {
        Ok(Self {
            hash: r.get("ticket_hash")?,
            mode: r.get("mode")?,
            entrant: r.get("entrant")?,
            bots: r.get("allow_bots")?,
            delay: r.get("bot_after_seconds")?,
            created: r.get("created_ms")?,
            room_id: r.get("room_id")?,
            seat: r.get("seat")?,
            token_hash: r.get("token_hash")?,
        })
    }
    fn get(db: &Connection, hash: &str) -> Result<Self, ApiError> {
        db.query_row(
            "SELECT * FROM match_tickets WHERE ticket_hash=?",
            [hash],
            Self::read,
        )
        .optional()?
        .ok_or_else(|| problem(StatusCode::NOT_FOUND, "排队票据不存在"))
    }
}
fn seat_token(ticket: &str) -> String {
    token_hash(&format!("seat:{ticket}"))
}

impl Store {
    fn enqueue(&self, mut request: MatchRequest, now: u64) -> Result<Value, ApiError> {
        let ticket = match request.ticket.take() {
            Some(t)
                if t.len() == 64
                    && t.bytes()
                        .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)) =>
            {
                t
            }
            Some(_) => return Err(problem(StatusCode::BAD_REQUEST, "排队票据格式无效")),
            None => secure(32)?,
        };
        let hash = token_hash(&ticket);
        let mode = request.mode.clone();
        let bots = request.allow_bots;
        let delay = request.bot_after_seconds;
        let entrant = serde_json::to_string(
            &request
                .entrant(u64::from_str_radix(&ticket[..16], 16).unwrap())
                .map_err(|e| problem(StatusCode::BAD_REQUEST, &e))?,
        )?;
        let db = self.inner.db.lock().unwrap();
        let changed = db.execute("INSERT INTO match_tickets(ticket_hash,token_hash,mode,entrant,allow_bots,bot_after_seconds,created_ms) VALUES(?,?,?,?,?,?,?) ON CONFLICT(ticket_hash) DO NOTHING",
            params![hash,token_hash(&seat_token(&ticket)),mode,entrant,bots,delay,now])?;
        if changed == 0 {
            let original = Ticket::get(&db, &hash)?;
            if (
                original.mode,
                original.entrant,
                original.bots,
                original.delay,
            ) != (mode, entrant, bots, delay)
            {
                return Err(problem(StatusCode::CONFLICT, "此票据已用于另一排队请求"));
            }
        }
        Ok(json!({"ticket":ticket}))
    }

    fn match_status(&self, ticket: &str, now: u64, fill: bool) -> Result<Value, ApiError> {
        let hash = token_hash(ticket);
        let mut db = self.inner.db.lock().unwrap();
        let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let mut mine = Ticket::get(&tx, &hash)?;
        let capacity = if mine.mode == "duel" { 2 } else { 4 };
        let waited = now.saturating_sub(mine.created);
        let mut count = 0;
        if mine.room_id.is_none() {
            if fill && waited < 15_000 {
                return Err(problem(StatusCode::BAD_REQUEST, "排队满15秒后可立即补位"));
            }
            let mut group = if mine.bots && mine.delay == 0 {
                vec![Ticket::get(&tx, &hash)?]
            } else {
                let mut stmt = tx.prepare("SELECT * FROM match_tickets WHERE mode=? AND room_id IS NULL AND (allow_bots=0 OR bot_after_seconds>0) ORDER BY rowid LIMIT ?")?;
                let rows = stmt.query_map(params![mine.mode, capacity], Ticket::read)?;
                rows.collect::<Result<Vec<_>, _>>()?
            };
            count = group.len();
            if group.len() < capacity {
                group.retain(|p| {
                    (fill && p.hash == hash)
                        || (p.bots && now >= p.created + u64::from(p.delay) * 1000)
                });
            }
            if !group.is_empty() {
                let id = secure(12)?;
                let invite = secure(6)?.to_uppercase();
                let seed = u64::from_str_radix(&secure(8)?, 16).unwrap();
                let entrants = group
                    .iter()
                    .map(|t| serde_json::from_str(&t.entrant))
                    .collect::<Result<_, _>>()?;
                let game = matchmaking::open(
                    id.clone(),
                    invite.clone(),
                    mine.mode.clone(),
                    entrants,
                    seed,
                )
                .map_err(ApiError::internal)?;
                let state = serde_json::to_string(&game)?;
                tx.execute(
                    "INSERT INTO rooms(id,invite,initial_state,state) VALUES(?1,?2,?3,?3)",
                    params![id, invite, state],
                )?;
                for (seat, t) in group.iter().enumerate() {
                    tx.execute(
                        "INSERT INTO seats(room_id,seat,token_hash) VALUES(?,?,?)",
                        params![id, seat, t.token_hash],
                    )?;
                    tx.execute(
                        "UPDATE match_tickets SET room_id=?,seat=? WHERE ticket_hash=?",
                        params![id, seat, t.hash],
                    )?;
                }
                count = tx.query_row("SELECT COUNT(*) FROM (SELECT 1 FROM match_tickets WHERE mode=? AND room_id IS NULL AND (allow_bots=0 OR bot_after_seconds>0) LIMIT ?)", params![mine.mode,capacity],|r|r.get(0))?;
                mine = Ticket::get(&tx, &hash)?;
            }
        }
        let result = if let Some(id) = mine.room_id {
            let state: String =
                tx.query_row("SELECT state FROM rooms WHERE id=?", [&id], |r| r.get(0))?;
            let room = RoomEnvelope::from_persisted(&state).map_err(ApiError::internal)?;
            let seat = mine.seat.unwrap();
            json!({"status":"matched","roomId":id,"inviteCode":room.invite_code,"token":seat_token(ticket),"seat":seat,"view":room.view(seat,now)})
        } else {
            json!({"status":"queued","count":count,"capacity":capacity,"waitedSeconds":waited/1000})
        };
        tx.commit()?;
        Ok(result)
    }
}

async fn enqueue(
    State(s): State<Store>,
    request: Result<Json<MatchRequest>, axum::extract::rejection::JsonRejection>,
) -> Result<Json<Value>, ApiError> {
    let Json(request) = request.map_err(|_| problem(StatusCode::BAD_REQUEST, "排队参数无效"))?;
    Ok(Json(s.enqueue(request, trusted_now_ms()?)?))
}
async fn poll(State(s): State<Store>, Path(ticket): Path<String>) -> Result<Json<Value>, ApiError> {
    Ok(Json(s.match_status(&ticket, trusted_now_ms()?, false)?))
}
async fn fill(State(s): State<Store>, Path(ticket): Path<String>) -> Result<Json<Value>, ApiError> {
    Ok(Json(s.match_status(&ticket, trusted_now_ms()?, true)?))
}
async fn cancel(
    State(s): State<Store>,
    Path(ticket): Path<String>,
) -> Result<Json<Value>, ApiError> {
    let db = s.inner.db.lock().unwrap();
    let hash = token_hash(&ticket);
    if db.execute(
        "DELETE FROM match_tickets WHERE ticket_hash=? AND room_id IS NULL",
        [&hash],
    )? == 0
    {
        Ticket::get(&db, &hash)?;
        return Err(problem(StatusCode::CONFLICT, "已经入席，请领取座位"));
    }
    Ok(Json(json!({"status":"cancelled"})))
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct BotSeat {
    seat: usize,
    occupied: bool,
    command_id: String,
    expected_version: u64,
}
async fn set_bot(
    State(s): State<Store>,
    Path(id): Path<String>,
    headers: HeaderMap,
    input: Result<Json<BotSeat>, axum::extract::rejection::JsonRejection>,
) -> Result<Json<RoomView>, ApiError> {
    let Json(input) = input.map_err(|_| ApiError::bad("人机入座参数无效"))?;
    let cmd = Command {
        command_id: input.command_id,
        expected_version: input.expected_version,
        action: SessionAction::SetBot {
            seat: input.seat,
            occupied: input.occupied,
        },
    };
    Ok(Json(s.command(&id, bearer(&headers)?, cmd).await?))
}
pub(super) fn routes() -> Router<Store> {
    Router::new()
        .route("/api/match", post(enqueue))
        .route("/api/match/{ticket}", get(poll).delete(cancel))
        .route("/api/match/{ticket}/fill", post(fill))
        .route("/api/rooms/{roomId}/bots", post(set_bot))
}

#[cfg(all(test, not(feature = "society-fixtures")))]
mod tests {
    use super::*;

    #[tokio::test]
    async fn timed_match_survives_restart_and_replays_bot_commands() {
        let file = tempfile::NamedTempFile::new().unwrap();
        let store = Store::open(file.path()).unwrap();
        let request = serde_json::from_value(json!({"name":"旅人","mode":"duel","deck":"random","allowBots":true,"botAfterSeconds":30})).unwrap();
        let receipt = store.enqueue(request, 1000).unwrap();
        let ticket = receipt["ticket"].as_str().unwrap();
        assert_eq!(
            store.match_status(ticket, 30_999, false).unwrap()["status"],
            "queued"
        );
        let s: Session =
            serde_json::from_value(store.match_status(ticket, 31_000, false).unwrap()).unwrap();
        let choice = s.view.game.pending_choice.unwrap();
        store
            .command_at_now(
                &s.room_id,
                &s.token,
                RoomCommand {
                    command_id: "opening".into(),
                    expected_version: 0,
                    action: crate::model::Action {
                        selected: Some(vec![]),
                        choice_id: Some(choice.id),
                        ..crate::model::Action::new("choose")
                    }
                    .into(),
                },
                31_000,
            )
            .await
            .unwrap();
        drop(store);
        let store = Store::open(file.path()).unwrap();
        let recovered = store.match_status(ticket, 32_000, false).unwrap();
        assert_eq!(recovered["token"], s.token);
        assert!(recovered["view"]["version"].as_u64().unwrap() > 1);
        assert!(store.audit_replay(&s.room_id).unwrap().matches);
    }
}
