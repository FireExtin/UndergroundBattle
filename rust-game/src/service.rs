//! Authoritative persisted-before-ACK room service. Tokens never occur in game state or SSE.
mod matches;
use crate::{
    catalog,
    model::Game,
    room::{
        replay::{self, Journal}, Quote, QuoteRequest, RoomCommand, RoomEnvelope, RoomTransition, RoomView, SessionAction,
        SessionEvent,
    },
};
use axum::{
    extract::{DefaultBodyLimit, Path, Query, State},
    http::{HeaderMap, StatusCode},
    response::{
        sse::{Event, KeepAlive, Sse},
        IntoResponse, Response,
    },
    routing::{get, post},
    Json, Router,
};
use rusqlite::{params, Connection, OpenFlags, OptionalExtension};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::HashMap,
    convert::Infallible,
    path::Path as FilePath,
    sync::{Arc, Mutex},
    time::Duration,
};
use tokio::sync::{broadcast, Mutex as AsyncMutex};
use tower_http::services::{ServeDir, ServeFile};

#[derive(Clone)]
pub struct Store {
    inner: Arc<Inner>,
}
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReplayAudit {
    pub room_id: String,
    pub version: u64,
    pub journal_entries: u64,
    pub status: String,
    pub matches: bool,
    pub persisted_digest: String,
    pub replayed_digest: String,
    pub versions: crate::model::Versions,
}
struct Inner {
    db: Mutex<Connection>,
    rooms: Mutex<HashMap<String, Arc<Room>>>,
}
struct Room {
    game: AsyncMutex<RoomEnvelope>,
    sender: broadcast::Sender<u64>,
}
#[derive(Debug)]
pub struct ApiError {
    pub status: StatusCode,
    pub error: String,
    pub message: String,
    pub view: Option<Box<RoomView>>,
}
impl std::fmt::Display for ApiError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.error, self.message)
    }
}
impl std::error::Error for ApiError {}
impl ApiError {
    fn bad(message: impl Into<String>) -> Self {
        Self {
            status: StatusCode::BAD_REQUEST,
            error: "invalid_action".into(),
            message: message.into(),
            view: None,
        }
    }
    fn internal(message: impl Into<String>) -> Self {
        Self {
            status: StatusCode::INTERNAL_SERVER_ERROR,
            error: "storage_error".into(),
            message: message.into(),
            view: None,
        }
    }
    fn room_state(message: String) -> Self {
        if message == crate::room::UNSUPPORTED_ROOM_VERSION {
            return Self {
                status: StatusCode::GONE,
                error: message,
                message: "旧牌桌使用的规则已停止支持，请返回大厅新建牌桌。".into(),
                view: None,
            };
        }
        Self::internal(message)
    }
    fn unauthorized() -> Self {
        Self {
            status: StatusCode::UNAUTHORIZED,
            error: "unauthorized".into(),
            message: "需要此房间的座位令牌".into(),
            view: None,
        }
    }
    fn missing() -> Self {
        Self {
            status: StatusCode::NOT_FOUND,
            error: "room_not_found".into(),
            message: "房间不存在".into(),
            view: None,
        }
    }
}
impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (
            self.status,
            Json(serde_json::json!({"error":self.error,"message":self.message,"view":self.view})),
        )
            .into_response()
    }
}
impl From<rusqlite::Error> for ApiError {
    fn from(e: rusqlite::Error) -> Self {
        tracing::error!(error=%e,"SQLite operation failed");
        Self::internal("持久化失败，操作未确认")
    }
}
impl From<serde_json::Error> for ApiError {
    fn from(e: serde_json::Error) -> Self {
        tracing::error!(error=%e,"state serialization failed");
        Self::internal("状态读取失败")
    }
}
#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateRoom {
    pub name: String,
    pub mode: String,
    #[serde(default)]
    pub deck_id: String,
    #[serde(default)]
    pub deck_draft: Option<crate::deck::DeckDraft>,
}
#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JoinRoom {
    pub invite_code: String,
    pub name: String,
    #[serde(default)]
    pub deck_id: String,
    #[serde(default)]
    pub deck_draft: Option<crate::deck::DeckDraft>,
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Session {
    pub room_id: String,
    pub invite_code: String,
    pub token: String,
    pub seat: usize,
    pub view: RoomView,
}
pub type Command = RoomCommand;
fn secure(bytes: usize) -> Result<String, ApiError> {
    let mut buf = vec![0; bytes];
    getrandom::fill(&mut buf).map_err(|_| ApiError::internal("安全随机源不可用"))?;
    Ok(buf.iter().map(|b| format!("{b:02x}")).collect())
}
fn token_hash(token: &str) -> String {
    format!("{:x}", Sha256::digest(token.as_bytes()))
}
fn name(input: String) -> Result<String, ApiError> {
    let n = input.trim();
    if n.is_empty() || n.chars().count() > 40 {
        return Err(ApiError::bad("昵称长度须为1至40字"));
    }
    Ok(n.into())
}
fn trusted_now_ms() -> Result<u64, ApiError> {
    let millis = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(|_| ApiError::internal("服务时钟无效"))?
        .as_millis();
    u64::try_from(millis).map_err(|_| ApiError::internal("服务时钟超出范围"))
}
fn room(game: RoomEnvelope) -> Arc<Room> {
    Arc::new(Room {
        game: AsyncMutex::new(game),
        sender: broadcast::channel(32).0,
    })
}
impl Store {
    pub fn open(path: impl AsRef<FilePath>) -> Result<Self, ApiError> {
        let mut connection = Connection::open(path)?;
        connection.busy_timeout(Duration::from_secs(5))?;
        connection.execute_batch("PRAGMA journal_mode=WAL; PRAGMA synchronous=FULL; PRAGMA foreign_keys=ON;
          CREATE TABLE IF NOT EXISTS rooms(id TEXT PRIMARY KEY,invite TEXT UNIQUE NOT NULL,initial_state TEXT NOT NULL,state TEXT NOT NULL,revision INTEGER NOT NULL DEFAULT 0);
          CREATE TABLE IF NOT EXISTS seats(room_id TEXT NOT NULL REFERENCES rooms(id),seat INTEGER NOT NULL,token_hash TEXT UNIQUE NOT NULL,PRIMARY KEY(room_id,seat));
          CREATE TABLE IF NOT EXISTS commands(room_id TEXT NOT NULL REFERENCES rooms(id),command_id TEXT NOT NULL,seat INTEGER NOT NULL,expected_version INTEGER NOT NULL,action TEXT NOT NULL,response TEXT NOT NULL,PRIMARY KEY(room_id,command_id));
          CREATE TABLE IF NOT EXISTS journal(room_id TEXT NOT NULL REFERENCES rooms(id),version INTEGER NOT NULL,entry TEXT NOT NULL,PRIMARY KEY(room_id,version));
          CREATE TABLE IF NOT EXISTS bot_traces(room_id TEXT NOT NULL REFERENCES rooms(id) ON DELETE CASCADE,version INTEGER NOT NULL,traces_json TEXT NOT NULL,updated_at INTEGER NOT NULL,PRIMARY KEY(room_id,version));")?;
        connection.execute_batch("CREATE TABLE IF NOT EXISTS match_tickets(ticket_hash TEXT PRIMARY KEY,token_hash TEXT NOT NULL,mode TEXT NOT NULL,entrant TEXT NOT NULL,allow_bots INTEGER NOT NULL,bot_after_seconds INTEGER NOT NULL,created_ms INTEGER NOT NULL,room_id TEXT REFERENCES rooms(id),seat INTEGER);
            CREATE INDEX IF NOT EXISTS match_queue ON match_tickets(mode,room_id);")?;
        let tx = connection.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        if tx.query_row("PRAGMA user_version", [], |r| r.get::<_, u32>(0))? == 0 {
            tx.execute_batch("ALTER TABLE match_tickets ADD COLUMN seen_ms INTEGER NOT NULL DEFAULT 0;
                UPDATE match_tickets SET seen_ms=created_ms;
                CREATE INDEX match_expiry ON match_tickets(seen_ms) WHERE room_id IS NULL;
                PRAGMA user_version=1;")?;
        }
        if !tx.query_row("SELECT EXISTS(SELECT 1 FROM pragma_table_info('rooms') WHERE name='updated_ms')", [], |r| r.get::<_, bool>(0))? {
            tx.execute_batch("ALTER TABLE rooms ADD COLUMN updated_ms INTEGER NOT NULL DEFAULT 0;")?;
        }
        tx.execute_batch("CREATE INDEX IF NOT EXISTS room_age ON rooms(updated_ms);
            CREATE INDEX IF NOT EXISTS ticket_room ON match_tickets(room_id);
            CREATE INDEX IF NOT EXISTS full_receipts ON commands(room_id,json_extract(response,'$.version')) WHERE response NOT IN ('null','0');
            CREATE TRIGGER IF NOT EXISTS delete_room BEFORE DELETE ON rooms BEGIN
              DELETE FROM commands WHERE room_id=OLD.id;
              DELETE FROM journal WHERE room_id=OLD.id;
              DELETE FROM seats WHERE room_id=OLD.id;
              DELETE FROM match_tickets WHERE room_id=OLD.id;
            END;
            CREATE TRIGGER IF NOT EXISTS retire_receipts AFTER UPDATE OF revision ON rooms WHEN NEW.revision>50 BEGIN
              UPDATE commands SET response='0' WHERE room_id=NEW.id AND json_extract(response,'$.version')<=NEW.revision-50 AND response NOT IN ('null','0');
            END;")?;
        tx.commit()?;
        Ok(Self {
            inner: Arc::new(Inner {
                db: Mutex::new(connection),
                rooms: Mutex::new(HashMap::new()),
            }),
        })
    }
    fn cleanup(&self, tx: &Connection, now: u64) -> Result<(), ApiError> {
        let mut expired = tx.prepare("DELETE FROM rooms WHERE id IN (SELECT id FROM rooms WHERE updated_ms>0 AND updated_ms<?1
            AND json_extract(state,'$.game.status') IN ('finished','lobby') ORDER BY updated_ms LIMIT 4) RETURNING id")?;
        let mut rooms = self.inner.rooms.lock().unwrap();
        for id in expired.query_map([now.saturating_sub(30 * 86_400_000)], |r| r.get::<_, String>(0))? {
            rooms.remove(&id?);
        }
        Ok(())
    }
    fn lookup(&self, id: &str) -> Result<Arc<Room>, ApiError> {
        if let Some(found) = self.inner.rooms.lock().unwrap().get(id).cloned() {
            return Ok(found);
        }
        let state: String = self.inner.db.lock().unwrap().query_row("SELECT state FROM rooms WHERE id=?",[id],|r|r.get(0))
            .optional()?.ok_or_else(ApiError::missing)?;
        let game = RoomEnvelope::from_persisted(&state).map_err(ApiError::room_state)?;
        Ok(self.inner.rooms.lock().unwrap().entry(id.into()).or_insert_with(|| room(game)).clone())
    }
    pub fn authenticate(&self, id: &str, token: &str) -> Result<usize, ApiError> {
        let db = self.inner.db.lock().unwrap();
        let seat: Option<usize> = db
            .query_row(
                "SELECT seat FROM seats WHERE room_id=?1 AND token_hash=?2",
                params![id, token_hash(token)],
                |r| r.get(0),
            )
            .optional()?;
        seat.ok_or_else(ApiError::unauthorized)
    }
    pub async fn create(&self, request: CreateRoom) -> Result<Session, ApiError> {
        let id = secure(12)?;
        let invite = secure(6)?.to_uppercase();
        let token = secure(32)?;
        let mut seed = [0u8; 8];
        getrandom::fill(&mut seed).map_err(|_| ApiError::internal("安全随机源不可用"))?;
        let n = name(request.name)?;
        let game = if let Some(draft) = request.deck_draft {
            Game::new_with_deck(
                id.clone(),
                invite.clone(),
                request.mode,
                n,
                draft,
                u64::from_le_bytes(seed),
            )
        } else {
            Game::new(
                id.clone(),
                invite.clone(),
                request.mode,
                n,
                request.deck_id,
                u64::from_le_bytes(seed),
            )
        }
        .map_err(ApiError::bad)?;
        let game = RoomEnvelope::from_game(game);
        let serialized = serde_json::to_string(&game)?;
        let now = trusted_now_ms()?;
        let view = game.view(0, now);
        {
            let mut db = self.inner.db.lock().unwrap();
            let tx = db.transaction()?;
            self.cleanup(&tx, now)?;
            tx.execute(
                "INSERT INTO rooms(id,invite,initial_state,state,updated_ms) VALUES(?1,?2,?3,?3,?4)",
                params![id, invite, serialized, now],
            )?;
            tx.execute(
                "INSERT INTO seats(room_id,seat,token_hash) VALUES(?1,0,?2)",
                params![id, token_hash(&token)],
            )?;
            tx.commit()?;
        }
        self.inner
            .rooms
            .lock()
            .unwrap()
            .insert(id.clone(), room(game));
        Ok(Session {
            room_id: id,
            invite_code: invite,
            token,
            seat: 0,
            view,
        })
    }
    pub async fn join(&self, request: JoinRoom) -> Result<Session, ApiError> {
        let invite = request.invite_code.trim().to_uppercase();
        let id: Option<String> = {
            let db = self.inner.db.lock().unwrap();
            db.query_row("SELECT id FROM rooms WHERE invite=?1", [&invite], |r| {
                r.get(0)
            })
            .optional()?
        };
        let id = id.ok_or_else(ApiError::missing)?;
        let target = self.lookup(&id)?;
        let mut current = target.game.lock().await;
        let n = name(request.name)?;
        for _ in 0..3 {
            *current = self.stored_room(&id)?;
            let mut next = current.clone();
            let (seat, journal) = if let Some(draft) = request.deck_draft.clone() {
                let seat = next
                    .game
                    .join_with_deck(n.clone(), draft.clone())
                    .map_err(ApiError::bad)?;
                (
                    seat,
                    Journal::JoinWithDeck {
                        name: n.clone(),
                        deck_draft: draft,
                    },
                )
            } else {
                let seat = next
                    .game
                    .join(n.clone(), request.deck_id.clone())
                    .map_err(ApiError::bad)?;
                (
                    seat,
                    Journal::Join {
                        name: n.clone(),
                        deck_id: request.deck_id.clone(),
                    },
                )
            };
            next.revision = next.game.version;
            let token = secure(32)?;
            let serialized = serde_json::to_string(&next)?;
            let entry = serde_json::to_string(&journal)?;
            let committed = {
                let mut db = self.inner.db.lock().unwrap();
                let tx = db.transaction()?;
                if tx.execute(
                    "UPDATE rooms SET state=?2,revision=?3,updated_ms=?5 WHERE id=?1 AND revision=?4",
                    params![id, serialized, next.revision, current.revision, trusted_now_ms()?],
                )? != 1
                {
                    false
                } else {
                    tx.execute(
                        "INSERT INTO seats(room_id,seat,token_hash) VALUES(?1,?2,?3)",
                        params![id, seat, token_hash(&token)],
                    )?;
                    tx.execute(
                        "INSERT INTO journal(room_id,version,entry) VALUES(?1,?2,?3)",
                        params![id, next.revision, entry],
                    )?;
                    tx.commit()?;
                    true
                }
            };
            if !committed {
                continue;
            }
            *current = next;
            let view = current.view(seat, trusted_now_ms()?);
            let _ = target.sender.send(current.revision);
            return Ok(Session {
                room_id: id,
                invite_code: invite,
                token,
                seat,
                view,
            });
        }
        Err(ApiError {
            status: StatusCode::CONFLICT,
            error: "version_conflict".into(),
            message: "加入座位CAS冲突，请重试".into(),
            view: None,
        })
    }
    fn stored_room(&self, id: &str) -> Result<RoomEnvelope, ApiError> {
        let db = self.inner.db.lock().unwrap();
        let state: String =
            db.query_row("SELECT state FROM rooms WHERE id=?1", [id], |r| r.get(0))?;
        RoomEnvelope::from_persisted(&state).map_err(ApiError::room_state)
    }
    fn receipt(
        &self,
        id: &str,
        seat: usize,
        command: &Command,
    ) -> Result<Option<RoomView>, ApiError> {
        let db = self.inner.db.lock().unwrap();
        let duplicate: Option<(usize,u64,String,String)> = db.query_row("SELECT seat,expected_version,action,response FROM commands WHERE room_id=?1 AND command_id=?2", params![id, command.command_id], |r| Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?))).optional()?;
        if let Some((owner, version, action, response)) = duplicate {
            let action: SessionAction = serde_json::from_str(&action)?;
            if owner != seat || version != command.expected_version || action != command.action {
                return Err(ApiError {
                    status: StatusCode::CONFLICT,
                    error: "command_id_conflict".into(),
                    message: "commandId已用于另一完整意图".into(),
                    view: None,
                });
            }
            if response == "null" || response == "0" {
                return Err(ApiError {
                    status: StatusCode::CONFLICT,
                    error: "version_conflict".into(),
                    message: if response == "0" { "操作已确认，回执已过期，请刷新牌桌。" } else { "此操作所在的练习分支已撤销" }.into(),
                    view: None,
                });
            }
            return Ok(Some(serde_json::from_str(&response)?));
        }
        Ok(None)
    }
    fn persist(
        &self,
        id: &str,
        prior: &RoomEnvelope,
        transition: &RoomTransition,
        command: Option<&Command>,
        bot_trace: Option<serde_json::Value>,
    ) -> Result<bool, ApiError> {
        let now = trusted_now_ms()?;
        let mut db = self.inner.db.lock().unwrap();
        let tx = db.transaction()?;
        if tx.execute(
            "UPDATE rooms SET state=?2,revision=?3,updated_ms=?5 WHERE id=?1 AND revision=?4",
            params![id, transition.state, transition.version, prior.revision, now],
        )? != 1
        {
            return Ok(false);
        }
        if let [SessionEvent::PracticeRestore { step, .. }] = transition.journal.as_slice() {
            // Keep the command IDs reserved. A retried command must never return an abandoned view.
            tx.execute("DELETE FROM journal WHERE room_id=?1 AND version>?2", params![id,step])?;
            tx.execute("UPDATE commands SET response='null' WHERE room_id=?1 AND json_extract(response,'$.version')>?2", params![id,step])?;
        }
        if let Some(through) = transition.prune_practice_through {
            tx.execute("UPDATE journal SET entry=json_remove(entry,'$.SessionEvents.practiceBefore')
                WHERE room_id=?1 AND version<=?2 AND json_type(entry,'$.SessionEvents.practiceBefore') IS NOT NULL",
                params![id, through])?;
        }
        let entry = serde_json::to_string(&Journal::SessionEvents {
            events: transition.journal.clone(),
            practice_before: transition.save_practice.then(|| serde_json::to_string(prior)).transpose()?,
        })?;
        tx.execute(
            "INSERT INTO journal(room_id,version,entry) VALUES(?1,?2,?3)",
            params![id, transition.version, entry],
        )?;
        if let Some(command) = command {
            let action = serde_json::to_string(&command.action)?;
            let response = serde_json::to_string(&transition.view)?;
            tx.execute("INSERT INTO commands(room_id,command_id,seat,expected_version,action,response) VALUES(?1,?2,?3,?4,?5,?6)",params![id,command.command_id,transition.seat,command.expected_version,action,response])?;
        }
        if let Some(trace) = bot_trace {
            tx.execute(
                "INSERT INTO bot_traces(room_id,version,traces_json,updated_at) SELECT ?1,?2,?3,?4
                 WHERE NOT EXISTS (SELECT 1 FROM bot_traces WHERE room_id=?1 LIMIT 1 OFFSET 3999)",
                params![id, prior.revision, serde_json::to_string(&trace)?, now],
            )?;
        }
        tx.commit()?;
        Ok(true)
    }
    fn run_bots(&self, id: &str, current: &mut RoomEnvelope, target: &Room, now: u64) -> Result<(),ApiError> {
        for _ in 0..8 {
            let Some((seat, command, raw_action, trace)) = crate::matchmaking::next_bot_with_trace(current) else { break };
            let record_trace = trace.is_some()
                || current.players.get(seat).is_some_and(|p| p.bot_difficulty == crate::bot::Difficulty::Master);
            let next = current.transition(seat,Some(command.clone()),now).map_err(ApiError::bad)?;
            let accepted = next.outcome == "accepted";
            let receipt = accepted.then_some(&command);
            let bot_trace = record_trace.then(|| {
                let view = current.game.view(seat);
                let decision_type = if view.pending_choice.is_some() {
                    "choice"
                } else if current.pacing.window.is_some() {
                    "response"
                } else {
                    "action"
                };
                let chosen_idx = view.legal_actions.iter().position(|l| l.action == raw_action);
                serde_json::json!({
                    "roomId": id,
                    "version": current.revision,
                    "seat": seat,
                    "team": current.game.team(seat),
                    "decisionType": decision_type,
                    "view": view,
                    "legalActions": view.legal_actions,
                    "chosenAction": raw_action,
                    "chosenIndex": chosen_idx,
                    "executedIndex": if accepted { chosen_idx } else { None },
                    "accepted": accepted,
                    "fallback": false,
                    "search": trace,
                })
            });
            if self.persist(id,current,&next,receipt,bot_trace)? {
                *current = serde_json::from_str(&next.state)?;
                let _ = target.sender.send(current.revision);
            } else {
                *current = self.stored_room(id)?;
                if current.practice.is_some() { break; }
            }
        }
        Ok(())
    }
    pub async fn state(&self, id: &str, token: &str) -> Result<RoomView, ApiError> {
        self.state_at_now(id, token, trusted_now_ms()?).await
    }
    pub async fn state_at_now(
        &self,
        id: &str,
        token: &str,
        now: u64,
    ) -> Result<RoomView, ApiError> {
        let seat = self.authenticate(id, token)?;
        let target = self.lookup(id)?;
        let mut current = target.game.lock().await;
        self.poll_seat(id,seat,now,&target,&mut current)
    }
    fn poll_seat(&self,id:&str,seat:usize,now:u64,target:&Room,current:&mut RoomEnvelope) -> Result<RoomView,ApiError> {
        for _ in 0..3 {
            *current = self.stored_room(id)?;
            let transition = current.transition(seat, None, now).map_err(ApiError::bad)?;
            if transition.changed {
                if !self.persist(id, current, &transition, None, None)? { continue; }
                *current = serde_json::from_str(&transition.state)?;
                let _ = target.sender.send(current.revision);
            }
            self.run_bots(id,current,target,now)?;
            return Ok(if current.revision == transition.version { transition.view } else { current.view(seat,now) });
        }
        Err(ApiError::internal("到期推进CAS持续冲突，请重试轮询"))
    }
    pub async fn command(
        &self,
        id: &str,
        token: &str,
        command: Command,
    ) -> Result<RoomView, ApiError> {
        self.command_at_now(id, token, command, trusted_now_ms()?)
            .await
    }
    pub async fn command_at_now(
        &self,
        id: &str,
        token: &str,
        command: Command,
        now: u64,
    ) -> Result<RoomView, ApiError> {
        if command.command_id.starts_with("bot:") { return Err(ApiError::bad("此命令标识由人机席位使用")); }
        if command.command_id.is_empty() || command.command_id.len() > 128 {
            return Err(ApiError::bad("commandId长度须为1至128字节"));
        }
        let seat = self.authenticate(id, token)?;
        let target = self.lookup(id)?;
        let mut current = target.game.lock().await;
        // Original receipt always precedes trusted-time expiry, including after restart.
        if let Some(receipt) = self.receipt(id, seat, &command)? {
            // A receipt may predate the current practice branch. Do not advance it on retry.
            if receipt.practice.is_none() && receipt.status == "playing" && receipt.players.iter().any(|p| p.is_bot) {
                self.poll_seat(id,seat,now,&target,&mut current)?;
            }
            return Ok(receipt);
        }
        let narrow = matches!(
            command.action,
            SessionAction::BeginResponse { .. }
                | SessionAction::PassResponse { .. }
                | SessionAction::CancelAndPass { .. }
        );
        for _ in 0..3 {
            *current = self.stored_room(id)?;
            let checkpoint = match command.action {
                SessionAction::RewindPractice { step } if current.practice.is_some() && step < current.revision =>
                    self.inner.db.lock().unwrap().query_row(
                        "SELECT json_extract(entry,'$.SessionEvents.practiceBefore') FROM journal WHERE room_id=?1 AND version=?2",
                        params![id, step + 1], |row| row.get::<_, Option<String>>(0)
                    ).optional()?.flatten(),
                _ => None,
            };
            let transition = current
                .transition_with_checkpoint(seat, Some(command.clone()), now, checkpoint.as_deref())
                .map_err(ApiError::bad)?;
            if transition.changed {
                let receipt = (transition.outcome == "accepted").then_some(&command);
                if !self.persist(id, &current, &transition, receipt, None)? {
                    if let Some(receipt) = self.receipt(id, seat, &command)? {
                        return Ok(receipt);
                    }
                    // Only decision metadata can retry with the original intent. The reducer
                    // rechecks the same window and this seat's state; paid actions never rebase.
                    if narrow {
                        continue;
                    }
                    *current = self.stored_room(id)?;
                    return Err(ApiError {
                        status: StatusCode::CONFLICT,
                        error: "version_conflict".into(),
                        message: "CAS失败，请刷新并重新确认".into(),
                        view: Some(Box::new(current.view(seat, now))),
                    });
                }
                *current = serde_json::from_str(&transition.state)?;
                let _ = target.sender.send(current.revision);
            }
            if transition.outcome == "rejected" {
                let code = transition
                    .error_code
                    .unwrap_or_else(|| "invalid_action".into());
                return Err(ApiError {
                    status: if code == "invalid_action" {
                        StatusCode::BAD_REQUEST
                    } else {
                        StatusCode::CONFLICT
                    },
                    error: code,
                    message: transition.error_message.unwrap_or_default(),
                    view: Some(Box::new(transition.view)),
                });
            }
            if !matches!(command.action, SessionAction::RewindPractice { .. }) {
                self.run_bots(id,&mut current,&target,now)?;
            }
            return Ok(transition.view);
        }
        *current = self.stored_room(id)?;
        Err(ApiError {
            status: StatusCode::CONFLICT,
            error: "version_conflict".into(),
            message: "响应意图CAS持续冲突，请刷新后重试原意图".into(),
            view: Some(Box::new(current.view(seat, now))),
        })
    }

    pub async fn quote(
        &self,
        id: &str,
        token: &str,
        request: QuoteRequest,
    ) -> Result<Quote, ApiError> {
        let seat = self.authenticate(id, token)?;
        let current = self.stored_room(id)?;
        current.quote(seat, request).map_err(ApiError::bad)
    }
    /// Offline audit, never an HTTP endpoint: reproduce state using fixed versions + seed + ordered journal.
    pub fn replay(&self, id: &str) -> Result<RoomEnvelope, ApiError> {
        let db = self.inner.db.lock().unwrap();
        replay_connection(&db, id)
    }
    /// Opens an existing database with SQLite read-only flags; does not migrate,
    /// change pragmas, write state, or load tokens into the room service.
    pub fn open_read_only(path: impl AsRef<FilePath>) -> Result<Self, ApiError> {
        let db = Connection::open_with_flags(
            path,
            OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )?;
        db.busy_timeout(Duration::from_secs(5))?;
        Ok(Self {
            inner: Arc::new(Inner {
                db: Mutex::new(db),
                rooms: Mutex::new(HashMap::new()),
            }),
        })
    }
    /// Consistent read snapshot, even while the normal service continues writing.
    pub fn audit_replay(&self, id: &str) -> Result<ReplayAudit, ApiError> {
        let mut db = self.inner.db.lock().unwrap();
        let tx = db.transaction()?;
        let replayed = replay_connection(&tx, id)?;
        let stored: String =
            tx.query_row("SELECT state FROM rooms WHERE id=?1", [id], |r| r.get(0))?;
        let persisted = RoomEnvelope::from_persisted(&stored).map_err(ApiError::room_state)?;
        let canonical = serde_json::to_vec(&persisted)?;
        let replay_bytes = serde_json::to_vec(&replayed)?;
        let journal_entries =
            tx.query_row("SELECT COUNT(*) FROM journal WHERE room_id=?1", [id], |r| {
                r.get(0)
            })?;
        let result = ReplayAudit {
            room_id: id.into(),
            version: persisted.version,
            journal_entries,
            status: persisted.status.clone(),
            matches: canonical == replay_bytes,
            persisted_digest: format!("{:x}", Sha256::digest(&canonical)),
            replayed_digest: format!("{:x}", Sha256::digest(&replay_bytes)),
            versions: persisted.versions,
        };
        tx.commit()?;
        Ok(result)
    }
}
fn replay_connection(db: &Connection, id: &str) -> Result<RoomEnvelope, ApiError> {
    let initial: String =
        db.query_row("SELECT initial_state FROM rooms WHERE id=?1", [id], |r| {
            r.get(0)
        })?;
    let mut game = RoomEnvelope::from_persisted(&initial).map_err(ApiError::room_state)?;
    let mut statement =
        db.prepare("SELECT entry FROM journal WHERE room_id=?1 ORDER BY version")?;
    let mut rows = statement.query([id])?;
    while let Some(row) = rows.next()? {
        let entry: String = row.get(0)?;
        game = game.replay_entry(serde_json::from_str(&entry)?).map_err(ApiError::internal)?;
    }
    Ok(game)
}
fn bearer(headers: &HeaderMap) -> Result<&str, ApiError> {
    headers
        .get("authorization")
        .and_then(|h| h.to_str().ok())
        .and_then(|h| h.strip_prefix("Bearer "))
        .filter(|s| !s.is_empty())
        .ok_or_else(ApiError::unauthorized)
}
async fn health() -> Json<serde_json::Value> {
    Json(
        serde_json::json!({"ok":true,"service":"hegemony-rust","engineVersion":catalog::ENGINE_VERSION}),
    )
}
async fn get_catalog() -> Json<catalog::Catalog> {
    Json(catalog::catalog().clone())
}
async fn room_catalog(
    State(store): State<Store>,
    Path(id): Path<String>,
    headers: HeaderMap,
) -> Result<Json<catalog::Catalog>, ApiError> {
    store.authenticate(&id, bearer(&headers)?)?;
    store.lookup(&id)?;
    Ok(Json(catalog::catalog().clone()))
}
async fn create_room(
    State(store): State<Store>,
    Json(request): Json<CreateRoom>,
) -> Result<Json<Session>, ApiError> {
    Ok(Json(store.create(request).await?))
}
async fn join_room(
    State(store): State<Store>,
    Json(request): Json<JoinRoom>,
) -> Result<Json<Session>, ApiError> {
    Ok(Json(store.join(request).await?))
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Poll {
    after_version: Option<u64>,
}
fn polled(view: RoomView, after: Option<u64>) -> Response {
    if after == Some(view.version) {
        StatusCode::NO_CONTENT.into_response()
    } else {
        Json(view).into_response()
    }
}
async fn get_state(
    State(store): State<Store>,
    Path(id): Path<String>,
    Query(poll): Query<Poll>,
    headers: HeaderMap,
) -> Result<Response, ApiError> {
    Ok(polled(store.state(&id, bearer(&headers)?).await?, poll.after_version))
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Spectate {
    invite: String,
    after_version: Option<u64>,
}
async fn spectate(
    State(store): State<Store>,
    Path(id): Path<String>,
    Query(query): Query<Spectate>,
) -> Result<Response, ApiError> {
    let state: String = store.inner.db.lock().unwrap().query_row(
        "SELECT state FROM rooms WHERE id=? AND invite=?",
        params![id, query.invite.trim().to_uppercase()], |row| row.get(0),
    ).optional()?.ok_or_else(ApiError::missing)?;
    let room = RoomEnvelope::from_persisted(&state).map_err(ApiError::room_state)?;
    Ok(polled(room.spectator_view(trusted_now_ms()?), query.after_version))
}
#[derive(Deserialize)]
struct ReplayQuery {
    invite: Option<String>,
}

async fn get_replay(
    State(store): State<Store>,
    Path(id): Path<String>,
    Query(query): Query<ReplayQuery>,
    headers: HeaderMap,
) -> Result<impl IntoResponse, ApiError> {
    if query.invite.is_none() {
        store.authenticate(&id, bearer(&headers)?)?;
    }
    let invite = query.invite.map(|s| s.trim().to_uppercase());
    let (initial, entries) = {
        let db = store.inner.db.lock().unwrap();
        let (current, initial): (String, String) = db.query_row(
            "SELECT state,initial_state FROM rooms WHERE id=?1 AND (?2 IS NULL OR invite=?2)",
            params![id, invite], |row| Ok((row.get(0)?, row.get(1)?)),
        ).optional()?.ok_or_else(ApiError::missing)?;
        let room = RoomEnvelope::from_persisted(&current).map_err(ApiError::room_state)?;
        room.require_finished().map_err(ApiError::bad)?;
        let mut statement = db.prepare("SELECT entry FROM journal WHERE room_id=?1 AND version<=?2 ORDER BY version")?;
        let entries = statement.query_map(params![id, room.revision], |row| row.get::<_, String>(0))?
            .collect::<Result<Vec<_>, _>>()?;
        (initial, entries)
    };
    let frames = tokio::task::spawn_blocking(move || replay::frames(&initial, entries))
        .await.map_err(|e| ApiError::internal(e.to_string()))?.map_err(ApiError::room_state)?;
    Ok(([("cache-control", "no-store")], Json(frames)))
}
async fn get_bot_traces(
    State(store): State<Store>,
    Path(id): Path<String>,
    Query(query): Query<ReplayQuery>,
    headers: HeaderMap,
) -> Result<impl IntoResponse, ApiError> {
    if query.invite.is_none() {
        store.authenticate(&id, bearer(&headers)?)?;
    }
    let invite = query.invite.map(|s| s.trim().to_uppercase());
    let stored_traces = {
        let db = store.inner.db.lock().unwrap();
        let current: String = db.query_row(
            "SELECT state FROM rooms WHERE id=?1 AND (?2 IS NULL OR invite=?2)",
            params![id, invite], |row| row.get(0),
        ).optional()?.ok_or_else(ApiError::missing)?;
        let room = RoomEnvelope::from_persisted(&current).map_err(ApiError::room_state)?;
        room.require_finished().map_err(ApiError::bad)?;
        let mut statement = db.prepare("SELECT traces_json FROM bot_traces WHERE room_id=?1 AND version<?2 ORDER BY version")?;
        let rows = statement.query_map(params![id, room.revision], |row| row.get::<_, String>(0))?;
        rows.collect::<Result<Vec<_>, _>>()?
    };
    let traces = stored_traces.iter().map(|row| serde_json::from_str::<serde_json::Value>(row))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(([("cache-control", "no-store")], Json(traces)))
}
async fn post_command(
    State(store): State<Store>,
    Path(id): Path<String>,
    headers: HeaderMap,
    Json(command): Json<Command>,
) -> Result<Json<RoomView>, ApiError> {
    Ok(Json(store.command(&id, bearer(&headers)?, command).await?))
}
async fn post_quote(
    State(store): State<Store>,
    Path(id): Path<String>,
    headers: HeaderMap,
    Json(request): Json<QuoteRequest>,
) -> Result<Json<Quote>, ApiError> {
    Ok(Json(store.quote(&id, bearer(&headers)?, request).await?))
}
async fn events(
    State(store): State<Store>,
    Path(id): Path<String>,
    headers: HeaderMap,
) -> Result<impl IntoResponse, ApiError> {
    store.authenticate(&id, bearer(&headers)?)?;
    let target = store.lookup(&id)?;
    let mut receiver = target.sender.subscribe();
    let stream = async_stream::stream! {
        loop {
            match receiver.recv().await {
                Ok(version) => yield Ok::<_, Infallible>(Event::default().event("version")
                    .data(format!(r#"{{"version":{version}}}"#))),
                Err(broadcast::error::RecvError::Lagged(_)) => continue,
                Err(broadcast::error::RecvError::Closed) => break,
            }
        }
    };
    Ok(Sse::new(stream).keep_alive(
        KeepAlive::new()
            .interval(Duration::from_secs(15))
            .text("keepalive"),
    ))
}
pub fn router(store: Store) -> Router {
    let directory = std::env::var("WEB_DIST").unwrap_or_else(|_| "web/dist".into());
    Router::new()
        .merge(matches::routes())
        .route("/api/health", get(health))
        .route("/api/catalog", get(get_catalog))
        .route("/api/rooms", post(create_room))
        .route("/api/rooms/join", post(join_room))
        .route("/api/rooms/{roomId}/state", get(get_state))
        .route("/api/rooms/{roomId}/spectate", get(spectate))
        .route("/api/rooms/{roomId}/replay", get(get_replay))
        .route("/api/rooms/{roomId}/bot-traces", get(get_bot_traces))
        .route("/api/rooms/{roomId}/catalog", get(room_catalog))
        .route("/api/rooms/{roomId}/events", get(events))
        .route("/api/rooms/{roomId}/commands", post(post_command))
        .route("/api/rooms/{roomId}/quote", post(post_quote))
        .layer(DefaultBodyLimit::max(32 * 1024))
        .fallback_service(
            ServeDir::new(&directory).fallback(ServeFile::new(format!("{directory}/index.html"))),
        )
        .with_state(store)
}

#[cfg(test)]
mod public_pass_metadata_tests {
    use super::*;

    #[test]
    fn public_pass_metadata_preserves_native_journal_replay() {
        let before = RoomEnvelope::from_game(crate::jc029_tests::game(0));
        let command = RoomCommand {
            command_id: "public-pass-replay-test".into(),
            expected_version: before.revision,
            action: SessionAction::Game {
                action: crate::model::Action::new("pass"),
            },
        };
        let accepted = before.transition(0, Some(command), 0).unwrap();
        assert_eq!(accepted.outcome, "accepted");
        let row = serde_json::json!({"SessionEvents": {
            "events": accepted.journal,
            "publicPasses": [{"id": format!("{}:0", accepted.version),
                "version": accepted.version, "playerId": "p0", "playerName": "P0",
                "turn": before.turn, "phase": "action", "step": "team:0",
                "region": null, "reason": "pass"}]
        }});
        let journal: Journal = serde_json::from_value(row).unwrap();
        let Journal::SessionEvents { events, .. } = journal else {
            panic!("public metadata changed the journal kind");
        };
        let replayed = before.replay_events(&events).unwrap();
        assert_eq!(serde_json::to_string(&replayed).unwrap(), accepted.state);
        for seat in 0..before.players.len() {
            assert_eq!(
                serde_json::to_value(replayed.view(seat, 0)).unwrap(),
                serde_json::to_value(RoomEnvelope::from_persisted(&accepted.state).unwrap().view(seat, 0)).unwrap()
            );
        }
    }
}
