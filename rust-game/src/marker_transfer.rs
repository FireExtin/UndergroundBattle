//! XQ20 atomic counter batch, reached through its canonical paid frame.
//! This transient plan has no Deserialize/Serialize implementation. It freezes
//! physical carriers, checks every addition, then writes one counter batch.
//! Plan crossings are observed after the complete atomic counter batch. XQ20
//! command module supplies payment, target admission and the common frame guard.
use crate::{batch4_markers::MarkerKind, catalog, engine::RuleResult, model::*};
use std::collections::BTreeSet;

#[derive(Clone, Debug, PartialEq, Eq)]
struct MarkerRow {
    before: Card,
    host: Option<String>,
    after: [u32; MarkerKind::ALL.len()],
}
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct PreparedMarkerMove {
    from: String,
    to: String,
    rows: Vec<MarkerRow>,
}

impl Game {
    /// Read physical counters inherited through valid attachments (manual P11),
    /// without copying them onto the host or counting a dual-type card twice.
    pub(crate) fn marker_carriers(&self, c: &Card) -> Vec<String> {
        let mut ids = vec![c.id.clone()];
        let mut seen = BTreeSet::from([c.id.clone()]); let mut cursor = 0;
        while cursor < ids.len() {
            let parent = ids[cursor].clone(); cursor += 1;
            for a in &self.attachments {
                if a.host_id == parent && (!a.card.face_down || crate::batch4_plans::secret(&a.card))
                    && self.attachment_host_valid(a) && seen.insert(a.card.id.clone()) { ids.push(a.card.id.clone()); }
            }
        }
        ids
    }
    pub(crate) fn effective_marker_count(&self, c: &Card, kind: MarkerKind) -> u32 {
        if !self.attachments.iter().any(|a| a.host_id == c.id) { return kind.count(c); }
        self.marker_carriers(c).iter().skip(1).filter_map(|id| self.in_play(id).map(|(_, c)| c))
            .fold(kind.count(c), |sum, child| sum.saturating_add(kind.count(child)))
    }
    pub(crate) fn marker_move_carrier(&self, id: &str) -> bool {
        self.in_play(id).is_some_and(|(_, c)| {
            (!c.face_down && catalog::card(&c.definition).kind == "character")
                || self.attachments.iter().any(|a| a.card.id == id
                    && self.attachment_host_valid(a)
                    && (!c.face_down || crate::batch4_plans::secret(c)))
        })
    }
    pub(crate) fn prepare_marker_move(&self, from: &str, to: &str) -> RuleResult<PreparedMarkerMove> {
        if from == to || !self.marker_move_carrier(from) || !self.marker_move_carrier(to) {
            return Err("灵魂通道需要两个不同的当前角色或附属目标".into());
        }
        if self.in_play(from).unwrap().1.controller != self.in_play(to).unwrap().1.controller {
            return Err("灵魂通道的两个目标必须由同一玩家操控".into());
        }
        // Manual P11: markers on an attachment also count as on its host.
        // Preserve physical identity; an attached destination retains its own
        // counters rather than clearing and counting them twice.
        let mut ids = vec![from.to_string()];
        let mut seen = BTreeSet::from([from.to_string()]);
        let mut cursor = 0;
        while cursor < ids.len() {
            let parent = ids[cursor].clone();
            cursor += 1;
            for a in &self.attachments {
                if a.host_id == parent && self.attachment_host_valid(a) && seen.insert(a.card.id.clone()) {
                    ids.push(a.card.id.clone());
                }
            }
        }
        if seen.insert(to.to_string()) { ids.push(to.to_string()); }
        let mut total = [0u32; MarkerKind::ALL.len()];
        let mut rows = Vec::with_capacity(ids.len());
        for id in ids {
            let c = self.in_play(&id).ok_or("标志的物理承载者已离场")?.1;
            let mut after = [0; MarkerKind::ALL.len()];
            for (i, k) in MarkerKind::ALL.into_iter().enumerate() {
                if id == to { after[i] = k.count(c); }
                else { total[i] = total[i].checked_add(k.count(c)).ok_or("指示物总数超过当前表示范围")?; }
            }
            rows.push(MarkerRow { before: c.clone(), host: self.attachments.iter().find(|a| a.card.id == id).map(|a| a.host_id.clone()), after });
        }
        let destination = rows.iter_mut().find(|r| r.before.id == to).unwrap();
        for (i, n) in total.into_iter().enumerate() {
            destination.after[i] = destination.after[i].checked_add(n).ok_or("目标指示物数量超过当前表示范围")?;
        }
        Ok(PreparedMarkerMove { from: from.into(), to: to.into(), rows })
    }
    pub(crate) fn commit_marker_move_counters(&mut self, prepared: PreparedMarkerMove) -> RuleResult<()> {
        // Revalidate the complete relevant snapshot before the first write.
        // No settlement/trigger dispatch can observe a half-written batch.
        if self.prepare_marker_move(&prepared.from, &prepared.to)? != prepared {
            return Err("标志移动的当前目标或物理承载者已改变".into());
        }
        let plan_changes = prepared.rows.iter().map(|r| (r.before.id.clone(), r.before.advancement_markers)).collect::<Vec<_>>();
        let mut placements = Vec::new();
        let turn = self.turn;
        for row in prepared.rows {
            let c = self.board_mut(&row.before.id).unwrap();
            for (k, n) in MarkerKind::ALL.into_iter().zip(row.after) { *k.field(c) = n; }
            for (kind, after) in MarkerKind::ALL.into_iter().zip(row.after) {
                let before = kind.count(&row.before);
                if after > before { placements.push(crate::marker_placement::MarkerPlacement {
                    turn, carrier: c.clone(), kind, before, placed: after-before,
                }); }
            }
        }
        // Observe actual additions from this prepared atomic operation, not a
        // before/after command diff; removals cannot undo the placement event.
        for event in placements { self.record_marker_placement(event); }
        for (id, before) in plan_changes { self.observe_plan_advancement(&id, before); }
        Ok(())
    }
}

impl Game {
    pub(crate) fn carried_markers(&self, card: &Card) -> Vec<(MarkerKind, u32)> {
        MarkerKind::ALL.into_iter().filter_map(|kind| {
            let count = self.effective_marker_count(card, kind);
            (count > 0).then_some((kind, count))
        }).collect()
    }

    pub(crate) fn transfer_printed_markers(&mut self, frame: &ResolutionFrame,
        from: crate::effect_plan::MarkerSource, to: &str, marker: Option<MarkerKind>) {
        use crate::effect_plan::MarkerSource;
        if self.in_play(to).is_none() { return; }
        let markers = match from {
            MarkerSource::Dead => self.departed_markers.remove(frame.source.observed_instance.as_ref().unwrap()).unwrap_or_default(),
            MarkerSource::Sacrificed => self.departed_markers.remove(&frame.source.card.id).unwrap(),
            MarkerSource::Source => {
                let Some((_, source)) = self.in_play(&frame.source.card.id) else { return; };
                if source.id == to { return; }
                let kind = marker.unwrap();
                let carriers = self.marker_carriers(source);
                let total = carriers.iter().filter(|id| id.as_str() != to)
                    .map(|id| std::mem::take(kind.field(self.board_mut(id).unwrap())))
                    .fold(0u32, u32::saturating_add);
                vec![(kind, total)]
            }
        };
        for (kind, n) in markers {
            if let Some((event, _)) = self.place_board_markers(to, kind, n) {
                if kind == MarkerKind::Advancement { self.observe_plan_advancement(to, event.before); }
            }
        }
    }
}
