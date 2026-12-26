//! Finite, trusted-time session policy around the unchanged deterministic rules.
//! Hosts authenticate seats and check original receipts before calling this reducer.
use crate::{catalog, engine::RuleResult, model::*};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

mod practice;
pub mod replay;
pub use practice::{Practice, PracticeStep};

pub const UNSUPPORTED_ROOM_VERSION: &str = "unsupported_room_version";
pub const INTENT_DURATION_MS: u64 = 15_000;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RoomCommand {
    pub command_id: String,
    pub expected_version: u64,
    pub action: SessionAction,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum SessionAction {
    SetBot { seat: usize, occupied: bool },
    PauseRoom,
    ResumeRoom,
    Concede,
    RewindPractice { step: u64 },
    Game {
        action: Action,
    },
    BeginResponse {
        #[serde(rename = "windowId")]
        window_id: String,
        #[serde(rename = "intentId")]
        intent_id: String,
    },
    PassResponse {
        #[serde(rename = "windowId")]
        window_id: String,
    },
    CancelAndPass {
        #[serde(rename = "windowId")]
        window_id: String,
        #[serde(rename = "intentId")]
        intent_id: String,
    },
    SubmitResponse {
        #[serde(rename = "windowId")]
        window_id: String,
        #[serde(rename = "intentId")]
        intent_id: String,
        action: Action,
    },
}
impl From<Action> for SessionAction {
    fn from(action: Action) -> Self {
        Self::Game { action }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "camelCase")]
pub enum Decision {
    Undecided {
        #[serde(rename = "deadlineMs")]
        deadline_ms: u64,
    },
    Composing {
        #[serde(rename = "intentId")]
        intent_id: String,
    },
    Passed,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PriorityWindow {
    pub id: String,
    pub stack_top_id: String,
    pub holder_team: usize,
    pub members: BTreeMap<usize, Decision>,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Pacing {
    pub window_seq: u64,
    pub last_server_now_ms: u64,
    pub window: Option<PriorityWindow>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pause: Option<RoomPause>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RoomPause {
    pub paused_at_ms: u64,
    pub paused_by: usize,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RoomEnvelope {
    pub state_schema: u32,
    pub revision: u64,
    pub versions: Versions,
    pub game: Game,
    pub pacing: Pacing,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub practice: Option<Practice>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MemberView {
    pub player_id: String,
    pub status: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub deadline_ms: Option<u64>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResponseWindowView {
    pub id: String,
    pub stack_top_id: String,
    pub holder_team: usize,
    pub members: Vec<MemberView>,
    pub can_begin: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub my_intent_id: Option<String>,
    /// Display-only sources before BeginResponse. Never submit these summaries.
    #[serde(default)]
    pub preview_sources: Vec<ResponseSourceHint>,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ResponseSourceHint {
    pub kind: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub card_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ability_id: Option<String>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RoomView {
    #[serde(flatten)]
    pub game: View,
    pub server_now_ms: u64,
    pub response_window: Option<ResponseWindowView>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pause: Option<RoomPause>,
    pub can_pause: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub practice: Option<Practice>,
}
impl std::ops::Deref for RoomView {
    type Target = View;
    fn deref(&self) -> &View {
        &self.game
    }
}
impl std::ops::Deref for RoomEnvelope {
    type Target = Game;
    fn deref(&self) -> &Game {
        &self.game
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum SessionEvent {
    PracticeRestore {
        step: u64,
        revision: u64,
        server_now_ms: u64,
        window_seq: u64,
    },
    Tick {
        server_now_ms: u64,
    },
    Command {
        seat: usize,
        command: RoomCommand,
        server_now_ms: u64,
    },
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RoomTransition {
    pub state: String,
    pub view: RoomView,
    pub version: u64,
    pub seat: usize,
    pub changed: bool,
    pub save_practice: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub prune_practice_through: Option<u64>,
    pub journal: Vec<SessionEvent>,
    pub outcome: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error_code: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error_message: Option<String>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QuoteRequest {
    pub window_id: String,
    pub intent_id: String,
    pub draft: Option<Action>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Quote {
    pub version: u64,
    pub window_id: String,
    pub intent_id: String,
    pub legal_actions: Vec<LegalAction>,
    pub ready: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub normalized_action: Option<Action>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

fn failure(code: &str, message: impl Into<String>) -> (String, String) {
    (code.into(), message.into())
}
impl RoomEnvelope {
    pub fn from_game(game: Game) -> Self {
        Self {
            state_schema: 4,
            revision: game.version,
            versions: game.versions.clone(),
            game,
            pacing: Pacing::default(),
            practice: None,
        }
    }
    pub fn check_version(state: &str) -> RuleResult<()> {
        #[derive(Deserialize)]
        struct Header {
            state_schema: Option<u32>,
            versions: Versions,
        }
        let header: Header = serde_json::from_str(state).map_err(|_| UNSUPPORTED_ROOM_VERSION)?;
        if header.state_schema != Some(4)
            || header.versions.rules != catalog::RULES_VERSION
            || header.versions.card_pool != catalog::POOL_VERSION
            || header.versions.engine != catalog::ENGINE_VERSION
        {
            return Err(UNSUPPORTED_ROOM_VERSION.into());
        }
        Ok(())
    }
    pub fn from_persisted(state: &str) -> RuleResult<Self> {
        Self::check_version(state)?;
        serde_json::from_str(state).map_err(|e| e.to_string())
    }
    fn synchronize_window(&mut self, now: u64, force: bool) -> RuleResult<()> {
        let top = self
            .game
            .stack
            .last()
            .filter(|_| self.game.status == "playing" && self.game.pending.is_none());
        let Some(top) = top else {
            self.pacing.window = None;
            return Ok(());
        };
        if !force
            && self.pacing.window.as_ref().is_some_and(|w| {
                w.stack_top_id == top.id && w.holder_team == self.game.priority_team
            })
        {
            return Ok(());
        }
        let deadline = now.checked_add(INTENT_DURATION_MS).ok_or("响应期限溢出")?;
        self.pacing.window_seq = self
            .pacing
            .window_seq
            .checked_add(1)
            .ok_or("响应窗口序号溢出")?;
        let members = self
            .game
            .players
            .iter()
            .filter(|p| !p.eliminated && self.game.team(p.seat) == self.game.priority_team)
            .map(|p| {
                (
                    p.seat,
                    if self.game.passed.contains(&p.seat) {
                        Decision::Passed
                    } else {
                        Decision::Undecided {
                            deadline_ms: deadline,
                        }
                    },
                )
            })
            .collect();
        self.pacing.window = Some(PriorityWindow {
            id: format!("response:{}", self.pacing.window_seq),
            stack_top_id: top.id.clone(),
            holder_team: self.game.priority_team,
            members,
        });
        Ok(())
    }
    fn offers(&self, seat: usize) -> Vec<LegalAction> {
        self.game
            .legal_actions(seat)
            .into_iter()
            .filter(|a| a.action.is_response())
            .collect()
    }
    pub fn view(&self, seat: usize, server_now_ms: u64) -> RoomView {
        self.project(Some(seat), server_now_ms)
    }
    pub fn spectator_view(&self, server_now_ms: u64) -> RoomView {
        self.project(None, server_now_ms)
    }
    fn project(&self, viewer: Option<usize>, server_now_ms: u64) -> RoomView {
        let mut view = self.game.project(viewer);
        view.version = self.revision;
        let response_window = self.pacing.window.as_ref().map(|w| {
            let mine = viewer.and_then(|seat| w.members.get(&seat));
            let can_begin = self.pacing.pause.is_none()
                && matches!(mine, Some(Decision::Undecided { .. }))
                && view
                    .legal_actions
                    .iter()
                    .any(|a| a.action.is_response());
            // Reuse the caller's already-computed engine candidates. No trial,
            // intent, ID allocation, target disclosure or mutable session call.
            let mut seen = BTreeSet::new();
            let preview_sources = if can_begin && matches!(mine, Some(Decision::Undecided { deadline_ms })
                if *deadline_ms > server_now_ms.max(self.pacing.last_server_now_ms)) {
                view.legal_actions.iter().filter(|a| a.action.is_response())
                    .filter_map(|a| {
                        let key=(a.action.kind.clone(),a.action.card_id.clone(),a.action.ability_id.clone());
                        seen.insert(key.clone()).then_some(ResponseSourceHint {kind:key.0,card_id:key.1,ability_id:key.2})
                    }).collect()
            } else { vec![] };
            if !matches!(mine, Some(Decision::Composing { .. })) {
                view.legal_actions.retain(|a| a.action.kind == "pass" || a.action.kind == "inspect-hidden");
            }
            ResponseWindowView {
                id: w.id.clone(),
                stack_top_id: w.stack_top_id.clone(),
                holder_team: w.holder_team,
                members: w
                    .members
                    .iter()
                    .map(|(seat, d)| MemberView {
                        player_id: format!("p{seat}"),
                        status: match d {
                            Decision::Undecided { .. } => "undecided",
                            Decision::Composing { .. } => "composing",
                            Decision::Passed => "passed",
                        }
                        .into(),
                        deadline_ms: if let Decision::Undecided { deadline_ms } = d {
                            Some(*deadline_ms)
                        } else {
                            None
                        },
                    })
                    .collect(),
                can_begin,
                preview_sources,
                my_intent_id: if let Some(Decision::Composing { intent_id }) = mine {
                    Some(intent_id.clone())
                } else {
                    None
                },
            }
        });
        if self.pacing.pause.is_some() {
            view.legal_actions.clear();
        }
        RoomView {
            game: view,
            server_now_ms: self.pacing.pause.as_ref().map_or_else(
                || server_now_ms.max(self.pacing.last_server_now_ms),
                |p| p.paused_at_ms,
            ),
            response_window,
            pause: self.pacing.pause.clone(),
            can_pause: viewer.is_some() && self.game.status == "playing",
            practice: if viewer == Some(0) { self.practice.clone() } else { None },
        }
    }
    fn expire_due(&mut self, now: u64, revision: u64) -> RuleResult<bool> {
        if self.pacing.pause.is_some() {
            return Ok(false);
        }
        let Some(w) = self.pacing.window.clone() else {
            return Ok(false);
        };
        let due: Vec<_> = w
            .members
            .iter()
            .filter_map(|(s, d)| match d {
                Decision::Undecided { deadline_ms } if now >= *deadline_ms => Some(*s),
                _ => None,
            })
            .collect();
        if due.is_empty() {
            return Ok(false);
        }
        if due.contains(&0) { self.record_decision(None, revision); }
        for seat in due {
            if self
                .pacing
                .window
                .as_ref()
                .is_none_or(|current| current.id != w.id)
            {
                break;
            }
            self.pacing
                .window
                .as_mut()
                .unwrap()
                .members
                .insert(seat, Decision::Passed);
            self.game
                .apply_at_revision(seat, Action::new("pass"), revision)?;
            self.synchronize_window(now, false)?;
        }
        self.revision = revision;
        self.game.version = revision;
        self.pacing.last_server_now_ms = now;
        Ok(true)
    }
    fn require_member(&self, seat: usize, id: &str) -> Result<&Decision, (String, String)> {
        let w = self
            .pacing
            .window
            .as_ref()
            .filter(|w| w.id == id)
            .ok_or_else(|| failure("window_expired", "响应窗口已经改变或关闭"))?;
        w.members
            .get(&seat)
            .ok_or_else(|| failure("invalid_action", "此座位不持有该响应窗口的优先权"))
    }
    fn commit_action(
        &mut self,
        seat: usize,
        command: &RoomCommand,
        now: u64,
        revision: u64,
        checkpoint: Option<&str>,
    ) -> Result<(), (String, String)> {
        if command.command_id.is_empty() || command.command_id.len() > 128 {
            return Err(failure("invalid_action", "commandId长度须为1至128字节"));
        }
        let strict = matches!(
            command.action,
            SessionAction::Game { .. }
                | SessionAction::RewindPractice { .. }
                | SessionAction::SetBot { .. }
                | SessionAction::SubmitResponse { .. }
                | SessionAction::PauseRoom
                | SessionAction::ResumeRoom
                | SessionAction::Concede
        );
        if (strict && command.expected_version != self.revision)
            || command.expected_version > self.revision
        {
            return Err(failure(
                "version_conflict",
                "房间已更新，请重新报价并确认动作",
            ));
        }
        if self.pacing.pause.is_some() && !matches!(command.action, SessionAction::ResumeRoom) {
            return Err(failure("room_paused", "此桌已暂停，请先恢复对局"));
        }
        if seat == 0 {
            self.record_decision(Some(&command.action), revision);
        }
        match &command.action {
            SessionAction::RewindPractice { step } => {
                return self.rewind(seat, *step, checkpoint, now, revision);
            }
            SessionAction::SetBot { seat: target, occupied } => {
                self.game.version = revision;
                self.game.set_bot(seat, *target, *occupied).map_err(|m| failure("invalid_action", m))?;
            }
            SessionAction::PauseRoom => {
                if self.game.status != "playing" {
                    return Err(failure("invalid_action", "只有进行中的对局可以暂停"));
                }
                self.pacing.pause = Some(RoomPause {
                    paused_at_ms: now,
                    paused_by: seat,
                });
            }
            SessionAction::ResumeRoom => {
                let pause = self
                    .pacing
                    .pause
                    .as_ref()
                    .ok_or_else(|| failure("invalid_action", "此桌尚未暂停"))?;
                self.restart_clock(pause.paused_at_ms, now)
                    .map_err(|e| failure("invalid_action", e))?;
                self.pacing.pause = None;
            }
            SessionAction::Concede => {
                if self.game.status != "playing" {
                    return Err(failure("invalid_action", "只有进行中的对局可以投降"));
                }
                let Some(player) = self.game.players.get(seat) else {
                    return Err(failure("invalid_action", "无效座位"));
                };
                let opp_team = 1 - self.game.team(seat);
                let name = player.name.clone();
                self.game.version = revision;
                self.game.note(format!("{name} 掀桌投降"));
                self.game.finish(opp_team);
                self.pacing.window = None;
                self.pacing.pause = None;
            }
            SessionAction::Game { action } => {
                let inspection=action.kind=="inspect-hidden";
                if self.pacing.window.is_some() && !inspection {
                    return Err(failure(
                        "invalid_action",
                        "请先决定是否连锁，再通过响应提交或明确让过",
                    ));
                }
                self.game
                    .apply_at_revision(seat, action.clone(), revision)
                    .map_err(|m| failure("invalid_action", m))?;
                self.synchronize_window(now, !inspection)
                    .map_err(|m| failure("invalid_action", m))?;
            }
            SessionAction::BeginResponse {
                window_id,
                intent_id,
            } => {
                if intent_id.is_empty() || intent_id.len() > 128 {
                    return Err(failure("invalid_action", "intentId长度须为1至128字节"));
                }
                match self.require_member(seat, window_id)? {
                    Decision::Composing {
                        intent_id: original,
                    } if original == intent_id => {}
                    Decision::Undecided { .. } => {}
                    _ => {
                        return Err(failure(
                            "window_expired",
                            "本席已决定或已让过，不能重复开始",
                        ))
                    }
                }
                if self.offers(seat).is_empty() {
                    return Err(failure(
                        "invalid_action",
                        "你当前没有合法响应动作，可明确让过",
                    ));
                }
                self.pacing.window.as_mut().unwrap().members.insert(
                    seat,
                    Decision::Composing {
                        intent_id: intent_id.clone(),
                    },
                );
            }
            SessionAction::PassResponse { window_id } => {
                if !matches!(
                    self.require_member(seat, window_id)?,
                    Decision::Undecided { .. }
                ) {
                    return Err(failure(
                        "window_expired",
                        "本席已决定；编辑中的响应应使用取消并让过",
                    ));
                }
                self.pacing
                    .window
                    .as_mut()
                    .unwrap()
                    .members
                    .insert(seat, Decision::Passed);
                self.game
                    .apply_at_revision(seat, Action::new("pass"), revision)
                    .map_err(|m| failure("invalid_action", m))?;
                self.synchronize_window(now, false)
                    .map_err(|m| failure("invalid_action", m))?;
            }
            SessionAction::CancelAndPass {
                window_id,
                intent_id,
            } => {
                if !matches!(self.require_member(seat, window_id)?, Decision::Composing { intent_id: current } if current == intent_id)
                {
                    return Err(failure(
                        "window_expired",
                        "响应编辑意图已改变，不能撤回已付款声明",
                    ));
                }
                self.pacing
                    .window
                    .as_mut()
                    .unwrap()
                    .members
                    .insert(seat, Decision::Passed);
                self.game
                    .apply_at_revision(seat, Action::new("pass"), revision)
                    .map_err(|m| failure("invalid_action", m))?;
                self.synchronize_window(now, false)
                    .map_err(|m| failure("invalid_action", m))?;
            }
            SessionAction::SubmitResponse {
                window_id,
                intent_id,
                action,
            } => {
                if !matches!(self.require_member(seat, window_id)?, Decision::Composing { intent_id: current } if current == intent_id)
                {
                    return Err(failure("window_expired", "请在当前窗口开始连锁并重新确认"));
                }
                if !action.is_response() {
                    return Err(failure("invalid_action", "该动作不是可提交的普通响应"));
                }
                self.game
                    .apply_at_revision(seat, action.clone(), revision)
                    .map_err(|m| failure("invalid_action", m))?;
                self.synchronize_window(now, true)
                    .map_err(|m| failure("invalid_action", m))?;
            }
        }
        self.revision = revision;
        self.game.version = revision;
        self.pacing.last_server_now_ms = now;
        Ok(())
    }
    pub fn transition(
        &self,
        seat: usize,
        command: Option<RoomCommand>,
        observed_now_ms: u64,
    ) -> RuleResult<RoomTransition> {
        self.transition_with_checkpoint(seat, command, observed_now_ms, None)
    }
    pub fn transition_with_checkpoint(
        &self,
        seat: usize,
        command: Option<RoomCommand>,
        observed_now_ms: u64,
        checkpoint: Option<&str>,
    ) -> RuleResult<RoomTransition> {
        if seat >= self.game.players.len() {
            return Err("无此认证座位".into());
        }
        let now = observed_now_ms.max(self.pacing.last_server_now_ms);
        let revision = self.revision.checked_add(1).ok_or("房间revision溢出")?;
        let mut next = self.clone();
        let mut journal = vec![];
        if let (Some(cmd), Some(practice)) = (&command, &self.practice) {
            if cmd.expected_version < practice.branch {
                return self.result(seat, now, vec![], Some(failure("version_conflict", "已悔棋，请在当前牌桌重新操作")));
            }
        }
        // A restore replaces the old clock. It must not generate a timeout on that timeline.
        let restoring = matches!(command.as_ref().map(|cmd| &cmd.action), Some(SessionAction::RewindPractice { .. }));
        if !restoring && next.expire_due(now, revision)? {
            journal.push(SessionEvent::Tick {
                server_now_ms: observed_now_ms,
            });
        }
        let mut error = None;
        if let Some(command) = command {
            let mut candidate = next.clone();
            match candidate.commit_action(seat, &command, now, revision, checkpoint) {
                Ok(()) => {
                    next = candidate;
                    journal.push(if let SessionAction::RewindPractice { step } = command.action {
                        SessionEvent::PracticeRestore { step, revision, server_now_ms: now,
                            window_seq: self.pacing.window_seq }
                    } else {
                        SessionEvent::Command { seat, command, server_now_ms: observed_now_ms }
                    });
                }
                Err(e) => error = Some(e),
            }
        }
        next.result(seat, now, journal, error)
    }
    fn result(&self, seat: usize, now: u64, journal: Vec<SessionEvent>, error: Option<(String, String)>) -> RuleResult<RoomTransition> {
        let practice = self.practice.as_ref().filter(|_| !journal.is_empty());
        let save_practice = self.game.status != "finished" && practice.and_then(|p| p.steps.last())
            .is_some_and(|step| !step.passed && step.version + 1 == self.revision);
        let prune_practice_through = practice.and_then(|p| {
            if self.game.status == "finished" {
                Some(self.revision)
            } else if save_practice {
                // Steps name the pre-action version, journal rows the committed version.
                p.steps.iter().rev().filter(|s| !s.passed).nth(60).map(|s| s.version + 1)
            } else {
                None
            }
        });
        Ok(RoomTransition {
            state: serde_json::to_string(self).map_err(|_| "房间状态序列化失败")?,
            view: self.view(seat, now),
            version: self.revision,
            seat,
            changed: !journal.is_empty(),
            save_practice,
            prune_practice_through,
            journal,
            outcome: if error.is_some() {
                "rejected"
            } else {
                "accepted"
            }
            .into(),
            error_code: error.as_ref().map(|e| e.0.clone()),
            error_message: error.map(|e| e.1),
        })
    }
    pub fn replay_events(&self, events: &[SessionEvent]) -> RuleResult<Self> {
        if !matches!(
            events,
            [SessionEvent::PracticeRestore { .. }]
                | [SessionEvent::Tick { .. }]
                | [SessionEvent::Command { .. }]
                | [SessionEvent::Tick { .. }, SessionEvent::Command { .. }]
        ) {
            return Err("SessionEvents须为一次Tick、一次Command或依次Tick/Command".into());
        }
        let revision = self.revision.checked_add(1).ok_or("房间revision溢出")?;
        let mut next = self.clone();
        for event in events {
            match event {
                SessionEvent::PracticeRestore { revision, server_now_ms, window_seq, .. } => {
                    next.resume_practice(*revision, *server_now_ms, *window_seq)?;
                    return Ok(next);
                }
                SessionEvent::Tick { server_now_ms } => {
                    if !next.expire_due(
                        (*server_now_ms).max(next.pacing.last_server_now_ms),
                        revision,
                    )? {
                        return Err("journal超时事件没有到期座位".into());
                    }
                }
                SessionEvent::Command {
                    seat,
                    command,
                    server_now_ms,
                } => {
                    next.commit_action(
                        *seat,
                        command,
                        (*server_now_ms).max(next.pacing.last_server_now_ms),
                        revision,
                        None,
                    )
                    .map_err(|e| e.1)?;
                }
            }
        }
        next.revision = revision;
        next.game.version = revision;
        Ok(next)
    }
    pub fn quote(&self, seat: usize, request: QuoteRequest) -> RuleResult<Quote> {
        if self.pacing.pause.is_some() {
            return Err("此桌已暂停，请先恢复对局".into());
        }
        if !matches!(self.require_member(seat, &request.window_id).map_err(|e|e.1)?, Decision::Composing { intent_id } if intent_id == &request.intent_id)
        {
            return Err("报价只可用于本席当前编辑意图".into());
        }
        let mut actions = self.offers(seat);
        let mut ready = false;
        let mut normalized = None;
        let mut error = None;
        if let Some(draft) = &request.draft {
            actions.retain(|offer| partial_matches(&offer.action, draft));
            if draft.is_response() {
                let mut trial = self.game.clone();
                match trial.apply_at_revision(seat, draft.clone(), self.revision) {
                    Ok(()) => {
                        ready = true;
                        normalized = Some(
                            actions
                                .first()
                                .map_or_else(|| draft.clone(), |a| a.action.clone()),
                        );
                    }
                    Err(e) => error = Some(e),
                }
            }
        }
        Ok(Quote {
            version: self.revision,
            window_id: request.window_id,
            intent_id: request.intent_id,
            legal_actions: actions,
            ready,
            normalized_action: normalized,
            error,
        })
    }
}
fn partial_matches(candidate: &Action, draft: &Action) -> bool {
    (draft.kind.is_empty() || draft.kind == candidate.kind)
        && draft
            .card_id
            .as_ref()
            .is_none_or(|v| candidate.card_id.as_ref() == Some(v))
        && draft
            .target_id
            .as_ref()
            .is_none_or(|v| candidate.target_id.as_ref() == Some(v))
        && draft.region.is_none_or(|v| candidate.region == Some(v))
        && draft
            .option
            .as_ref()
            .is_none_or(|v| candidate.option.as_ref() == Some(v))
        && draft
            .ability_id
            .as_ref()
            .is_none_or(|v| candidate.ability_id.as_ref() == Some(v))
        && draft
            .cost_selected
            .as_ref()
            .is_none_or(|v| candidate.cost_selected.as_ref() == Some(v))
}

#[cfg(test)]
mod concede_tests {
    use super::*;
    use crate::matchmaking::{self, MatchDeck, MatchRequest};

    #[test]
    fn concede_finishes_playing_room_for_opponent_team() {
        let req = MatchRequest {
            mode: "duel".into(),
            deck: MatchDeck::Id("veil-sanctuary".into()),
            bot_deck: Some(MatchDeck::Id("hunters-return".into())),
            bot_difficulty: None,
            name: "Tester".into(),
            allow_bots: true,
            bot_after_seconds: 0,
            ticket: None,
            game_seed: None,
            my_seat: None,
            first_team: None,
        };
        let entrant = req.entrant(42).unwrap();
        let room = matchmaking::open("r1".into(), "INV".into(), "duel".into(), vec![entrant], 42).unwrap();
        assert_eq!(room.game.status, "playing");
        let cmd = RoomCommand {
            command_id: "concede-1".into(),
            expected_version: room.revision,
            action: SessionAction::Concede,
        };
        let out = room.transition(0, Some(cmd), 1000).unwrap();
        assert!(out.error_code.is_none(), "{:?}", out.error_message);
        let after = RoomEnvelope::from_persisted(&out.state).unwrap();
        assert_eq!(after.game.status, "finished");
        assert_eq!(after.game.winner_team, Some(1));
        assert!(after.pacing.window.is_none());
        assert!(after.game.log.iter().any(|l| l.text.contains("掀桌投降")));
    }

    #[test]
    fn match_request_accepts_custom_bot_deck_draft() {
        let custom = crate::deck::preset("hunters-return").unwrap();
        let req = MatchRequest {
            mode: "duel".into(),
            deck: MatchDeck::Id("veil-sanctuary".into()),
            bot_deck: Some(MatchDeck::Draft(custom)),
            bot_difficulty: None,
            name: "Tester".into(),
            allow_bots: true,
            bot_after_seconds: 0,
            ticket: None,
            game_seed: None,
            my_seat: None,
            first_team: None,
        };
        let entrant = req.entrant(7).unwrap();
        let room = matchmaking::open("r2".into(), "INV2".into(), "duel".into(), vec![entrant], 7).unwrap();
        assert_eq!(room.game.status, "playing");
    }

    #[test]
    fn match_request_supports_game_seed_my_seat_and_first_team() {
        let req = MatchRequest {
            mode: "duel".into(),
            deck: MatchDeck::Id("veil-sanctuary".into()),
            bot_deck: Some(MatchDeck::Id("hunters-return".into())),
            bot_difficulty: Some(crate::bot::Difficulty::Master),
            name: "Bench".into(),
            allow_bots: true,
            bot_after_seconds: 0,
            ticket: None,
            game_seed: Some(123456),
            my_seat: Some(1),
            first_team: Some(1),
        };
        let entrant = req.entrant(99).unwrap();
        assert_eq!(matchmaking::entrant_seat(&[entrant], 0), 1);
        let req2 = MatchRequest {
            mode: "duel".into(),
            deck: MatchDeck::Id("veil-sanctuary".into()),
            bot_deck: Some(MatchDeck::Id("hunters-return".into())),
            bot_difficulty: Some(crate::bot::Difficulty::Master),
            name: "Bench".into(),
            allow_bots: true,
            bot_after_seconds: 0,
            ticket: None,
            game_seed: Some(123456),
            my_seat: Some(1),
            first_team: Some(1),
        };
        let room = matchmaking::open("r3".into(), "INV3".into(), "duel".into(), vec![req2.entrant(99).unwrap()], 99).unwrap();
        assert_eq!(room.game.seed, 123456);
        assert_eq!(room.game.first_team, 1);
        assert_eq!(room.game.players[0].seat_kind, matchmaking::SeatKind::Bot);
        assert_eq!(room.game.players[1].seat_kind, matchmaking::SeatKind::Human);
        assert_eq!(room.game.players[1].name, "Bench");
    }
}
