//! Printed hegemony p17: wound replaces allocated combat damage with equal
//! wound markers; kill alone adds damage. The allocating player must have
//! participated with a wound character. X is not an extra amount or multiplier.
use crate::{engine::RuleResult, model::*, rules::Event};
use crate::effect_plan::{DamageSubject, Grant};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, VecDeque};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) enum AfterDamage {
    DrawOnRenownDeath(usize),
    Hourglass { region: usize, source: String },
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DamageBatch {
    allocations: BTreeMap<String, u32>,
    pub(crate) redirects: BTreeMap<String, String>,
    offers: VecDeque<(String, usize, Vec<String>)>,
    combat: bool,
    #[serde(default, skip_serializing_if = "crate::model::is_false")]
    unpreventable: bool,
    source: Option<String>,
    after: Option<AfterDamage>,
}

impl Game {
    pub(crate) fn combat_damage_recipients(&self, region: usize) -> impl Iterator<Item = &Card> {
        self.regions[region].cards.iter().chain(self.region_attachment_cards(region)).filter(|c|
            c.controller != crate::encounter::INDEPENDENT && (c.is_character() || crate::plan_continuous::grants(c).iter()
                .any(|g| matches!(g, Grant::CombatDamageable {}) && !self.text_blanked(c))))
    }

    fn redirects_damage(&self, source: &Card, recipient: &Card) -> bool {
        !source.face_down && !recipient.face_down && !self.text_blanked(source)
            && recipient.is_character()
            && crate::plan_continuous::grants(source).iter().any(|grant| match grant {
                Grant::RedirectDamage { from: DamageSubject::Host } => self.attachments.iter()
                    .any(|a| a.card.id == source.id && a.host_id == recipient.id),
                Grant::RedirectDamage { from: DamageSubject::Local(filter) } =>
                    filter.matches(self, source, recipient, false),
                _ => false,
            })
    }

    pub(crate) fn start_damage(&mut self, allocations: BTreeMap<String, u32>, combat: bool, unpreventable: bool, source: Option<String>, after: Option<AfterDamage>) -> RuleResult<()> {
        let mut offers = VecDeque::new();
        for (id, amount) in &allocations {
            if let Some((r, target)) = self.board(id).filter(|_| *amount > 0) {
                let mut seats = BTreeMap::new();
                for c in self.region_characters(r).filter(|c| self.redirects_damage(c, target)) {
                    seats.entry((self.team(c.controller) != self.first_team, c.controller))
                        .or_insert_with(Vec::new).push(c.id.clone());
                }
                offers.extend(seats.into_iter().map(|((_, seat), ids)| (id.clone(), seat, ids)));
            }
        }
        self.continue_damage(DamageBatch { allocations, offers, redirects: BTreeMap::new(), combat, unpreventable, source, after })
    }

    pub(crate) fn continue_damage(&mut self, mut batch: DamageBatch) -> RuleResult<()> {
        while let Some((original, seat, sources)) = batch.offers.pop_front() {
            let redirected = batch.redirects.get(&original);
            let target = self.board(redirected.unwrap_or(&original)).unwrap().1;
            let options: Vec<_> = sources.iter().map(|id| self.board(id).unwrap())
                .filter(|(_, c)| redirected.is_none() || self.redirects_damage(c, target))
                .map(|(r, c)| self.option(c, seat, Some(r), None)).collect();
            if !options.is_empty() {
                let amount = batch.allocations[&original];
                let title = format!("可改由所选角色承受{}将受到的 {amount} 点伤害", crate::catalog::card(&target.definition).name);
                self.choice(seat, "redirectDamage", title, options, 0, 1, Some(amount),
                    ChoiceResolution::RedirectDamage { original, batch });
                return Ok(());
            }
        }
        let mut hits = BTreeMap::new();
        for (id, amount) in batch.allocations {
            *hits.entry(batch.redirects.remove(&id).unwrap_or(id)).or_default() += amount;
        }
        let deaths = self.damage_with_receipts(hits, batch.combat, batch.unpreventable, batch.source.as_deref())?;
        match batch.after {
            Some(AfterDamage::DrawOnRenownDeath(seat)) if deaths.iter().any(|d| d.was_renown) => self.draw(seat, 1)?,
            Some(AfterDamage::Hourglass { region, source }) if self.region_time(region) >= 3 => {
                self.remove_dead(&source, RemovalCause::Sacrifice);
            }
            _ => {}
        }
        Ok(())
    }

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
    pub(crate) fn place_wounds(&mut self, allocations: BTreeMap<String, u32>) -> RuleResult<bool> {
        let mut recipients = vec![];
        for (id, amount) in allocations.into_iter().filter(|(_, n)| *n > 0) {
            if let Some((_, c)) = self.in_play(&id) {
                if self.gained_keyword(c, crate::effect_plan::GrantedKeyword::PreventWound) { continue; }
                c.wounds.checked_add(amount).ok_or("创伤标志超出数值范围")?;
                self.place_board_markers(&id, crate::batch4_markers::MarkerKind::Wound, amount);
                recipients.push(id);
            }
        }
        let wounded = !recipients.is_empty();
        for id in recipients {
            if let Some((region, c)) = self.board(&id) {
                self.emit_event(c.controller, self.source_snapshot(c, Some(region)), Event::ReceiveWound);
            }
        }
        Ok(wounded)
    }
}
