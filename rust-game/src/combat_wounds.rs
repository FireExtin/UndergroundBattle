//! Printed hegemony p17: wound replaces allocated combat damage with equal
//! wound markers; kill alone adds damage. The allocating player must have
//! participated with a wound character. X is not an extra amount or multiplier.
use crate::{engine::RuleResult, model::*, rules::Event};
use std::collections::BTreeMap;

impl Game {
    /// The existing reward policy: actual contributors in seat order. Influence
    /// alone falls back to the living team when no character contributed.
    pub(crate) fn reward_recipient_seats(&self, team: usize, region: usize, contest: usize) -> RuleResult<Vec<usize>> {
        if team > 1 || contest > 2 || !self.region_live(region) { return Err("奖励地区或对抗类别无效".into()); }
        let mut seats = self.contributors(team, region, contest);
        if contest == 2 && seats.is_empty() { seats = self.living(team); }
        Ok(seats)
    }
    /// Do not trust persisted options or min/max when consuming a recipient.
    /// Run before taking pending, so invalid input leaves even direct choose unchanged.
    pub(crate) fn selected_reward_recipient(&self, chooser: usize, region: usize, contest: usize, selected: &[String]) -> RuleResult<usize> {
        let [id] = selected else { return Err("必须恰好选择一位实际参战的奖励领取者".into()); };
        if chooser >= self.players.len() { return Err("奖励选择者无效".into()); }
        let recipient = id.strip_prefix('p').and_then(|s| s.parse::<usize>().ok()).ok_or("奖励领取者无效")?;
        let seats = self.reward_recipient_seats(self.team(chooser), region, contest)?;
        if seats.first() != Some(&chooser) || !seats.contains(&recipient) || *id != player_id(recipient) {
            return Err("奖励只可交给本次实际参战的获胜方玩家".into());
        }
        Ok(recipient)
    }
    pub(crate) fn combat_wound_sources(&self, region: usize, team: usize, seat: Option<usize>) -> Vec<String> {
        if !self.region_live(region) { return vec![]; }
        self.region_characters(region).filter(|c| c.controller < self.players.len()
            && self.team(c.controller) == team && seat.is_none_or(|s| c.controller == s)
            && !c.face_down && !c.exhausted && self.icons(c, region).combat > 0
            && self.effective_wound(c) > 0).map(|c| c.id.clone()).collect()
    }
    /// Apply every marker before checking lethal defense, preserving real
    /// ReceiveWound events (including lethal recipients) and avoiding Damage
    /// prevention/received-damage triggers for replacement markers.
    pub(crate) fn place_wounds(&mut self, allocations: BTreeMap<String, u32>) -> RuleResult<()> {
        let mut recipients = vec![];
        for (id, amount) in allocations.into_iter().filter(|(_, n)| *n > 0) {
            if let Some((_, c)) = self.in_play(&id) {
                c.wounds.checked_add(amount).ok_or("创伤标志超出数值范围")?;
                self.place_board_markers(&id, crate::batch4_markers::MarkerKind::Wound, amount);
                recipients.push(id);
            }
        }
        for id in recipients {
            if let Some((region, c)) = self.board(&id) {
                self.emit_event(c.controller, self.source_snapshot(c, Some(region)), Event::ReceiveWound);
            }
        }
        Ok(())
    }
}
