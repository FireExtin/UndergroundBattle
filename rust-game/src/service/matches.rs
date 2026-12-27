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
        let changed = db.execute("INSERT INTO match_tickets(ticket_hash,token_hash,mode,entrant,allow_bots,bot_after_seconds,created_ms,seen_ms) VALUES(?,?,?,?,?,?,?,?) ON CONFLICT(ticket_hash) DO NOTHING",
            params![hash,token_hash(&seat_token(&ticket)),mode,entrant,bots,delay,now,now])?;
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
        tx.execute(
            "UPDATE match_tickets SET seen_ms=? WHERE ticket_hash=?",
            params![now, hash],
        )?;
        let mut mine = Ticket::get(&tx, &hash)?;
        let capacity = if mine.mode == "duel" { 2 } else { 4 };
        let waited = now.saturating_sub(mine.created);
        let mut count = 0;
        if mine.room_id.is_none() {
            if fill && waited < 15_000 {
                tx.commit()?;
                return Err(problem(StatusCode::BAD_REQUEST, "排队满15秒后可立即补位"));
            }
            let active_since = now.saturating_sub(20_000);
            tx.execute(
                "DELETE FROM match_tickets WHERE room_id IS NULL AND seen_ms<?",
                [now.saturating_sub(120_000)],
            )?;
            let mut group = if mine.bots && mine.delay == 0 {
                vec![Ticket::get(&tx, &hash)?]
            } else {
                let mut stmt = tx.prepare("SELECT * FROM match_tickets WHERE mode=? AND room_id IS NULL AND seen_ms>=? AND (allow_bots=0 OR bot_after_seconds>0) ORDER BY rowid LIMIT ?")?;
                let rows =
                    stmt.query_map(params![mine.mode, active_since, capacity], Ticket::read)?;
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
                let entrants: Vec<matchmaking::Entrant> = group
                    .iter()
                    .map(|t| serde_json::from_str(&t.entrant))
                    .collect::<Result<_, _>>()?;
                let assigned: Vec<usize> = (0..entrants.len())
                    .map(|idx| matchmaking::entrant_seat(&entrants, idx))
                    .collect();
                let game = matchmaking::open(
                    id.clone(),
                    invite.clone(),
                    mine.mode.clone(),
                    entrants,
                    seed,
                )
                .map_err(ApiError::internal)?;
                let state = serde_json::to_string(&game)?;
                self.cleanup(&tx, now)?;
                tx.execute(
                    "INSERT INTO rooms(id,invite,initial_state,state,updated_ms) VALUES(?1,?2,?3,?3,?4)",
                    params![id, invite, state, now],
                )?;
                for (seat, t) in assigned.into_iter().zip(group.iter()) {
                    tx.execute(
                        "INSERT INTO seats(room_id,seat,token_hash) VALUES(?,?,?)",
                        params![id, seat, t.token_hash],
                    )?;
                    tx.execute(
                        "UPDATE match_tickets SET room_id=?,seat=? WHERE ticket_hash=?",
                        params![id, seat, t.hash],
                    )?;
                }
                count = tx.query_row("SELECT COUNT(*) FROM (SELECT 1 FROM match_tickets WHERE mode=? AND room_id IS NULL AND seen_ms>=? AND (allow_bots=0 OR bot_after_seconds>0) LIMIT ?)", params![mine.mode,active_since,capacity],|r|r.get(0))?;
                mine = Ticket::get(&tx, &hash)?;
            }
        }
        let result = if let Some(id) = mine.room_id {
            let state: String =
                tx.query_row("SELECT state FROM rooms WHERE id=?", [&id], |r| r.get(0))?;
            let room = RoomEnvelope::from_persisted(&state).map_err(ApiError::room_state)?;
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn poll_skips_a_stale_ticket_and_removes_it_after_120_seconds() {
        let store = Store::open(":memory:").unwrap();
        let join = |name: &str| {
            let request = serde_json::from_value(json!({
                "name": name, "mode": "duel", "deck": "watchers", "allowBots": false, "botAfterSeconds": 60
            })).unwrap();
            store.enqueue(request, 1000).unwrap()["ticket"]
                .as_str()
                .unwrap()
                .to_owned()
        };
        let stale = join("离席");
        let live = join("在线");
        let poll = |now| {
            let status = store.match_status(&live, now, false).unwrap();
            assert_eq!(status["status"], "queued");
            assert_eq!(status["count"], 1);
        };
        poll(31_000);
        poll(121_000);
        assert!(Ticket::get(&store.inner.db.lock().unwrap(), &token_hash(&stale)).is_ok());
        poll(121_001);
        let expired = store.match_status(&stale, 121_001, false).unwrap_err();
        assert_eq!(expired.status, StatusCode::NOT_FOUND);
    }

    #[test]
    fn practice_assigns_the_requested_preset_to_each_bot_and_rejects_unknown_ids() {
        let store = Store::open(":memory:").unwrap();
        let join = |bot| store.enqueue(serde_json::from_value(json!({
            "name": "陪练", "mode": "teams", "deck": "watchers", "botDeck": bot,
            "allowBots": true, "botAfterSeconds": 0,
        })).unwrap(), 1000);
        assert_eq!(join("unknown").unwrap_err().status, StatusCode::BAD_REQUEST);
        let ticket = join("watchers").unwrap();
        let matched = store.match_status(ticket["ticket"].as_str().unwrap(), 1000, false).unwrap();
        let seats = matched["view"]["players"].as_array().unwrap();
        assert_eq!(seats.len(), 4);
        assert!(seats[1..].iter().all(|p| p["isBot"] == true && p["deckId"] == "watchers"));
    }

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
        assert!(s.view.practice.is_none());
        let rejected = store.command_at_now(&s.room_id, &s.token, RoomCommand {
            command_id: "no-practice".into(), expected_version: 0,
            action: SessionAction::RewindPractice { step: 0 },
        }, 31_000).await.unwrap_err();
        assert_eq!(rejected.status, StatusCode::BAD_REQUEST);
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

    #[tokio::test]
    async fn sqlite_bot_traces_survive_restart_and_require_a_finished_room() {
        use axum::{body::Body, http::Request};
        use http_body_util::BodyExt;
        use tower::ServiceExt;

        let file = tempfile::NamedTempFile::new().unwrap();
        let store = Store::open(file.path()).unwrap();
        let request = serde_json::from_value(json!({
            "name":"旅人", "mode":"duel", "deck":"watchers", "botDeck":"watchers",
            "botDifficulty":"master", "allowBots":true, "botAfterSeconds":0,
            "gameSeed":1, "firstTeam":0,
        })).unwrap();
        let receipt = store.enqueue(request, 1000).unwrap();
        let session: Session = serde_json::from_value(
            store.match_status(receipt["ticket"].as_str().unwrap(), 1000, false).unwrap(),
        ).unwrap();
        let opening = RoomCommand {
            command_id: "opening".into(),
            expected_version: session.view.version,
            action: crate::model::Action {
                selected: Some(vec![]),
                choice_id: Some(session.view.game.pending_choice.unwrap().id),
                ..crate::model::Action::new("choose")
            }.into(),
        };
        store.command_at_now(&session.room_id, &session.token, opening, 1000).await.unwrap();
        let endpoint = || Request::get(format!("/api/rooms/{}/bot-traces?invite={}", session.room_id, session.invite_code))
            .body(Body::empty()).unwrap();

        drop(store);
        let store = Store::open(file.path()).unwrap();
        let response = router(store.clone()).oneshot(endpoint()).await.unwrap();
        assert_eq!(response.status(), StatusCode::BAD_REQUEST);
        let revision = store.stored_room(&session.room_id).unwrap().revision;
        store.command_at_now(&session.room_id, &session.token, RoomCommand {
            command_id: "concede".into(), expected_version: revision, action: SessionAction::Concede,
        }, 2000).await.unwrap();

        drop(store);
        let store = Store::open(file.path()).unwrap();
        let response = router(store.clone()).oneshot(endpoint()).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(response.headers()["cache-control"], "no-store");
        let body = response.into_body().collect().await.unwrap().to_bytes();
        let traces: Vec<Value> = serde_json::from_slice(&body).unwrap();
        assert_eq!(traces[0]["roomId"], session.room_id);
        assert_eq!(traces[0]["seat"], 1);
        assert_eq!(traces[0]["decisionType"], "choice");
        assert!(traces[0]["chosenAction"].is_object());

        let revision = store.stored_room(&session.room_id).unwrap().revision;
        store.command_at_now(&session.room_id, &session.token, RoomCommand {
            command_id: "restart".into(), expected_version: revision, action: crate::model::Action::new("restart").into(),
        }, 3000).await.unwrap();
        let revision = store.stored_room(&session.room_id).unwrap().revision;
        store.command_at_now(&session.room_id, &session.token, RoomCommand {
            command_id: "concede-again".into(), expected_version: revision, action: SessionAction::Concede,
        }, 4000).await.unwrap();
        let rounds = store.inner.db.lock().unwrap().query_row(
            "SELECT count(*) FROM journal WHERE room_id=?1 AND json_type(entry,'$.SessionEvents.arenaFinish')='text'",
            [&session.room_id], |row| row.get::<_, usize>(0)).unwrap();
        assert_eq!(rounds, 2);
        let response = router(store).oneshot(endpoint()).await.unwrap();
        let body = response.into_body().collect().await.unwrap().to_bytes();
        let latest: Vec<Value> = serde_json::from_slice(&body).unwrap();
        assert!(latest.iter().all(|trace| trace["version"].as_u64().unwrap() > traces[0]["version"].as_u64().unwrap()));
    }

    #[tokio::test]
    async fn two_seats_reconnect_at_the_same_committed_version() {
        use axum::{body::Body, http::Request};
        use http_body_util::BodyExt;
        use tower::ServiceExt;

        async fn call(app: axum::Router, path: &str, token: &str, body: Option<Value>) -> (StatusCode, Value) {
            let mut request = Request::builder().uri(path).header("authorization", format!("Bearer {token}"));
            let body = if let Some(body) = body {
                request = request.method("POST").header("content-type", "application/json");
                Body::from(body.to_string())
            } else {
                Body::empty()
            };
            let response = app.oneshot(request.body(body).unwrap()).await.unwrap();
            let status = response.status();
            let bytes = response.into_body().collect().await.unwrap().to_bytes();
            (status, if bytes.is_empty() { Value::Null } else { serde_json::from_slice(&bytes).unwrap() })
        }

        let file = tempfile::NamedTempFile::new().unwrap();
        let app = router(Store::open(file.path()).unwrap());
        let (_, a) = call(app.clone(), "/api/rooms", "", Some(json!({"name":"A","mode":"duel","deckId":"watchers"}))).await;
        let (_, b) = call(app.clone(), "/api/rooms/join", "", Some(json!({
            "name":"B", "inviteCode":a["inviteCode"], "deckId":"responders",
        }))).await;
        let a_token = a["token"].as_str().unwrap();
        let b_token = b["token"].as_str().unwrap();
        let room = a["roomId"].as_str().unwrap();
        let command = format!("/api/rooms/{room}/commands");
        let state = format!("/api/rooms/{room}/state");
        let ready = |id, version| json!({"commandId":id,"expectedVersion":version,"action":{"kind":"game","action":{"kind":"ready"}}});
        let a_ready = ready("ready-a", &b["view"]["version"]);
        let (status, original) = call(app.clone(), &command, a_token, Some(a_ready.clone())).await;
        assert_eq!(status, StatusCode::OK);
        let (status, peer) = call(app.clone(), &state, b_token, None).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(peer["version"], original["version"]);
        let (status, latest) = call(app, &command, b_token, Some(ready("ready-b", &peer["version"]))).await;
        assert_eq!(status, StatusCode::OK);

        let app = router(Store::open(file.path()).unwrap());
        let (status, recovered) = call(app.clone(), &command, a_token, Some(a_ready)).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(recovered, original);
        let (status, current) = call(app.clone(), &format!("{state}?afterVersion={}", original["version"]), a_token, None).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(current["version"], latest["version"]);
        let (status, _) = call(app, &format!("{state}?afterVersion={}", current["version"]), b_token, None).await;
        assert_eq!(status, StatusCode::NO_CONTENT);
    }

    #[tokio::test]
    async fn practice_journal_replays_after_pruning_and_finish() {
        use axum::{body::Body, http::Request};
        use http_body_util::BodyExt;
        use tower::ServiceExt;
        let store = Store::open(":memory:").unwrap();
        let request: MatchRequest = serde_json::from_value(json!({
            "name":"练习", "mode":"duel", "deck":"responders", "botDeck":"watchers",
            "allowBots":true, "botAfterSeconds":0
        })).unwrap();
        let mut room = matchmaking::open("solo".into(), "SOLO".into(), "duel".into(),
            vec![request.entrant(1).unwrap()], 1).unwrap();
        store.inner.db.lock().unwrap().execute(
            "INSERT INTO rooms(id,invite,initial_state,state) VALUES('solo','SOLO',?1,?1)",
            [serde_json::to_string(&room).unwrap()]).unwrap();
        let snapshots = || store.inner.db.lock().unwrap().query_row(
            "SELECT count(json_type(entry,'$.SessionEvents.practiceBefore')) FROM journal",
            [], |row| row.get::<_, usize>(0)).unwrap();
        let mut saved = 0;
        while room.status == "playing" {
            let (seat, command) = matchmaking::next_bot(&room)
                .unwrap_or_else(|| (0, crate::bot::command(&room, 0).unwrap()));
            let next = room.transition(seat, Some(command), 10_000 + room.revision * 30).unwrap();
            assert!(store.persist("solo", &room, &next, None, None).unwrap());
            if next.save_practice {
                saved += 1;
                assert_eq!(snapshots(), saved.min(60));
            }
            room = RoomEnvelope::from_persisted(&next.state).unwrap();
        }
        assert!(saved > 60);
        assert_eq!(snapshots(), 0);
        assert!(store.audit_replay("solo").unwrap().matches);
        let response = router(store.clone()).oneshot(Request::get("/api/rooms/solo/replay?invite=SOLO")
            .body(Body::empty()).unwrap()).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let bytes = response.into_body().collect().await.unwrap().to_bytes();
        let replay: Value = serde_json::from_slice(&bytes).unwrap();
        let frames = replay["frames"].as_array().unwrap();
        assert_eq!(frames.len() as u64, room.revision + 1);
        let mut board = serde_json::Map::new();
        for frame in frames {
            board.extend(frame.as_object().unwrap().clone());
        }
        let expected = json!(room.spectator_view(0));
        for field in ["status", "version", "turn", "winnerTeam", "players", "regions", "scoreCards"] {
            assert_eq!(board[field], expected[field]);
        }
        assert_eq!(replay["chronicle"], expected["chronicle"]);
        assert!(!replay.to_string().contains("SOLO"));
        let mut db = store.inner.db.lock().unwrap();
        let tx = db.transaction().unwrap();
        store.cleanup(&tx, trusted_now_ms().unwrap() + 31 * 86_400_000).unwrap();
        assert_eq!(tx.query_row("SELECT count(*) FROM rooms", [], |r| r.get::<_, usize>(0)).unwrap(), 0);
    }

    #[tokio::test]
    async fn practice_rewinds_an_opening_shuffle_restarts_and_forks_without_replaying_stale_ids() {
        let file = tempfile::NamedTempFile::new().unwrap();
        let store = Store::open(file.path()).unwrap();
        let receipt = store.enqueue(serde_json::from_value(json!({
            "name": "练习", "mode": "duel", "deck": "watchers", "botDeck": "hunters",
            "allowBots": true, "botAfterSeconds": 0
        })).unwrap(), 1000).unwrap();
        let s: Session = serde_json::from_value(store.match_status(receipt["ticket"].as_str().unwrap(), 1000, false).unwrap()).unwrap();
        let id = &s.room_id;
        let initial = store.stored_room(id).unwrap();
        let choice = s.view.pending_choice.as_ref().unwrap();
        let mut opening = RoomCommand {
            command_id: "first".into(),
            expected_version: 0,
            action: crate::model::Action {
                selected: Some(choice.options.iter().take(3).map(|o| o.id.clone()).collect()),
                choice_id: Some(choice.id.clone()),
                ..crate::model::Action::new("choose")
            }.into(),
        };
        let original = store.command_at_now(id, &s.token, opening.clone(), 1001).await.unwrap();
        let current = store.stored_room(id).unwrap();
        assert_ne!(current.random, initial.random);
        assert_eq!(current.practice.as_ref().unwrap().steps[0].version, 0);
        assert!(current.view(1, 1100).practice.is_none());
        let rewind = RoomCommand {
            command_id: "rewind".into(), expected_version: current.revision,
            action: SessionAction::RewindPractice { step: 0 },
        };
        assert_eq!(store.command_at_now(id, "other", rewind.clone(), 2000).await.unwrap_err().status, StatusCode::UNAUTHORIZED);
        let back = store.command_at_now(id, &s.token, rewind.clone(), 2001).await.unwrap();
        assert_eq!(back.version, current.revision + 1);
        assert_eq!(back.practice.as_ref().unwrap().branch, back.version);
        assert!(back.practice.as_ref().unwrap().steps.is_empty());
        assert_eq!(back.pending_choice.as_ref().unwrap().id, choice.id);
        assert_eq!(store.stored_room(id).unwrap().random, initial.random);
        assert_eq!(serde_json::to_value(&back.hand).unwrap(), serde_json::to_value(&s.view.hand).unwrap());
        drop(store);
        let store = Store::open(file.path()).unwrap();
        assert_eq!(store.command_at_now(id, &s.token, rewind, 3000).await.unwrap().version, back.version);
        assert_eq!(store.command_at_now(id, &s.token, opening.clone(), 3000).await.unwrap_err().status, StatusCode::CONFLICT);
        opening.command_id = "late".into();
        assert_eq!(store.command_at_now(id, &s.token, opening.clone(), 3001).await.unwrap_err().status, StatusCode::CONFLICT);
        assert_eq!(store.stored_room(id).unwrap().revision, back.version);
        opening.expected_version = back.version;
        opening.command_id = "second".into();
        let repeated = store.command_at_now(id, &s.token, opening, 3002).await.unwrap();
        assert_eq!(serde_json::to_value(&repeated.hand).unwrap(), serde_json::to_value(&original.hand).unwrap());
        let latest = store.stored_room(id).unwrap();
        assert_eq!(latest.practice.as_ref().unwrap().steps.len(), 1);
        assert!(store.audit_replay(id).unwrap().matches);
        let fork = |step| RoomCommand { command_id: "again".into(), expected_version: latest.revision,
            action: SessionAction::RewindPractice { step } };
        assert_eq!(store.command_at_now(id, &s.token, fork(0), 3010).await.unwrap_err().status, StatusCode::BAD_REQUEST);
        let back_again = store.command_at_now(id, &s.token, fork(back.version), 3011).await.unwrap();
        assert!(back_again.practice.unwrap().steps.is_empty());
        assert_eq!(store.stored_room(id).unwrap().random, initial.random);
        assert!(store.audit_replay(id).unwrap().matches);
    }

}
