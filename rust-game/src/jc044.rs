//! Complete JC044: optional entry time marker and a paid standard repression.
use crate::{catalog, engine::RuleResult, model::*, rules::*};

pub(crate) const ENTRY: &str = "jc044-entry-one-time";
pub(crate) const ACTIVATE: &str = "jc044-repress-one";
use crate::rules::same;
pub(crate) fn definition() -> Definition {
    with_abilities(vec![
        ability(ENTRY, "时间标志1：进场放置一个时间标志", Timing::Fast,
            vec![], vec![], vec![Op::JC044AddOneTimeToOriginalSource], Some(Event::Enter)),
        ability(ACTIVATE, "标准行动：移除一个本方时间标志，遏制1", Timing::Standard,
            vec![Cost::RemoveOneTimeFromSelectedControlledCard],
            vec![target(Zone::Player, EntityKind::Any, Relation::Any, Range::Anywhere)],
            vec![Op::RepressOpponentOne { slot: 0 }], None),
    ])
}
impl Game {
    /// Actual marked carriers, never an effective host-plus-attachments total.
    pub(crate) fn jc044_time_payments(&self, actor: usize) -> Vec<TimeMarkerPayment> {
        let mut payments = vec![];
        for (region, r) in self.regions.iter().enumerate().filter(|(_, r)| !r.vacant) {
            for c in &r.cards {
                if c.controller == actor && !c.face_down && c.time_markers > 0
                    && catalog::card(&c.definition).kind == "character" {
                    payments.push(TimeMarkerPayment { carrier: c.clone(), region: Some(region),
                        attachment_host: None, remaining: c.time_markers - 1 });
                }
            }
        }
        for a in &self.attachments {
            let c = &a.card;
            if c.controller == actor && !c.face_down && c.time_markers > 0 && self.attachment_host_valid(a) {
                payments.push(TimeMarkerPayment { carrier: c.clone(), region: self.attachment_region(a),
                    attachment_host: Some(a.host_id.clone()), remaining: c.time_markers - 1 });
            }
        }
        payments
    }
    pub(crate) fn jc044_pay_time(&mut self, actor: usize, a: &Action) -> RuleResult<PaidCost> {
        let ids = a.cost_selected.as_ref().filter(|ids| ids.len() == 1).ok_or("请选择一个本方时间标志载体作为费用")?;
        let payment = self.jc044_time_payments(actor).into_iter().find(|p| p.carrier.id == ids[0])
            .ok_or("时间费用必须来自自己操控的真实在场载体")?;
        self.board_mut(&payment.carrier.id).ok_or("时间费用载体已离场")?.time_markers = payment.remaining;
        self.note(format!("{} 从{}移除1个时间标志作为费用", self.players[actor].name, catalog::card(&payment.carrier.definition).name));
        Ok(PaidCost::RemovedTime(payment))
    }
    pub(crate) fn jc044_check_activation(&self, source: &SourceSnapshot, a: &Action) -> RuleResult<()> {
        if source.card.definition == "JC044" && (a.kind != "activate"
            || a.ability_id.as_deref().is_some_and(|key| key != ACTIVATE)
            || a.region.is_some() || a.option.is_some() || a.choice_id.is_some() || a.selected.is_some()
            || a.top.is_some() || a.bottom.is_some() || a.allocations.is_some() || a.deck_draft.is_some()) {
            return Err("JC044标准行动不接受额外模式、地区或待选载荷".into());
        }
        Ok(())
    }
    pub(crate) fn jc044_add_time(&mut self, f: &ResolutionFrame) -> RuleResult<()> {
        if f.ability_key != ENTRY || f.cursor != 1 || !matches!(f.guard, GuardState::Accepted) {
            return Err("JC044时间标志须来自已接受的进场触发".into());
        }
        if let Some(c) = self.board_mut(&f.source.card.id).filter(|c| c.definition == "JC044" && !c.face_down) {
            let placement_before = c.time_markers; let placement_id = c.id.clone(); c.time_markers = c.time_markers.saturating_add(1); self.record_board_marker_write(&placement_id, crate::batch4_markers::MarkerKind::Time, placement_before);
        }
        Ok(())
    }
}
