//! WM044 native candidate, including entry-lock through the full MSJC14 society.
use crate::{engine::RuleResult, model::*, rules::*, mystic_contest::ContestOutcome};

pub(crate) const INSPECT: &str = "wm044-win-inspect";
pub(crate) const LOCK: &str = "wm044-sentinel-entry-lock";
const KIND: &str = "wm044-private-inspection";
const TITLE: &str = "情报分析中心：检视所选暗藏者或秘密计划";
use crate::rules::same;

pub(crate) fn definition() -> Definition {
    let mut d = attachment_definition(target(Zone::Society, EntityKind::Any, Relation::ControlledByActor, Range::Anywhere));
    let mut inspection = target(Zone::Board, EntityKind::Any, Relation::Any, Range::Anywhere);
    inspection.predicate = Some(TargetPredicate::WM044HiddenOrSecretPlan);
    d.abilities.push(ability(INSPECT, "赢得隐秘对抗：检视目标暗藏者或秘密计划", Timing::Fast,
        vec![], vec![inspection], vec![Op::WM044Inspect { contest_id: None }], Some(Event::MysticContestWon)));
    d.abilities.push(ability(LOCK, "进场：若本方秘社为哨兵，在目标暗藏者上放置锁定1", Timing::Fast,
        vec![], vec![target(Zone::Board, EntityKind::Hidden, Relation::Any, Range::Anywhere)],
        vec![Op::WM044SentinelLock], Some(Event::Enter)));
    d
}
fn canonical(a: &AbilitySpec) -> Option<AbilitySpec> {
    let mut expected = definition().abilities.into_iter().find(|b| b.key == a.key)?;
    if let [Op::WM044Inspect { contest_id }] = a.ops.as_slice() {
        if a.key == INSPECT { expected.ops = vec![Op::WM044Inspect { contest_id: contest_id.clone() }]; }
    }
    Some(expected)
}
pub(crate) fn validate_ability(id: &str, a: &AbilitySpec) -> RuleResult<()> {
    if id != "WM044" || canonical(a).is_none_or(|expected| !same(a, &expected)) {
        return Err("情报分析中心须保留原卡完整触发程序".into());
    }
    Ok(())
}

impl Game {
    /// Call only when a concealed character actually enters the board. This
    /// requirement does not reveal its print, emit printed entry triggers, or
    /// repeatedly exhaust an existing hidden card on movement/ready/hide.
    pub(crate) fn apply_hidden_entry_slow(&self, entrant: &mut Card) {
        if entrant.face_down && self.attachments.iter().any(|a| {
            a.card.definition == "WM044"
                && !a.card.face_down
                && self.players.get(a.card.controller).is_some_and(|p| !p.eliminated)
                && self.attachment_host_valid(a)
        }) {
            entrant.exhausted = true;
        }
    }
}

impl Game {
    // Exact source identity, never a generic gray society or a subtype alias.
    // Do not insert an incomplete MSJC14 definition merely to make this true.
    pub(crate) fn wm044_has_sentinel(&self, actor: usize) -> bool {
        self.players.get(actor).is_some_and(|p| !p.eliminated && p.society_zone.card.as_ref()
            .is_some_and(|c| c.definition == "MSJC14" && !c.face_down && c.controller == actor))
    }
    pub(crate) fn wm044_trigger_available(&self, d: &Declaration) -> bool {
        d.source.card.definition != "WM044" || d.ability.key != LOCK || self.wm044_has_sentinel(d.actor)
    }
    pub(crate) fn wm044_observe_win(&mut self, o: &ContestOutcome) {
        let Some(team) = o.winner_team else { return; };
        let sources = self.attachments.iter().filter(|a| a.card.definition == "WM044" && !a.card.face_down
            && self.attachment_host_valid(a) && !self.players[a.card.controller].eliminated
            && self.team(a.card.controller) == team && o.participants.contains(&a.card.controller))
            .map(|a| self.source_snapshot(&a.card, None)).collect::<Vec<_>>();
        for source in sources {
            let mut a = definition().abilities.remove(1);
            a.ops = vec![Op::WM044Inspect { contest_id: Some(o.contest_id.clone()) }];
            self.effects.push_back(Effect::Declare { declaration: Declaration { actor: source.card.controller, source, ability: a } });
        }
    }
    pub(crate) fn wm044_lock(&mut self, f: &ResolutionFrame) {
        if self.wm044_has_sentinel(f.actor) {
            if let Some(c) = f.targets.first().and_then(|t| self.board_mut(&t.id)).filter(|c| c.face_down) {
                let placement_before = c.lock_markers; let placement_id = c.id.clone(); c.lock_markers = c.lock_markers.saturating_add(1); self.record_board_marker_write(&placement_id, crate::batch4_markers::MarkerKind::Lock, placement_before);
            }
        }
    }
    pub(crate) fn wm044_inspect_start(&mut self, f: ResolutionFrame) -> RuleResult<()> {
        let c = self.in_play(&f.targets[0].id).map(|(_, c)| c.clone()).ok_or("检视原目标已离场")?;
        if !crate::batch4_plans::is_plan(&c) { self.observe_hidden_inspection(f.actor, &c.id); }
        self.choice(f.actor, KIND, TITLE.into(), vec![], 0, 0, None,
            ChoiceResolution::Frame { frame: Box::new(f), choice: FrameChoice::WM044Inspection { inspected: c } });
        self.pending.as_mut().unwrap().choice.allow_decline = Some(false);
        Ok(())
    }
    pub(crate) fn wm044_inspect_complete(&self, f: &ResolutionFrame, actor: usize, a: &Action, selected: &[String], c: &Card) -> RuleResult<()> {
        if actor != f.actor || f.cursor != 1 || !selected.is_empty() || c.id != f.targets[0].id
            || *a != (Action { choice_id: a.choice_id.clone(), selected: a.selected.clone(), ..Action::new("choose") }) {
            return Err("情报分析中心只能由原玩家确认检视".into());
        }
        Ok(())
    }
    pub(crate) fn wm044_private_choice(&self, p: &Pending, viewer: usize) -> Choice {
        let mut choice = p.choice.clone();
        if let ChoiceResolution::Frame { frame, choice: FrameChoice::WM044Inspection { inspected } | FrameChoice::WM057Inspection { inspected } } = &p.resolution {
            if viewer == frame.actor {
                let mut front = inspected.clone(); front.face_down = false;
                choice.preview_cards = vec![self.card_view(&front, viewer, None, None)];
            }
        }
        choice
    }
}
