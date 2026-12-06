//! Project 2v2 interpretation: compare team totals and merge renown into one
//! optional reward. Hegemony win-before-renown ordering preserves the old flow.
use crate::{
    catalog::card,
    model::*,
    rules::{self, AbilitySpec, Event, Op, ResponsePolicy, Timing},
};

pub(crate) fn renown_ability(region_instance: &str) -> AbilitySpec {
    AbilitySpec {
        observed_subject: None,
        play_only: false,
        activation_only: false,
        key: "renown".into(),
        label: "声望：本地区额外放置一个势力标志".into(),
        timing: Timing::Fast,
        response_policy: ResponsePolicy::Respondable,
        costs: vec![],
        targets: vec![],
        ops: vec![Op::PlaceInfluence {
            region_instance: region_instance.into(),
            amount: 1,
        }],
        event: Some(Event::RegionConfrontationsEnded),
        modes: vec![],
        requires_ready_source: false,
        once_per_game: false,
        per_turn_limit: None,
    }
}

impl Game {

    pub(crate) fn jc089_combat_glory(&self, team: usize, region: usize) -> Option<Declaration> {
        // Only the fully admitted JC018 print and real JC089 host grant qualify.
        // Merge their identical 威名 into one optional combat-time reward.
        let source = self.region_characters(region).filter(|c|
            self.team(c.controller) == team && !self.players[c.controller].eliminated
                && self.icons(c, region).combat > 0 && self.has_combat_glory(c))
            .min_by_key(|c| c.controller)?;
        let mut snapshot = self.source_snapshot(source, Some(region));
        snapshot.source_region_instance = Some(self.regions[region].card.id.clone());
        Some(Declaration {
            actor: source.controller,
            source: snapshot,
            ability: rules::jc089_combat_glory_ability(&self.regions[region].card.id),
        })
    }
    pub(crate) fn has_renown(&self, c: &Card) -> bool {
        !c.face_down
            && c.is_character()
            && !self.wm041_renown_denied(c)
            && self.turn_attribute_modifiers.iter().rev().find(|m| m.target_instance == c.id && m.expires_turn == self.turn && (m.loses_renown || m.grants_renown))
                .map_or_else(|| self.gained_keyword(c, crate::effect_plan::GrantedKeyword::Renown) || self.wm064_status_grant(c) || self.wm029_renown(c) || self.wm041_renown_granted(c) || self.jz32_destroyed(c) || self.xg17_conditional_renown(c) || self.text_rules(c).traits.renown, |m| m.grants_renown)
    }

    pub(crate) fn region_influence(&self, region: &crate::model::Region) -> [u32; 2] {
        let mut total = region.influence;
        for marks in self.attachments.iter().filter(|a| a.host_id == region.card.id).filter_map(|a| a.card.team_influence) {
            total[0] += marks[0];
            total[1] += marks[1];
        }
        total
    }

    pub(crate) fn add_district_influence(&mut self, seat: usize, region: usize, amount: u32) {
        if self.attachments.iter().any(|a| a.host_id == self.regions[region].card.id && a.card.team_influence.is_some()) {
            self.place_influence(seat, region, amount);
        } else {
            let team = self.team(seat);
            let marks = &mut self.regions[region].influence[team];
            *marks = marks.saturating_add(amount);
        }
    }

    pub(crate) fn place_influence(&mut self, seat: usize, region: usize, amount: u32) {
        self.put_influence(seat, region, amount, None);
    }

    pub(crate) fn put_influence(&mut self, seat: usize, region: usize, amount: u32, attachment: Option<usize>) {
        if !self.region_live(region) { return; }
        let team = self.team(seat);
        let enemy = 1 - team;
        let removed = amount.min(self.region_influence(&self.regions[region])[enemy]);
        self.remove_influence_recorded(region,enemy,removed,None);
        // The incoming markers are also removed by simultaneous cancellation.
        self.record_influence_removal(region,team,removed);
        if amount > removed {
            if let Some(i) = attachment { self.attachments[i].card.team_influence.get_or_insert([0; 2])[team] += amount - removed; }
            else { self.regions[region].influence[team] += amount - removed; }
        }
        let district = card(&self.regions[region].card.definition);
        let threshold = district.threshold.unwrap_or(3);
        let progress = self.region_influence(&self.regions[region])[team];
        let cancellation = if removed == 0 { String::new() } else {
            format!("，其中 {removed} 个与团队{} 的标志抵消", enemy + 1)
        };
        self.note(format!("{} · 势力：团队{} 放置 {amount} 个势力标志{cancellation}（{progress}/{threshold}）",
            district.name, team + 1));
        if progress >= threshold {
            self.effects.push_back(Effect::Award {
                seat, region, region_instance: self.regions[region].card.id.clone(),
            });
        }
    }

    pub(crate) fn declare_region_renown(&mut self, region: usize, region_instance: &str) {
        // An ordinary influence Award is queued first and opens Win before this
        // effect. After(r,2) is also used after replacement: never emit there.
        if self.window != Some(Window::After(region, 2))
            || !self.influence_contests.iter().any(|p| p.region == region && p.region_instance == region_instance && p.ended && p.turn == self.turn)
            || !self
                .regions
                .get(region)
                .is_some_and(|r| !r.vacant && r.card.id == region_instance && !r.skip)
        {
            return;
        }
        let mut counts = [0u32; 2];
        let eligible = self.region_characters(region)
            .filter(|c| {
                !c.exhausted && self.players.get(c.controller).is_some_and(|p| !p.eliminated) && self.has_renown(c)
            })
            .collect::<Vec<_>>();
        for c in &eligible {
            counts[self.team(c.controller)] += 1;
        }
        if counts[0] == counts[1] {
            return;
        }
        let team = usize::from(counts[1] > counts[0]);
        // Existing trigger order chooses the first eligible controller, then
        // board order. One ordinary optional declaration, no team vote or
        // repeated per-card rewards, even if that controller declines.
        let source = eligible
            .into_iter()
            .filter(|c| self.team(c.controller) == team)
            .min_by_key(|c| c.controller)
            .unwrap();
        let actor = source.controller;
        let mut source = self.source_snapshot(source, Some(region));
        source.source_region_instance = Some(region_instance.into());
        let ability = renown_ability(region_instance);
        let reward = Effect::Declare { declaration: Declaration { actor, source, ability } };
        if crate::plan_continuous::grants(&self.regions[region].card).iter().any(|g| matches!(g, crate::effect_plan::Grant::ExtraRenown {})) {
            self.effects.push_front(reward.clone());
        }
        self.effects.push_front(reward);
    }
}
