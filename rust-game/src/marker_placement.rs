//! Physical marker placement boundary for WM031's pending implementation.
//! A placement is observed at the write, never inferred from an action's net delta.
use crate::{batch4_markers::MarkerKind, model::*};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MarkerPlacement {
    pub turn: u32,
    pub carrier: Card,
    pub kind: MarkerKind,
    pub before: u32,
    /// Actual increase, including the existing saturating-write boundary.
    pub placed: u32,
}
impl Game {
    /// Existing board/attachment callers retain their own target and shield checks.
    /// No event is created for zero, a missing carrier, or saturation at MAX.
    /// Returns every real placement and whether it is this instance's first this turn.
    pub(crate) fn place_board_markers(&mut self, id: &str, kind: MarkerKind, amount: u32)
        -> Option<(MarkerPlacement, bool)>
    {
        self.place_markers(id, kind, amount, true)
    }
    pub(crate) fn place_markers(&mut self, id: &str, kind: MarkerKind, amount: u32, repeat: bool)
        -> Option<(MarkerPlacement, bool)>
    {
        if kind == MarkerKind::Lock && self.in_play(id).is_some_and(|(_, c)| self.bars_lock(c)) {
            return None;
        }
        let turn = self.turn;
        let c = self.board_mut(id)?;
        let before = kind.count(c);
        let after = before.saturating_add(amount);
        if after == before { return None; }
        *kind.field(c) = after;
        let event = MarkerPlacement { turn, carrier: c.clone(), kind, before, placed: after-before };
        // The receipt is deliberately independent of the carrier's current count:
        // removing the marker later in this same command must not erase the event.
        let first = self.marker_events(&event, repeat);
        Some((event, first))
    }
    fn observe_lock_placement(&mut self, actor: usize, carrier: &Card) {
        if !self.is_enemy(actor, carrier) || crate::batch4_plans::is_plan(carrier)
            || !(carrier.face_down || carrier.is_character()) { return; }
        let declarations = self.plan_observers(crate::effect_plan::ObservedEvent::LockPlaced, carrier, None, false);
        for declaration in declarations.into_iter().filter(|d| d.actor == actor) {
            self.effects.push_back(Effect::Declare { declaration });
        }
    }

    pub(crate) fn place_markers_as(&mut self, actor: usize, id: &str, kind: MarkerKind, amount: u32)
        -> Option<(MarkerPlacement, bool)>
    {
        let result = self.place_board_markers(id, kind, amount)?;
        if kind == MarkerKind::Lock { self.observe_lock_placement(actor, &result.0.carrier); }
        Some(result)
    }

    fn bars_lock(&self, c: &Card) -> bool {
        !c.face_down && self.text_rules(c).modifiers.iter().any(|modifier| matches!(modifier,
            crate::rules::StaticModifier::Prohibit(crate::effect_plan::Prohibition::LockPlacement {})))
    }

    pub(crate) fn record_lock_write(&mut self, actor: usize, id: &str, before: u32) {
        let carrier = self.in_play(id).unwrap().1;
        if self.bars_lock(carrier) {
            self.board_mut(id).unwrap().lock_markers = before;
            return;
        }
        let placed = carrier.lock_markers - before;
        if placed > 0 {
            let carrier = carrier.clone();
            let event = MarkerPlacement { turn: self.turn, carrier, kind: MarkerKind::Lock, before, placed };
            self.marker_events(&event, true);
            self.observe_lock_placement(actor, &event.carrier);
        }
    }

    /// Called only after an atomic marker batch has finished writing all carriers.
    pub(crate) fn record_marker_placement(&mut self, event: MarkerPlacement) -> bool {
        self.marker_events(&event, true)
    }
    fn marker_events(&mut self, event: &MarkerPlacement, repeat: bool) -> bool {
        if repeat && event.kind != MarkerKind::Wound {
            let sources = self.attachments.iter().filter(|a| a.host_id == event.carrier.id && !a.card.face_down
                && self.text_rules(&a.card).abilities.iter().any(|p| p.event == Some(crate::rules::Event::HostMarker)))
                .map(|a| self.source_snapshot(&a.card, self.attachment_region(a))).collect::<Vec<_>>();
            for mut source in sources {
                source.observed_marker = Some(event.kind);
                source.attachment_host_instance = Some(event.carrier.id.clone());
                for _ in 0..event.placed { self.emit_event(source.card.controller, source.clone(), crate::rules::Event::HostMarker); }
            }
        }
        self.first_marker_placements.retain(|e| e.turn == self.turn);
        let first = !self.first_marker_placements.iter().any(|e| e.carrier.id == event.carrier.id);
        if first { self.first_marker_placements.push(event.clone()); }
        self.wm031_observe(event,first);
        first
    }
    /// Observe this exact write before another operation may remove the marker.
    pub(crate) fn record_board_marker_write(&mut self, id: &str, kind: MarkerKind, before: u32) {
        let Some((_, c)) = self.in_play(id) else { return; };
        let after = kind.count(c);
        if after > before {
            self.record_marker_placement(MarkerPlacement { turn: self.turn, carrier: c.clone(), kind, before, placed: after-before });
        }
    }
}
