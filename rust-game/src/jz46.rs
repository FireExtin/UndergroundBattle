//! Closed JZ46 program: inspect one original-region hidden card privately,
//! then exhaust and lock it iff its actual front is a criminal. No reveal.
use crate::{catalog, engine::RuleResult, model::*, rules::*};
use std::collections::BTreeSet;
const PLAY: &str = "jz46-attach-region";
const INSPECT: &str = "jz46-inspect-hidden";
const CHOICE: &str = "jz46-hidden-inspect";
const TITLE: &str = "狴犴铜雕：检视所选暗藏者";
const DESCRIPTION: &str = "仅你可见。确认后完成铜雕的结算。";
use crate::rules::same;
fn uses(ops: &[Op]) -> bool {
    ops.iter().any(|op| match op {
        Op::JZ46InspectHiddenCriminal => true,
        Op::ForEachLivingPlayer(body) | Op::ForEachLivingPlayerFromActor(body) => uses(body),
        Op::IfTargetExhausted {
            exhausted, ready, ..
        } => uses(std::slice::from_ref(exhausted)) || uses(std::slice::from_ref(ready)),
        _ => false,
    })
}
fn related(f: &ResolutionFrame) -> bool {
    f.source.card.definition == "JZ46"
        || matches!(f.ability_key.as_str(), PLAY | INSPECT)
        || f.steps.iter().any(|s| uses(std::slice::from_ref(&s.op)))
}
pub(crate) fn definition() -> Definition {
    let host = target(
        Zone::Region,
        EntityKind::Any,
        Relation::Any,
        Range::Anywhere,
    );
    let mut play = ability(
        PLAY,
        "标准行动：结附于目标地区",
        Timing::Standard,
        vec![],
        vec![host.clone()],
        vec![],
        None,
    );
    play.play_only = true;
    let mut inspect = ability(
        INSPECT,
        "行动：横置，检视本地区目标暗藏者，锁定罪犯",
        Timing::Standard,
        vec![Cost::ExhaustSource],
        vec![target(
            Zone::Board,
            EntityKind::Hidden,
            Relation::Any,
            Range::SourceRegion,
        )],
        vec![Op::JZ46InspectHiddenCriminal],
        None,
    );
    inspect.activation_only = true;
    Definition {
        abilities: vec![play, inspect],
        attachment: Some(AttachmentSpec {
            controls_host: false,
            host_subtype_change: SubtypeChange::None,
            host,
            host_icons: Icons::default(),
            host_temporary_icons: None,
            host_barrier: false,
            host_defense_bonus: 0,
            host_leaves: HostLeaveDestination::OwnerGraveyard,
        }),
        ..Default::default()
    }
}
pub(crate) fn validate_action(id: &str, a: &Action) -> RuleResult<()> {
    if id != "JZ46" {
        return Ok(());
    }
    if a.option.is_some()
        || a.choice_id.is_some()
        || a.selected.is_some()
        || a.top.is_some()
        || a.bottom.is_some()
        || a.allocations.is_some()
        || a.cost_selected.is_some()
        || a.deck_draft.is_some()
        || (a.kind == "play"
            && (a.region.is_none()
                || a.target_id.is_some()
                || a.ability_id.as_deref().is_some_and(|k| k != PLAY)))
        || (a.kind == "activate"
            && (a.region.is_some()
                || a.target_id.is_none()
                || a.ability_id.as_deref() != Some(INSPECT)))
    {
        return Err("JZ46只接受完整地区结附或单个暗藏者检视行动".into());
    }
    Ok(())
}
impl Game {
    fn jz46_inspected_valid(&self, f: &ResolutionFrame, inspected: &Card) -> bool {
        f.ability_key == INSPECT
            && f.cursor == 1
            && matches!(f.guard, GuardState::Accepted)
            && inspected.face_down
            && inspected.id == f.targets[0].id
            && inspected.owner < self.players.len()
            && inspected.controller < self.players.len()
            && catalog::catalog()
                .cards
                .iter()
                .any(|d| d.id == inspected.definition && catalog::runtime_implemented(d) && d.kind == "character")
            && self.valid_bound_target(f.actor, &f.source, &f.targets[0])
            && self
                .board(&inspected.id)
                .is_some_and(|(_, live)| same(live, inspected))
    }
    pub(crate) fn jz46_inspect_start(&mut self, f: ResolutionFrame) -> RuleResult<()> {
        let inspected = self
            .board(&f.targets[0].id)
            .ok_or("JZ46原目标已失效")?
            .1
            .clone();
        if !self.jz46_inspected_valid(&f, &inspected) {
            return Err("JZ46检视检查点无效".into());
        }
        self.observe_hidden_inspection(f.actor,&inspected.id);
        self.choice(
            f.actor,
            CHOICE,
            TITLE.into(),
            vec![],
            0,
            0,
            None,
            ChoiceResolution::Frame {
                frame: Box::new(f),
                choice: FrameChoice::JZ46InspectHidden { inspected },
            },
        );
        let p = self.pending.as_mut().unwrap();
        p.choice.description = DESCRIPTION.into();
        p.choice.allow_decline = Some(false);
        Ok(())
    }
    pub(crate) fn jz46_inspect_complete(
        &mut self,
        f: &ResolutionFrame,
        inspected: Card,
        chooser: usize,
        a: &Action,
        selected: &[String],
    ) -> RuleResult<()> {
        if chooser != f.actor
            || !selected.is_empty()
            || !self.jz46_inspected_valid(f, &inspected)
            || a.kind != "choose"
            || a.card_id.is_some()
            || a.region.is_some()
            || a.target_id.is_some()
            || a.ability_id.is_some()
            || a.option.is_some()
            || a.top.is_some()
            || a.bottom.is_some()
            || a.allocations.is_some()
            || a.cost_selected.is_some()
            || a.deck_draft.is_some()
        {
            return Err("JZ46检视确认者或冻结暗藏者无效".into());
        }
        // Hidden cards have no public subtype. Inspect the actual front, without
        // turning it face up or publishing its name/subtypes to any other seat.
        if catalog::card(&inspected.definition)
            .subtypes
            .iter()
            .any(|s| s == "罪犯")
        {
            let c = self.board_mut(&inspected.id).ok_or("JZ46原暗藏者已失效")?;
            c.exhausted = true;
            let placement_before = c.lock_markers; let placement_id = c.id.clone(); c.lock_markers = c.lock_markers.saturating_add(1); self.record_board_marker_write(&placement_id, crate::batch4_markers::MarkerKind::Lock, placement_before);
        }
        Ok(())
    }
    pub(crate) fn jz46_private_choice(&self, p: &Pending, viewer: usize) -> Choice {
        let mut choice = p.choice.clone();
        if let ChoiceResolution::Frame {
            frame,
            choice: FrameChoice::JZ46InspectHidden { inspected },
        } = &p.resolution
        {
            if viewer == frame.actor {
                let mut front = inspected.clone();
                front.face_down = false;
                choice.preview_cards =
                    vec![self.card_view(&front, viewer, frame.source.region, None)];
            }
        }
        choice
    }
}
