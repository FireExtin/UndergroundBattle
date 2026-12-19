//! Only the server can supply a pre-decision room. The client selects its revision.
use super::*;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Practice {
    pub branch: u64,
    pub steps: Vec<PracticeStep>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PracticeStep {
    pub version: u64,
    pub turn: u32,
    pub label: String,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub passed: bool,
}

impl RoomEnvelope {
    fn pass_label(&self) -> String {
        let region = |r: usize| &catalog::card(&self.game.regions[r].card.definition).name;
        let step = match self.game.window {
            Some(Window::Prepare) => "准备".into(),
            Some(Window::Draw) => "抓牌".into(),
            Some(Window::Action(0)) => "我方行动".into(),
            Some(Window::Action(_)) => "对方行动".into(),
            Some(Window::Mobility) => "机动".into(),
            Some(Window::Before(r, c)) => {
                format!("{} · {}前", region(r), ["调查", "战斗", "势力"][c])
            }
            Some(Window::After(r, c)) => {
                format!("{} · {}后", region(r), ["调查", "战斗", "势力"][c])
            }
            Some(Window::Win(r, _)) => format!("{} · 赢得地区", region(r)),
            Some(Window::End) => "回合结束".into(),
            None => return "让过".into(),
        };
        format!("{step} · 让过")
    }

    pub(super) fn record_decision(&mut self, action: Option<&SessionAction>, revision: u64) {
        if self.practice.is_none() {
            return;
        }
        let effect = |verb: &str| match self.game.stack.last() {
            Some(top) => format!("{verb} · {}", top.label),
            None => verb.into(),
        };
        // Record only information already available to the practice seat at this decision.
        let label = match action {
            None => effect("超时让过"),
            Some(SessionAction::BeginResponse { .. }) => effect("开始连锁"),
            Some(SessionAction::PassResponse { .. }) => effect("不连锁"),
            Some(SessionAction::CancelAndPass { .. }) => effect("取消并让过"),
            Some(SessionAction::Game { action } | SessionAction::SubmitResponse { action, .. }) => {
                match action.kind.as_str() {
                    "inspect-hidden" => return,
                    "choose" => self.game.pending.as_ref().map_or_else(
                        || "确认选择".into(),
                        |p| {
                            if p.choice.kind != "mulligan" {
                                return p.choice.title.clone();
                            }
                            match action.selected.as_ref().map_or(0, Vec::len) {
                                0 => "起手 · 保留全部手牌".into(),
                                n => format!("起手 · 换掉 {n} 张手牌"),
                            }
                        },
                    ),
                    "pass" => self.pass_label(),
                    _ => self
                        .game
                        .legal_actions(0)
                        .into_iter()
                        .find(|candidate| {
                            candidate.action == *action
                                || candidate.amount_range.is_some()
                                    && candidate.action
                                        == (Action {
                                            amount: candidate.action.amount,
                                            ..action.clone()
                                        })
                        })
                        .map_or_else(|| "执行行动".into(), |a| a.label),
                }
            }
            _ => return,
        };
        let passed = match action {
            None
            | Some(SessionAction::PassResponse { .. } | SessionAction::CancelAndPass { .. }) => {
                true
            }
            Some(SessionAction::Game { action } | SessionAction::SubmitResponse { action, .. }) => {
                action.kind == "pass"
            }
            _ => false,
        };
        let steps = &mut self.practice.as_mut().unwrap().steps;
        // Expiration and a command can share one transaction.
        if steps.last().is_none_or(|last| last.version != revision - 1) {
            steps.push(PracticeStep {
                version: revision - 1,
                turn: self.game.turn,
                label,
                passed,
            });
        }
    }

    pub(super) fn rewind(
        &mut self,
        seat: usize,
        step: u64,
        checkpoint: Option<&str>,
        now: u64,
        revision: u64,
    ) -> Result<(), (String, String)> {
        let Some(practice) = self.practice.as_ref().filter(|_| seat == 0) else {
            return Err(failure("invalid_action", "仅人机陪练可以悔棋"));
        };
        if self.game.status == "finished" {
            return Err(failure("invalid_action", "本局已结束，无法悔棋"));
        }
        let Some(decision) = practice.steps.iter().find(|s| s.version == step) else {
            return Err(failure("invalid_action", "请选择当前练习记录里的步骤"));
        };
        if decision.passed {
            return Err(failure("invalid_action", "让过不保存快照，请选择其他行动"));
        }
        let before = checkpoint.ok_or_else(|| {
            failure(
                "invalid_action",
                "这一步的快照已清理，最多保留最近 60 次非让过决定",
            )
        })?;
        let window_seq = self.pacing.window_seq;
        *self = Self::from_persisted(before).map_err(|e| failure("invalid_action", e))?;
        self.resume_practice(revision, now, window_seq)
            .map_err(|e| failure("invalid_action", e))
    }

    pub(super) fn resume_practice(
        &mut self,
        revision: u64,
        now: u64,
        window_seq: u64,
    ) -> RuleResult<()> {
        self.practice.as_mut().unwrap().branch = revision;
        self.revision = revision;
        self.game.version = revision;
        self.pacing.window_seq = window_seq;
        self.restart_clock(self.pacing.last_server_now_ms, now)?;
        self.pacing.last_server_now_ms = now;
        Ok(())
    }

    // Preserve the paid stack, composing intents and time left, retire the old window ID.
    pub(super) fn restart_clock(&mut self, from: u64, now: u64) -> RuleResult<()> {
        if let Some(window) = &mut self.pacing.window {
            for decision in window.members.values_mut() {
                if let Decision::Undecided { deadline_ms } = decision {
                    let remaining = deadline_ms.checked_sub(from).ok_or("暂停响应期限无效")?;
                    *deadline_ms = now.checked_add(remaining).ok_or("恢复响应期限溢出")?;
                }
            }
            self.pacing.window_seq = self
                .pacing
                .window_seq
                .checked_add(1)
                .ok_or("响应窗口序号溢出")?;
            window.id = format!("response:{}", self.pacing.window_seq);
        }
        Ok(())
    }
}
