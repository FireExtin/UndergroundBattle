//! Deterministic, bounded rules interpreter. No clocks, I/O, or ambient randomness.
use crate::{
    catalog::{self, card},
    model::*,
    rules::{self, Event, StaticModifier},
};
use std::collections::{BTreeMap, BTreeSet};

pub type RuleResult<T> = Result<T, String>;

impl Game {
    pub fn new(
        room_id: String,
        invite_code: String,
        mode: String,
        name: String,
        deck_id: String,
        seed: u64,
    ) -> RuleResult<Self> {
        if catalog::deck(&deck_id).is_none() {
            return Err("未知牌组".into());
        }
        Self::new_lobby(
            room_id,
            invite_code,
            mode,
            Player::new(0, name, deck_id),
            seed,
        )
    }
    pub fn new_with_deck(
        room_id: String,
        invite_code: String,
        mode: String,
        name: String,
        draft: crate::deck::DeckDraft,
        seed: u64,
    ) -> RuleResult<Self> {
        let snapshot = crate::deck::validate(draft)?;
        let mut player = Player::new(0, name, "custom".into());
        player.deck_snapshot = Some(snapshot);
        Self::new_lobby(room_id, invite_code, mode, player, seed)
    }
    pub(crate) fn new_lobby(
        room_id: String,
        invite_code: String,
        mode: String,
        player: Player,
        seed: u64,
    ) -> RuleResult<Self> {
        if mode != "duel" && mode != "teams" {
            return Err("模式必须为 duel 或 teams".into());
        }
        Ok(Self {
            bq095_headquarters: vec![],
            wm026_pending: vec![],
            wm031_observations: vec![],
            highest_played_cost: None,
            played_subtypes: Default::default(),
            played_subtitles: Default::default(),
            society_sealed_this_turn: None,
            team_win_scores: None,
            character_left_grave: [false; 4],
            first_marker_placements: vec![],
            bq065_cancelled: vec![],
            bq067_grants: vec![],
            bq049_grants: vec![],
            core_zones: vec![],
            state_schema: 2,
            death_replacements: vec![],
            departed_markers: BTreeMap::new(),
            region_deaths: None,
            all_character_deaths: false,
            return_regions: vec![],
            influence_removals: vec![],
            step_resources: vec![],
            industry_bonuses: vec![],
            mystic_contest: None,
            mystic_history: vec![],
            mswm01_grants: vec![],
            msjz03_zero_scores: vec![],
            modifiers: vec![],
            turn_attribute_modifiers: vec![],
            skip_extra_draws: 0,
            hidden_reveal_barred: false,
            cq28_defense_reductions: vec![],
            politician_auras: vec![],
            wm058_receipts: vec![],
            turn_ability_usage: vec![],
            jc054_end_step_turn: None,
            bq088_continuations: vec![],
            cq10_continuations: vec![],
            jc035_preparation: None,
            entry_order_groups: vec![],
            attachment_declines: vec![],
            influence_contests: vec![],
            control_effects: vec![],
            control_baselines: vec![],
            room_id,
            invite_code,
            mode,
            version: 0,
            status: "lobby".into(),
            players: vec![player],
            seed,
            random: seed.max(1),
            sequence: 0,
            first_team: 0,
            active_team: 0,
            priority_team: 0,
            turn: 0,
            winner_team: None,
            regions: vec![],
            attachments: vec![],
            inspection_receipts: vec![],
            sealed_cards: vec![],
            crisis_hand: vec![],
            campaign_threat: None,
            awaiting_collection: Default::default(),
            region_return: None,
            world: vec![],
            encounters: false,
            stack: vec![],
            pending: None,
            effects: Default::default(),
            window: None,
            win_contexts: vec![],
            extra_battles: vec![],
            passed: Default::default(),
            team_passed: [false; 2],
            privilege_used: false,
            log: vec![],
            chronicle: vec![],
            versions: Versions {
                rules: catalog::RULES_VERSION.into(),
                card_pool: catalog::POOL_VERSION.into(),
                engine: catalog::ENGINE_VERSION.into(),
            },
        })
    }
    pub fn team(&self, seat: usize) -> usize {
        if self.mode == "duel" {
            seat
        } else {
            seat / 2
        }
    }
    pub(crate) fn controller_team(&self, controller: usize) -> Option<usize> {
        self.players.get(controller).map(|p| self.team(p.seat))
    }
    pub fn capacity(&self) -> usize {
        if self.mode == "duel" {
            2
        } else {
            4
        }
    }
    pub fn win_score(&self) -> u32 {
        if self.mode == "duel" {
            8
        } else {
            10
        }
    }
    pub(crate) fn id(&mut self) -> String {
        self.sequence += 1;
        format!("i{}", self.sequence)
    }
    pub(crate) fn random_below(&mut self, n: usize) -> usize {
        self.random ^= self.random << 13;
        self.random ^= self.random >> 7;
        self.random ^= self.random << 17;
        (self.random % n as u64) as usize
    }
    pub(crate) fn shuffle<T>(&mut self, cards: &mut [T]) {
        for i in (1..cards.len()).rev() {
            let j = self.random_below(i + 1);
            cards.swap(i, j)
        }
    }
    pub(crate) fn fresh(&mut self, mut c: Card) -> Card {
        if let Some(original) = c.copy_original.take() { c.definition = original; }
        c.text_was_blank = false;
        if matches!(c.definition.as_str(), "ZHJZ65" | "ZHWM048") { c.definition = c.definition[2..].into(); }
        if c.definition==crate::wm026::FORM {c.definition=crate::wm026::ID.into();}
        if c.definition==crate::jc028::FORM {c.definition=crate::jc028::ID.into();c.blood_origin=None;c.controller=c.owner;}
        c.advancement_markers = 0;
        c.named_character = None;
        c.chosen_domain = None;
        c.added_subtype = None;
        c.return_exhausted_turn = None;
        c.reveal_at_prepare = false;
        c.hide_at_end = false;
        c.chosen_number = None;
        c.chosen_subtype = None;
        c.rival_subtypes.clear();
        c.form = None;
        c.time_markers = 0;
        c.charge_markers = 0;
        c.team_influence = None;
        c.meditation_markers = 0;
        c.permanent_combat_markers = 0; c.permanent_investigation_markers = 0;
        c.permanent_defense_markers = 0;
        c.philosopher_stones = 0;
        c.permanent_influence_markers = 0;
        // Only the new finite grants are removed here; old attribute cleanup
        // retains its published timing. A replacement cannot inherit a grant.
        self.turn_attribute_modifiers
            .retain(|m| m.target_instance != c.id || (m.kill_bonus == 0 && !m.grants_retreat));
        self.bq067_grants.retain(|g|g.recipient.id!=c.id);
        self.bq049_grants.retain(|g|g.recipient.id!=c.id);
        self.industry_bonuses.retain(|m| m.target_instance != c.id);
        c.id = self.id();
        c.lock_markers = 0;
        c
    }
    pub fn make_card(&mut self, definition: &str, owner: usize) -> Card {
        if crate::effect_plan::plans().get(definition).is_some_and(|p| p.grants.iter().any(|g|
            matches!(g, crate::effect_plan::Grant::DiscountPlay { first_at_least: Some(_), .. }))) {
            self.highest_played_cost.get_or_insert([0; 4]);
        }
        if let Some(plan) = crate::effect_plan::plans().get(definition) {
            for grant in &plan.grants {
                if let crate::effect_plan::Grant::DiscountPlay { first_subtype: Some(subtype), .. } = grant {
                    self.played_subtypes.entry(subtype.clone()).or_default();
                }
                if let crate::effect_plan::Grant::DiscountPlay { first_subtitle: Some(subtitle), .. } = grant {
                    self.played_subtitles.entry(subtitle.clone()).or_default();
                }
            }
        }
        if crate::plan_exec::event_plan(definition, crate::effect_plan::Activation::EndStep)
            .is_some_and(|a| matches!(a.condition, Some(crate::effect_plan::PlanCondition::SocietySealedThisTurn {})))
        {
            self.society_sealed_this_turn.get_or_insert_with(BTreeSet::new);
        }
        if crate::effect_plan::plans().get(definition).is_some_and(|p| p.abilities.iter()
            .flat_map(|a| &a.ops).any(|op| matches!(op, crate::effect_plan::PlanOp::Apply { effects, .. } if effects.iter().any(|e|
                matches!(e, crate::effect_plan::Effect::Move { entity: crate::effect_plan::MoveEntities::Group(crate::effect_plan::MoveGroup::TurnDeaths { .. }), .. }))))) {
            self.all_character_deaths = true;
        }
        if self.all_character_deaths || crate::effect_plan::plans().get(definition).is_some_and(|p| p.abilities.iter()
            .flat_map(|a| &a.ops).any(|op| matches!(op, crate::effect_plan::PlanOp::ReturnRegionDeaths { .. }))) {
            self.region_deaths.get_or_insert_with(Vec::new);
        }
        // Only active definitions may be instantiated, before allocating an identity.
        card(definition);
        Card {
            chosen_core: false,
            text_was_blank: false,
            generated: None,
            blood_origin: None,
            charge_markers: 0,
            team_influence: None,
            meditation_markers: 0,
            advancement_markers: 0,
            named_character: None,
            spell_copy: false,
            chosen_domain: None,
            added_subtype: None,
            return_exhausted_turn: None,
            reveal_at_prepare: false,
            hide_at_end: false,
            chosen_number: None,
            chosen_subtype: None,
            rival_subtypes: vec![],
            copy_original: None,
            form: None,
            permanent_combat_markers: 0,
            permanent_investigation_markers: 0,
            permanent_defense_markers: 0,
            philosopher_stones: 0,
            permanent_influence_markers: 0,
            time_markers: 0,
            id: self.id(),
            definition: definition.into(),
            owner,
            controller: owner,
            exhausted: false,
            face_down: false,
            damage: 0,
            wounds: 0,
            shield: 0,
            lock_markers: 0,
        }
    }
    pub(crate) fn note(&mut self, text: String) {
        self.chronicle.push(ChronicleEntry {
            turn: self.turn,
            version: self.version,
            text: text.clone(),
        });
        self.log.push(LogEntry {
            version: self.version,
            text,
        });
        if self.log.len() > 150 {
            self.log.remove(0);
        }
    }
    pub fn join(&mut self, name: String, deck_id: String) -> RuleResult<usize> {
        let seat = self.next_lobby_seat()?;
        if catalog::deck(&deck_id).is_none() {
            return Err("未知牌组".into());
        }
        self.seat_player(Player::new(seat, name.clone(), deck_id));
        self.version += 1;
        self.note(format!("{name} 加入座位 {}", seat + 1));
        Ok(seat)
    }
    pub fn join_with_deck(
        &mut self,
        name: String,
        draft: crate::deck::DeckDraft,
    ) -> RuleResult<usize> {
        let seat = self.next_lobby_seat()?;
        let snapshot = crate::deck::validate(draft)?;
        let mut player = Player::new(seat, name.clone(), "custom".into());
        player.deck_snapshot = Some(snapshot);
        self.seat_player(player);
        self.version += 1;
        self.note(format!("{name} 加入座位 {}", seat + 1));
        Ok(seat)
    }
    pub(crate) fn can_standard(&self, seat: usize) -> bool {
        self.status == "playing"
            && self.pending.is_none()
            && self.stack.is_empty()
            && self.priority_team == self.team(seat)
            && self.window == Some(Window::Action(self.team(seat)))
            && !self.players[seat].eliminated
    }
    pub(crate) fn can_fast(&self, seat: usize) -> bool {
        self.status == "playing"
            && self.pending.is_none()
            && self.priority_team == self.team(seat)
            && !self.players[seat].eliminated
    }
    pub(crate) fn accessible(&self, seat: usize, region: usize) -> bool {
        self.region_live(region)
            && (self.mode == "duel"
                || if seat % 2 == 0 {
                    region <= 2
                } else {
                    region >= 2 && self.regions[region + 1..].iter().filter(|r| !r.vacant).count() < 3
                })
    }
    pub(crate) fn resources(&self, seat: usize) -> u32 {
        self.players[seat]
            .assets
            .iter()
            .filter(|c| !c.exhausted)
            .count() as u32 + self.step_resource_count(seat)
    }
    pub(crate) fn loyalty(&self, seat: usize, definition: &str) -> bool {
        self.meets_loyalty(seat, definition, false)
    }
    pub(crate) fn meets_loyalty(&self, seat: usize, definition: &str, playing_character: bool) -> bool {
        let mut available: BTreeMap<String, usize> = BTreeMap::new();
        for c in &self.players[seat].assets {
            let d = card(&c.definition);
            *available.entry(format!("{}色", d.color)).or_default() += 1;
            if !d.magic.is_empty() {
                *available.entry(d.magic.clone()).or_default() += 1;
            }
        }
        let mut needed: BTreeMap<String, usize> = BTreeMap::new();
        let ignore_purple = self.society_grants(seat).iter().any(|g| matches!(g, crate::effect_plan::Grant::IgnorePurpleLoyalty {}));
        for icon in card(definition).loyalty.iter().filter(|v| !ignore_purple || *v != "紫色") {
            *needed.entry(icon.clone()).or_default() += 1;
        }
        if needed.iter().all(|(icon,n)|available.get(icon).copied().unwrap_or(0)>=*n) {
            return true;
        }
        let printed = card(definition);
        if !playing_character || !printed.unique { return false; }
        let colors = self.regions.iter().flat_map(|r| &r.cards)
            .filter(|s| s.controller == seat && !s.face_down)
            .find_map(|s| crate::plan_continuous::grants(s).iter().find_map(|grant| match grant {
                crate::effect_plan::Grant::UniqueLoyalty { colors } if !self.text_blanked(s) => Some(colors),
                _ => None,
            }));
        colors.is_some_and(|colors| {
            let mut assets: Vec<_> = self.players[seat].assets.iter().map(|c| {
                let d = card(&c.definition);
                let wild = colors.iter().any(|v| v.strip_suffix('色') == Some(d.color.as_str()));
                (d.color.as_str(), d.magic.as_str(), wild)
            }).collect();
            Self::assign_loyalty_symbols(&printed.loyalty.iter().filter(|v| !ignore_purple || *v != "紫色").cloned().collect::<Vec<_>>(), &mut assets)
        })
    }

    fn assign_loyalty_symbols(symbols: &[String], assets: &mut [(&str, &str, bool)]) -> bool {
        let Some((symbol, rest)) = symbols.split_first() else { return true; };
        if symbols.len() > assets.len() { return false; }
        let last = assets.len() - 1;
        for i in 0..assets.len() {
            let (color, domain, wild) = assets[i];
            if wild || symbol.strip_suffix('色') == Some(color) || symbol == domain {
                assets.swap(i, last);
                let matched = Self::assign_loyalty_symbols(rest, &mut assets[..last]);
                assets.swap(i, last);
                if matched { return true; }
            }
        }
        false
    }
    pub(crate) fn pay(&mut self, seat: usize, amount: u32) -> RuleResult<()> {
        self.capture_money(seat,amount, PaidCost::Assets)?;
        Ok(())
    }
    pub(crate) fn board(&self, id: &str) -> Option<(usize, &Card)> {
        self.in_play(id).and_then(|(region, card)| region.map(|r| (r, card)))
    }
    /// Characters and attachments in play; a Society attachment has no region.
    pub(crate) fn in_play(&self, id: &str) -> Option<(Option<usize>, &Card)> {
        self.regions
            .iter()
            .enumerate()
            .find_map(|(i, r)| r.cards.iter().find(|c| c.id == id).map(|c| (Some(i), c)))
            .or_else(|| {
                self.attachments
                    .iter()
                    .find(|a| a.card.id == id)
                    .map(|a| (self.attachment_region(a), &a.card))
            })
    }
    pub(crate) fn board_mut(&mut self, id: &str) -> Option<&mut Card> {
        self.regions
            .iter_mut()
            .find_map(|r| r.cards.iter_mut().find(|c| c.id == id))
            .or_else(|| {
                self.attachments
                    .iter_mut()
                    .find(|a| a.card.id == id)
                    .map(|a| &mut a.card)
            })
    }
    pub(crate) fn remove_board(&mut self, id: &str) -> Option<(usize, Card)> {
        let region = self.board(id)?.0;
        self.remove_in_play(id).map(|(_, c)| (region, c))
    }
    pub(crate) fn remove_in_play(&mut self, id: &str) -> Option<(Option<usize>, Card)> {
        for (i, r) in self.regions.iter_mut().enumerate() {
            if let Some(p) = r.cards.iter().position(|c| c.id == id) {
                return Some((Some(i), r.cards.remove(p)));
            }
        }
        if let Some(index) = self.attachments.iter().position(|a| a.card.id == id) {
            let region = self.attachment_region(&self.attachments[index]);
            return Some((region, self.attachments.remove(index).card));
        }
        None
    }
    pub(crate) fn is_enemy(&self, seat: usize, c: &Card) -> bool {
        self.controller_team(seat).is_some_and(|team| self.controller_team(c.controller) == Some(1 - team))
    }
    pub(crate) fn targetable(&self, seat: usize, c: &Card) -> bool {
        c.face_down || !self.text_rules(c).modifiers.iter().any(|m| matches!(m, StaticModifier::Prohibit(crate::effect_plan::Prohibition::Target {})))
            && (!self.is_enemy(seat, c) || !self.has_barrier(c) && self.controlled_character_bonus(c, |_, deny, _| u32::from(deny)) == 0)
    }
    pub(crate) fn has_barrier(&self, c: &Card) -> bool {
        !c.face_down && !self.loses_keyword(c, crate::effect_plan::GrantedKeyword::Barrier) && !self.turn_attribute_modifiers.iter().any(|m| m.loses_barrier && m.target_instance == c.id && m.expires_turn == self.turn)
            && (self.bq067_barrier(c) || self.wm029_barrier(c) || self.secrecy_barrier(c) || self.gained_keyword(c, crate::effect_plan::GrantedKeyword::Barrier) || self.text_rules(c).traits.barrier
                || self.turn_attribute_modifiers.iter().any(|m| m.target_instance == c.id && m.expires_turn == self.turn && m.grants_barrier)
                || self.attachments.iter().any(|a| {
                    a.host_id == c.id
                        && self.attachment_host_valid(a)
                        && self.text_rules(&a.card)
                            .attachment
                            .as_ref()
                            .is_some_and(|spec| spec.host_barrier)
                }))
    }
    pub(crate) fn shield_stops(&mut self, actor: usize, target: &str) -> bool {
        if let Some((_, c)) = self.in_play(target) {
            if self.is_enemy(actor, c) {
                let physical = self.marker_carriers(c).into_iter().find(|id| self.in_play(id).is_some_and(|(_, c)| c.shield > 0));
                let Some(physical) = physical else { return false; };
                self.board_mut(&physical).unwrap().shield -= 1;
                self.note("护盾强制移除，终止该来源效果".into());
                return true;
            }
        }
        false
    }
    pub fn icons(&self, c: &Card, region: usize) -> Icons {
        self.controller_team(c.controller).map_or_else(Icons::default, |_| self.contest_icons(c, region))
    }
    fn participates_in_contest(&self, c: &Card) -> bool {
        !c.exhausted && !self.host_prohibited(&c.id, |p| matches!(p, crate::effect_plan::Prohibition::HostContests {}))
    }
    fn contest_icons(&self, c: &Card, region: usize) -> Icons {
        if !self.participates_in_contest(c) {
            return Icons::default();
        }
        let mut icons = self.current_icons(c, region);
        if matches!(self.window, Some(Window::Before(..) | Window::After(..))) && !c.face_down
            && crate::plan_continuous::grants(c).iter().any(|g| matches!(g,
                crate::effect_plan::Grant::ContestCombatIcons { condition } if !self.text_blanked(c)
                    && self.plan_condition(condition, c.controller, &self.source_snapshot(c, Some(region)), None))) {
            let white_counts = self.team(c.controller) == self.first_team || self.region_converts_temporary(c, region);
            let combat = self.colored_combat(c, region, white_counts);
            icons.investigation += combat;
            icons.influence += combat;
        }
        if c.face_down && self.region_characters(region).any(|source| !source.face_down && self.is_enemy(c.controller, source)
            && self.text_rules(source).modifiers.iter().any(|m| matches!(m, StaticModifier::Prohibit(crate::effect_plan::Prohibition::LocalEnemyHiddenInfluence {})))) {
            icons.influence = 0;
        }
        icons
    }
    /// Current attributes before exhaustion suppresses confrontation participation.
    /// Catalog fields remain the immutable printed values.
    pub fn current_icons(&self, c: &Card, region: usize) -> Icons {
        if c.face_down {
            return Icons {
                influence: u32::from(!self.locked_prohibition(c, |p| matches!(p, crate::effect_plan::Prohibition::InfluenceIconsLocked {}))),
                ..Icons::default()
            };
        }
        if !c.is_character() {
            return self.attachment_current_icons(c, region);
        }
        let (permanent, temporary, ordinary) = self.character_icon_parts(c, region);
        Self::combine_character_icons(
            permanent,
            temporary,
            ordinary,
            self.controller_team(c.controller) == Some(self.first_team),
            self.region_converts_temporary(c, region),
        )
    }
    /// Turn duration is independent of the printed temporary icon category.
    pub(crate) fn combine_character_icons(
        mut permanent: Icons,
        mut temporary: Icons,
        ordinary: Icons,
        initiative: bool,
        convert: bool,
    ) -> Icons {
        if convert {
            permanent = permanent.add(temporary);
            temporary = Icons::default();
        }
        permanent.add(ordinary).add(if initiative {
            temporary
        } else {
            Icons::default()
        })
    }
    fn region_converts_temporary(&self, c: &Card, region: usize) -> bool {
        !c.face_down
            && c.is_character()
            && self.current_spirit(c)
            && self.board(&c.id).is_some_and(|(r,_)| r==region)
            && self.attachments.iter().any(|a| {
                !a.card.face_down
                    && self.attachment_region(a) == Some(region)
                    && self.attachment_host_valid(a)
                    && rules::definition(&a.card.definition)
                        .modifiers
                        .iter()
                        .any(|m| {
                            matches!(
                                m,
                                StaticModifier::AttachedRegionSpiritTemporaryIconsPermanent
                            )
                        })
            })
    }
    pub(crate) fn converted_temporary_icons(&self, c: &Card, region: usize) -> Option<Icons> {
        if !self.region_converts_temporary(c, region) {
            return None;
        }
        let temporary = self.character_icon_parts(c, region).1;
        (temporary != Icons::default()).then_some(temporary)
    }
    pub(crate) fn character_icon_parts(&self, c: &Card, region: usize) -> (Icons, Icons, Icons) {
        let d = card(&c.definition);
        if self.turn_attribute_modifiers.iter().any(|m| m.target_instance == c.id && m.lose_icons && m.expires_turn == self.turn) { return Default::default(); }
        let (sealed_permanent, sealed_temporary) = self.jc066_sealed_printed_icons(c, region);
        let mut permanent_result = d.permanent_icons.add(sealed_permanent);
        permanent_result = permanent_result.add(self.wm030_cultist_icons(c, region));
        permanent_result = permanent_result.add(self.scored_core_stats(c).0);
        let core_support = self.bq058_bonus(c, region);
        permanent_result.combat += self.sealed_combat(c);
        permanent_result.influence += self.effective_marker_count(c, crate::batch4_markers::MarkerKind::PermanentInfluence);
        permanent_result.investigation = permanent_result.investigation.saturating_add(core_support);
        permanent_result.combat = permanent_result.combat.saturating_add(core_support);
        permanent_result.investigation = permanent_result.investigation.saturating_add(self.effective_marker_count(c, crate::batch4_markers::MarkerKind::PermanentInvestigation));
        permanent_result.combat = permanent_result.combat.saturating_add(self.effective_marker_count(c, crate::batch4_markers::MarkerKind::PermanentCombat))
            .saturating_add(self.cq17_combat_bonus(c, region));
        if !self.text_blanked(c) && matches!(c.definition.as_str(),"JC045"|"TK009") && !c.face_down
            && self.board(&c.id).is_some_and(|(_, live)| live.definition == c.definition && !live.face_down)
        {
            permanent_result.influence = permanent_result.influence.saturating_add(self.effective_time_markers(c));
        }
        permanent_result.influence += u32::from(self.jz48_other_controlled_criminal_active(c, region));
        permanent_result.investigation += u32::from(self.jc030_blood_assets_active(c));
        permanent_result.combat += self.green_source_attribute_bonus(c, region).0;
        permanent_result.combat = permanent_result
            .combat
            .saturating_add(self.jc060_friendly_sources(c));
        permanent_result.influence += if self.jz32_destroyed(c) { 2 } else { 0 };
        let mut temporary_result = d.temporary_icons.add(sealed_temporary);
        temporary_result.investigation += self.bq056_investigation(c,region);
        let (night, enhanced_night) = self.jz56_aura(c);
        permanent_result.combat = permanent_result.combat.saturating_add(enhanced_night);
        temporary_result.influence = temporary_result.influence.saturating_add(night);
        let (black_permanent, black_temporary) = self.black_next20_icon_bonus(c, region);
        permanent_result = permanent_result.add(black_permanent);
        temporary_result = temporary_result.add(black_temporary);
        permanent_result.influence += self.bq052_influence(c);
        temporary_result.combat += self.tentacle_temporary_combat(c, region);
        temporary_result.influence += self.jc051_aura(c);
        temporary_result.influence += u32::from(self.xg26_local_influence(c, region));
        let ordinary = self.turn_attribute_bonus(c).1;
        for modifier in &self.text_rules(c).modifiers {
            if matches!(modifier, StaticModifier::JC037ControlledHiddenInvestigation) {
                permanent_result.investigation = permanent_result.investigation.saturating_add(self.jc037_controlled_hidden(c));
            }
            if let StaticModifier::NoEnemyCharacters(permanent, temporary) = modifier {
                if !self.region_characters(region).any(|other| {
                    !other.face_down
                        && other.is_character()
                        && self.is_enemy(c.controller, other)
                }) {
                    permanent_result = permanent_result.add(*permanent);
                    temporary_result = temporary_result.add(*temporary);
                }
            }
            if let StaticModifier::ConditionalIcons {
                condition,
                permanent,
                temporary,
            } = modifier
            {
                if self.icon_condition(c, region, condition) {
                    permanent_result = permanent_result.add(*permanent);
                    temporary_result = temporary_result.add(*temporary);
                }
            }
        }
        for attachment in self
            .attachments
            .iter()
            .filter(|a| a.host_id == c.id && self.attachment_host_valid(a))
        {
            if let Some(spec) = &self.text_rules(&attachment.card).attachment {
                permanent_result = permanent_result.add(spec.host_icons);
                temporary_result =
                    temporary_result.add(spec.host_temporary_icons.unwrap_or_default());
            }
        }
        for m in self.turn_attribute_modifiers.iter().filter(|m| m.target_instance == c.id && m.expires_turn == self.turn) {
            permanent_result.combat += m.black_combat;
            permanent_result.investigation += m.black_investigation;
            temporary_result.combat += m.white_combat;
            temporary_result.investigation += m.white_investigation;
        }
        self.plan_icons(c, region, &mut permanent_result, &mut temporary_result);
        let (mut black, mut white, mut granted) =
            self.xq13_icons(c, self.xg15_double_icons(c, region, (permanent_result, temporary_result, ordinary)));
        for m in self.turn_attribute_modifiers.iter().filter(|m| m.target_instance == c.id && m.expires_turn == self.turn) {
            if m.influence_to_combat {
                black.combat += std::mem::take(&mut black.influence)
                    + std::mem::take(&mut white.influence) + std::mem::take(&mut granted.influence);
            }
            if m.lose_influence { black.influence = 0; white.influence = 0; granted.influence = 0; }
            black.influence += m.black_influence;
            white.influence += m.white_influence;
        }
        if self.locked_prohibition(c, |p| matches!(p, crate::effect_plan::Prohibition::InfluenceIconsLocked {})) {
            black.influence = 0;
            white.influence = 0;
            granted.influence = 0;
        }
        if self.controlled_character_bonus(c, |_, _, lose| u32::from(lose)) > 0 {
            black.combat = 0;
            white.combat = 0;
        }
        (black, white, granted)
    }

    pub(crate) fn transfer_influence_icons(&mut self, target: &str, source: &str) {
        let (r, c) = self.board(target).unwrap();
        let (black, white, ordinary) = self.character_icon_parts(c, r);
        let mut black = black.influence + ordinary.influence;
        let mut white = white.influence;
        if self.region_converts_temporary(c, r) { black += std::mem::take(&mut white); }
        self.turn_attribute_modifiers.push(TurnAttributeModifier { target_instance: target.into(), expires_turn: self.turn, lose_influence: true, ..Default::default() });
        if self.board(source).is_some_and(|(_, c)| !c.face_down) {
            self.turn_attribute_modifiers.push(TurnAttributeModifier { target_instance: source.into(), expires_turn: self.turn, black_influence: black, white_influence: white, ..Default::default() });
        }
    }
    pub(crate) fn colored_combat(&self, c: &Card, region: usize, include_white: bool) -> u32 {
        let (black, white, _) = self.character_icon_parts(c, region);
        black.combat + if include_white { white.combat } else { 0 }
    }
    pub(crate) fn combat_icons(&self, c: &Card, r: usize) -> u32 {
        let (black, white, ordinary) = self.character_icon_parts(c, r);
        black.combat + white.combat + ordinary.combat
    }
    pub(crate) fn investigation_icons(&self, c: &Card, r: usize) -> u32 {
        let (black, white, ordinary) = self.character_icon_parts(c, r);
        black.investigation + white.investigation + ordinary.investigation
    }
    pub(crate) fn has_investigation_icon(&self, c: &Card, r: usize) -> bool {
        self.investigation_icons(c, r) > 0
    }
    // MSJC11 black-bottom eligibility: duration does not change icon category.
    pub(crate) fn current_permanent_combat(&self, c: &Card, region: usize) -> u32 {
        if c.face_down
            || !c.is_character()
            || !self.board(&c.id).is_some_and(|(r,_)|r==region)
        {
            return 0;
        }
        let (permanent, temporary, ordinary) = self.character_icon_parts(c, region);
        Self::permanent_combat_from_parts(
            permanent,
            temporary,
            ordinary,
            self.region_converts_temporary(c, region),
        )
    }
    pub(crate) fn permanent_combat_from_parts(
        permanent: Icons,
        temporary: Icons,
        ordinary: Icons,
        convert: bool,
    ) -> u32 {
        permanent.combat + ordinary.combat + if convert { temporary.combat } else { 0 }
    }
    pub fn defense(&self, c: &Card, region: usize) -> u32 {
        let (time_bonus, time_penalty) = self.xg16_time_defense(c);
        let bonus = self.regions[region]
            .cards
            .iter()
            .filter(|other| {
                !c.face_down
                    && c.is_character()
                    && !other.face_down
                    && self.team(other.controller) == self.team(c.controller)
                    && other.id != c.id
            })
            .flat_map(|other| self.text_rules(other).modifiers.iter())
            .map(|m| match m {
                StaticModifier::OtherFriendlyCharactersDefense(n) => *n,
                _ => 0,
            })
            .sum::<u32>();
        let attachment_bonus = if !c.face_down && c.is_character() {
            self.attachments
                .iter()
                .filter(|a| a.host_id == c.id && self.attachment_host_valid(a))
                .filter_map(|a| self.text_rules(&a.card).attachment.as_ref())
                .map(|a| a.host_defense_bonus)
                .sum()
        } else {
            0u32
        };
        (self
            .printed_defense_override(c)
            .unwrap_or_else(|| if !self.text_blanked(c) && crate::plan_continuous::grants(c).iter().any(|g| matches!(g, crate::effect_plan::Grant::DefensePerSeal {})) { self.sealed_cards.iter().filter(|s| s.host_id == c.id).count() as u32 } else { card(&c.definition).defense.unwrap_or(0) })
            + bonus
            + self.per_controlled_bonus(c).1
            + self.character_attachment_bonus(c).1
            + crate::plan_continuous::grants(c).iter().filter_map(|g| match g {
                crate::effect_plan::Grant::Defense { condition, amount } if !c.face_down && !self.text_blanked(c)
                    && self.plan_condition(condition, c.controller, &self.source_snapshot(c, Some(region)), None) => Some(*amount),
                _ => None,
            }).sum::<u32>()
            + self.local_plan_defense(c, region)
            + self.controlled_character_bonus(c, |defense, _, _| defense)
            + self.exposure_bonus(c).1
            + self.defense_and_shown_bonus(c)
            + self.active_form(c).map_or(0, |f| f.defense)
            + self.tentacle_core_defense(c)
            + self.green_source_attribute_bonus(c, region).1
            + u32::from(self.jz48_other_controlled_criminal_active(c, region))
            + attachment_bonus)
            .saturating_add(self.xg17_defense_bonus(c))
            .saturating_add(self.bq067_defense(c))
            .saturating_add(self.scored_core_stats(c).1)
            .saturating_add(self.jz56_aura(c).0)
            .saturating_add(time_bonus)
            .saturating_add(self.effective_marker_count(c, crate::batch4_markers::MarkerKind::PermanentDefense))
            .saturating_add_signed(self.turn_attribute_bonus(c).0)
            .saturating_sub(time_penalty)
            .saturating_sub(self.jc089_host_curses(c) as u32)
            .saturating_sub(self.cq28_defense_penalty(c))
            .saturating_sub(self.effective_marker_count(c, crate::batch4_markers::MarkerKind::Wound))
    }
    pub(crate) fn reset_passes(&mut self) {
        self.passed.clear();
        self.team_passed = [false; 2];
    }
    pub(crate) fn priority_default(&self) -> usize {
        if let Some(Window::Action(team)) = self.window {
            team
        } else {
            self.first_team
        }
    }
    pub(crate) fn begin_window(&mut self, window: Window) {
        if let Window::After(r, 1) = window {
            if self.extra_battles.last().is_some_and(|b| b.region == r && self.window == Some(Window::Before(r, 1))) {
                let actor = self.extra_battles.last().unwrap().source.card.controller;
                let participants = self.region_characters(r).filter(|c| c.controller == actor && !self.regions[r].skip
                    && !c.face_down && self.icons(c, r).combat > 0)
                    .map(|c| c.id.clone()).collect();
                self.extra_battles.last_mut().unwrap().participants = participants;
            }
        }
        if let Window::Win(region, seat) = window {
            let region_instance = self.regions[region].card.id.clone();
            for p in self.influence_contests.iter_mut().filter(|p| p.region_instance == region_instance) { p.ended = true; }
            if !self.win_contexts.iter().any(|c| c.region_instance == region_instance) {
                // A nested capture also invalidates an earlier saved contest
                // in this region; its replacement must not contest this turn.
                for context in &mut self.win_contexts {
                    if matches!(context.resume_window,
                        Window::Before(r, _) | Window::After(r, _) if r == region) {
                        context.resume_window = Window::After(region, 2);
                    }
                }
                let interrupted = self.window.clone().unwrap_or(Window::After(region, 2));
                // Replacement does not give the captured region another set of
                // contests this turn. Wins elsewhere preserve the interrupted step.
                let resume_window = match interrupted {
                    Window::Before(r, _) | Window::After(r, _) if r == region => Window::After(region, 2),
                    _ => interrupted,
                };
                self.win_contexts.push(WinContext { region, seat, region_instance, resume_window });
            }
        }
        if let Window::Action(team) = window {
            self.active_team = team;
        }
        let end_step = window == Window::End;
        let prepare = window == Window::Prepare;
        self.window = Some(window);
        self.prune_step_resources();
        if end_step { self.jc054_begin_end_step(); }
        if prepare {
            self.jc035_begin_preparation();
            self.effects.extend(self.regions.iter().flat_map(|r| &r.cards).filter(|c| c.reveal_at_prepare)
                .map(|c| Effect::RevealAtPrepare { instance: c.id.clone() }));
        }
        self.priority_team = self.priority_default();
        self.reset_passes();
    }
    pub(crate) fn push_stack(
        &mut self,
        seat: usize,
        label: String,
        c: Option<Card>,
        region: Option<usize>,
        reveal: bool,
        target: Option<String>,
    ) {
        let id = self.id();
        self.stack.push(StackItem {
            id,
            label,
            controller: seat,
            card: c,
            deploy_region: region,
            reveal,
            target,
            frame: None,
        });
        self.reset_passes();
    }
    pub fn apply(&mut self, seat: usize, action: Action) -> RuleResult<()> {
        self.apply_at_revision(seat, action, self.version + 1)
    }
    pub(crate) fn apply_at_revision(
        &mut self,
        seat: usize,
        action: Action,
        revision: u64,
    ) -> RuleResult<()> {
        if seat >= self.players.len() {
            return Err("无此座位".into());
        }

        // Work on a clone: every rejected command is a strict no-op, including PRNG/ID counters.

        self.msbq03_action(seat,&action)?;
        self.msjc16_action(seat,&action)?;
        self.mswm01_action(seat,&action)?;
        let mut next = self.clone();
        next.version = revision;
        next.mystic_effect_scope(|g| {
            g.apply_inner(seat, action)?;
            g.settle_deaths();
            Ok(())
        })?;
        next.drive()?;

        next.step_resources.retain(|c| c.response_to.as_ref().is_none_or(|id| next.stack.iter().any(|s| &s.id == id)));
        next.prune_inspection_receipts();
        next.prune_attachment_declines();

        *self = next;
        Ok(())
    }
    fn validate_core_action_fields(&self, seat: usize, card: &Card, action: &Action) -> RuleResult<()> {
        crate::bq048::validate_action(&card.definition, action)?;
        crate::bq062::validate_action(card, action)?;
        self.bq060_action(seat, card, action)?;
        crate::bq067::validate_action(card, action)?;
        crate::bq049::validate_action(card, action)?;
        crate::cq27::validate_action(&card.definition, action)?;
        crate::bq061::validate_action(card, action)?;
        self.bq063_action(seat, card, action)?;
        crate::bq045::validate_action(&card.definition, action)?;
        crate::bq046::validate_action(&card.definition, action)?;
        Ok(())
    }

    fn validate_play_action_fields(definition: &str, action: &Action) -> RuleResult<()> {
        if definition == crate::cq12::ID && matches!(action.kind.as_str(), "deploy" | "reveal") {
            let fields = Action {
                card_id: action.card_id.clone(),
                region: if action.kind == "deploy" { action.region } else { None },
                cost_selected: action.cost_selected.clone(),
                ..Action::new(&action.kind)
            };
            if *action != fields { return Err("盖罗涅仅接受原角色、派遣地区和牺牲选择".into()); }
        }
        crate::import20_tax_ban::validate_action(definition, action)?;
        crate::exposure::validate_action(definition, action)?;
        crate::batch20::validate_action(definition, action)?;
        crate::next20_blue_gray::validate_action(definition, action)?;
        crate::next20_red::validate_action(definition, action)?;
        crate::batch3::validate_action(definition, action)?;
        crate::batch4::validate_action(definition, action)?;
        crate::next20_anchor::validate_action(definition, action)?;
        Ok(())
    }

    fn validate_character_action_fields(definition: &str, action: &Action) -> RuleResult<()> {
        if definition == "XQ35" && action.kind == "reveal" {return Err("白骨仆人不能付费现身".into());}
        crate::bq086::validate_action(definition, action)?;
        crate::cq09::validate_action(definition, action)?;
        crate::cq11::validate_action(definition, action)?;
        crate::cq10::validate_action(definition, action)?;
        crate::bq084::validate_action(definition, action)?;
        crate::test034::validate_action(definition, action)?;
        crate::next20_blue_vampires::validate_action(definition, action)?;
        crate::next20_black_wraiths::validate_action(definition, action)?;
        Ok(())
    }

    pub(crate) fn apply_inner(&mut self, seat: usize, a: Action) -> RuleResult<()> {
        self.apply_command(seat, a, None, None, None)
    }

    pub(crate) fn apply_command(&mut self, seat: usize, a: Action, free: Option<&Card>, grant: Option<String>, anchor_discount: Option<u32>) -> RuleResult<()> {
        if a.amount.is_some() && !self.xg20_numeric_action(&a) && self.activation_amount_range(&a).is_none() { return Err("X数量只属于达摩克里斯之剑的原充能行动".into()); }
        if a.kind=="inspect-hidden" {return self.inspect_hidden_command(seat,&a);}
        if self.pending.is_some() {
            if a.kind != "choose" {
                return Err("等待玩家完成选择".into());
            }
            return self.choose(seat, a);
        }
        if self.status == "lobby" || (self.status == "finished" && a.kind == "restart") {
            match a.kind.as_str() {
                "ready" if self.status == "lobby" => {
                    self.players[seat].ready = !self.players[seat].ready;
                    return Ok(());
                }
                "deck" if self.status == "lobby" => {
                    if let Some(draft) = a.deck_draft {
                        let snapshot = crate::deck::validate(draft)?;
                        self.players[seat].deck_id = "custom".into();
                        self.players[seat].deck_snapshot = Some(snapshot);
                    } else {
                        let id = a.option.ok_or("请选择牌组")?;
                        crate::deck::preset(&id)?;
                        self.players[seat].deck_id = id;
                        self.players[seat].deck_snapshot = None;
                    }
                    self.players[seat].ready = false;
                    return Ok(());
                }
                "start" | "restart" if seat == 0 => {
                    if self.players.len() != self.capacity()
                        || self.players.iter().any(|p| !p.ready)
                    {
                        return Err("需要全部座位到齐并准备".into());
                    }
                    self.encounters = match a.option.as_deref() {
                        None => false,
                        Some("encounters") => true,
                        Some(_) => return Err("未知的遭遇设置".into()),
                    };
                    return self.start();
                }
                _ => return Err("该大厅操作不可用".into()),
            }
        }
        if free.is_none() && !self.can_fast(seat) {
            return Err("当前没有行动权".into());
        }
        if a.kind == "pass" {
            return self.pass(seat);
        }
        let standard = free.is_some() || self.can_standard(seat);
        match a.kind.as_str() {
            "asset" if standard => {
                if self.players[seat].asset_used {
                    return Err("本回合已建立资产".into());
                }
                let mut c = self.remove_hand(seat, a.card_id.as_deref().ok_or("请选择手牌")?)?;
                if c.definition=="BQ029" { crate::batch3::validate_action(&c.definition,&a)?; }
                self.validate_core_action_fields(seat, &c, &a)?;
                if self.current_non_asset(&c,seat) { return Err("非资产牌不能建立资产".into()); }
                c = self.fresh(c);
                self.players[seat].assets.push(c);
                self.players[seat].asset_used = true;
                self.note(format!("{} 建立资产", self.players[seat].name));
                self.reset_passes();
            }
            "deploy" | "conceal" => {
                if !standard {
                    return Err("只可在己方行动步骤派遣".into());
                }
                let id = a.card_id.as_deref().ok_or("请选择角色")?;
                let (c, mut play_source) = match free {
                    Some(c) => (c.clone(), PlaySource::FreeSealed),
                    None => self.character_play_source(seat, id, a.kind == "conceal")?,
                };
                if a.ability_id.as_deref() == Some(crate::action_declaration::ENTRY) {
                    return self.begin_entry(seat, self.source_snapshot(&c, None), a);
                }
                self.msjz03_allow_play(seat,&c)?;
                if c.definition=="XQ35" && a.kind=="deploy" {return Err("白骨仆人不能正面打出".into());}
                if c.definition=="XQ19"&&a.kind=="deploy"{return Err("熵力化身不能正面打出".into())}
                if a.kind=="deploy" {self.msbq02_allow_play(seat,&c)?;}
                let chaos_play = a.kind == "deploy" && self.enters_with_chaos(&c);
                let r = if chaos_play {
                    if a.region.is_some() { return Err("混乱进场不能指定地区".into()); }
                    if self.chaos_regions().next().is_none() { return Err("没有可进场的地区".into()); }
                    None
                } else {
                    let r = a.region.ok_or("请选择地区")?;
                    if !self.accessible(seat, r) { return Err("超出正常派遣距离".into()); }
                    Some(r)
                };
                self.validate_core_action_fields(seat, &c, &a)?;
                if free.is_none() { Self::validate_play_action_fields(&c.definition, &a)?; }
                Self::validate_character_action_fields(&c.definition, &a)?;
                crate::jc052::validate_character_action(&c.definition, &a)?;
                crate::jc046::validate_character_action(&c.definition, &a)?;
                crate::jc066::validate_character_action(&c.definition, &a)?;
                crate::jc041::validate_character_action(&c.definition, &a)?;
                crate::plan_exec::character_input(&c.definition, &a)?;
                crate::jc054::validate_character_action(&c.definition, &a)?;
                crate::jc095::validate_character_action(&c.definition, &a)?;
                crate::bq035::validate_character_action(&c.definition, &a)?;
                let d = card(&c.definition);
                if d.kind != "character" {
                    return Err("只有角色可派遣".into());
                }
                if a.kind == "conceal" {
                    let r = r.ok_or("秘密派遣需要地区")?;
                    if self.players[seat].society_zone.exposure >= 2 && self.conceal_mark_grants() > 0
                        || self.players[seat].conceal_used
                        || self.jc068_blocks_conceal(seat)
                        || self.current_public(&c, seat)
                    {
                        return Err("该角色不能秘密派遣或本回合已用".into());
                    }

                    self.pay(seat, self.secret_deploy_cost(seat, r))?;
                    let mut c = self.remove_hand(seat, id)?;
                    c = self.fresh(c);
                    c.face_down = true;
                    self.apply_hidden_entry_slow(&mut c, r);
                    self.regions[r].cards.push(c);
                    self.players[seat].conceal_used = true;
                    self.note(format!(
                        "{} 秘密派遣至{}",
                        self.players[seat].name,
                        self.regions[r].card.name()
                    ));
                    self.reset_passes();
                } else {
                    if rules::definition(&c.definition).traits.stealth || self.gained_keyword(&c, crate::effect_plan::GrantedKeyword::Stealth) {return Err("隐匿角色不能正面打出".into());}
                    if r.is_some_and(|r| self.jc064_blocks_character(&c, r)) { return Err("戒严地区不能正面打出非国家机构角色".into()); }
                    if rules::definition(&c.definition).traits.city_play_only
                        && r.is_some_and(|r| !card(&self.regions[r].card.definition).subtypes.iter().any(|s| s == "城市"))
                    {
                        return Err("该角色只能打出在城市地区".into());
                    }
                    let waived = self.free_printed_play(seat, &c);
                    let free_cost = free.is_some() || waived;
                    if !waived && !self.meets_loyalty(seat, &c.definition, true) {
                        return Err("忠诚不足".into());
                    }
                    self.xg20_check_play(seat,&c)?;
                    if c.definition=="CQ12" && !free_cost && a.cost_selected.is_none() {
                        return self.cq12_begin_cost(seat,&c,&a);
                    }
                    if matches!(play_source, PlaySource::Sealed { grant: Some(_) }) {
                        if let Some(id) = &grant { play_source = PlaySource::Sealed { grant: Some(id.clone()) }; }
                        else {
                            let options: Vec<_> = self.sealed_play_grants(seat)
                                .map(|g| self.option(g, seat, None, None)).collect();
                            if options.len() > 1 {
                                self.clone().apply_command(seat, a.clone(), None, Some(options[0].id.clone()), None)?;
                                self.choice(seat, "sealedGrant", "选择本回合使用的封印出牌许可".into(),
                                    options, 1, 1, None, ChoiceResolution::SealedGrant { action: a });
                                return Ok(());
                            }
                        }
                    }
                    if !free_cost && anchor_discount.is_none() && crate::plan_continuous::discounts_society_seals(&c) {
                        let (_, options) = self.society_seal_weights(seat, None);
                        if !options.is_empty() {
                            let min = self.effective_cost(seat, &c).saturating_sub(self.resources(seat)) as usize;
                            let max = options.len();
                            if min > max { return Err("可用费用不足".into()); }
                            self.choice(seat, "anchorWeight", "选择本次计为两张的精神锚点".into(), options, min, max,
                                None, ChoiceResolution::DeploySealWeight { action: a, grant });
                            return Ok(());
                        }
                    }
                    let reduction = if !free_cost {
                        let Some(shown) = self.hand_discount(seat, &c, &a)? else { return Ok(()); };
                        anchor_discount.unwrap_or(0) + shown
                    } else { 0 };
                    let paid = if free_cost {
                        match c.definition.as_str() {
                            "CQ24" => vec![PaidCost::CQ24ExtraAssets(vec![])],
                            "BQ029" => vec![PaidCost::BQ029ExtraAssets(vec![])],
                            _ => vec![],
                        }
                    } else {
                        let mut paid = if c.definition=="CQ12"{self.cq12_pay(seat,&c,&a)?}else{self.pay_printed_reduced(seat, &c, true, a.option.as_deref()==Some("honor-rest"), reduction)?};
                        if c.definition == "BQ033" { paid.push(self.pay_bq033_extra(seat, &a)?); }
                        if c.definition=="BQ029" && a.option.as_deref()==Some("pay-extra-1") { paid.push(self.bq029_pay_extra(seat)?); }
                        if c.definition=="CQ24" && a.option.as_deref()==Some("pay-extra-3") { paid.push(self.cq24_pay_extra(seat)?); }
                        paid
                    };
                    let mut snapshot = self.source_snapshot(&c, r);
                    self.record_play_cost(seat, &c, false);
                    snapshot.play_source = Some(play_source.clone());
                    let c = self.take_character_play_source(seat, id, play_source)?;
                    let c = self.fresh(c);
                    self.note(format!("{} 打出 {}", self.players[seat].name, d.name));
                    self.push_stack(
                        seat,
                        format!("派遣 {}", d.name),
                        Some(c),
                        r,
                        false,
                        None,
                    );
                    let (paid,resource_payments)=crate::step_resources::unpack_payments(paid);
                    self.stack.last_mut().unwrap().frame = Some(ResolutionFrame { resource_payments,
                        frame_id: self.stack.last().unwrap().id.clone(),
                        ability_key: "deploy".into(),
                        actor: seat,
                        source: snapshot,
                        targets: vec![],
                        already_paid: paid,
                        guard: GuardState::Unchecked,
                        cursor: 0,
                        steps: vec![],
                        chosen_region: r,
                    });
                    let play_observers = self.effects.len();
                    self.wm041_observe_last_play();
                    self.omega_observe_last_play();
                    let paid_play = self.stack.last().unwrap().frame.as_ref().unwrap().clone();
                    self.msbq02_observe_play(&paid_play);
                    self.pete_observe_attachment(&paid_play);
                    self.observe_batch4_disaster(&paid_play);
                    self.batch3_register_entry_order(&paid_play.frame_id, play_observers);
                    self.resolve_unanswerable_core(seat, &paid_play.source.card)?;
                }
            }
            "reveal" => {
                let id = a.card_id.as_deref().ok_or("请选择暗藏者")?;
                let (r, c) = self.board(id).ok_or("实体引用已失效")?;
                if crate::tentacle::generated(c) {return Err("生成触手无印刷费用，不能普通付费现身".into());}
                if c.definition=="XQ19"{return Err("熵力化身不能付费现身".into())}
                self.msbq02_allow_play(seat,c)?;
                if c.controller != seat || !c.face_down {
                    return Err("只能现身自己的暗藏者".into());
                }
                if self.locked_prohibition(c, |p| matches!(p, crate::effect_plan::Prohibition::FlipLocked {})) {
                    return Err("有锁定标志，不能翻面".into());
                }
                if self.hidden_reveal_barred { return Err("本回合暗藏者不能现身".into()); }
                if free.is_none() {
                    if let Some(reason) = self.paid_reveal_restriction(c) { return Err(reason.into()); }
                }
                if a.ability_id.as_deref() == Some(crate::action_declaration::ENTRY) {
                    return self.begin_entry(seat, self.source_snapshot(&c, Some(r)), a);
                }
                self.validate_core_action_fields(seat, &c, &a)?;
                Self::validate_play_action_fields(&c.definition, &a)?;
                Self::validate_character_action_fields(&c.definition, &a)?;
                crate::jc052::validate_character_action(&c.definition, &a)?;
                crate::jc046::validate_character_action(&c.definition, &a)?;
                crate::jc066::validate_character_action(&c.definition, &a)?;
                crate::jc041::validate_character_action(&c.definition, &a)?;
                crate::plan_exec::character_input(&c.definition, &a)?;
                crate::jc054::validate_character_action(&c.definition, &a)?;
                crate::jc095::validate_character_action(&c.definition, &a)?;
                crate::bq035::validate_character_action(&c.definition, &a)?;
                if !self.meets_loyalty(seat, &c.definition, true) {
                    return Err("忠诚不足".into());
                }
                let snapshot = self.source_snapshot(c, Some(r));
                let printed = c.clone();
                self.xg20_check_play(seat,&printed)?;
                if free.is_none() && printed.definition=="CQ12"&&a.cost_selected.is_none(){return self.cq12_begin_cost(seat,&printed,&a);}
                let reduction = if free.is_none() {
                    let Some(shown) = self.hand_discount(seat, &printed, &a)? else { return Ok(()); };
                    shown
                } else { 0 };
                let mut paid = if free.is_some() { vec![] } else if printed.definition=="CQ12"{self.cq12_pay(seat,&printed,&a)?}else{self.pay_printed_reduced(seat, &printed, false, false, reduction)?};
                if free.is_none() && printed.definition == "BQ033" { paid.push(self.pay_bq033_extra(seat, &a)?); }
                if free.is_none() { self.record_play_cost(seat, &printed, true); }
                let observers = self.plan_observers(crate::effect_plan::ObservedEvent::WouldReveal, &printed, None, false);
                let (_, c) = self.remove_board(id).unwrap();
                self.push_observed_reveal(snapshot, c, seat, r, paid, observers, None);
                let paid = self.stack.last().unwrap().frame.as_ref().unwrap().clone();
                self.msbq02_observe_play(&paid);
                if free.is_none() { self.resolve_unanswerable_core(seat, &paid.source.card)?; }
            }
            "play" => {
                let id = a.card_id.as_deref().ok_or("请选择事务或附属")?;
                if let Some(c)=self.bq095_self_grave_sources(seat).into_iter().find(|c|c.id==id&&c.definition=="CQ14").cloned(){return self.cq14_begin(seat,c,true,false,&a);}
                let hand = self.players[seat].hand.iter().find(|c| c.id == id);
                let from_hand = hand.is_some();
                let grave = self.bq095_self_grave_sources(seat).into_iter().find(|c|
                    c.id == id && crate::plan_exec::grave_play_only(&c.definition));
                let from_grave = grave.is_some();
                let c = free.or(hand).or(grave).cloned().or_else(|| self.players[seat].assets.iter()
                    .find(|c| c.id == id && self.plays_from_assets(seat, c))
                    .map(|c| Card { exhausted: false, face_down: false, ..c.clone() }))
                    .ok_or("手牌引用已失效")?;
                if crate::plan_exec::grave_play_only(&c.definition) && !from_grave {
                    return Err("该牌只能从墓地打出".into());
                }
                if c.definition=="CQ14" {return self.cq14_begin(seat,c,false,free.is_some(),&a);}
                if c.definition=="CQ28" && a.option.is_none() { return self.cq28_begin(seat,&c,&a,free.is_some()); }
                if let Some(spec) = crate::action_declaration::opening(&c, &a) {
                    return self.begin_action_declaration(seat, self.source_snapshot(&c, None), a, spec, free.is_some());
                }
                let waived = self.free_printed_play(seat, &c);
                let free_cost = free.is_some() || waived;
                let d = card(&c.definition);
                if d.kind == "spell" && self.xq22_spell_banned() { return Err("未横置的州议员禁止所有玩家打出事务牌".into()); }
                if d.kind != "spell" && d.kind != "attachment" && !crate::catalog::has_kind(d,"task") {
                    return Err("该牌不是事务或附属".into());
                }
                self.validate_core_action_fields(seat, &c, &a)?;
                Self::validate_play_action_fields(&c.definition, &a)?;
                crate::next20_blue_vampires::validate_action(&c.definition,&a)?;
                crate::next20_black_wraiths::validate_action(&c.definition,&a)?;
                crate::xq25::validate_play_action(&c.definition, &a)?;
                crate::jz46::validate_action(&c.definition, &a)?;
                crate::wm062::validate_action(&c.definition, &a)?;
                crate::wm038::validate_play_action(&c.definition, &a)?;
                crate::jz35::validate_play_action(&c.definition, &a)?;
                crate::jc035::validate_play_action(&c.definition, &a)?;
                crate::plan_exec::ability_input(&c, &a)?;
                self.msbq02_allow_play(seat,&c)?;
                self.bq_command_action(seat,&c,&a)?;
                let mut spec = self.ability_for_action(&c.definition, &a)?;
                if d.kind == "attachment" && self.fast_attachment(seat, &c) {
                    spec.timing = rules::Timing::Fast;
                }
                if free.is_none() { self.check_timing(seat, &spec)?; }
                if waived { self.msjz03_allow_play(seat, &c)?; }
                if !waived && !self.loyalty(seat, &c.definition) {
                    return Err("忠诚不足".into());
                }
                let mut c = c;
                self.plan_play_spec(seat, &mut c, &a, &mut spec)?;
                let mut source = self.source_snapshot(&c, None);
                if from_grave { source.play_source = Some(PlaySource::Graveyard); }
                else if free.is_some() && !from_hand { source.play_source = Some(PlaySource::FreeSealed); }
                if spec.targets.first().is_some_and(|t| t.range == rules::Range::ShooterRegion) {
                    let Some([id]) = a.selected.as_deref() else { return Err("须公开选择一个本方射手".into()); };
                    source.observed_instance = Some(id.clone());
                }
                let targets = self.bind_action(seat, &source, &spec, &a)?;
                if free_cost && a.amount.is_some_and(|n| n > 0) { return Err("免费打出时X为0".into()); }
                if !free_cost && c.definition==crate::jz42::ID&&a.cost_selected.is_none(){return self.jz42_begin(seat,&c,&a);}
                if !free_cost && c.definition == "JZ36" && a.cost_selected.is_none() { return self.jz36_begin_cost(seat,&c,&a,targets); }
                if spec.ops.iter().any(|op| {
                    matches!(
                        op,
                        rules::Op::Move(_, rules::Destination::HiddenInChosenRegion)
                    )
                }) && a.region.is_none_or(|r| !self.region_live(r))
                {
                    return Err("请选择合法地区".into());
                }
                if a.option.as_deref()!=Some("secret-plan") { self.xg20_check_play(seat,&c)?; }
                if !free_cost && a.cost_selected.is_none() {
                    if let Some(cost @ crate::effect_plan::PlanCost::SacrificeCharacters { count, .. }) = spec.costs.iter().find_map(|c| match c {
                        rules::Cost::Plan(r) if matches!(r.cost(), crate::effect_plan::PlanCost::SacrificeCharacters { .. }) => Some(r.cost()), _ => None,
                    }) {
                        if self.resources(seat) < self.effective_cost(seat, &c) { return Err("可用费用不足".into()); }
                        let options: Vec<_> = self.plan_cost_cards(cost, seat, &source).into_iter().map(|c| self.option(c, seat, None, None)).collect();
                        let min = count.unwrap_or(0);
                        if options.len() < min { return Err("可牺牲的本方角色不足".into()); }
                        let max = count.unwrap_or(options.len());
                        self.choice(seat, "sacrificeCharacters", "选择要牺牲的本方角色".into(), options, min, max, None,
                            ChoiceResolution::PlanCostSelection { action: a });
                        return Ok(());
                    }
                    if let Some(cost) = spec.costs.iter().find_map(|c| match c {
                        rules::Cost::Plan(r) if matches!(r.cost(), crate::effect_plan::PlanCost::SacrificeAsset {}) => Some(r.cost()), _ => None,
                    }) {
                        let options: Vec<_> = self.plan_cost_cards(cost, seat, &source).into_iter().map(|c| self.option(c, seat, None, Some("asset"))).collect();
                        if options.is_empty() || self.resources(seat) < self.effective_cost(seat, &c) { return Err("支付需要足够的资源和一个本方资产".into()); }
                        self.choice(seat, "sacrificeAsset", "选择要牺牲的资产".into(), options, 1, 1, None,
                            ChoiceResolution::PlanCostSelection { action: a });
                        return Ok(());
                    }
                }
                let discount_cost = spec.costs.iter().find_map(|c| match c {
                    rules::Cost::Plan(r) if matches!(r.cost(), crate::effect_plan::PlanCost::ExhaustCharacter { discount_each: true, .. }) => Some(r.cost()),
                    _ => None,
                });
                let exhaust_cost = discount_cost.or_else(|| spec.costs.iter().find_map(|c| match c {
                    rules::Cost::Plan(r) if matches!(r.cost(), crate::effect_plan::PlanCost::ExhaustCharacter { optional: true, .. }) => Some(r.cost()),
                    _ => None,
                }));
                if let Some(cost @ crate::effect_plan::PlanCost::ExhaustCharacter { subtype, .. }) = exhaust_cost.filter(|_| !free_cost && a.cost_selected.is_none()) {
                    let options: Vec<_> = self.plan_cost_cards(cost, seat, &source).iter().map(|c| self.option(c,seat,None,None)).collect();
                    let min = self.effective_cost(seat,&c).saturating_sub(self.resources(seat)) as usize;
                    let n = if discount_cost.is_some() { options.len() } else { options.len().min(1) };
                    let who = subtype.as_deref().unwrap_or("角色");
                    if (discount_cost.is_none() && min > 0) || min > n { return Err(format!("可用费用和就绪{who}不足")); }
                    self.choice(seat, "exhaustCost", if discount_cost.is_some() {format!("选择横置以减费的本方{who}")} else {format!("可横置一个本方{who}")}, options, min, n, None,
                        ChoiceResolution::PlanCostSelection { action: a });
                    return Ok(());
                }
                if !free_cost && a.cost_selected.is_none() && spec.costs.iter().any(|c| matches!(c, rules::Cost::Plan(r)
                    if matches!(r.cost(), crate::effect_plan::PlanCost::RemoveTime { source: false, .. }))) {
                    if self.resources(seat) < self.effective_cost(seat, &c) { return Err("可用费用不足".into()); }
                    let options = self.time_cost_options(seat, false);
                    let n = options.len();
                    self.choice(seat, "timeCost", "选择要移除的时间标志".into(), options, 0, n, None,
                        ChoiceResolution::PlanCostSelection { action: a });
                    return Ok(());
                }
                let paid = if free_cost {
                    if spec.costs.iter().any(|c| matches!(c, rules::Cost::Plan(r)
                        if matches!(r.cost(), crate::effect_plan::PlanCost::RemoveTime { source: false, .. }))) { vec![PaidCost::RemovedTimeCount(0)] }
                        else if c.definition == "JZ36" { vec![PaidCost::JZ36Sacrificed(vec![])] }
                        else { vec![] }
                } else {
                    let mut paid = if c.definition==crate::jz42::ID{self.jz42_pay(seat,&c,&a)?}else if discount_cost.is_some() {
                        self.pay_printed_reduced(seat, &c, true, false, a.cost_selected.as_ref().unwrap().len() as u32)?
                    } else {
                        let discount = crate::plan_continuous::grants(&c).iter().find_map(|g| match g {
                            crate::effect_plan::Grant::DiscountIfHost { subtype, amount }
                                if self.in_play(&targets[0].id).is_some_and(|(_, host)| self.current_subtypes(host).contains(subtype)) => Some(*amount),
                            _ => None,
                        }).unwrap_or(0);
                        let host = targets.first().and_then(|t| self.board(&t.id)).filter(|(_, h)| !h.face_down && h.is_character()).and_then(|(_, h)| card(&h.definition).subtitle.as_ref());
                        let next: u32 = self.modifiers.iter().filter(|m| m.actor == seat && m.uses > 0 && m.expires_turn == self.turn
                            && matches!(&m.filter, rules::CardFilter::EquipmentForHostSubtitle(s) if Some(s) == host) && m.filter.matches(card(&c.definition))).map(|m| m.amount).sum();
                        self.pay_printed_reduced(seat, &c, true, false, discount + next)?
                    };
                    paid.extend(self.pay_ability_costs(seat, &source, &spec, &a)?);
                    paid
                };
                let mut c = if from_grave { self.bq095_take_reference(&c, id)? }
                    else if from_hand { self.remove_hand(seat, id)? }
                    else if free.is_some() { self.take_sealed(id) }
                    else { self.take_play_asset(seat, id) };
                if free_cost { c.controller = seat; c.face_down = false; }
                let c = self.fresh(c);
                let mut c = c;
                c.face_down = crate::batch4_plans::secret(&source.card);
                let frame = self.make_frame(seat, source, &spec, targets, paid, a.region);
                let label = if spec.targets.first().is_some_and(|t| t.range == rules::Range::ShooterRegion) {
                    let shooter = self.board(frame.source.observed_instance.as_ref().unwrap()).unwrap().1;
                    format!("{}（射手 {} [{}]）", d.name, shooter.name(), shooter.id)
                } else if crate::batch4_plans::secret(&c) { "秘密计划".to_string() } else { d.name.clone() };
                self.note(format!("{} 打出 {}", self.players[seat].name, label));
                self.dispatch_played_card(frame, label, c, spec.response_policy, from_hand);
            }
            "activate" => {
                if a.card_id.as_deref().is_some_and(|id| self.local_abilities_silenced(id) || self.host_prohibited(id, |p| matches!(p, crate::effect_plan::Prohibition::HostActions {}))) {
                    return Err("该地区的角色不能发动行动能力".into());
                }
                if a.ability_id.as_deref()==Some(crate::cq27::GRAVE){return self.cq27_begin(seat,&a);}
                if a.ability_id.as_deref()==Some(crate::xq35::KEY) {return self.xq35_begin(seat,&a);}
                if a.ability_id.as_deref()==Some(crate::cq12::OMEN){return self.cq12_begin(seat,&a);}
                if a.ability_id.as_deref()==Some(crate::import20_entropy::HAND){return self.xq19_begin_hand(seat,&a);}
                if a.ability_id.as_deref().is_some_and(|k|k.starts_with(crate::import20_swords::PREFIX)) { return self.cq15_begin(seat,&a); }
                if a.ability_id.as_deref()==Some(crate::import20_tax_ban::ASSET) { return self.pete_begin_asset(seat,&a); }
                if a.ability_id.as_deref().is_some_and(crate::import20_contest::is_hand_key) { return self.import20_begin_hand(seat, &a); }
                if a.ability_id.as_deref() == Some(crate::batch4_vampire_contest::HAND) { return self.bq032_begin_hand(seat, &a); }
                if a.ability_id.as_deref() == Some(crate::batch4_wendigo::GRAVE) { return self.jz51_begin_grave(seat, &a); }
                let id = a.card_id.as_deref().ok_or("请选择能力来源")?;
                if self.sealed_cards.iter().any(|s|s.card.id==id && s.card.definition=="XG25") {
                    return self.xg25_begin_sealed_action(seat,&a);
                }
                let hand = self.players[seat].hand.iter().find(|c| c.id == id
                    && crate::plan_exec::event_plan(&c.definition, crate::effect_plan::Activation::Hand).is_some());
                use crate::effect_plan::Activation;
                let grave = self.bq095_self_grave_sources(seat).into_iter().find(|c| c.id == id
                    && crate::plan_exec::event_plan(&c.definition, Activation::GraveAction).is_some());
                let (region, c) = if let Some(c) = hand.or(grave) { (None, c) }
                    else if let Some((r, district)) = self.regions.iter().enumerate().find(|(_, r)| !r.vacant && r.card.id == id) {
                        (Some(r), &district.card)
                    }
                    else { self.ability_source(id).ok_or("实体引用已失效")? };
                let granted = region.and_then(|r| self.granted_actions(c, r).find(|(_, p)| a.ability_id.as_ref() == Some(&p.key)));
                if let Some((provider, grant)) = granted {
                    if c.controller != seat { return Err("只能发动本方角色获得的行动".into()); }
                    crate::plan_exec::ability_input(provider, &a)?;
                    let spec = rules::definition(&provider.definition).abilities.iter().find(|s| s.key == grant.key).unwrap();
                    self.check_timing(seat, spec)?;
                    let mut source = self.source_snapshot(c, region);
                    if grant.activation == Activation::HostAction {
                        source.source_region_instance = region.map(|r| self.regions[r].card.id.clone());
                    }
                    let targets = self.bind_action(seat, &source, spec, &a)?;
                    let paid = self.pay_ability_costs(seat, &source, spec, &a)?;
                    let frame = self.make_frame(seat, source, spec, targets, paid, None);
                    self.dispatch_frame(frame, spec.label.clone(), None, spec.response_policy);
                    return Ok(());
                }
                let from_hand = hand.is_some();
                let public = crate::plan_exec::event_plan(&c.definition, Activation::PublicAction)
                    .is_some_and(|p| a.ability_id.as_ref().is_none_or(|k| *k == p.key));
                if (!from_hand && !public && c.controller != seat && c.definition != "XQ22" && !self.wm057_borrow_command(seat,c,&a) && !self.wm063_borrow(seat,c)) || (c.face_down && !crate::jc041::hidden_action(c, &a) && !(crate::batch4_plans::secret(c) && (a.ability_id.as_deref() == Some(crate::batch4_plans::ADVANCE)
                    || a.ability_id.as_deref().and_then(|key| crate::plan_exec::ability_plan(&c.definition,key))
                        .is_some_and(|p| p.costs.iter().any(|k| matches!(k,crate::effect_plan::PlanCost::SacrificeSource {})))))) {
                    return Err("只能发动自己操控的正面角色或完整准入的暗藏者能力".into());
                }
                if self.text_blanked(c) { return Err("该角色的印刷文本框为空白".into()); }
                let retained;
                let c = if let Some(original) = c.copy_original.as_ref().filter(|_| a.ability_id.as_deref() == Some("copy-character")) {
                    retained = Card { definition: original.clone(), ..c.clone() };
                    &retained
                } else { c };
                if let Some(spec) = crate::action_declaration::opening(c, &a) {
                    return self.begin_action_declaration(seat, self.source_snapshot(c, region), a, spec, false);
                }
                crate::next20_red::validate_action(&c.definition, &a)?;
                crate::batch3::validate_action(&c.definition, &a)?;
                crate::batch4::validate_action(&c.definition, &a)?;
                crate::next20_anchor::validate_action(&c.definition,&a)?;
                crate::next20_blue_vampires::validate_action(&c.definition,&a)?;
                crate::next20_black_wraiths::validate_action(&c.definition,&a)?;
                self.validate_core_action_fields(seat, &c, &a)?;
                if a.kind != "activate" { crate::import20_tax_ban::validate_action(&c.definition, &a)?; }
                crate::exposure::validate_action(&c.definition, &a)?;
                crate::jz46::validate_action(&c.definition, &a)?;
                self.jc041_check_activation(seat, region, c, &a)?;
                let mut source = self.source_snapshot(c, region);
                if from_hand { source.card.controller = seat; }
                crate::plan_exec::ability_input(c, &a)?;
                let mut spec = self.ability_for_action(&c.definition, &a)?;
                spec.targets.truncate(crate::plan_exec::active_targets(c, &spec.key, &spec.targets).len());
                match crate::plan_exec::ability_plan(&c.definition, &spec.key).map(|p| &p.activation) {
                    Some(Activation::RegionCharacterAction) => return Err("该行动由地区内角色发动".into()),
                    Some(Activation::HostAction) => return Err("该行动由受结附角色发动".into()),
                    _ => {}
                }
                if from_hand != crate::plan_exec::hand_ability(&c.definition, &spec.key)
                    || grave.is_some() != crate::plan_exec::ability_plan(&c.definition, &spec.key)
                        .is_some_and(|a| a.activation == Activation::GraveAction) {
                    return Err("能力来源不在发动区域".into());
                }
                if crate::plan_exec::ability_plan(&c.definition, &spec.key).filter(|p| matches!(p.activation, Activation::Hand | Activation::Activate)).and_then(|p| p.condition.as_ref())
                    .is_some_and(|cond| !self.plan_condition(cond, seat, &source, None)) {
                    return Err("当前不满足该能力的发动条件".into());
                }
                self.check_timing(seat, &spec)?;
                let targets = self.bind_action(seat, &source, &spec, &a)?;
                if a.cost_selected.is_none() {
                    if let Some(n) = spec.costs.iter().find_map(|c| match c {
                        rules::Cost::Plan(r) => match r.cost() { crate::effect_plan::PlanCost::Influence { count } => Some(*count), _ => None },
                        _ => None,
                    }) {
                        let options = self.influence_options(seat, n);
                        if options.len() < n || spec.costs.iter().any(|c| matches!(c, rules::Cost::Assets(n) if self.resources(seat) < *n)) {
                            return Err("利用费用不足".into());
                        }
                        self.choice(seat, "influenceCost", format!("选择本队的{n}枚势力"), options, n, n, None, ChoiceResolution::PlanCostSelection { action: a });
                        return Ok(());
                    }
                    if let Some((index, cost, count)) = spec.costs.iter().enumerate().find_map(|(i, c)| match c {
                        rules::Cost::Plan(r) => match r.cost() {
                            cost @ crate::effect_plan::PlanCost::ExhaustCharacter { count: Some(n), .. } => Some((i, cost, *n)),
                            _ => None,
                        }, _ => None,
                    }) {
                        spec.costs.remove(index);
                        let mut trial = self.clone();
                        trial.pay_ability_costs(seat, &source, &spec, &a)?;
                        let options: Vec<_> = trial.plan_cost_cards(cost, seat, &source).into_iter().map(|c| self.option(c, seat, None, None)).collect();
                        if options.len() < count { return Err("可横置的角色不足".into()); }
                        self.choice(seat, "exhaustCost", format!("选择横置的{count}名本方角色"), options, count, count, None,
                            ChoiceResolution::PlanCostSelection { action: a });
                        return Ok(());
                    }
                }
                if source.card.definition==crate::msjc16::ID&&spec.key==crate::msjc16::REVIVE&&a.cost_selected.is_none(){return self.msjc16_begin_payment(seat,source,a,targets,spec);}
                if source.card.definition == "JC055" { return self.jc055_begin_payment(source, &a); }
                if source.card.definition == "XG21" && spec.key == crate::batch4_phantom::KEY { self.phantom_validate_activation(&source)?; }
                let paid = self.pay_ability_costs(seat, &source, &spec, &a)?;
                if let Some((r, id)) = paid.iter().find_map(|p| match p { PaidCost::SacrificedAt { region, instance } => Some((*region, instance)), _ => None }) {
                    source.region = Some(r);
                    source.source_region_instance = Some(id.clone());
                }
                if spec.costs.iter().any(|cost| matches!(cost, rules::Cost::Plan(r) if matches!(r.cost(), crate::effect_plan::PlanCost::ExhaustAttachment { name: Some(_) }))) {
                    let well = &a.cost_selected.as_ref().unwrap()[0];
                    let region = self.in_play(well).unwrap().0.unwrap();
                    source.region = Some(region);
                    source.source_region_instance = Some(self.regions[region].card.id.clone());
                }
                let label = format!("{}：{}", crate::batch4_plans::label(&source.card), spec.label);
                let frame = self.make_frame(seat, source, &spec, targets, paid, a.region);
                self.note(format!("{} 发动 {}", self.players[seat].name, label));
                self.dispatch_frame(frame, label, None, spec.response_policy);
                if from_hand && !spec.costs.iter().any(|c| matches!(c, rules::Cost::Plan(r) if matches!(r.cost(), crate::effect_plan::PlanCost::DiscardSource {} | crate::effect_plan::PlanCost::RevealSource {}))) {
                    let c = self.remove_hand(seat, id)?;
                    self.stack.last_mut().unwrap().card = Some(c);
                }
            }
            "privilege" => return self.privilege(seat),
            _ => return Err("当前操作不合法".into()),
        }
        Ok(())
    }
    pub(crate) fn push_observed_reveal(&mut self, mut source: SourceSnapshot, card: Card, seat: usize, region: usize,
        paid: Vec<PaidCost>, observers: Vec<Declaration>, effect_label: Option<String>) {
        source.source_region_instance = Some(self.regions[region].card.id.clone());
        let name = crate::catalog::card(&card.definition).name.clone();
        let hide_at_end = card.hide_at_end;
        let mut c = self.fresh(card);
        c.hide_at_end = hide_at_end;
        c.face_down = false;
        self.note(format!("{} 宣告现身 {}", self.players[seat].name, name));
        let key = if effect_label.is_some() { "freeReveal" } else { "reveal" };
        self.push_stack(seat, effect_label.unwrap_or_else(|| format!("现身 {name}")), Some(c), Some(region), true, None);
        let item = self.stack.last_mut().unwrap();
        let id = item.id.clone();
        let (already_paid, resource_payments) = crate::step_resources::unpack_payments(paid);
        item.frame = Some(ResolutionFrame { frame_id: id.clone(), ability_key: key.into(), actor: seat, source,
            targets: vec![], already_paid, resource_payments, guard: GuardState::Unchecked, cursor: 0, steps: vec![], chosen_region: Some(region) });
        let before = self.effects.len();
        for mut d in observers {
            d.source.observed_instance = Some(id.clone());
            self.effects.push_back(Effect::Declare { declaration: d });
        }
        self.batch3_register_entry_order(&id, before);
    }

    pub(crate) fn remove_hand(&mut self, seat: usize, id: &str) -> RuleResult<Card> {
        let p = self.players[seat]
            .hand
            .iter()
            .position(|c| c.id == id)
            .ok_or("手牌实体已失效")?;
        Ok(self.players[seat].hand.remove(p))
    }
    pub(crate) fn start(&mut self) -> RuleResult<()> {
        let decks=self.players.iter().map(|p|match p.deck_snapshot.clone(){Some(d)=>crate::deck::validate(d),None=>crate::deck::preset(&p.deck_id)}).collect::<RuleResult<Vec<_>>>()?;
        self.start_validated_decks(decks)
    }
    // Every production caller validates against the public admission registry above.
    pub(crate) fn start_validated_decks(&mut self,decks:Vec<crate::deck::DeckDraft>)->RuleResult<()> {
        self.start_validated_decks_with_first_team(decks, None)
    }
    pub(crate) fn start_validated_decks_with_first_team(&mut self,decks:Vec<crate::deck::DeckDraft>,first_team_override:Option<usize>)->RuleResult<()> {
        if self.status == "finished" {
            self.chronicle.clear();
        }
        self.core_zones.clear();
        self.bq095_headquarters.clear();
        self.wm026_pending.clear();
        self.bq049_grants.clear();self.bq067_grants.clear();
        self.status = "playing".into();
        self.modifiers.clear();
        self.turn_attribute_modifiers.clear();
        self.skip_extra_draws = 0;
        self.hidden_reveal_barred = false;
        self.cq28_defense_reductions.clear();
        self.politician_auras.clear();
        self.wm058_receipts.clear();
        self.inspection_receipts.clear();
        self.turn_ability_usage.clear();
        self.influence_removals.clear();
                self.jc054_end_step_turn = None;
                self.jc035_preparation = None;
        self.regions.clear();
        self.attachments.clear();
        self.sealed_cards.clear();
        self.awaiting_collection.clear();
        self.crisis_hand.clear();
        self.society_sealed_this_turn = None;
        self.team_win_scores = None;
        self.highest_played_cost = None;
        self.played_subtypes.clear();
        self.played_subtitles.clear();
        self.region_return = None;
        self.win_contexts.clear();
        self.extra_battles.clear();
        self.world.clear();
        self.stack.clear();
        self.pending = None;
        self.effects.clear();
        self.winner_team = None;
        self.mystic_contest = None;
        self.mystic_history.clear();
        self.character_left_grave = [false; 4];
        self.mswm01_grants.clear();
        self.msjz03_zero_scores.clear();
        self.turn = 0;
        for seat in 0..self.players.len() {
            self.players[seat].hand.clear();
            self.players[seat].deck.clear();
            self.players[seat].assets.clear();
            self.players[seat].graveyard.clear();
            self.players[seat].score_cards.clear();
            self.players[seat].honor = 0;
            self.players[seat].destruction_markers = 0;
            self.players[seat].side_story = None;
            self.players[seat].society_zone = Default::default();
            self.players[seat].eliminated = false;
            self.players[seat].cannot_draw = false;
            let snapshot = decks[seat].clone();
            let entries = snapshot.cards.clone();
            if let Some(id) = &snapshot.society_id {
                let mut entity = self.make_card(id, seat);
                entity.face_down = true;
                self.players[seat].society_zone.card = Some(entity);
            }
            if let Some(id)=&snapshot.core_card_id {let core=self.make_core(id,seat);self.core_zones.push(crate::core_zone::CoreZone{owner:seat,definition:id.clone(),card:Some(core),rest:0});}
            self.players[seat].deck_snapshot = Some(snapshot);
            let mut pile = vec![];
            for entry in entries {
                for _ in 0..entry.count {
                    pile.push(self.make_card(&entry.card_id, seat));
                }
            }
            self.shuffle(&mut pile);
            self.players[seat].deck = pile;
        }
        // Start is one atomic command: no seat can observe a partially revealed set.
        for player in &mut self.players {
            if let Some(entity) = &mut player.society_zone.card {
                entity.face_down = false;
            }
        }
        let mut world = vec![];
        for entry in &catalog::catalog().world {
            for _ in 0..entry.count {
                world.push(self.make_card(&entry.card_id, 0));
            }
        }
        if self.encounters {
            for plan in crate::effect_plan::plans().values().filter(|p| p.encounter_priority.is_some()) {
                world.push(self.make_card(&plan.id, crate::encounter::INDEPENDENT));
            }
        }
        self.shuffle(&mut world);
        self.world = world;
        let mut aside = Vec::new();
        let count = if self.mode == "duel" { 3 } else { 5 };
        for _ in 0..count {
            let card = self.draw_district(&mut aside).unwrap();
            self.regions.push(Region {
                vacant: false,
                destroyed: false,
                card,
                influence: [0; 2],
                cards: vec![],
                skip: false,
            })
        }
        self.place_encounters(aside, Some(count - 1));
        self.first_team = self.random_below(2);
        if let Some(ft) = first_team_override {
            self.first_team = ft % 2;
        }
        self.turn = 1;
        self.privilege_used = false;
        self.mscq02_observe_start();
        for r in 0..self.regions.len() { self.region_entry_event(r); }
        for seat in 0..self.players.len() {
            self.players[seat].asset_used = false;
            self.players[seat].conceal_used = false;
            let starting_hand = self.players[seat]
                .deck_snapshot
                .as_ref()
                .and_then(|d| d.society_id.as_deref())
                .map(crate::society::definition)
                .transpose()?
                .map_or(6, |s| s.starting_hand);
            if !self.msjz04_defer_hand(seat) && !self.msbq01_defer_hand(seat) && !self.mswm03_defer_hand(seat) {self.draw(seat, starting_hand)?;}
            self.effects.push_back(Effect::Mulligan { seat });
        }
        for seat in 0..self.players.len() {
            if let Some(c) = &self.players[seat].society_zone.card {
                self.emit_event(seat, self.source_snapshot(c, None), Event::GameStart);
            }
        }
        self.begin_window(Window::Prepare);
        self.note(format!(
            "开始 {}；团队 {} 持先手",
            if self.mode == "duel" {
                "两人对决"
            } else {
                "四人协作"
            },
            self.first_team + 1
        ));
        Ok(())
    }
    pub(crate) fn draw(&mut self, seat: usize, count: usize) -> RuleResult<()> {
        self.draw_from_end(seat, count, false)
    }
    pub(crate) fn draw_from_end(&mut self, seat: usize, count: usize, bottom: bool) -> RuleResult<()> {
        self.draw_before(seat, count, bottom, || None);
        Ok(())
    }
    fn draw_allowed(&self, seat: usize) -> bool {
        !self.players[seat].cannot_draw && !self.players[seat].eliminated && (self.window == Some(Window::Draw)
            || !self.regions.iter().flat_map(|r| &r.cards).any(|c| !c.face_down && self.text_rules(c).modifiers.iter().any(|m|
                matches!(m, StaticModifier::Prohibit(crate::effect_plan::Prohibition::DrawOutsideDrawStep {})))))
    }
    pub(crate) fn draw_with_frame(&mut self, seat: usize, count: usize, bottom: bool, frame: &ResolutionFrame) -> bool {
        self.draw_before(seat, count, bottom, || Some(Effect::Frame { frame: Box::new(frame.clone()) }))
    }
    pub(crate) fn draw_before(&mut self, seat: usize, count: usize, bottom: bool, resume: impl FnOnce() -> Option<Effect>) -> bool {
        if count == 0 || !self.draw_allowed(seat) { return false; }
        if self.window != Some(Window::Draw) && self.skip_extra_draws > 0 {
            self.skip_extra_draws -= 1;
            self.note(format!("{} 略过此次抓牌", self.players[seat].name));
            return false;
        }
        let observers = self.attachments.iter().filter(|a| a.card.controller == seat && !a.card.face_down
            && self.sealed_cards.iter().any(|s| s.host_id == a.card.id))
            .filter_map(|a| self.text_rules(&a.card).abilities.iter().find(|p| p.event == Some(Event::BeforeDraw))
                .map(|ability| (self.source_snapshot(&a.card, self.attachment_region(a)), ability.clone())))
            .collect::<Vec<_>>();
        if observers.is_empty() {
            self.draw_now(seat, count, bottom);
            return false;
        }
        if let Some(effect) = resume() { self.effects.push_front(effect); }
        let attempt = self.id();
        self.effects.push_front(Effect::FinishDraw { attempt: attempt.clone(), seat, count, bottom });
        for (mut source, ability) in observers.into_iter().rev() {
            source.observed_instance = Some(attempt.clone());
            self.effects.push_front(Effect::Declare { declaration: Declaration { actor: seat, source, ability } });
        }
        true
    }
    fn draw_now(&mut self, seat: usize, count: usize, bottom: bool) {
        let bottom = bottom || self.society_grants(seat).iter().any(|g| matches!(g, crate::effect_plan::Grant::BottomDraw {}));
        let drawn = count.min(self.players[seat].deck.len());
        for _ in 0..count {
            if self.players[seat].deck.is_empty() {
                self.eliminate(seat);
                break;
            }
            let deck = &mut self.players[seat].deck;
            let c = if bottom { deck.pop().unwrap() } else { deck.remove(0) };
            let c = self.fresh(c);
            self.players[seat].hand.push(c);
        }
        if drawn > 0 {
            self.emit_plan_step(crate::effect_plan::Activation::OwnDraw, Event::OwnDraw, Some(drawn as u32), |s| s == seat);
            if self.window != Some(Window::Draw) { self.observe_draw(seat, drawn); }
        }
    }
    pub(crate) fn eliminate(&mut self, seat: usize) {
        self.wm026_pending.retain(|s|s.card.controller!=seat);
        self.players[seat].eliminated = true;
        self.cancel_pregrave_owner(seat);
        self.core_zones.retain(|z|z.owner!=seat);
        if self.pending.as_ref().is_some_and(|p|p.seat==seat&&matches!(&p.resolution,ChoiceResolution::CoreEntryRegion{..})){self.pending=None;}
        self.bq067_grants.retain(|g|g.recipient.owner!=seat);
        self.bq049_grants.retain(|g|g.recipient.owner!=seat);
        if self.pending.as_ref().is_some_and(|p|matches!(&p.resolution,ChoiceResolution::CoreReturn{departure}if departure.card.owner==seat)){self.pending=None;}
        self.effects.retain(|e|!matches!(e,Effect::CoreReturn{departure}if departure.card.owner==seat));
        self.host_leaves(&format!("society:p{seat}"));
        let leaving = self.regions.iter().flat_map(|r| &r.cards)
            .chain(self.attachments.iter().map(|a| &a.card))
            .chain(self.players.iter().flat_map(|p| &p.assets))
            .filter(|c| c.owner == seat)
            .map(|c| c.id.clone())
            .collect::<Vec<_>>();
        for id in leaving {
            self.host_leaves(&id);
        }
        let zones: [fn(&mut Player) -> &mut Vec<Card>; 4] =
            [|p| &mut p.hand, |p| &mut p.deck, |p| &mut p.assets, |p| &mut p.graveyard];
        for zone in zones {
            for mut card in std::mem::take(zone(&mut self.players[seat])) {
                let owner = card.owner;
                if !self.players[owner].eliminated {
                    card.controller = owner;
                    zone(&mut self.players[owner]).push(card);
                }
            }
            for player in &mut self.players {
                zone(player).retain(|c| c.owner != seat);
            }
        }
        let mut grave = Vec::new();
        for zone in &mut self.bq095_headquarters {
            if zone.seat == seat {
                grave.append(&mut zone.cards);
            } else {
                zone.cards.retain(|c| c.owner != seat);
            }
        }
        for mut card in grave {
            if !self.players[card.owner].eliminated {
                card.controller = card.owner;
                self.bq095_commit_destination(card);
            }
        }
        self.attachments.retain(|a| a.card.owner != seat);
        self.sealed_cards.retain(|s| s.card.owner != seat);
        for region in &mut self.regions {
            region.cards.retain(|c| c.owner != seat);
        }
        for c in self.regions.iter_mut().flat_map(|r| &mut r.cards)
            .chain(self.attachments.iter_mut().map(|a| &mut a.card))
            .chain(self.sealed_cards.iter_mut().map(|s| &mut s.card)) {
            if c.controller == seat { c.controller = c.owner; }
        }
        self.stack.retain_mut(|item| match &mut item.card {
            Some(card) if card.owner == seat => false,
            Some(card) if item.controller == seat => {
                item.controller = card.owner;
                card.controller = card.owner;
                if let Some(frame) = &mut item.frame {
                    frame.actor = card.owner;
                    frame.source.card.controller = card.owner;
                }
                true
            }
            _ => item.controller != seat,
        });
        self.entry_order_groups.retain(|g|g.actor!=seat);
        self.attachment_declines.retain(|d|d.event.host.card.controller!=seat);
        for queue in std::iter::once(&mut self.effects).chain(self.extra_battles.iter_mut().map(|b| &mut b.later)) {
            queue.retain_mut(|e| {
                let reward = if let Effect::BattleDamage { offers, reward, .. } = e {
                    offers.retain(|d| d.actor != seat);
                    reward.as_mut()
                } else { e };
                match reward {
                    Effect::Recipient { seats, .. } => {
                        seats.retain(|s| *s != seat);
                        !seats.is_empty()
                    }
                    Effect::Draw { seat: s, .. } | Effect::FinishDraw { seat: s, .. }
                    | Effect::Mulligan { seat: s }
                    | Effect::Discard { seat: s, .. }
                    | Effect::Forecast { seat: s, .. }
                    | Effect::Damage { seat: s, .. }
                    | Effect::Unique { seat: s } => *s != seat,
                    Effect::Declare { declaration } => declaration.actor != seat,
                    Effect::Frame { frame } => frame.actor != seat,
                    Effect::DeathCaller { caller } => caller.frame.actor != seat,
                    Effect::BQ044CoreResume { frame, .. } | Effect::BQ044CoreOpponent { frame, .. }
                    | Effect::MSWM03AfterDraw { frame } => frame.actor != seat,
                    Effect::Bury { card } | Effect::FinishPlayedSpell { card } => card.owner != seat,
                    _ => true,
                }
            });
        }
        self.note(format!("{} 牌库耗尽，退出游戏", self.players[seat].name));
        self.settle_controls();
        let team = self.team(seat);
        if self.living(team).is_empty() {
            self.finish(1 - team);
        }
    }
    pub(crate) fn living(&self, team: usize) -> Vec<usize> {
        self.players
            .iter()
            .filter(|p| !p.eliminated && self.team(p.seat) == team)
            .map(|p| p.seat)
            .collect()
    }
    pub(crate) fn finish(&mut self, team: usize) {
        self.wm026_pending.clear();
        self.bq088_continuations.clear();
        self.cq10_continuations.clear();
        self.status = "finished".into();
        self.winner_team = Some(team);
        self.pending = None;
        self.mystic_contest = None;
        self.death_replacements.clear();
        self.effects.clear();
        self.entry_order_groups.clear();
        self.attachment_declines.clear();
        self.inspection_receipts.clear();
        self.stack.retain(|item| item.card.is_some());
        self.note(format!("团队 {} 获胜", team + 1));
        self.win_contexts.clear();
    }
    pub(crate) fn check_win(&mut self) {
        if let Some(seat)=(0..self.players.len()).find(|s|self.msjz03_active(*s)&&self.players[*s].destruction_markers>=3){self.finish(self.team(seat));return;}
        let scores = self.team_scores();
        let thresholds = self.team_win_scores.unwrap_or([self.win_score(); 2]);
        match (scores[0] >= thresholds[0], scores[1] >= thresholds[1]) {
            (true, false) => self.finish(0),
            (false, true) => self.finish(1),
            (true, true) if scores[0] != scores[1] => self.finish(usize::from(scores[1] > scores[0])),
            _ => {}
        }
    }
    pub(crate) fn pass(&mut self, seat: usize) -> RuleResult<()> {
        if self.passed.contains(&seat) {
            return Err("本轮已让过，等待队友".into());
        }
        let team = self.team(seat);
        self.passed.insert(seat);
        if self.living(team).iter().all(|s| self.passed.contains(s)) {
            self.team_passed[team] = true;
            self.priority_team = 1 - team;
            if self.team_passed == [true; 2] {
                self.reset_passes();
                if self.stack.last().is_some_and(|s| self.extra_battles.last().is_none_or(|b| !b.lower_stack.contains(&s.id))) {
                    let item = self.stack.pop().unwrap();
                    self.resolve_stack(item)?;
                    self.priority_team = self.priority_default();
                } else {
                    self.close_window()?;
                }
            }
        }
        Ok(())
    }
    pub(crate) fn resolve_stack(&mut self, item: StackItem) -> RuleResult<()> {
        self.resolve_stack_with_core_region(item,None)
    }
    pub(crate) fn resolve_stack_with_core_region(&mut self, mut item: StackItem, core_region:Option<usize>) -> RuleResult<()> {

        self.step_resources.retain(|credit| credit.response_to.as_ref() != Some(&item.id));
        if item.reveal && self.hidden_reveal_barred {
            let frame = item.frame.unwrap();
            let region = self.original_region(&frame.source);
            let mut c = frame.source.card;
            if let Some(region) = region {
                c.exhausted = true;
                self.regions[region].cards.push(c);
            } else {
                self.effects.push_front(Effect::Bury { card: c });
            }
            return Ok(());
        }
        if item.reveal && item.frame.as_ref().unwrap().ability_key == "freeReveal" {
            let c = item.card.unwrap();
            if let Some(r) = self.original_region(&item.frame.unwrap().source) {
                self.finish_free_reveal(item.controller, r, c, item.label);
            } else {
                self.effects.push_front(Effect::Bury { card: c });
            }
            return Ok(());
        }
        if item.card.as_ref().is_some_and(|c| c.definition == crate::xq35::ID) {
            return Err("白骨仆人不能正面打出或付费现身".into());
        }
        if core_region.is_none() && self.core_entry_needs_region(&item) {
            return self.begin_core_entry_region(item);
        }
        self.note(format!("结算：{}", item.label));
        let mut frame = item.frame.take().ok_or("v2堆叠对象缺少已支付的通用frame")?;
        if let Some(c) = item.card.take() {
            let chaos = c.is_character() && self.enters_with_chaos(&c);
            let destination = if chaos { self.chaos_region() } else { core_region.or(item.deploy_region) };
            if chaos && destination.is_none() { self.effects.push_front(Effect::Bury { card: c }); return Ok(()); }
            if let Some(region) = destination {
                if !self.region_live(region)
                    || (!chaos && !item.reveal && self.jc064_blocks_character(&c, region))
                    || (crate::next20_blue_gray::CARDS.contains(&c.definition.as_str())
                        && self.original_region(&frame.source) != Some(region))
                    || (rules::definition(&c.definition).attachment.as_ref().is_some_and(|a| a.host.zone == rules::Zone::Region)
                        && self.original_region(&frame.source) != Some(region))
                    || (c.definition == "JC052" && self.original_region(&frame.source).is_none())
                    || (c.definition == "JC095" && !self.jc095_original_region_live(&frame.source)) {
                    self.effects.push_front(Effect::Bury { card: c });
                    return Ok(());
                }
                let mut c = self.fresh(c);
                c.face_down = false;
                let id = c.id.clone();
                let definition = c.definition.clone();
                self.regions[region].cards.push(c);
                let extra=if definition=="BQ029" && !item.reveal { frame.already_paid.iter().find_map(|p|if let PaidCost::BQ029ExtraAssets(ids)=p { Some(crate::batch3_blood::BQ029ExtraPayment{play_instance:frame.source.card.id.clone(),play_frame:frame.frame_id.clone(),assets:ids.clone(),credits:frame.resource_payments.iter().filter(|p|p.paid_index==1).flat_map(|p|p.credits.clone()).collect()}) } else { None }) } else { None };
                let carmen = if definition == "CQ24" && !item.reveal { frame.already_paid.iter().find_map(|p| if let PaidCost::CQ24ExtraAssets(ids) = p {
                    Some(crate::import20_carmen::ExtraPayment { play_instance: frame.source.card.id.clone(), play_frame: frame.frame_id.clone(), assets: ids.clone(), credits: frame.resource_payments.iter().filter(|p|p.paid_index==1).flat_map(|p|p.credits.clone()).collect() }) } else { None }) } else { None };
                self.enter_triggers_with_extra(item.controller, &definition, &id, item.reveal,extra,carmen,true);
            } else if crate::plan_exec::hand_ability(&c.definition, &frame.ability_key) {
                if !self.accept_frame_guard(&mut frame) {
                    self.effects.push_front(Effect::Bury { card: c });
                    return Ok(());
                }
            } else if crate::catalog::has_kind(card(&c.definition), "task") {
                self.place_task_region(c, item.controller);
            } else if card(&c.definition).kind == "attachment" && rules::definition(&c.definition).attachment.is_some() {
                if self.accept_frame_guard(&mut frame) {
                    let target = frame.targets.first().ok_or("附属缺少宿主目标")?;
                    let host_id = target.region_instance.as_ref().unwrap_or(&target.id);
                    let mut c = self.fresh(c);
                    c.face_down = crate::batch4_plans::secret(&c);
                    c.controller = item.controller;
                    self.attach_card(c, host_id);
                } else {
                    self.effects.push_front(Effect::Bury { card: c });
                }
            } else if !c.spell_copy {
                if frame.steps.iter().any(|s| matches!(&s.op, rules::Op::Plan(p) if matches!(p.op(),
                    crate::effect_plan::PlanOp::Seal { from: crate::effect_plan::SealFrom::Resolving, .. }))) {
                    frame.source.card.id.clone_from(&c.id);
                }
                match frame.steps.first_mut().map(|s| &mut s.op) {
                    Some(rules::Op::ShuffleGraveyard { source }) => *source = Some(c),
                    _ => self.effects.push_front(Effect::Bury { card: c }),
                }
            }
        }
        self.effects.push_front(Effect::Frame {
            frame: Box::new(frame),
        });
        Ok(())
    }
    pub(crate) fn place_task_region(&mut self, card: Card, actor: usize) {
        let mut card = self.fresh(card);
        card.controller = actor;
        self.regions.push(Region { card, vacant: false, destroyed: false, influence: [0; 2], cards: vec![], skip: false });
        self.region_entry_event(self.regions.len() - 1);
    }
    fn region_entry_event(&mut self, region: usize) {
        let c = &self.regions[region].card;
        if crate::plan_exec::event_plan(&c.definition, crate::effect_plan::Activation::Enter).is_some() {
            let actor = if crate::catalog::has_kind(card(&c.definition), "task") { c.controller } else { self.living(self.first_team)[0] };
            self.emit_event(actor, self.source_snapshot(c, Some(region)), Event::Enter);
        }
    }

    pub(crate) fn enter_triggers(&mut self, seat: usize, definition: &str, id: &str, reveal: bool) { self.enter_triggers_with_extra(seat,definition,id,reveal,None,None,false); }
    pub(crate) fn enter_triggers_with_extra(&mut self,seat:usize,definition:&str,id:&str,reveal:bool,extra:Option<crate::batch3_blood::BQ029ExtraPayment>,carmen:Option<crate::import20_carmen::ExtraPayment>,final_region:bool) {
        let previous=self.effects.len();
        if !final_region && !self.route_chaos_entry(id) { return; }
        let time = if definition == "XG14" { 1 } else { rules::definition(definition).traits.entry_time }
            + self.in_play(id).map_or(0, |(_, c)| self.entry_marker_grant(c, crate::batch4_markers::MarkerKind::Time));
        if time > 0 && self.in_play(id).is_some_and(|(_, c)| !c.face_down) {
            self.place_board_markers(id, crate::batch4_markers::MarkerKind::Time, time);
        }
        if card(definition).kind == "character" && rules::definition(definition).attachment.as_ref().is_some_and(|a| a.host.zone == rules::Zone::Region) {
            let (region, card) = self.remove_board(id).unwrap();
            self.attachments.push(Attachment { card, host_id: self.regions[region].card.id.clone() });
            self.observe_attachment_committed(id);
        }
        self.batch3_entry_keywords(definition, id);
        let shield = rules::definition(definition).traits.shield
            + self.in_play(id).map_or(0, |(_, c)| self.entry_marker_grant(c, crate::batch4_markers::MarkerKind::Shield));
        if shield > 0 {
            let c = self.board_mut(id).unwrap();
            let before = c.shield;
            c.shield += shield;
            self.record_board_marker_write(id, crate::batch4_markers::MarkerKind::Shield, before);
        }
        // Intermezzo slow is an entry requirement, not an optional trigger or
        // an exhaust cost. Apply it before freezing the entry declaration.
        if self.board(id).is_some_and(|(_, c)| self.enters_slow(c)) {
            if let Some(c) = self.board_mut(id).filter(|c| !c.face_down) {
                c.exhausted = true;
            }
        }
        if let Some((r, c)) = self.in_play(id) {
            let source = self.source_snapshot(c, r);
            self.emit_event(seat, source.clone(), Event::Enter);
            self.emit_event(seat, source.clone(), Event::EnterRegion);
            if reveal {
                self.emit_event(seat, source, Event::Reveal);
            }
        }
        self.xq26_observe_entry(id);
        self.bq037_observe_entry(id);
        self.bq029_observe_entry(id,extra);
        self.wm060_observe_entry(id);
        self.xg17_observe_entry(id);
        self.xg13_observe_entry(id);
        self.cq24_observe_entry(id,carmen);
        self.batch3_register_entry_order(id,previous);
        if card(definition).unique || crate::jc052::printed_leader(definition) {
            self.effects.push_front(Effect::Unique { seat });
        }
    }
    pub(crate) fn close_window(&mut self) -> RuleResult<()> {
        match self.window.clone().ok_or("缺少步骤")? {
            Window::Prepare => {
                for seat in 0..self.players.len() {
                    self.effects.push_back(Effect::Draw { seat, count: 1 });
                }
                self.begin_window(Window::Draw);
            }
            Window::Draw => self.begin_window(Window::Action(self.first_team)),
            Window::Action(team) if team == self.first_team => {
                self.begin_window(Window::Action(1 - self.first_team))
            }
            Window::Action(_) => {
                self.begin_window(Window::Mobility);
                self.note("全场 · 机动对抗开始".into());
                // Capture every grant before processing the first declaration.
                let mut sources = Vec::new();
                for (r, region) in self.regions.iter().enumerate() {
                    for c in &region.cards {
                        if !region.vacant && !c.face_down && c.controller != crate::encounter::INDEPENDENT {
                            sources.push((c.controller, self.mobility_source(c, r)));
                        }
                    }
                }
                sources.sort_by_key(|(seat, _)| (self.team(*seat) != self.first_team, *seat));
                for (seat, source) in sources {
                    self.emit_event(seat, source, Event::ConfrontationStart);
                }
            }
            Window::Mobility => {
                let offered = self.turn_ability_usage.iter().any(|u| u.turn == self.turn && u.ability_key == "mobility");
                self.note(if offered { "全场 · 机动结束" } else { "全场 · 机动：无人参与，跳过" }.into());
                self.begin_next_region(0);
            }
            Window::Before(region, 1) if self.extra_battles.last().is_some_and(|b| b.region == region
                && (!self.region_live(region) || self.regions[region].card.id != b.region_instance)) => self.finish_extra_battle(),
            Window::After(region, _) if self.extra_battles.last().is_some_and(|b| b.region == region) => self.finish_extra_battle(),
            Window::Before(region, contest) => {
                if !self.region_live(region) {
                    self.begin_next_region(region + 1);
                    return Ok(());
                }
                if self.skips_contest(region, contest) {
                    self.note(format!("{}：因牌效跳过", self.contest_label(region, contest)));
                    if contest == 1 && self.extra_battles.last().is_some_and(|b| b.region == region) {
                        self.finish_extra_battle();
                    } else {
                        self.begin_region_contest(region, contest + 1);
                    }
                    return Ok(());
                }
                self.begin_window(Window::After(region, contest));
                if self.regions[region].skip {
                    self.note(format!("{}：因牌效跳过", self.contest_label(region, contest)));
                } else {
                    let counts = self.contest_counts(region, contest);
                    self.resolve_contest(region, contest, counts, false);
                    if contest == 2 { self.complete_influence_contest(region); }
                }
            }
            Window::After(region, contest) => {
                if self.region_live(region) && contest < 2 {
                    self.begin_region_contest(region, contest + 1);
                } else if contest == 2 && self.continue_influence_contests(region) {
                    // The helper opens another real before-window, or retains
                    // the after-window while the final renown event resolves.
                } else {
                    self.begin_next_region(region + 1);
                }
            }
            Window::Win(region, seat) => {
                let context = self.win_contexts.pop().ok_or("赢区缺少恢复上下文")?;
                if context.region != region || context.seat != seat
                    || !self.region_live(region)
                    || self.regions[region].card.id != context.region_instance {
                    return Err("赢区恢复上下文已失效".into());
                }
                if crate::catalog::has_kind(card(&self.regions[region].card.definition), "task") {
                    self.emit_plan_step(crate::effect_plan::Activation::TaskWon, Event::TaskWon, None, |s| s == seat);
                }
                self.observe_bq058_win(seat, region);
                self.effects
                    .push_back(Effect::PrepareRegionReturn { region });
                for owner in 0..self.players.len() {
                    self.effects.push_back(Effect::Bottom {
                        seat: owner,
                        region,
                    });
                }
                self.effects
                    .push_back(Effect::CommitRegionReturn { region });
                self.effects.push_back(Effect::Score { seat, region });
                self.begin_window(context.resume_window);
            }
            Window::End => {
                let recruited: Vec<_> = self.regions.iter_mut().flat_map(|r| &mut r.cards)
                    .chain(self.attachments.iter_mut().map(|a| &mut a.card))
                    .filter_map(|c| (std::mem::take(&mut c.hide_at_end) && !c.face_down && c.is_character()).then(|| c.id.clone()))
                    .collect();
                for id in recruited { self.hide_in_place(&id); }
                for (actor, region) in std::mem::take(&mut self.return_regions) {
                    for (_, dead) in self.region_deaths.iter().flatten().filter(|(seat, d)| *seat == actor && d.region.as_ref() == Some(&region)) {
                        self.effects.push_back(Effect::ReturnCharacter { dead: dead.clone(), exhausted: false });
                    }
                }
                self.effects.push_back(Effect::Cleanup);
            }
        }
        Ok(())
    }
    pub(crate) fn start_extra_battle(&mut self, source: SourceSnapshot, region: usize) {
        if self.skips_contest(region, 1) { return; }
        self.extra_battles.push(ExtraBattle {
            source, region, region_instance: self.regions[region].card.id.clone(), resume: self.window.clone().unwrap(),
            participants: vec![], lower_stack: self.stack.iter().map(|s| s.id.clone()).collect(),
            later: std::mem::take(&mut self.effects),
        });
        self.open_region_contest(region, 1);
    }

    fn finish_extra_battle(&mut self) {
        let battle = self.extra_battles.pop().unwrap();
        self.window = Some(battle.resume);
        self.priority_team = self.priority_default();
        self.reset_passes();
        let actor = battle.source.card.controller;
        let plan = crate::plan_exec::event_plan(&battle.source.card.definition, crate::effect_plan::Activation::AfterBattle).unwrap();
        if !self.players[actor].eliminated && !battle.participants.is_empty()
            && plan.condition.as_ref().is_none_or(|c| self.plan_condition(c, actor, &battle.source, None)) {
            let mut ability = rules::definition(&battle.source.card.definition).abilities.iter().find(|a| a.key == plan.key).unwrap().clone();
            ability.targets[0].predicate = Some(rules::TargetPredicate::BattleParticipants(battle.participants));
            self.effects.push_back(Effect::Declare { declaration: Declaration { actor, source: battle.source, ability } });
        }
        self.effects.extend(battle.later);
    }

    fn begin_region_contest(&mut self, region: usize, mut contest: usize) {
        while self.skips_contest(region, contest) {
            self.note(format!("{}：因牌效跳过", self.contest_label(region, contest)));
            contest += 1;
        }
        self.open_region_contest(region, contest);
    }
    fn contest_label(&self, region: usize, contest: usize) -> String {
        format!("{} · {}", self.regions[region].card.name(), ["调查", "战斗", "势力"][contest])
    }
    fn note_empty_contest(&mut self, region: usize, contest: usize) {
        self.note(format!("{}：无人参与，跳过", self.contest_label(region, contest)));
    }
    pub(crate) fn open_region_contest(&mut self, region: usize, contest: usize) {
        self.begin_window(Window::Before(region, contest));
        if !self.region_characters(region).any(|c| self.controller_team(c.controller).is_some())
            && self.contest_counts(region, contest) == [0, 0]
            && !self.any_contest_response()
        {
            self.begin_window(Window::After(region, contest));
            self.note_empty_contest(region, contest);
            if contest == 2 && !self.regions[region].skip { self.complete_influence_contest(region); }
            // Finish this contest's effects before advancing to the next window.
            self.effects.push_back(Effect::AdvanceEmptyContest);
            return;
        }
        self.note(format!("{}对抗开始", self.contest_label(region, contest)));
        if contest == 1 { self.before_combat_terror(region); }
    }
    fn any_contest_response(&self) -> bool {
        let mut probe = self.clone();
        self.players.iter().any(|p| {
            // Each seat's legal actions are visible only with its team's priority.
            probe.priority_team = self.team(p.seat);
            probe.legal_actions_matching(p.seat, Action::is_response).next().is_some()
        })
    }
    fn begin_next_region(&mut self, start: usize) {
        if let Some(region) = (start..self.regions.len()).find(|&r| self.region_live(r)) {
            self.begin_region_contest(region, 0);
        } else {
            self.begin_window(Window::End);
        }
    }
    pub(crate) fn region_team_totals(&self, region: usize, value: impl Fn(&Card) -> u32) -> [u32; 2] {
        let mut counts = [0; 2];
        for c in self.regions[region].cards.iter().chain(self.region_attachment_cards(region)) {
            if let Some(team) = self.controller_team(c.controller) {
                counts[team] += value(c);
            }
        }
        counts
    }
    fn contest_cards(&self, region: usize, contest: usize) -> impl Iterator<Item = (usize, &Card)> {
        let local = self.regions[region].cards.iter().chain(self.region_attachment_cards(region)).map(move |c| (region, c));
        let remote = self.regions.iter().enumerate().filter(move |(r, d)| contest == 2 && *r != region && !d.vacant)
            .flat_map(|(r, d)| d.cards.iter().map(move |c| (r, c)))
            .filter(move |(_, c)| !c.face_down && crate::plan_continuous::grants(c).iter().any(|g| matches!(g,
                crate::effect_plan::Grant::InfluenceWithCharacter { name } if !self.text_blanked(c)
                    && self.region_characters(region).any(|p| !p.face_down && p.controller == c.controller && p.name() == name))));
        local.chain(remote)
    }
    pub(crate) fn contest_counts(&self, region: usize, contest: usize) -> [u32; 2] {
        if !self.region_live(region) { return [0, 0]; }
        let mut totals = [0; 2];
        for (r, c) in self.contest_cards(region, contest) {
            if let Some(team) = self.controller_team(c.controller) { totals[team] += self.contest_icons(c, r).at(contest); }
        }
        totals
    }
    pub(crate) fn contributors(&self, team: usize, region: usize, contest: usize) -> Vec<usize> {
        self.living(team)
            .into_iter()
            .filter(|s| {
                self.contest_cards(region, contest).any(|(r, c)| c.controller == *s && self.icons(c, r).at(contest) > 0)
            })
            .collect()
    }
    fn resolve_contest(
        &mut self,
        region: usize,
        contest: usize,
        counts: [u32; 2],
        privilege: bool,
    ) {
        if counts == [0, 0] {
            self.note_empty_contest(region, contest);
            return;
        }
        let step = self.contest_label(region, contest);
        let [first, second] = counts;
        let comparison = format!("{step}：团队1 {first} 对 团队2 {second}");
        let high = usize::from(second > first);
        let (team, amount, outcome) = if privilege {
            (self.first_team, 1, "凭先手特权获胜")
        } else if first == second {
            self.note(format!("{comparison}，平局"));
            return;
        } else if contest == 0 && self.region_turn_rule(region, crate::effect_plan::RegionContestRule::ReverseInvestigation) {
            (1 - high, counts[1 - high], "依逆转规则获胜")
        } else {
            (high, first.abs_diff(second), "胜")
        };
        let result = format!("{comparison}，团队{} {outcome}", team + 1);
        let mut seats = self.contributors(team, region, contest);
        if contest == 2 && seats.is_empty() {
            seats = self.living(team);
        }
        if seats.is_empty() {
            self.note(format!("{result}（无人可领取奖励）"));
            return;
        }
        if contest == 1 {
            // Freeze the participating host/controller and real region before
            // damage or departure. Exactly one optional 威名 declaration,
            // even when printed JC018 or several curses/hosts contributed.
            let glory = self.jc089_combat_glory(team, region);
            let host_wins = self.attachments.iter().filter(|a| !a.card.face_down && seats.contains(&a.card.controller)
                && crate::plan_exec::event_plan(&a.card.definition, crate::effect_plan::Activation::HostCombatWin).is_some()
                && self.board(&a.host_id).is_some_and(|(r, host)| r == region && self.icons(host, r).combat > 0))
                .map(|a| self.source_snapshot(&a.card, Some(region))).collect::<Vec<_>>();
            let combat_wins = self.region_characters(region).filter(|c| !c.face_down && seats.contains(&c.controller)
                && self.text_rules(c).abilities.iter().any(|a| a.event == Some(Event::CombatWin))
                && self.icons(c, region).combat > 0).map(|c| self.source_snapshot(c, Some(region))).collect::<Vec<_>>();
            let path_triggers = self.jc034_combat_observers(team, region);
            let eye_triggers = self.import20_eye_battle_observers(team, region);
            let kills = self.region_characters(region)
                .filter(|c| {
                    self.team(c.controller) == team
                        && !c.face_down
                        && !c.exhausted
                        && self.icons(c, region).combat > 0
                        && self.effective_kill(c) > 0
                })
                .map(|c| self.effective_kill(c))
                .sum::<u32>();
            let total = amount + kills;
            self.note(format!("{result}（待分配战斗伤害 {total} 点）"));
            let offers: std::collections::VecDeque<_> = self.region_characters(region)
                .filter(|c| !c.face_down && seats.contains(&c.controller))
                .filter_map(|c| {
                    let ability = self.text_rules(c).abilities.iter().find(|a| a.event == Some(Event::BeforeBattleDamage))?;
                    (self.icons(c, region).combat > 0).then(|| Declaration { actor: c.controller, source: self.source_snapshot(c, Some(region)), ability: ability.clone() })
                }).collect();
            let reward = if seats.len() > 1 {
                Effect::Recipient {
                    team,
                    region,
                    contest,
                    amount: total,
                    seats,
                    wound_sources: self.combat_wound_sources(region, team, None),
                }
            } else {
                Effect::Damage {
                    seat: seats[0],
                    region,
                    amount: total,
                    wound_sources: self.combat_wound_sources(region, team, Some(seats[0])),
                }
            };
            if offers.is_empty() { self.effects.push_back(reward); } else {
                let id = self.id();
                let lower_stack = self.stack.iter().map(|s| s.id.clone()).collect();
                self.effects.push_back(Effect::BattleDamage { id, offers, reward: Box::new(reward), lower_stack });
            }
            let eye_event = eye_triggers.first().and_then(|d| match d.ability.ops.as_slice() {
                [crate::rules::Op::BQ039BattleDiscard { observation: Some(o) }] => Some(o.event_id.clone()),
                _ => None,
            });
            // Keep damage ahead of the win triggers. Only their simultaneous
            // declaration tail participates in the existing controller order.
            let trigger_start = self.effects.len();
            let order_event = eye_event.or_else(|| host_wins.first().or(combat_wins.first()).map(|s| s.card.id.clone()));
            for source in combat_wins { self.emit_event(source.card.controller, source, Event::CombatWin); }
            for source in host_wins { self.emit_event(source.card.controller, source, Event::HostCombatWin); }
            self.effects.extend(path_triggers.into_iter().map(|declaration| Effect::Declare { declaration }));
            self.effects.extend(eye_triggers.into_iter().map(|declaration| Effect::Declare { declaration }));
            if let Some(declaration) = glory {
                self.effects.push_back(Effect::Declare { declaration });
            }
            if let Some(event) = order_event {
                self.batch3_register_entry_order(&event, trigger_start);
            }
        } else if contest == 0 {
            self.note(format!("{result}（预测至多 {amount} 张，抽 1 张）"));
            let cunning: Vec<_> = self.region_characters(region)
                .filter(|c| !c.exhausted && seats.contains(&c.controller)
                    && self.contest_icons(c, region).investigation > 0
                    && self.gained_keyword(c, crate::effect_plan::GrantedKeyword::Cunning))
                .map(|c| c.controller).collect();
            for seat in cunning { self.place_influence(seat, region, 1); }
            let scholars = self.region_characters(region)
                .filter(|c| !c.face_down && if self.team(c.controller) == team {
                    !c.exhausted && crate::plan_exec::event_plan(&c.definition, crate::effect_plan::Activation::InvestigationWin).is_some()
                        && self.icons(c, region).investigation > 0
                } else {
                    crate::plan_exec::event_plan(&c.definition, crate::effect_plan::Activation::EnemyInvestigationWin).is_some()
                })
                .map(|c| self.source_snapshot(c, Some(region)))
                .chain(self.attachments.iter().filter(|a| !a.card.face_down && seats.contains(&a.card.controller)
                    && self.society_host_seat(&a.host_id) == Some(a.card.controller)
                    && crate::plan_exec::event_plan(&a.card.definition, crate::effect_plan::Activation::OwnInvestigationWin).is_some())
                    .map(|a| self.source_snapshot(&a.card, None))).collect::<Vec<_>>();
            for source in scholars { self.emit_event(source.card.controller, source, Event::InvestigationWin); }
            for &seat in &seats {
                self.effects.extend(self.players[seat].investigation_rewards.drain(..).map(|declaration| Effect::Declare { declaration }));
            }
            if seats.len() > 1 {
                self.effects.push_back(Effect::Recipient {
                    team,
                    region,
                    contest,
                    amount,
                    seats,
                    wound_sources: vec![],
                });
            } else {
                self.effects.push_back(Effect::Forecast {
                    seat: seats[0],
                    amount: amount as usize,
                    draw: true,
                });
            }
        } else {
            self.note(format!("{result}（放置 {amount} 个势力标志）"));
            let draws: Vec<_> = self.attachments.iter().filter(|a| {
                !a.card.face_down && seats.contains(&a.card.controller) && !self.text_blanked(&a.card)
                    && crate::plan_continuous::grants(&a.card).iter().any(|g| matches!(g, crate::effect_plan::Grant::HostInfluenceWinDraw {}))
                    && self.board(&a.host_id).is_some_and(|(r, host)| r == region && host.face_down
                        && host.controller == a.card.controller && self.contest_icons(host, r).influence > 0)
            }).map(|a| a.card.controller).collect();
            self.place_influence(seats[0], region, amount);
            for seat in draws { self.effects.push_back(Effect::Draw { seat, count: 1 }); }
        }
    }
    pub(crate) fn privilege(&mut self, seat: usize) -> RuleResult<()> {
        let Some(Window::Before(region, contest)) = self.window else {
            return Err("仅可在对抗前发动先手特权".into());
        };
        if !self.region_live(region) { return Err("空位不能发动先手特权".into()); }
        let counts = self.contest_counts(region, contest);
        if self.stack.last().is_some_and(|s| self.extra_battles.last().is_none_or(|b| !b.lower_stack.contains(&s.id)))
            || self.skips_contest(region, contest)
            || self.privilege_used
            || self.team(seat) != self.first_team
            || counts[0] != counts[1]
            || self.regions[region].skip
            || !self.contributors(self.first_team, region, contest).contains(&seat)
        {
            return Err("先手特权条件不足".into());
        }
        self.pay(seat, 1)?;
        self.privilege_used = true;
        self.begin_window(Window::After(region, contest));
        self.resolve_contest(region, contest, counts, true);
        if contest == 2 { self.complete_influence_contest(region); }
        Ok(())
    }
    pub(crate) fn choice(
        &mut self,
        seat: usize,
        kind: &str,
        title: String,
        options: Vec<ChoiceOption>,
        min: usize,
        max: usize,
        amount: Option<u32>,
        resolution: ChoiceResolution,
    ) {
        let id = self.id();
        self.pending = Some(Pending {
            seat,
            resolution,
            choice: Choice {
                id,
                kind: kind.into(),
                title,
                description: if kind == "damage" {
                    "分配全部伤害；护卫角色须优先承受其护卫数值。".into()
                } else if kind == "investigation" || kind == "order" {
                    "将所有选项按所选顺序分到牌库顶和底。".into()
                } else {
                    "选择符合数量限制的选项，然后确认。".into()
                },
                player_id: player_id(seat),
                options,
                preview_cards: vec![],
                min: Some(min),
                max: Some(max),
                amount,
                allow_decline: Some(min == 0 && kind != "damage" && kind != "actionDeclaration"),
            },
        });
    }
    pub(crate) fn option(
        &self,
        c: &Card,
        viewer: usize,
        region: Option<usize>,
        kind: Option<&str>,
    ) -> ChoiceOption {
        let projected = self.card_view(c, viewer, region, kind);
        ChoiceOption {
            id: c.id.clone(),
            label: projected.name.clone(),
            card: Some(projected),
        }
    }
    pub(crate) fn drive(&mut self) -> RuleResult<()> {
        let mut processed = 0;
        self.observe_society_conditions();
        self.mscq02_continuous();
        while self.pending.is_none() && self.status == "playing" {
            // Mobility has a specific first-team-before-rear-team order. Do not
            // declare the next move until the current responsive stack resolves.
            if !self.stack.is_empty()
                && matches!(self.effects.front(),Some(Effect::Declare{declaration}) if declaration.ability.event==Some(Event::ConfrontationStart))
            {
                break;
            }
            // BQ058 replaces return with a responsive move. Freeze no return
            // batch until that trigger (and responses above it) has resolved.
            if matches!(self.effects.front(), Some(Effect::PrepareRegionReturn { .. }))
                && self.stack.iter().any(|i| i.frame.as_ref().is_some_and(|f| f.ability_key == crate::bq058::KEY))
            { break; }
            if matches!(self.effects.front(), Some(Effect::DeathFinish { death_instance }) if self.death_boundary_waits(death_instance)) { break; }
            if matches!(self.effects.front(), Some(Effect::MysticContinue { .. } | Effect::MysticFinish { .. })) && self.mystic_responses_pending() { break; }
            if self.effects.front().is_some_and(|e| match e {
                Effect::BattleDamage { lower_stack, .. } | Effect::ResumeHidden { lower_stack, .. } | Effect::NextPlayerStep { lower_stack, .. } => self.stack.iter().any(|s| !lower_stack.contains(&s.id)),
                Effect::ReleaseHostSeals { host } => self.stack.iter().filter_map(|i| i.frame.as_ref()).any(|f|
                    f.source.card.id == *host || f.source.observed_instance.as_ref() == Some(host)),
                Effect::FinishDraw { attempt, .. } | Effect::FinishReady { attempt, .. } => self.stack.iter().filter_map(|i| i.frame.as_ref())
                    .any(|f| f.source.observed_instance.as_ref() == Some(attempt)),
                Effect::FinishPlayedSpell { card } => self.stack.iter().filter_map(|i| i.frame.as_ref())
                    .any(|f| f.source.observed_instance.as_ref() == Some(&card.id)),
                Effect::FinishRumor { instance, .. } => self.stack.iter().filter_map(|i| i.frame.as_ref())
                    .any(|f| f.source.observed_instance.as_ref() == Some(instance)),
                _ => false,
            }) { break; }
            let Some(effect) = self.effects.pop_front() else {
                break;
            };
            processed += 1;
            if processed > 1000 {
                return Err("效果步骤超过有界上限".into());
            }
            self.mystic_effect_scope(|g| g.effect(effect))?;
            self.observe_society_conditions();
            self.mscq02_continuous();
        }
        Ok(())
    }
    pub(crate) fn effect(&mut self, e: Effect) -> RuleResult<()> {
        match e {
            Effect::ResumeHidden { action, pending, .. } => {
                self.resume_hidden(*action)?;
                if let Some(pending) = pending { self.pending = Some(*pending); }
            }
            Effect::BQ044CoreResume{frame,state}=>self.bq044_core_after(*frame,state)?,
            Effect::Reincarnate { owner, instance, sealed } => {
                let c = if sealed {
                    self.sealed_cards.iter().position(|s| s.card.id == instance).map(|i| self.sealed_cards.remove(i).card)
                } else {
                    self.players[owner].graveyard.iter().position(|c| c.id == instance).map(|i| self.take_grave_observed(owner, i))
                };
                if let Some(c) = c {
                    let c = self.reset_zone_card(c);
                    self.players[owner].deck.push(c);
                    self.shuffle_player(owner);
                    self.note("转生：洗入拥有者牌库".into());
                }
            }
            Effect::ReleaseHostSeals { host } => self.return_sealed_cards(&host),
            Effect::FinishRumor { card, transfer, .. } => self.finish_intercepted_rumor(card, transfer)?,
            Effect::CoreReturn{departure}=>self.core_departure_choice(*departure),
            Effect::DeathFinish { death_instance } => self.finish_pregrave_death(&death_instance),
            Effect::DeathCaller { caller } => self.resume_death_caller(*caller)?,
            Effect::MysticQueueFence { .. } => return Err("临时隐秘队列边界不得作为效果执行".into()),
            Effect::GraveSeal { card } => self.offer_grave_seal(card),
            Effect::MysticContinue { .. } => self.mystic_contest_resume()?,
            Effect::MysticFinish { .. } => self.mystic_finish_nested(),
            Effect::AdvanceEmptyContest => self.close_window()?,
            Effect::RegionConfrontationsEnded {
                region,
                region_instance,
            } => self.declare_region_renown(region, &region_instance),
            Effect::Declare { declaration } => self.declare_trigger(declaration)?,
            Effect::RemoveTeamInfluence { region, seat, count } => {
                self.remove_region_influence(region, self.team(seat), count, Some(seat));
            }
            Effect::NextPlayerStep { frame, .. } | Effect::Frame { frame } => self.resolve_frame(*frame)?,
            Effect::Draw { seat, count } => self.draw(seat, count)?,
            Effect::MSWM03Opening{seat}=>self.mswm03_open(seat)?,
            Effect::MSBQ01Opening{seat}=>self.msbq01_open(seat)?,
            Effect::MSJZ04Opening{seat}=>self.msjz04_open(seat)?,
            Effect::Mulligan { seat } => {
                let options = self.players[seat]
                    .hand
                    .iter()
                    .map(|c| self.option(c, seat, None, None))
                    .collect();
                let max = self.players[seat].hand.len();
                self.choice(
                    seat,
                    "mulligan",
                    "一次再调度：暂放任意手牌，抓等量，再洗回原牌".into(),
                    options,
                    0,
                    max,
                    None,
                    ChoiceResolution::Mulligan,
                );
            }
            Effect::Discard {
                seat,
                amount,
                redraw,
                optional,
            } => {
                if !self.players[seat].eliminated && !self.players[seat].hand.is_empty() {
                    let options = self.players[seat]
                        .hand
                        .iter()
                        .map(|c| self.option(c, seat, None, None))
                        .collect();
                    let count = amount.min(self.players[seat].hand.len());
                    self.choice(
                        seat,
                        "discard",
                        if redraw {
                            "弃任意手牌并抓等量".into()
                        } else {
                            format!("弃 {} 张手牌", count)
                        },
                        options,
                        if optional { 0 } else { count },
                        count,
                        None,
                        ChoiceResolution::Discard { redraw },
                    );
                }
            }
            Effect::Forecast { seat, amount, draw } => {
                if self.players[seat].eliminated {
                    return Ok(());
                }
                let options: Vec<_> = self.players[seat]
                    .deck
                    .iter()
                    .take(amount)
                    .map(|c| self.option(c, seat, None, None))
                    .collect();
                if options.is_empty() {
                    if draw {
                        self.draw(seat, 1)?
                    }
                } else {
                    let n = options.len();
                    self.choice(
                        seat,
                        "investigation",
                        format!("预测 {}{}", n, if draw { "，然后抓一张牌" } else { "" }),
                        options,
                        n,
                        n,
                        Some(n as u32),
                        ChoiceResolution::Forecast { draw },
                    );
                }
            }
            Effect::BattleDamage { id, mut offers, reward, lower_stack } => {
                if let Some(mut d) = offers.pop_front() {
                    d.source.observed_instance = Some(id.clone());
                    self.effects.push_front(Effect::BattleDamage { id, offers, reward, lower_stack });
                    self.declare_trigger(d)?;
                } else { self.effects.push_front(*reward); }
            }
            Effect::Damage {
                seat,
                region,
                amount,
                wound_sources,
            } => {
                if !self.region_live(region) { return Ok(()); }
                let options: Vec<_> = self.combat_damage_recipients(region)
                    .filter(|c| !c.face_down && self.is_enemy(seat, c))
                    .map(|c| self.option(c, seat, Some(region), None))
                    .collect();
                if options.is_empty() {
                    self.note(format!("{} · 战斗：没有可分配伤害的目标", self.regions[region].card.name()));
                } else if amount > 0 {
                    let target_count = options.len();
                    self.choice(
                        seat,
                        "damage",
                        if wound_sources.is_empty() { format!("地区 {}：分配 {} 点同时战斗伤害", region + 1, amount) }
                        else { format!("地区 {}：将 {} 点战斗伤害改为等量创伤标志", region + 1, amount) },
                        options,
                        0,
                        target_count,
                        Some(amount),
                        ChoiceResolution::Damage { region, wound_sources },
                    );
                }
            }
            Effect::Recipient {
                team: _,
                region,
                contest,
                amount,
                seats,
                wound_sources,
            } => {
                if !self.region_live(region) { return Ok(()); }
                let chooser = seats[0];
                let options = seats
                    .into_iter()
                    .map(|s| ChoiceOption {
                        id: player_id(s),
                        label: self.players[s].name.clone(),
                        card: None,
                    })
                    .collect();
                self.choice(
                    chooser,
                    "recipient",
                    "选择本次实际参战的奖励执行者".into(),
                    options,
                    1,
                    1,
                    Some(amount),
                    ChoiceResolution::Recipient {
                        region,
                        contest,
                        amount,
                        wound_sources,
                    },
                );
            }
            Effect::Award { seat, region, region_instance } => {
                if self.regions.get(region).is_none_or(|r| r.vacant || r.card.id != region_instance)
                    || self.win_contexts.iter().any(|c| c.region_instance == region_instance) {
                    return Ok(());
                }
                self.note(format!(
                    "{} · 控制：团队{} 取得控制，计分前可进行快速行动",
                    self.regions[region].card.name(), self.team(seat) + 1
                ));
                self.begin_window(Window::Win(region, seat));
                let observers = self.regions[region].cards.iter().chain(self.region_attachment_cards(region)).filter(|c| c.controller == seat && !c.face_down
                    && crate::plan_exec::event_plan(&c.definition, crate::effect_plan::Activation::LocalRegionWon).is_some())
                    .map(|c| self.source_snapshot(c, Some(region))).collect::<Vec<_>>();
                for source in observers { self.emit_event(seat, source, Event::LocalRegionWon); }
            }
            Effect::PrepareRegionReturn { region } => self.prepare_region_return(region)?,
            Effect::CommitRegionReturn { region } => self.commit_region_return(region)?,
            Effect::Bottom { seat, region } => {
                if !self.region_live(region) { return Ok(()); }
                if self
                    .region_return
                    .as_ref()
                    .is_some_and(|batch| batch.region == region)
                {
                    let ids = self.region_return.as_ref().unwrap().bottom[seat].clone();
                    let options = ids
                        .iter()
                        .map(|id| {
                            self.board(id)
                                .map(|(_, c)| self.option(c, seat, Some(region), None))
                                .ok_or("赢区回底对象已失效")
                        })
                        .collect::<Result<Vec<_>, _>>()?;
                    if options.len() <= 1 {
                        self.region_return.as_mut().unwrap().orders[seat] = Some(ids);
                    } else {
                        let n = options.len();
                        self.choice(
                            seat,
                            "region_return",
                            "排列自己的回底牌；所有人确认后一起移区".into(),
                            options,
                            n,
                            n,
                            None,
                            ChoiceResolution::Bottom { region },
                        );
                    }
                    return Ok(());
                }
                let retreat: Vec<_> = self.regions[region]
                    .cards
                    .iter()
                    .filter(|c| c.owner == seat && !c.face_down && self.has_retreat(c))
                    .map(|c| c.id.clone())
                    .collect();
                for id in retreat {
                    self.return_hand(&id);
                }
                let options: Vec<_> = self.regions[region]
                    .cards
                    .iter()
                    .filter(|c| c.owner == seat)
                    .map(|c| self.option(c, seat, Some(region), None))
                    .collect();
                if options.len() == 1 {
                    let id = options[0].id.clone();
                    self.to_bottom(&id);
                } else if !options.is_empty() {
                    let n = options.len();
                    self.choice(
                        seat,
                        "region_return",
                        "按自己的顺序将赢区中的牌放到牌库底".into(),
                        options,
                        n,
                        n,
                        None,
                        ChoiceResolution::Bottom { region },
                    );
                }
            }
            Effect::Score { seat, region } => {
                if !self.region_live(region) { return Ok(()); }
                let team = self.team(seat);
                let previous_score = self.team_scores()[team];
                for team in 0..2 { self.remove_influence_recorded(region,team,u32::MAX,None); }
                let definition = self.regions[region].card.definition.clone();
                let mut scored = self.regions[region].card.clone();
                let seal_host = crate::plan_exec::event_plan(&definition, crate::effect_plan::Activation::RegionWon)
                    .filter(|a| a.ops.iter().any(|op| matches!(op, crate::effect_plan::PlanOp::ShuffleSeals { .. })))
                    .map(|_| scored.id.clone());
                if seal_host.is_none() { self.return_sealed_cards(&scored.id); }
                let task = crate::catalog::has_kind(card(&definition), "task");
                if !task { scored.owner = seat; }
                scored.controller = seat;
                scored = self.fresh(scored);
                let score_id=scored.id.clone();
                self.players[seat].score_cards.push(scored);
                self.msjz03_score(seat,score_id,self.regions[region].destroyed);
                self.msbq02_observe_score(seat);
                self.society_observes_progress(seat, crate::effect_plan::ObservedEvent::RegionWon);
                let destroyed = self.regions[region].destroyed;
                if destroyed { self.players[seat].destruction_markers += 1; }
                let score = self.team_scores()[team];
                self.note(format!(
                    "{} · 计分：{} 将地区收入计分区，团队{} {:+} 分（共 {score} 分）",
                    card(&definition).name, self.players[seat].name, team + 1, i64::from(score) - i64::from(previous_score)
                ));
                let mut aside = Vec::new();
                let replacement = (!task).then(|| self.draw_district(&mut aside)).flatten();
                if let Some(c) = replacement {
                    let c = self.fresh(c);
                    self.regions[region] = Region {
                        vacant: false,
                        destroyed: false,
                        card: c,
                        influence: [0; 2],
                        cards: vec![],
                        skip: false,
                    };
                } else {
                    // Keep the original slot. The retired card metadata is not
                    // part of the live world and is never projected as a card.
                    self.regions[region].card.time_markers = 0;
                    self.regions[region].vacant = true;
                    self.regions[region].destroyed = false;
                    self.regions[region].influence = [0, 0];
                    self.regions[region].skip = false;
                }
                self.place_encounters(aside, self.region_live(region).then_some(region));
                self.check_win();
                if self.status == "playing" {
                    let mut source = self.source_snapshot(
                        self.players[seat].score_cards.last().unwrap(),
                        Some(region),
                    );
                    source.observed_instance.clone_from(&seal_host);
                    self.emit_event(seat, source, Event::RegionWon);
                    if !self.regions[region].vacant { self.region_entry_event(region); }
                    if destroyed { self.mscq02_observe_win(seat); }
                    if let Some(host) = seal_host { self.effects.push_back(Effect::ReleaseHostSeals { host }); }
                } else if let Some(host) = seal_host { self.return_sealed_cards(&host); }
            }
            Effect::Unique { seat } => {
                if self.offer_leader_choice(seat) { return Ok(()); }
                let mut options = vec![];
                let mut group = None;
                let in_play = self.in_play_cards();
                for (r, c) in &in_play {
                    if c.controller == seat && !c.face_down && card(&c.definition).unique {
                        let printed = card(&c.definition);
                        let name = printed.unique_name.as_ref().unwrap_or(&printed.name);
                        let count = in_play
                            .iter()
                            .filter(|(_, other)| {
                                other.controller == seat
                                    && !other.face_down
                                    && {
                                        let printed = card(&other.definition);
                                        printed.unique_name.as_ref().unwrap_or(&printed.name) == name
                                    }
                            })
                            .count();
                        if count > 1 && group.as_ref().is_none_or(|n| n == name) {
                            group = Some(name.clone());
                            options.push(self.option(c, seat, *r, None));
                        }
                    }
                }
                if options.len() > 1 {
                    // Each sacrifice may leave another same-name group unresolved.
                    self.effects.push_front(Effect::Unique { seat });
                    let title = if options
                        .iter()
                        .any(|o| o.card.as_ref().is_some_and(|c| c.kind == "attachment"))
                    {
                        "独有：选择同名独有牌中的一张牺牲"
                    } else {
                        "独有：选择同名独有角色中的一张牺牲"
                    };
                    self.choice(
                        seat,
                        "target",
                        title.into(),
                        options,
                        1,
                        1,
                        None,
                        ChoiceResolution::Unique,
                    );
                }
            }
            Effect::Cleanup => {
                // Printed rules 4.2.1/2: finish hand-limit choices first.
                // The queued atomic cleanup survives a paused choice/reload.
                self.effects.push_front(Effect::FinishCleanup);
                let mut discards = vec![];
                for seat in self
                    .living(self.first_team)
                    .into_iter()
                    .chain(self.living(1 - self.first_team))
                {
                    if self.players[seat].hand.len() > self.hand_limit(seat) {
                        discards.push(Effect::Discard {
                            seat,
                            amount: self.players[seat].hand.len() - self.hand_limit(seat),
                            redraw: false,
                            optional: false,
                        });
                    }
                }
                for e in discards.into_iter().rev() {
                    self.effects.push_front(e);
                }
            }
            Effect::FinishCleanup => {
                // Printed 4.2.3: damage removal and end-of-turn expiry are one
                // batch. Never settle lethal damage between these mutations.
                for region in &mut self.regions {
                    region.skip = false;
                    for c in &mut region.cards {
                        c.damage = 0;
                    }
                }
                // Dual-type characters keep their damage in the attachment
                // container; clear it in the same batch as field characters.
                for attachment in &mut self.attachments {
                    if attachment.card.is_character() {
                        attachment.card.damage = 0;
                    }
                }
                for p in &mut self.players { p.grave_barrier = false; }
                self.turn_attribute_modifiers.clear();
        self.cq28_defense_reductions.clear();
                self.politician_auras.clear();
                self.wm058_receipts.clear();
                self.modifiers.clear();
                self.control_effects
                    .retain(|effect| !matches!(effect.lifetime, ControlLifetime::TurnEnd { .. }));
                let queued = self.effects.len();
                self.settle_deaths();
                if self.effects.len() > queued || !self.stack.is_empty() || self.pending.is_some() {
                    // 4.2.4: existing responsive death triggers finish under the
                    // current initiative, then another cleanup after all pass.
                    self.begin_window(Window::End);
                } else {
                    self.effects.push_back(Effect::NextTurn);
                }
            }
            Effect::JZ57AfterMill { frame } => self.jz57_after_mill(*frame),
            Effect::Bury { card: c } | Effect::FinishPlayedSpell { card: c } => {
                if !self.players[c.owner].eliminated {
                    let c = self.fresh(c);
                    self.commit_owner_grave(c, None);
                }
            }
            Effect::NextTurn => {
                self.step_resources.clear();
                self.industry_bonuses.clear();
                self.bq049_grants.clear();self.bq067_grants.clear();
                self.turn += 1;
                self.skip_extra_draws = 0;
                self.hidden_reveal_barred = false;
                for a in &mut self.attachments {
                    if a.card.form.as_ref().is_some_and(|f| f.character.is_some()) { a.card.form = None; }
                }
                self.first_marker_placements.clear();
                self.character_left_grave = [false; 4];
                self.departed_markers.clear();
                if let Some(deaths) = &mut self.region_deaths { deaths.clear(); }
                self.played_subtypes.values_mut().chain(self.played_subtitles.values_mut()).for_each(|seats| *seats = [false; 4]);
                if let Some(costs) = &mut self.highest_played_cost { *costs = [0; 4]; }
                if let Some(history) = &mut self.society_sealed_this_turn { history.clear(); }
                self.wm031_observations.clear();
                self.mystic_history.clear();
                self.influence_contests.clear();
                self.turn_ability_usage.clear();
                self.influence_removals.clear();
                self.jc054_end_step_turn = None;
                self.jc035_preparation = None;
                self.modifiers.clear();
                self.first_team = 1 - self.first_team;
                self.privilege_used = false;
                for p in &mut self.players {
                    p.next_shown_bonus = 0;
                    p.investigation_rewards.clear();
                    p.asset_used = false;
                    p.conceal_used = false;
                    if let Some(c) = &mut p.society_zone.card {
                        c.exhausted = false;
                    }
                    for c in &mut p.assets {
                        c.exhausted = false;
                    }
                }
                let ready: Vec<_> = self.in_play_cards().into_iter()
                    .filter(|(_, c)| c.exhausted && !self.step_ready_prohibited(c))
                    .map(|(_, c)| Effect::StartReady { actor: c.controller, target: c.id.clone() }).collect();
                self.effects.push_front(Effect::BeginPreparation);
                for e in ready.into_iter().rev() { self.effects.push_front(e); }
            }
            Effect::PlaceMarker { target, kind } => { self.place_board_markers(&target, kind, 1); }
            Effect::StartReady { actor, target } => { self.orient_card(actor, &target, false); }
            Effect::CQ10AfterDraw { frame } => self.cq10_run(*frame, true)?,
            Effect::BQ044CoreOpponent { frame, state } => self.bq044_core_offer(*frame, state),
            Effect::MSWM03AfterDraw { frame } => self.mswm03_after_draw(&frame),
            Effect::FinishDraw { seat, count, bottom, .. } => {
                if self.draw_allowed(seat) { self.draw_now(seat, count, bottom); }
            }
            Effect::FinishReady { target, allowed, .. } => { if allowed { self.set_exhausted(&target, false); } }
            Effect::ReturnCharacter { dead, exhausted } => self.return_dead_character(&dead, exhausted),
            Effect::RevealAtPrepare { instance } => {
                if let Some(c) = self.board_mut(&instance) {
                    c.reveal_at_prepare = false;
                    let seat = c.controller;
                    self.world_reveal(seat, &instance, false)?;
                }
            }
            Effect::BeginPreparation => {
                self.begin_window(Window::Prepare);
                self.note(format!(
                    "第 {} 回合，团队 {} 持先手",
                    self.turn,
                    self.first_team + 1
                ));
            }
        }
        Ok(())
    }
    pub(crate) fn shuffle_player(&mut self, seat: usize) {
        let mut deck = std::mem::take(&mut self.players[seat].deck);
        self.shuffle(&mut deck);
        self.players[seat].deck = deck;
    }
    pub(crate) fn return_hand(&mut self, target: &str) {
        let core=self.board(target).filter(|(_,c)|self.selected_core_card(c)).map(|(r,c)|self.source_snapshot(c,Some(r)));
        if let Some((_, mut c)) = self.leave_board(target) {
            if self.generated_disappears(&c) { return; }
            if let Some(source)=core {let card=self.reset_zone_card(c);self.defer_core_departure(source,card,crate::core_zone::Destination::Hand);return;}
            c = self.fresh(c);
            c.face_down = false;
            c.exhausted = false;
            c.damage = 0;
            c.wounds = 0;
            c.shield = 0;
            let owner = c.owner;
            self.players[owner].hand.push(c);
        }
    }
    pub(crate) fn to_bottom(&mut self, target: &str) {
        let core=self.board(target).filter(|(_,c)|self.selected_core_card(c)).map(|(r,c)|self.source_snapshot(c,Some(r)));
        if let Some((_, mut c)) = self.leave_board(target) {
            if self.generated_disappears(&c) { return; }
            if let Some(source)=core {let card=self.reset_zone_card(c);self.defer_core_departure(source,card,crate::core_zone::Destination::Bottom);return;}
            c = self.fresh(c);
            c.face_down = false;
            c.exhausted = false;
            c.damage = 0;
            c.wounds = 0;
            c.shield = 0;
            let owner = c.owner;
            self.players[owner].deck.push(c);
        }
    }
    pub(crate) fn damage(&mut self, allocations: BTreeMap<String, u32>) -> RuleResult<()> {
        self.start_damage(allocations, false, false, None, None)
    }
    pub(crate) fn damage_with_receipts(&mut self, allocations: BTreeMap<String, u32>, combat: bool, unpreventable: bool, dealer: Option<&str>) -> RuleResult<Vec<crate::death_observers::CharacterDeathReceipt>> {
        let mut battle_hits = BTreeSet::new();
        for (target, amount) in allocations {
            if !unpreventable && !combat && self.board(&target).is_some_and(|(_, c)| !c.face_down && self.text_rules(c).modifiers.iter().any(|m|
                matches!(m, StaticModifier::Prohibit(crate::effect_plan::Prohibition::NonCombatDamage {})))) { continue; }
            if !unpreventable && amount > 0
                && self
                    .board(&target)
                    .is_some_and(|(_, c)| self.spirit_protected(c))
            {
                self.note(format!(
                    "灵体领域优势：为 {} 防止 {amount} 点伤害",
                    card(&self.board(&target).unwrap().1.definition).name
                ));
                continue;
            }
            if !unpreventable && amount > 0
                && self
                    .board(&target)
                    .is_some_and(|(_, c)| self.damage_prevented(c))
            {
                self.note(format!(
                    "本回合伤害防止：为 {} 防止 {amount} 点伤害",
                    card(&self.board(&target).unwrap().1.definition).name
                ));
                continue;
            }
            if let Some(c) = self.board_mut(&target) {
                if !c.face_down {
                    c.damage += amount;
                    if combat && amount > 0 { battle_hits.insert(target.clone()); }
                }
            }
            if amount > 0 {
                self.jz41_observe_damage(&target);
                if let Some((r, c)) = self.board(&target).filter(|(_, c)| !c.face_down && crate::plan_exec::event_plan(&c.definition, crate::effect_plan::Activation::ReceiveDamage).is_some()) {
                    let mut source = self.source_snapshot(c, Some(r));
                    source.event_amount = Some(amount);
                    source.observed_instance = dealer.map(str::to_owned);
                    self.emit_event(c.controller, source, Event::ReceiveDamage);
                }
            }
        }
        Ok(self.settle_deaths_with_receipts(&battle_hits))
    }
    pub(crate) fn settle_deaths(&mut self) {
        self.settle_deaths_with_receipts(&BTreeSet::new());
    }
    pub(crate) fn settle_deaths_with_receipts(&mut self, battle_hits: &BTreeSet<String>) -> Vec<crate::death_observers::CharacterDeathReceipt> {
        let mut receipts = Vec::new();
        self.settle_controls();
        self.prune_turn_attribute_modifiers();
        self.settle_attachments();
        self.settle_controls();
        let previous_effects = self.effects.len();
        let mut first_wave = true;
        // Loss of a defense aura is checked again after the simultaneous lethal set.
        loop {
            let mut dead = vec![];
            for r in 0..self.regions.len() {
                for c in self.combat_damage_recipients(r) {
                    if !c.face_down
                        && !self.wm026_waiting(&c.id)
                        && c.damage >= self.defense(c, r)
                        && !self.prevents_destruction(&c.id)
                    {
                        // Capture the entire lethal set before any departure can
                        // restore another member's controller or end its modifiers.
                        dead.push((c.id.clone(), self.source_snapshot(c, Some(r))));
                    }
                }
            }
            if dead.is_empty() {
                break;
            }
            receipts.extend(self.remove_death_batch_with_receipts(dead.into_iter()
                .map(|(id, source)| {
                    let cause = if first_wave && battle_hits.contains(&id) { RemovalCause::Combat } else { RemovalCause::Lethal };
                    (id, cause, source)
                }).collect()));
            first_wave = false;
        }
        let mut simultaneous = self
            .effects
            .split_off(previous_effects)
            .into_iter()
            .collect::<Vec<_>>();
        simultaneous.sort_by_key(|e| match e {
            Effect::Declare { declaration } if matches!(declaration.ability.event,
                Some(Event::JZ38HostDied | Event::Death | Event::CharacterDeathObserved)) => (
                self.team(declaration.actor) != self.first_team,
                declaration.actor,
            ),
            _ => (true, usize::MAX),
        });
        self.effects.extend(simultaneous);
        self.prune_turn_attribute_modifiers();
        self.queue_leader_checks();
        receipts
    }
    fn validate_choice_fields(resolution: &ChoiceResolution, a: &Action) -> RuleResult<()> {
        enum Fields { Selected, Number, Decimal, Order }
        use Fields::*;
        let (fields, error) = match resolution {
            ChoiceResolution::InfluenceCarriers { .. } => (Selected, "请选择要移除的势力标志"),
            ChoiceResolution::RedirectDamage { .. } | ChoiceResolution::DeathGraveSeal { .. } | ChoiceResolution::GraveSeal { .. } | ChoiceResolution::PaidRumor { .. } | ChoiceResolution::ShownSeal { .. } => (Selected, "请选择封印目标"),
            ChoiceResolution::ActionDeclaration { .. } => (Selected, "声明只能提交当前模式或目标"),
            ChoiceResolution::Declare { stage: DeclareChoice::MultipleTargets, .. }
            | ChoiceResolution::Frame { choice: FrameChoice::HideControlled | FrameChoice::PlaceTopCharacterUntilEnd { .. } | FrameChoice::TakeSecrecyUnlessPaid { .. }, .. } =>
                (Selected, "该效果只接受当前选项"),
            ChoiceResolution::DeploySealWeight { .. } | ChoiceResolution::SealedGrant { .. } | ChoiceResolution::PlanCostSelection { .. } => (Selected, "只能提交所选费用对象"),
            ChoiceResolution::Frame { choice: FrameChoice::PayToContinue | FrameChoice::XG12Host | FrameChoice::ReplaceCore | FrameChoice::MoveCore { .. } | FrameChoice::DeployCore { .. } | FrameChoice::CoreToHand | FrameChoice::PayHonorDraw { .. } | FrameChoice::ExhaustForTokens { .. } | FrameChoice::ChooseMarker { .. } | FrameChoice::HandPermanent | FrameChoice::HandDestination { .. } | FrameChoice::InspectCrisis | FrameChoice::MostEnemies { .. } | FrameChoice::SpiritUntilEnd { .. } | FrameChoice::RenownUntilEnd { .. } | FrameChoice::ReturnDeadHost | FrameChoice::RevealLocks { .. } | FrameChoice::AddRevival | FrameChoice::SearchPlacement { .. } | FrameChoice::SeatModes { .. } | FrameChoice::SeatGraveTarget { .. } | FrameChoice::SeatSelection { .. } | FrameChoice::Inspection | FrameChoice::FreeRevivalPlay | FrameChoice::RecoverOtherSeal | FrameChoice::ExhaustDraw { .. } | FrameChoice::OptionalContest | FrameChoice::OptionalDraw | FrameChoice::BottomGraveOrSacrifice | FrameChoice::FreeSealedPlay | FrameChoice::DestroyLowest | FrameChoice::PlaceSeal | FrameChoice::SealFaceDown { .. } | FrameChoice::SealHand { .. } | FrameChoice::SearchWeight { .. } | FrameChoice::ShownWeights { .. } | FrameChoice::PlanPayment { .. } | FrameChoice::PlanGraveSeal { .. } | FrameChoice::HostReadiness, .. } =>
                (Selected, "该效果只接受当前选项"),
            ChoiceResolution::Declare { declaration: d, .. } if crate::import20_tax_ban::related(&d.source.card.definition, &d.ability) =>
                (Selected, "禁令/皮特待选只能提交原选择，不能夹带其他命令"),
            ChoiceResolution::Frame { frame: f, choice } if crate::import20_tax_ban::frame_related(f) =>
                (if matches!(choice, FrameChoice::XG20Number) { Number } else { Selected }, "禁令/皮特待选只能提交原选择，不能夹带其他命令"),
            ChoiceResolution::Frame { choice, .. } if matches!(choice, FrameChoice::MysticCommit { .. } | FrameChoice::MysticReward { .. }) =>
                (Selected, "隐秘对抗只能提交当前本人的原选项，不能修改费用或对抗结果"),
            ChoiceResolution::Declare { declaration: d, .. } if crate::pack_a_contest::CARDS.contains(&d.source.card.definition.as_str()) =>
                (Selected, "隐秘卡待选只能提交当前选择，不能夹带其他行动字段"),
            ChoiceResolution::Frame { frame: f, .. } if crate::pack_a_contest::CARDS.contains(&f.source.card.definition.as_str()) =>
                (Selected, "隐秘卡待选只能提交当前选择，不能夹带其他行动字段"),
            ChoiceResolution::Declare { declaration: d, .. } if crate::next20_blue_gray::CARDS.contains(&d.source.card.definition.as_str()) || d.ability.key.starts_with("next-bg-") =>
                (Selected, "蓝灰待选只接受原choiceId和selected列表"),
            ChoiceResolution::Frame { frame: f, .. } if crate::next20_blue_gray::CARDS.contains(&f.source.card.definition.as_str()) || f.ability_key.starts_with("next-bg-") =>
                (Selected, "蓝灰待选只接受原choiceId和selected列表"),
            ChoiceResolution::Declare { declaration: d, .. } if crate::next20_anchor::related(&d.source.card.definition, &d.ability) =>
                (Selected, "精神锚点续体不能夹带其他行动或费用载荷"),
            ChoiceResolution::Frame { frame: f, choice } if f.source.card.definition == crate::next20_anchor::ID =>
                (if matches!(choice, FrameChoice::Forecast { .. }) { Order } else { Selected }, "精神锚点续体不能夹带其他行动或费用载荷"),
            ChoiceResolution::Declare { declaration: d, .. } if crate::next20_blue_vampires::CARDS.contains(&d.source.card.definition.as_str()) || crate::next20_blue_vampires::related(&d.ability) =>
                (Selected, "蓝色新卡待选只接受原选项，不接受额外费用、数量或目标"),
            ChoiceResolution::Frame { frame: f, choice } if matches!(choice, FrameChoice::Next20Blue(_)) || f.ability_key.starts_with("next20-bq03") =>
                (Selected, "蓝色新卡待选只接受原选项，不接受额外费用、数量或目标"),
            ChoiceResolution::Declare { declaration: d, .. } if crate::next20_black_wraiths::related(&d.ability) =>
                (Selected, "黑色新卡待选只能提交原选项"),
            ChoiceResolution::Frame { frame: f, choice } if matches!(choice, FrameChoice::Next20Wraith(_)) || crate::next20_black_wraiths::frame_related(f) =>
                (Selected, "黑色新卡待选只能提交原选项"),
            ChoiceResolution::Declare { declaration: d, .. } if d.ability.key == crate::bq044::KEY =>
                (Selected, "BQ044选择不能夹带额外载荷"),
            ChoiceResolution::Frame { frame: f, choice } if f.ability_key == crate::bq044::KEY || matches!(choice, FrameChoice::BQ044Enemy | FrameChoice::BQ044Sacrifice { .. }) =>
                (Selected, "BQ044选择不能夹带额外载荷"),
            ChoiceResolution::Declare { declaration: d, stage } if crate::bq086::related(&d.ability) || matches!(stage, DeclareChoice::BQ086Host { .. }) =>
                (Selected, "BQ086选择只能提交原选项"),
            ChoiceResolution::Frame { frame: f, choice } if crate::bq086::frame_related(f) || matches!(choice, FrameChoice::BQ086Sacrifice) =>
                (Selected, "BQ086选择只能提交原选项"),
            ChoiceResolution::Declare { declaration: d, .. } if crate::jz53::related(&d.ability) =>
                (Selected, "尸舞选择不能夹带额外载荷"),
            ChoiceResolution::Frame { frame: f, .. } if crate::jz53::frame_related(f) =>
                (Selected, "尸舞选择不能夹带额外载荷"),
            ChoiceResolution::Declare { declaration: d, .. } if crate::jc097::related(&d.ability) =>
                (Selected, "阿斯旺选择不能夹带额外载荷"),
            ChoiceResolution::Frame { frame: f, .. } if crate::jc097::frame_related(f) =>
                (Selected, "阿斯旺选择不能夹带额外载荷"),
            ChoiceResolution::Declare { declaration: d, .. } if crate::cq09::related(&d.ability) =>
                (Selected, "CQ09选择不能夹带额外规则载荷"),
            ChoiceResolution::Frame { frame: f, .. } if crate::cq09::frame_related(f) =>
                (Selected, "CQ09选择不能夹带额外规则载荷"),
            ChoiceResolution::Declare { declaration: d, .. } if crate::cq10::related(&d.ability) =>
                (Selected, "CQ10选择不能夹带次数、费用或目标"),
            ChoiceResolution::Frame { frame: f, choice } if crate::cq10::entry(f) || matches!(choice, FrameChoice::CQ10Discard) =>
                (Selected, "CQ10选择不能夹带次数、费用或目标"),
            ChoiceResolution::Declare { declaration: d, .. } if crate::bq084::related(&d.ability) =>
                (Selected, "战栗凶灵选择不能夹带费用、数量或地区"),
            ChoiceResolution::Frame { frame: f, choice } if crate::bq084::frame_related(f) || matches!(choice, FrameChoice::BQ084Anchor) =>
                (Selected, "战栗凶灵选择不能夹带费用、数量或地区"),
            ChoiceResolution::Declare { declaration: d, .. } if matches!(d.source.card.definition.as_str(), "JZ25" | "BQ029" | "BQ026" | "JZ26" | "CQ07" | "XG14") =>
                (Selected, "第三批声明只接受原待选选择，不能附加其他载荷"),
            ChoiceResolution::Declare { declaration: d, .. } if d.source.card.definition == "BQ041" =>
                (Selected, "欢宴声明只能提交原目标选择，不能附带费用或其他载荷"),
            ChoiceResolution::Declare { declaration: d, .. } if d.source.card.definition == "XG17" =>
                (Selected, "研讨会触发待选只接受原选择，不接受额外费用或载荷"),
            ChoiceResolution::Declare { declaration: d, .. } if d.source.card.definition == "XG11" =>
                (Selected, "阴魂术士袭击待选只接受原目标或放弃"),
            ChoiceResolution::Declare { declaration: d, .. } if crate::import20_broker::CARDS.contains(&d.source.card.definition.as_str()) || crate::import20_broker::related(&d.ability) =>
                (Selected, "黑色新卡续体只接受当前选择"),
            ChoiceResolution::Frame { frame: f, .. } if crate::import20_broker::frame_related(f) =>
                (Selected, "黑色新卡续体只接受当前选择"),
            ChoiceResolution::Declare { declaration: d, .. } if crate::import20_vampires::CARDS.contains(&d.source.card.definition.as_str()) || crate::import20_vampires::related(&d.ability) =>
                (Selected, "吸血鬼触发待选只接受当前原选项或放弃"),
            ChoiceResolution::Declare { declaration: d, .. } if d.source.card.definition == "XG16" =>
                (Selected, "计时人戴森触发只接受原待选，不接受额外费用或数量"),
            ChoiceResolution::Declare { declaration: d, .. } if d.source.card.definition == "WM029" =>
                (Selected, "政要触发待选只接受原选择"),
            ChoiceResolution::Declare { declaration: d, .. } if d.source.card.definition == "WM058" =>
                (Selected, "钱斯触发待选只接受原选择"),
            ChoiceResolution::Declare { declaration: d, .. } if d.source.card.definition == "BQ053" =>
                (Selected, "老看守触发只接受原发动或放弃选择"),
            ChoiceResolution::JZ36Payment { .. } => (Selected, "额外牺牲只接受当前选择，不接受重选目标或费用载荷"),
            ChoiceResolution::Declare { declaration: d, .. } if crate::batch4_vampires::CARDS.contains(&d.source.card.definition.as_str()) =>
                (Selected, "本包待选只接受当前选项集合"),
            ChoiceResolution::Frame { frame: f, .. } if crate::batch4_vampires::related_frame(f) =>
                (Selected, "本包待选只接受当前选项集合"),
            ChoiceResolution::JZ51Payment { .. } | ChoiceResolution::Frame { choice: FrameChoice::JZ51EntryRegion { .. }, .. } => (Selected, "温迪戈待选只接受当前选项集合"),
            ChoiceResolution::Frame { choice: FrameChoice::PlanSearch { reference, .. }, .. } => {
                let Some(error) = reference.search().choice_input_error.as_deref() else { return Ok(()); };
                (Selected, error)
            }
            ChoiceResolution::Frame { choice: FrameChoice::GuessCost, .. } => (Decimal, "请选择一个非负整数"),
            ChoiceResolution::Frame { choice: FrameChoice::AdjustExposure { .. } | FrameChoice::CopyTarget { .. } | FrameChoice::DrawSeal { .. } | FrameChoice::ReadyPayment { .. } | FrameChoice::Domain, .. } => (Selected, "此选择只接受所选项"),
            ChoiceResolution::Frame { choice: FrameChoice::XQ21Marker { .. }, .. } => (Selected, "标志类别选择不能重新指定目标、数量或费用"),
            ChoiceResolution::Frame { choice: FrameChoice::XG21RenownSearch, .. } => (Selected, "幻影英雄检索只能选择原牌库实例，不能改写推进数、地区或费用"),
            _ => return Ok(()),
        };
        let mut allowed = Action { choice_id: a.choice_id.clone(), selected: a.selected.clone(), ..Action::new("choose") };
        match fields {
            Selected => {}
            Number => allowed.amount = a.amount,
            Decimal => allowed.option = a.option.clone(),
            Order => { allowed.top = a.top.clone(); allowed.bottom = a.bottom.clone(); }
        }
        if *a != allowed { return Err(error.into()); }
        if matches!(fields, Number) && (a.amount.is_none() || a.selected.as_ref().is_some_and(|s| !s.is_empty())) {
            return Err("禁令须由原待选提交一个非负整数".into());
        }
        Ok(())
    }

    pub(crate) fn choose(&mut self, seat: usize, a: Action) -> RuleResult<()> {

        let p = self.pending.clone().ok_or("没有待选")?;
        Self::validate_choice_fields(&p.resolution, &a)?;
        if p.seat != seat || a.choice_id.as_deref() != Some(&p.choice.id) {
            return Err("选择者或选择ID不符".into());
        }
        if matches!(&p.resolution,ChoiceResolution::Declare{declaration:d,..}if matches!(d.source.card.definition.as_str(),crate::msjz04::ID|crate::msbq01::ID))&&a!=(Action{choice_id:a.choice_id.clone(),selected:a.selected.clone(),..Action::new("choose")}){return Err("破茧者触发选择不能夹带其他载荷".into());}
        let option_ids = p
            .choice
            .options
            .iter()
            .map(|o| o.id.clone())
            .collect::<BTreeSet<_>>();
        let selected = a.selected.clone().unwrap_or_default();
        let selected_set = selected.iter().cloned().collect::<BTreeSet<_>>();
        if selected_set.len() != selected.len() || !selected_set.is_subset(&option_ids) {
            return Err("选项重复或已失效".into());
        }
        if !matches!(
            p.resolution,
            ChoiceResolution::Forecast { .. }
                | ChoiceResolution::Bottom { .. }
                | ChoiceResolution::Damage { .. }
                | ChoiceResolution::Frame {
                    choice: FrameChoice::Forecast { .. },
                    ..
                }
        ) && (selected.len() < p.choice.min.unwrap_or(0)
            || selected.len() > p.choice.max.unwrap_or(usize::MAX))
        {
            return Err("选择数量不符".into());
        }
        let reward_recipient = if let ChoiceResolution::Recipient { region, contest, .. } = &p.resolution {
            Some(self.selected_reward_recipient(seat, *region, *contest, &selected)?)
        } else { None };
        self.pending = None;
        match p.resolution {
            ChoiceResolution::CoreEntryRegion{frame_id,regions}=>self.finish_core_entry_region(&frame_id,&regions,&a,&selected)?,
            ChoiceResolution::CoreReturn{departure}=>self.finish_core_departure(*departure,&a,&selected)?,
            ChoiceResolution::ActionDeclaration { draft, field } => self.choose_action_declaration(seat, *draft, field, selected)?,
            ChoiceResolution::CQ28Draft {draft} => self.cq28_choose(*draft,seat,&a,&selected)?,
            ChoiceResolution::JZ51Payment { draft } => self.jz51_finish_payment(*draft,&selected)?,
            ChoiceResolution::JZ36Payment { draft } => self.jz36_finish_cost(*draft,selected)?,
            ChoiceResolution::JZ38EchoTarget { declaration } => self.statue_echo_target(*declaration, seat, &a, selected)?,
            ChoiceResolution::Batch3EntryOrder { entry_instance } => self.batch3_choose_entry_order(&entry_instance,seat,&a,&selected)?,
            ChoiceResolution::JC055TimePayment { source } => self.jc055_finish_payment(source, &a, &selected)?,
            ChoiceResolution::MSJC16Payment{draft}=>self.msjc16_finish_payment(*draft,&a,&selected)?,
            ChoiceResolution::JC055PreparationTarget { declaration, remaining } => self.jc055_preparation_target(declaration, remaining, &a, &selected)?,
            ChoiceResolution::InfluenceCarriers { region } => {
                for id in selected {
                    let (carrier, _) = id.rsplit_once('#').unwrap();
                    self.take_influence_from(region, self.team(seat), carrier, 1);
                }
            }
            ChoiceResolution::RedirectDamage { mut batch, original } => {
                if let Some(id) = selected.first() { batch.redirects.insert(original, id.clone()); }
                self.continue_damage(batch)?;
            }
            ChoiceResolution::DeathGraveSeal { dead } => {
                if let Some(host) = selected.first() { self.seal_pregrave(&dead, seat, host); }
                self.finish_grave_destination(&dead);
            }
            ChoiceResolution::GraveSeal { card } => {
                if let Some(host) = selected.first() { self.seal_card_on_valid_host(card, seat, host); }
                else { self.bq095_commit_destination(card); }
            }
            ChoiceResolution::PaidRumor { card } => self.paid_rumor_complete(card, seat, &selected)?,
            ChoiceResolution::ShownSeal { outcome, index, mut shuffled } => {
                let shown = &outcome.shown[index];
                let c = self.take_shown_card(seat, &shown.card.id).unwrap();
                if self.shield_stops(seat, &selected[0]) {
                    let owner = c.owner;
                    let c = self.reset_zone_card(c);
                    self.players[owner].deck.push(c);
                    shuffled.insert(owner);
                } else { self.seal_card_on_valid_host(c, seat, &selected[0]); }
                self.mystic_dispose_shown(*outcome, index + 1, shuffled)?;
            }
            ChoiceResolution::Rumor { batch } => self.rumor_complete(batch, seat, &selected)?,
            ChoiceResolution::JC035PreparationOrder { declarations } => self.jc035_choose_order(declarations, &a, &selected)?,
            ChoiceResolution::JC054TriggerOrder { declarations } => self.jc054_choose_order(declarations, &a, &selected)?,
            ChoiceResolution::Declare { declaration, stage } => {
                self.choose_declaration(declaration, stage, selected)?
            }
            ChoiceResolution::Frame { frame, choice } => {
                self.choose_frame(frame, choice, seat, a, selected, option_ids)?
            }
            ChoiceResolution::MSJZ04Opening{seat:s}=>{if seat!=s||a!=(Action{choice_id:a.choice_id.clone(),selected:a.selected.clone(),..Action::new("choose")}){return Err("起手封印只能由原玩家提交选择".into());}self.msjz04_open_finish(s,&selected)?;},
            ChoiceResolution::CQ14Draft{draft}=>self.cq14_choose(*draft,seat,&a,&selected)?,
            ChoiceResolution::CQ12Payment{draft}=>self.cq12_choose_cost(*draft,seat,&a,&selected)?,
            ChoiceResolution::JZ42Payment{draft}=>self.jz42_choose(*draft,seat,&a,&selected)?,
            ChoiceResolution::MSWM03Opening{seat:s}=>{if seat!=s||a!=(Action{choice_id:a.choice_id.clone(),selected:a.selected.clone(),..Action::new("choose")}){return Err("冷山帮寻牌只能提交原选择".into());}self.mswm03_open_finish(s,&selected)?;},
            ChoiceResolution::MSBQ01Opening{seat:s}=>{if seat!=s||a!=(Action{choice_id:a.choice_id.clone(),selected:a.selected.clone(),..Action::new("choose")}){return Err("起手封印只能由原玩家提交选择".into());}self.msbq01_open_finish(s,&selected)?;},
            ChoiceResolution::Mulligan => {
                let mut held = vec![];
                for id in selected {
                    held.push(self.remove_hand(seat, &id)?)
                }
                let n = held.len();
                self.draw(seat, n)?;
                for c in held {
                    let c = self.fresh(c);
                    self.players[seat].deck.push(c);
                }
                self.shuffle_player(seat);
                self.note(format!(
                    "{} 完成一次再调度（{}张）",
                    self.players[seat].name, n
                ));
            }
            ChoiceResolution::Discard { redraw } => {
                let count = selected.len();
                let cleanup = self.effects.iter().any(|e| matches!(e, Effect::FinishCleanup));
                if cleanup {
                    self.discard_hand_cards_no_rumor(seat, &selected)?;
                } else {
                    self.discard_hand_cards(seat, &selected)?;
                }
                if redraw {
                    self.draw(seat, count)?;
                }
                self.note(format!("{} 弃掉 {} 张手牌", self.players[seat].name, count));
            }
            ChoiceResolution::Forecast { draw } => {
                let top = a.top.unwrap_or_default();
                let bottom = a.bottom.unwrap_or_default();
                let all = top.iter().chain(bottom.iter()).cloned().collect::<Vec<_>>();
                let set = all.iter().cloned().collect::<BTreeSet<_>>();
                if set != option_ids || set.len() != all.len() {
                    return Err("必须将所有预测牌完整分到顶或底".into());
                }
                let mut inspected = std::mem::take(&mut self.players[seat].deck);
                let remainder = inspected.split_off(all.len());
                let mut map = inspected
                    .into_iter()
                    .map(|c| (c.id.clone(), c))
                    .collect::<BTreeMap<_, _>>();
                let mut pile = vec![];
                for id in top {
                    pile.push(map.remove(&id).ok_or("预测牌引用失效")?)
                }
                pile.extend(remainder);
                for id in bottom {
                    pile.push(map.remove(&id).ok_or("预测牌引用失效")?)
                }
                self.players[seat].deck = pile;
                if draw {
                    self.draw(seat, 1)?;
                }
                self.note(format!("{} 完成预测排序", self.players[seat].name));
            }
            ChoiceResolution::Damage { region, wound_sources } => {
                let allocations = a.allocations.unwrap_or_default();
                if !allocations.keys().all(|id| option_ids.contains(id))
                    || allocations.values().map(|x| *x as u64).sum::<u64>()
                        != p.choice.amount.unwrap_or(0) as u64
                {
                    return Err("须向合法角色分配全部伤害".into());
                }
                let guards = self.combat_damage_recipients(region)
                    .filter(|c| {
                        !c.face_down
                            && self.is_enemy(seat, c)
                            && self.current_guard(c) > 0
                    })
                    .collect::<Vec<_>>();
                let total = p.choice.amount.unwrap_or(0);
                let guard_assigned = guards
                    .iter()
                    .map(|c| {
                        allocations
                            .get(&c.id)
                            .copied()
                            .unwrap_or(0)
                            .min(self.current_guard(c))
                    })
                    .sum::<u32>();
                if guard_assigned
                    < total.min(
                        guards
                            .iter()
                            .map(|c| self.current_guard(c))
                            .sum(),
                    )
                {
                    return Err("必须先向护卫分配护卫值".into());
                }
                if wound_sources.is_empty() { self.start_damage(allocations, true, false, None, None)?; }
                else {
                    self.place_wounds(allocations)?;
                    self.note(format!("{} · 战斗：将 {total} 点战斗伤害改为创伤标志", self.regions[region].card.name()));
                    self.settle_deaths();
                }
            }
            ChoiceResolution::Recipient {
                region,
                contest,
                amount,
                wound_sources,
            } => {
                let recipient = reward_recipient.ok_or("奖励缺少合法领取者")?;
                if contest == 0 {
                    self.effects.push_front(Effect::Forecast {
                        seat: recipient,
                        amount: amount as usize,
                        draw: true,
                    })
                } else {
                    self.effects.push_front(Effect::Damage {
                        seat: recipient,
                        region,
                        amount,
                        wound_sources: wound_sources.into_iter().filter(|id| self.board(id).is_some_and(|(_, c)| c.controller == recipient)).collect(),
                    })
                }
            }
            ChoiceResolution::Bottom { region } => {
                let ordered = a.bottom.or(a.selected).unwrap_or_default();
                let set = ordered.iter().cloned().collect::<BTreeSet<_>>();
                if set != option_ids || set.len() != ordered.len() {
                    return Err("请完整排列自己的所有地区牌".into());
                }
                if let Some(batch) = &mut self.region_return {
                    if batch.region != region
                        || batch.bottom[seat].iter().cloned().collect::<BTreeSet<_>>() != set
                    {
                        return Err("赢区回底批次已失效".into());
                    }
                    batch.orders[seat] = Some(ordered);
                    return Ok(());
                }
                for id in ordered {
                    if self.board(&id).is_some_and(|(r, _)| r != region) {
                        return Err("地区引用失效".into());
                    }
                    self.to_bottom(&id);
                }
            }
            ChoiceResolution::CQ24Reattach { draft } => self.cq24_choose_host(*draft, seat, &a, &selected)?,
            ChoiceResolution::SealedGrant { action } => return self.apply_command(seat, action, None, Some(selected[0].clone()), None),
            ChoiceResolution::DeploySealWeight { action, grant } => return self.apply_command(seat, action, None, grant, Some(selected.len() as u32)),
            ChoiceResolution::PlanCostSelection { mut action } => { action.cost_selected = Some(selected); return self.apply_inner(seat, action); }
            ChoiceResolution::Unique => {
                self.remove_dead(&selected[0], RemovalCause::Sacrifice);
            }
        }
        Ok(())
    }
    pub(crate) fn card_view(
        &self,
        c: &Card,
        viewer: usize,
        region: Option<usize>,
        kind: Option<&str>,
    ) -> CardView {
        let d = card(&c.definition);
        let asset = kind == Some("asset");
        let hidden = c.face_down && (asset || c.controller != viewer);
        CardView {
            team_influence: c.team_influence,
            spell_copy: !hidden && !asset && c.spell_copy,
            meditation_markers: (!asset && (region.is_some() || kind == Some("attachment")) && c.meditation_markers > 0).then_some(c.meditation_markers),
            charge_markers: (!asset && (region.is_some() || kind == Some("attachment")) && c.charge_markers > 0).then_some(c.charge_markers),
            current_leader: (!asset && !c.face_down && region.is_some() && self.current_leader(c)).then_some(true),
            advancement_markers: (!asset && (region.is_some() || kind == Some("attachment")) && (c.advancement_markers > 0 || crate::batch4_plans::is_plan(c))).then_some(c.advancement_markers),
            current_enemy_spell_protection: (!hidden && !asset && !c.face_down && region.is_some() && self.bq026_protected(c)).then_some(true),
            named_character: if !asset && !c.face_down && kind == Some("attachment") { c.named_character.clone() } else { None },
            chosen_domain: if !asset && !c.face_down { c.chosen_domain.clone() } else { None },
            chosen_number: if !asset && !c.face_down && kind==Some("attachment") && c.definition=="XG20" { c.chosen_number } else { None },
            chosen_subtype: if !asset && !c.face_down && kind == Some("attachment") { c.chosen_subtype.map(|kind| kind.label().into()) } else { None },
            permanent_influence_markers: (!asset && !c.face_down && (region.is_some() || kind == Some("attachment")) && c.permanent_influence_markers > 0).then_some(c.permanent_influence_markers),
            philosopher_stones: (!asset && !c.face_down && (region.is_some() || kind == Some("attachment")) && c.philosopher_stones > 0).then_some(c.philosopher_stones),
            permanent_defense_markers: (!asset && (region.is_some() || kind == Some("attachment")) && c.permanent_defense_markers > 0).then_some(c.permanent_defense_markers),
            permanent_investigation_markers: (!asset && !c.face_down && (region.is_some() || kind == Some("attachment")) && c.permanent_investigation_markers > 0).then_some(c.permanent_investigation_markers),
            permanent_combat_markers: (!asset && (region.is_some() || kind == Some("attachment") || kind == Some("core")) && c.permanent_combat_markers > 0).then_some(c.permanent_combat_markers),
            current_public: (!asset && !c.face_down && region.is_some()).then(|| self.current_public(c, c.controller)),
            current_domains: if hidden || asset || c.face_down || region.is_none() {
                None
            } else {
                self.jc060_current_domains(c)
            },
            time_markers: (!asset && (region.is_some() || kind == Some("attachment")) && c.time_markers > 0).then_some(c.time_markers),
            current_mobility: (!asset && !c.face_down && region.is_some() && self.has_mobility(c)).then_some(true),
            current_mobility_source: if !asset && !c.face_down && region.is_some()
                && !crate::mobility::printed(&c.definition) {
                self.bq035_mobility_witness(&c.id).map(|w| w.knight.id).or_else(|| {
                    if c.definition == "WM040" && self.society_exposure(c.controller) > 0 { None }
                    else { self.xg12_mobility_grant(c).map(|p|p.attachment.card.id) }
                })
            } else { None },
            current_combat_glory: (!asset && !c.face_down && region.is_some()
                && self.has_combat_glory(c)).then_some(true),
            current_kill: (!asset
                && !c.face_down
                && region.is_some()
                && (self.execution_turn_grants(c).0 > 0 || self.jz39_host_kill(c) > 0 || self.gained_keyword(c, crate::effect_plan::GrantedKeyword::Kill(1))))
                .then(|| self.effective_kill(c)),
            current_guard: (!asset && !c.face_down && region.is_some())
                .then(|| self.current_guard(c)).filter(|n| *n > 0 || d.rule_traits.guard > 0),
            current_wound: (!asset && !c.face_down && region.is_some() && self.effective_wound(c) > 0)
                .then(|| self.effective_wound(c)),
            current_retreat: (!asset
                && !c.face_down
                && region.is_some()
                && (self.execution_turn_grants(c).1 || self.cq24_retreat(c) || self.gained_keyword(c, crate::effect_plan::GrantedKeyword::Retreat)))
                .then_some(true),
            converted_temporary_icons: if hidden || asset || c.face_down {
                None
            } else {
                region.and_then(|r| self.converted_temporary_icons(c, r))
            },
            current_spirit_protection: (!asset
                && !c.face_down
                && region.is_some()
                && c.is_character()
                && self.current_spirit(c))
                .then(|| self.spirit_protected(c)),
            current_printed_defense: (!asset && !c.face_down && region.is_some())
                .then(|| self.printed_defense_override(c))
                .flatten(),
            current_damage_prevention: (!asset
                && !c.face_down
                && region.is_some()
                && self.damage_prevented(c))
            .then_some(true),
            current_barrier: ((kind == Some("graveyard") && self.players[c.owner].grave_barrier) || (!asset
                && !c.face_down
                && (region.is_some() || kind == Some("attachment"))
                && (d.kind == "character" || kind == Some("attachment"))
                && self.has_barrier(c)))
            .then_some(true),
            current_renown: (!asset && !c.face_down && region.is_some() && self.has_renown(c))
                .then_some(true),
            current_subtypes: if hidden || asset || c.face_down || region.is_none() && !self.xq15_owner_aura(c) {
                None
            } else {
                let current = self.current_subtypes(c);
                (current != d.subtypes).then_some(current)
            },
            instance_id: c.id.clone(),
            card_id: if hidden {
                None
            } else {
                Some(d.id.clone())
            },
            name: if crate::batch4_plans::secret(c) {
                "秘密计划".into()
            } else if hidden {
                "暗藏者".into()
            } else {
                c.name().clone()
            },
            owner: if c.owner == crate::encounter::INDEPENDENT { "world".into() } else { player_id(c.owner) },
            controller: if c.controller == crate::encounter::INDEPENDENT { "independent".into() } else { player_id(c.controller) },
            kind: kind
                .unwrap_or(if c.face_down { "hidden" } else { &d.kind })
                .into(),
            region,
            exhausted: c.exhausted,
            face_down: c.face_down,
            cost_appearance: if hidden||asset||kind==Some("sealed"){None}else{d.cost_appearance},
            cost: if !asset && kind == Some("attachment") && crate::batch4_plans::secret(c) { Some(1) } else if hidden || asset || d.kind == "society" || d.cost_appearance.is_some() {
                None
            } else {
                Some(d.cost)
            },
            effective_cost: if hidden
                || d.cost_appearance.is_some()
                || asset
                || !self.players.get(viewer).is_some_and(|p| p.hand.iter().any(|own| own.id == c.id))
            {
                None
            } else {
                Some(if self.free_printed_play(viewer, c) { 0 } else { self.effective_cost(c.controller, c) })
            },
            text: if hidden {
                None
            } else {
                Some(if self.text_blanked(c) { String::new() } else if let Some(original) = c.copy_original.as_ref().filter(|id| *id != &c.definition) {
                    format!("{}\n{}", d.text, card(original).text.lines().last().unwrap())
                } else { d.text.clone() })
            },
            icons: if hidden || asset {
                None
            } else {
                Some(
                    region
                        .map(|r| self.icons(c, r))
                        .unwrap_or_else(|| {let mut icons=d.permanent_icons;if kind==Some("attachment")&&!c.face_down&&!c.exhausted{icons.influence+=self.msbq03_influence(c);}icons}),
                )
            },
            defense: if hidden || asset || (!c.is_character() && !crate::plan_continuous::grants(c).iter().any(|g| matches!(g, crate::effect_plan::Grant::CombatDamageable {}))) {
                None
            } else {
                Some(
                    region
                        .map(|r| self.defense(c, r))
                        .unwrap_or(d.defense.unwrap_or(0)),
                )
            },
            damage: if hidden || asset {
                None
            } else {
                Some(c.damage)
            },
            wounds: if (hidden && !crate::batch4_plans::secret(c)) || asset {
                None
            } else {
                Some(c.wounds)
            },
            shield: if (hidden && !crate::batch4_plans::secret(c)) || asset {
                None
            } else {
                Some(c.shield)
            },
            // Board markers remain public even when the card's print is concealed.
            lock_markers: (!asset && (region.is_some() || kind == Some("attachment")) && c.lock_markers > 0)
                .then_some(c.lock_markers),
            color: if hidden { None } else { Some(d.color.clone()) },
            magic: if hidden { None } else { Some(if self.domains_suppressed(c) { String::new() } else { d.magic.clone() }) },
            used_once_per_game: if hidden || d.kind != "society" {
                None
            } else {
                self.society_usage(&c.id)
                    .filter(|used| !used.is_empty())
                    .map(|used| used.iter().cloned().collect())
            },
        }
    }
    pub fn view(&self, seat: usize) -> View {
        self.project(Some(seat))
    }
    pub(crate) fn project(&self, viewer: Option<usize>) -> View {
        // A public viewer controls no cards, including independent encounters.
        let seat = viewer.unwrap_or(usize::MAX);
        let player = viewer.map(|s| &self.players[s]);
        let (phase, step) = match &self.window {
            Some(Window::Prepare) => ("start", "prepare".into()),
            Some(Window::Draw) => ("start", "draw".into()),
            Some(Window::Action(team)) => ("action", format!("team:{team}")),
            Some(Window::Mobility) => ("confrontation", "mobility".into()),
            Some(Window::Before(r, c)) => (
                "confrontation",
                format!(
                    "region:{}:{}:before",
                    r,
                    ["investigation", "combat", "influence"][*c]
                ),
            ),
            Some(Window::After(r, c)) => (
                "confrontation",
                format!(
                    "region:{}:{}:after",
                    r,
                    ["investigation", "combat", "influence"][*c]
                ),
            ),
            Some(Window::Win(r, _)) => ("confrontation", format!("region:{r}:win")),
            Some(Window::End) => ("end", "end".into()),
            None => ("lobby", "lobby".into()),
        };
        let regions = self
            .regions
            .iter()
            .enumerate()
            .map(|(index, r)| {
                if r.vacant {
                    return RegionView {
                        current_subtypes: vec![],
                        time_markers: 0,
                        id: format!("empty-region:{index}"), index,
                        card_id: String::new(), name: "空位".into(),
                        threshold: 0, points: 0, destroyed: false, influence: [0, 0],
                        skip_confrontation: true, icons_by_team: [Icons::default(); 2],
                        characters: vec![],
                    };
                }
                let d = card(&r.card.definition);
                RegionView {
                    current_subtypes: {
                        let types = self.current_subtypes(&r.card);
                        if types == d.subtypes { vec![] } else { types }
                    },
                    time_markers: r.card.time_markers,
                    id: r.card.id.clone(),
                    index,
                    card_id: d.id.clone(),
                    name: d.name.clone(),
                    threshold: d.threshold.unwrap_or(0),
                    points: d.points.unwrap_or(0).saturating_sub(u32::from(r.destroyed)),
                    destroyed: r.destroyed,
                    influence: self.region_influence(r),
                    skip_confrontation: r.skip,
                    icons_by_team: {
                        let investigation = self.contest_counts(index, 0);
                        let combat = self.contest_counts(index, 1);
                        let influence = self.contest_counts(index, 2);
                        [0, 1].map(|team| Icons {
                            investigation: investigation[team],
                            combat: combat[team],
                            influence: influence[team],
                        })
                    },
                    characters: r
                        .cards
                        .iter()
                        .map(|c| self.card_view(c, seat, Some(index), None))
                        .collect(),
                }
            })
            .collect();
        View {
            choice_context: self.pending.as_ref().filter(|p| p.seat == seat).and_then(|p| match &p.resolution {
                ChoiceResolution::ActionDeclaration { draft, .. } => Some(ChoiceContext::ActionDeclaration { action: draft.action.clone() }),
                ChoiceResolution::Declare { declaration, .. } => {
                    let (_, c) = self.in_play(&declaration.source.card.id)?;
                    if declaration.ability.key == "mobility" {
                        Some(ChoiceContext::Move { instance_id: c.id.clone() })
                    } else {
                        (!c.face_down || c.controller == seat).then(|| ChoiceContext::Trigger {
                            instance_id: c.id.clone(), ability_id: declaration.ability.key.clone(),
                        })
                    }
                }
                ChoiceResolution::Frame { frame, choice: FrameChoice::MoveTarget { slot, .. } } =>
                    Some(ChoiceContext::Move { instance_id: frame.targets[*slot].id.clone() }),
                ChoiceResolution::Frame { frame, choice: FrameChoice::MoveSource | FrameChoice::MoveAndHide } =>
                    Some(ChoiceContext::Move { instance_id: frame.source.card.id.clone() }),
                _ => None,
            }),
            headquarters: self.bq095_views(seat),
            core_zones: self.core_zone_views(seat),
            room_id: self.room_id.clone(),
            invite_code: self.invite_code.clone(),
            version: self.version,
            mode: self.mode.clone(),
            status: self.status.clone(),
            you: viewer.map(player_id).unwrap_or_else(|| "spectator".into()),
            players: self
                .players
                .iter()
                .filter(|p| p.seat_kind != crate::matchmaking::SeatKind::Vacant)
                .map(|p| PlayerView {
                    is_bot: p.seat_kind == crate::matchmaking::SeatKind::Bot,
                    bot_difficulty: (p.seat_kind == crate::matchmaking::SeatKind::Bot)
                        .then_some(p.bot_difficulty),
                    grave_barrier: p.grave_barrier,
                honor: p.honor,
                    step_resources: self.step_resource_count(p.seat),
                    asset_used: p.asset_used,
                    id: player_id(p.seat),
                    seat: p.seat,
                    name: p.name.clone(),
                    team: self.team(p.seat),
                    deck_id: p.deck_id.clone(),
                    deck_name: p
                        .deck_snapshot
                        .as_ref()
                        .map(|d| d.name.clone())
                        .or_else(|| catalog::deck(&p.deck_id).map(|d| d.name.clone()))
                        .unwrap_or_default(),
                    ready: p.ready,
                    eliminated: p.eliminated,
                    hand_count: p.hand.len(),
                    deck_count: p.deck.len(),
                    score: self.player_score(p.seat),
                    destruction_markers: p.destruction_markers,
                })
                .collect(),
            first_team: self.first_team,
            active_team: self.active_team,
            priority_team: self.priority_team,
            turn: self.turn,
            phase: phase.into(),
            step,
            win_score: self.win_score(),
            team_win_scores: self.team_win_scores,
            winner_team: self.winner_team,
            regions,
            society_zones: self.society_views(seat),
            sealed_cards: self.sealed_cards.iter().map(|s| SealedCardView {
                card: self.sealed_card_view(&s.card, seat),
                host_id: s.host_id.clone(),
            }).collect(),
            attachments: self
                .attachments
                .iter()
                .filter(|a| self.attachment_host_valid(a))
                .map(|a| AttachmentView {
                    card: self.card_view(&a.card, seat, self.attachment_region(a), Some("attachment")),
                    host_id: a.host_id.clone(),
                })
                .collect(),
            private_deck_top: if player.is_some() && self.status == "playing"
                && !self.players[seat].eliminated
                && self.regions.iter().flat_map(|r| &r.cards).any(|c| {
                    c.controller == seat
                        && !c.face_down
                        && rules::definition(&c.definition)
                            .modifiers
                            .iter()
                            .any(|m| matches!(m, rules::StaticModifier::PeekOwnDeckTop))
                }) {
                self.players[seat]
                    .deck
                    .first()
                    .map(|c| self.card_view(c, seat, None, None))
            } else {
                None
            },
            private_inspections: viewer.map(|s| self.jc057_private_inspections(s)).unwrap_or_default(),
            hand: player.into_iter().flat_map(|p| &p.hand)
                .map(|c| self.card_view(c, seat, None, None))
                .collect(),
            revealed_hands: if viewer.is_none() { vec![] } else { match self.pending.as_ref().map(|p| &p.resolution) {
                Some(ChoiceResolution::Frame {
                    choice:
                        FrameChoice::RevealedHandDiscard {
                            seat: holder,
                            revealed,
                        },
                    ..
                }) => vec![RevealedHandView {
                    player_id: player_id(*holder),
                    cards: revealed
                        .iter()
                        .map(|c| self.card_view(c, seat, None, None))
                        .collect(),
                }],
                _ => self.mystic_revealed_hands(seat),
            } },
            assets: self
                .players
                .iter()
                .flat_map(|p| p.assets.iter())
                .map(|c| self.card_view(c, seat, None, Some("asset")))
                .collect(),
            graveyard: self
                .players
                .iter()
                .flat_map(|p| p.graveyard.iter())
                .map(|c| self.card_view(c, seat, None, None))
                .collect(),
            score_cards: self
                .players
                .iter()
                .flat_map(|p| p.score_cards.iter())
                .map(|c| self.card_view(c, seat, None, None))
                .collect(),
            stack: self
                .stack
                .iter()
                .map(|s| {
                    if let Some(frame) = &s.frame {
                        self.frame_view(frame, viewer.is_none(), s.deploy_region, s.label.clone(), "awaitingResponses")
                    } else {
                        StackView {
                            id: s.id.clone(),
                            label: s.label.clone(),
                            controller: player_id(s.controller),
                            region: s.deploy_region,
                            card_id: s.card.as_ref().filter(|c| viewer.is_some() || !c.face_down).map(|c| c.definition.clone()),
                            target_id: s.target.clone(),
                            ability_id: None,
                            targets: s.target.iter().cloned().collect(),
                            target_summaries: vec![],
                            resolution_state: "awaitingResponses".into(),
                        }
                    }
                })
                .chain(self.pending.iter().filter_map(|p| {
                    if let ChoiceResolution::Frame { frame, .. } = &p.resolution {
                        Some(self.frame_view(
                            frame, viewer.is_none(),
                            None,
                            format!("{}：结算中", card(&frame.source.card.definition).name),
                            "resolving",
                        ))
                    } else {
                        None
                    }
                }))
                .collect(),
            pending_choice: self
                .pending
                .as_ref()
                .filter(|p| p.seat == seat)
                .map(|p| {
                    if matches!(p.resolution, ChoiceResolution::Frame { choice: FrameChoice::BQ028InspectAttachments { .. }, .. }) {
                        self.blue_expansion_private_choice(p, seat)
                    } else if matches!(p.resolution, ChoiceResolution::Frame { choice: FrameChoice::WM044Inspection { .. } | FrameChoice::WM057Inspection { .. }, .. }) {
                        self.wm044_private_choice(p, seat)
                    } else if matches!(p.resolution, ChoiceResolution::Frame { choice: FrameChoice::JC062Inspection { .. }, .. }) {
                        self.jc062_private_choice(p, seat)
                    } else if matches!(p.resolution, ChoiceResolution::Frame { choice: FrameChoice::JZ46InspectHidden { .. }, .. }) {
                        self.jz46_private_choice(p, seat)
                    } else if matches!(p.resolution, ChoiceResolution::Frame { choice: FrameChoice::JC057InspectHand { .. }, .. }) {
                        self.jc057_private_choice(p, seat)
                    } else {
                        let mut prompt = p.choice.clone();
                        if let ChoiceResolution::Frame { choice: FrameChoice::PlanSearch { inspected_ids, .. }, .. } = &p.resolution {
                            prompt.preview_cards = inspected_ids.iter().filter_map(|id| self.players[seat].deck.iter().find(|c| c.id == *id))
                                .map(|c| self.card_view(c, seat, None, None)).collect();
                        }
                        prompt
                    }
                }),
            waiting_choice: self.pending.as_ref().map(|p| WaitingChoice {
                player_id: player_id(p.seat),
                kind: p.choice.kind.clone(),
                title: if viewer.is_none() { "正在选择".into() } else if p.seat != seat && p.choice.kind == "actionDeclaration" { "正在声明行动".into() } else { p.choice.title.clone() },
            }),
            legal_actions: viewer.map(|s| self.legal_actions(s)).unwrap_or_default(),
            log: self.log.clone(),
            chronicle: (self.status == "finished").then(|| self.chronicle.clone()),
            versions: self.versions.clone(),
            your_deck: player.and_then(|p| p.deck_snapshot.clone().or_else(|| crate::deck::preset(&p.deck_id).ok())),
            world_deck_count: self.world.len(),
        }
    }
    pub fn legal_actions(&self, seat: usize) -> Vec<LegalAction> {
        if let Some(p) = &self.pending {
            let mut actions=if p.seat == seat {
                vec![LegalAction { amount_range: if matches!(p.resolution,ChoiceResolution::Frame {choice:FrameChoice::XG20Number,..}) {Some(AmountRange{min:0,max:u32::MAX})} else {None},
                    action: Action {
                        amount: matches!(p.resolution,ChoiceResolution::Frame {choice:FrameChoice::XG20Number,..}).then_some(0),
                        option: matches!(p.resolution,ChoiceResolution::Frame {choice:FrameChoice::GuessCost,..}).then(|| "0".into()),
                        kind: "choose".into(),
                        choice_id: Some(p.choice.id.clone()),
                        ..Action::default()
                    },
                    id: format!("choose:{}", p.choice.id),
                    label: "确认选择".into(),
                    description: None,
                    source_zone_id: None,
                }]
            } else {
                vec![]
            };
            actions.extend(self.jc057_inspection_actions(seat).into_iter().map(|(action,label)|LegalAction{amount_range:None,id:serde_json::to_string(&action).unwrap(),source_zone_id:None,action,label,description:None}));
            return actions;
        }
        self.legal_actions_matching(seat, |_| true).collect()
    }
    fn legal_actions_matching(&self, seat: usize, include: fn(&Action) -> bool) -> impl Iterator<Item = LegalAction> + '_ {
        let mut candidates = self.jc057_inspection_actions(seat);
        if self.status == "lobby" {
            candidates.push((
                Action::new("ready"),
                if self.players[seat].ready {
                    "取消准备"
                } else {
                    "准备"
                }
                .into(),
            ));
            for deck in &catalog::catalog().decks {
                candidates.push((
                    Action {
                        option: Some(deck.id.clone()),
                        ..Action::new("deck")
                    },
                    format!("选择牌组：{}", deck.name),
                ));
            }
            if seat == 0 {
                candidates.push((Action::new("start"), "开始游戏".into()));
                candidates.push((Action { option: Some("encounters".into()), ..Action::new("start") }, "启用遭遇并开始".into()));
            }
        } else if self.status == "finished" {
            if seat == 0 {
                candidates.push((Action::new("restart"), "重新开局".into()));
                candidates.push((Action { option: Some("encounters".into()), ..Action::new("restart") }, "启用遭遇并重新开局".into()));
            }
        } else if self.can_fast(seat) {
            if !self.passed.contains(&seat) {
                candidates.push((Action::new("pass"), "让过".into()));
            }
            candidates.push((Action::new("privilege"), "先手特权（支付1）".into()));
            for c in self.bq095_self_grave_sources(seat).into_iter().filter(|c|c.definition=="CQ14"){candidates.push((Action{card_id:Some(c.id.clone()),..Action::new("play")},"墓地重打盖罗涅的召令".into()));}
            for c in self.bq095_self_grave_sources(seat).into_iter().filter(|c| crate::plan_exec::grave_play_only(&c.definition)) {
                candidates.extend(self.rule_action_candidates(seat, c, None, "play", false));
            }
            let board = self
                .regions
                .iter()
                .enumerate()
                .flat_map(|(r, region)| region.cards.iter().map(move |c| (r, c)))
                .collect::<Vec<_>>();
            for c in &self.players[seat].hand {
                let d = card(&c.definition);
                if c.definition=="CQ12" {for r in self.cq12_regions(seat){candidates.push((Action{card_id:Some(c.id.clone()),ability_id:Some(crate::cq12::OMEN.into()),region:Some(r),..Action::new("activate")},"盖罗涅先兆：占场地区生成邪教徒".into()));}}
                if c.definition=="XQ19"&&self.can_standard(seat){candidates.push((Action{card_id:Some(c.id.clone()),ability_id:Some(crate::import20_entropy::HAND.into()),..Action::new("activate")},"熵力化身手牌行动0：四时间标志，放置进地区一".into()));}
                if let Some(hand) = crate::import20_contest::hand_ability(&c.definition).filter(|_| self.can_standard(seat)) {
                    candidates.push((Action { card_id: Some(c.id.clone()), ability_id: Some(hand.key), ..Action::new("activate") }, hand.label));
                }
                if c.definition == "BQ032" && self.can_standard(seat) {
                    candidates.push((Action { card_id: Some(c.id.clone()), ability_id: Some(crate::batch4_vampire_contest::HAND.into()), ..Action::new("activate") }, "宴会司仪手牌行动：支付2并弃自身".into()));
                }
                if self.can_standard(seat) {
                    candidates.push((
                        Action {
                            card_id: Some(c.id.clone()),
                            ..Action::new("asset")
                        },
                        format!("{} 建立资产", d.name),
                    ));
                }
                if d.kind == "character" {
                    let entry = self.entry_action(c, "deploy");
                    let staged = entry.is_some();
                    if let Some(entry) = entry {
                        candidates.push(entry);
                    } else if self.enters_with_chaos(c) {
                        candidates.push((Action { card_id: Some(c.id.clone()), ..Action::new("deploy") }, format!("派遣 {}（混乱：随机地区）", d.name)));
                    }
                    for r in 0..self.regions.len() {
                        if !self.region_live(r) { continue; }
                        for kind in ["deploy", "conceal"] {
                            if kind == "deploy" && (staged || self.enters_with_chaos(c)) { continue; }
                            candidates.push((
                                Action {
                                    card_id: Some(c.id.clone()),
                                    region: Some(r),
                                    ..Action::new(kind)
                                },
                                format!(
                                    "{} {} → {}{}",
                                    if kind == "deploy" {
                                        "派遣"
                                    } else {
                                        "秘密派遣"
                                    },
                                    d.name,
                                    card(&self.regions[r].card.definition).name,
                                    if kind == "conceal" && self.secret_deploy_cost(seat, r) != 1 {
                                        format!("（费用：支付{}）", self.secret_deploy_cost(seat, r))
                                    } else { String::new() }
                                ),
                            ));
                        }
                    }
                } else if d.kind == "spell" || d.kind == "attachment" || crate::catalog::has_kind(d,"task") {
                    candidates.extend(self.rule_action_candidates(seat, c, None, "play", false));
                }
            }
            if self.can_standard(seat) {
                for c in &self.players[seat].assets { if c.definition=="BQ057" {
                    for r in 0..self.regions.len() { if self.region_live(r) {
                        candidates.push((Action {card_id:Some(c.id.clone()),ability_id:Some(crate::import20_tax_ban::ASSET.into()),region:Some(r),..Action::new("activate")},format!("皮特：支付名誉3，从资产区进场至地区{}",r+1)));
                    }}
                }}
                for c in self.players[seat].assets.iter().filter(|c| self.plays_from_assets(seat, c)) {
                    candidates.extend(self.rule_action_candidates(seat, c, None, "play", false));
                }
                if self.omega_can_play_assets(seat) { for c in &self.players[seat].assets {
                    if self.omega_asset_play(seat, c).is_none() { continue; }
                    if let Some(entry) = self.entry_action(c, "deploy") { candidates.push(entry); continue; }
                    if rules::definition(&c.definition).traits.chaos||self.msbq02_chaos(c)||self.wm031_chaos(c) {
                        candidates.push((Action { card_id: Some(c.id.clone()), ..Action::new("deploy") }, format!("资产正面打出 {}（混乱）", card(&c.definition).name)));
                    } else { for r in 0..self.regions.len() { if self.region_live(r) {
                        candidates.push((Action { card_id: Some(c.id.clone()), region: Some(r), ..Action::new("deploy") }, format!("资产正面打出 {} → 地区{}", card(&c.definition).name,r+1)));
                    } } }
                }
                }
                for s in &self.sealed_cards {
                    if self.sealed_play_source(seat, s).is_none() { continue; }
                    let c = &s.card;
                    if let Some(entry) = self.entry_action(c, "deploy") { candidates.push(entry); continue; }
                    let chaos = rules::definition(&c.definition).traits.chaos || self.msbq02_chaos(c) || self.wm031_chaos(c);
                    let regions = if chaos { vec![None] } else { (0..self.regions.len()).map(Some).collect() };
                    for region in regions {
                        candidates.push((Action { card_id: Some(c.id.clone()), region, ..Action::new("deploy") },
                            format!("封印区正面打出 {}", card(&c.definition).name)));
                    }
                }
                for c in self.grave_character_candidates(seat) {
                    if c.definition == "JZ51" && c.owner==seat { candidates.push((Action {card_id:Some(c.id.clone()),ability_id:Some(crate::batch4_wendigo::GRAVE.into()),..Action::new("activate")},"温迪戈墓地行动：封印三张无名尸体".into())); }
                    if !c.is_character()
                        || !self.can_play_grave_character(seat, c)
                    {
                        continue;
                    }
                    if let Some(entry) = self.entry_action(c, "deploy") { candidates.push(entry); continue; }
                    if rules::definition(&c.definition).traits.chaos||self.msbq02_chaos(c)||self.wm031_chaos(c) {
                        candidates.push((Action { card_id: Some(c.id.clone()), ..Action::new("deploy") }, format!("墓地正面打出 {}（混乱：随机地区）", card(&c.definition).name)));
                        continue;
                    }
                    for r in 0..self.regions.len() {
                        if !self.region_live(r) { continue; }
                        candidates.push((
                            Action {
                                card_id: Some(c.id.clone()),
                                region: Some(r),
                                ..Action::new("deploy")
                            },
                            format!(
                                "墓地正面打出 {} → {}",
                                card(&c.definition).name,
                                card(&self.regions[r].card.definition).name
                            ),
                        ));
                    }
                }
            }
            for c in &self.players[seat].hand {
                if crate::plan_exec::event_plan(&c.definition, crate::effect_plan::Activation::Hand).is_some() {
                    candidates.extend(self.rule_action_candidates(seat, c, None, "activate", false));
                }
            }
            for c in self.bq095_self_grave_sources(seat) {
                if crate::plan_exec::event_plan(&c.definition, crate::effect_plan::Activation::GraveAction).is_some() {
                    candidates.extend(self.rule_action_candidates(seat, c, None, "activate", false));
                }
            }
            for (r, district) in self.regions.iter().enumerate().filter(|(_, r)| !r.vacant) {
                if crate::plan_exec::event_plan(&district.card.definition, crate::effect_plan::Activation::PublicAction).is_some() {
                    candidates.extend(self.rule_action_candidates(seat, &district.card, Some(r), "activate", false));
                }
            }
            candidates.extend(self.cq15_actions(seat));
            for (r, c) in &board {
                if c.controller != seat && !(c.definition == "XQ22" && !c.face_down) && !self.wm057_borrow_available(seat,c) && crate::plan_exec::event_plan(&c.definition, crate::effect_plan::Activation::PublicAction).is_none() {
                    continue;
                }
                for (provider, grant) in self.granted_actions(c, *r) {
                    let action = Action { card_id: Some(c.id.clone()), ability_id: Some(grant.key.clone()), ..Action::new("activate") };
                    if grant.targets.is_empty() {
                        candidates.push((action, grant.label.clone()));
                    } else {
                        let spec = rules::definition(&provider.definition).abilities.iter().find(|a| a.key == grant.key).unwrap();
                        for target in self.binding_options(seat, &self.source_snapshot(c, Some(*r)), &spec.targets[0]) {
                            candidates.push((Action { target_id: Some(target.id), ..action.clone() }, format!("{} → {}", grant.label, target.label)));
                        }
                    }
                }
                if c.face_down {
                    if crate::tentacle::generated(c) { continue; }
                    candidates.push(self.entry_action(c, "reveal").unwrap_or_else(|| (
                        Action { card_id: Some(c.id.clone()), ..Action::new("reveal") },
                        format!("现身 {}", c.name()),
                    )));
                    if c.definition == "JC041" {
                        candidates.extend(self.rule_action_candidates(seat, c, Some(*r), "activate", false));
                    }
                } else if c.controller != seat && c.definition=="WM057" {
                    candidates.push((Action {card_id:Some(c.id.clone()),ability_id:Some(crate::import20_broker::ACT.into()),..Action::new("activate")},"借用信息掮客：本人隐秘，支付2并横置原牌进行隐秘对抗".into()));
                } else {
                    candidates.extend(self.rule_action_candidates(seat, c, Some(*r), "activate", false));
                }
            }
            for attachment in &self.attachments {
                let c = &attachment.card;
                if (c.controller != seat && !self.wm063_borrow(seat,c) && crate::plan_exec::event_plan(&c.definition, crate::effect_plan::Activation::PublicAction).is_none())
                    || !rules::definition(&c.definition)
                        .abilities
                        .iter()
                        .any(|ability| ability.activation_only)
                {
                    continue;
                }
                if self.attachment_host_valid(attachment) {
                    candidates.extend(self.rule_action_candidates(
                        seat,
                        c,
                        self.attachment_region(attachment),
                        "activate", false,
                    ));
                }
            }
            if let Some(c) = &self.players[seat].society_zone.card {
                candidates.extend(self.rule_action_candidates(seat, c, None, "activate", false));
            }
        }
        for c in self.core_zones.iter().filter(|z| z.owner == seat).filter_map(|z| z.card.as_ref()) {
            if let Some(entry) = self.entry_action(c, "deploy") {
                candidates.push(entry);
            } else {
                let regions = if self.msbq02_chaos(c) { vec![None] } else { (0..self.regions.len()).map(Some).collect() };
                for region in regions {
                    let dest = region.map_or_else(|| "随机地区".into(), |r| format!("地区{}", r + 1));
                    candidates.push((Action { card_id: Some(c.id.clone()), region, ..Action::new("deploy") },
                        format!("派遣核心 {} → {dest}", c.name())));
                }
            }
        }
        candidates.extend(self.cq27_actions(seat));
        candidates.extend(self.xq35_actions(seat));
        candidates.extend(self.xg25_sealed_actions(seat));
        candidates.into_iter()
            .filter(move |(action, _)| include(action))
            .filter_map(move |(action, label)| {
                let mut trial = self.clone();
                if trial.apply_inner(seat, action.clone()).is_ok() {
                    let id = serde_json::to_string(&action).unwrap();
                    Some(LegalAction {
                        amount_range: self.activation_amount_range(&action),
                        source_zone_id: self.society_source_zone(action.card_id.as_deref()),
                        action,
                        id,
                        label,
                        description: None,
                    })
                } else {
                    None
                }
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn published_deploy_reveal_play_and_activate_preserve_first_payload_error() {
        use crate::unit_support as u;
        for (kind, expected) in [
            ("deploy", "热夜额外费用或角色行动含无关载荷"),
            ("reveal", "热夜额外费用或角色行动含无关载荷"),
            ("play", "BQ048须明确选择模式"),
            ("activate", "BQ046普通行动须使用印刷行动键；不能直接免费发动核心"),
        ] {
            let mut g = u::game();
            let id = match kind {
                "deploy" => { u::fund(&mut g, 0, "JC029", 4); u::held(&mut g, "BQ034", 0) }
                "reveal" => {
                    u::fund(&mut g, 0, "JC029", 4);
                    let id = u::field(&mut g, "BQ034", 0);
                    g.board_mut(&id).unwrap().face_down = true;
                    id
                }
                "play" => {
                    let core = g.make_core("BQ046", 0);
                    g.core_zones.push(crate::core_zone::CoreZone { owner: 0, definition: "BQ046".into(), rest: 0, card: Some(core) });
                    u::fund(&mut g, 0, "JC042", 2);
                    u::held(&mut g, "BQ048", 0)
                }
                _ => { g.players[0].honor = 2; u::field(&mut g, "BQ046", 0) }
            };
            let actions = g.legal_actions(0);
            let action = actions.iter().map(|entry| &entry.action)
                .find(|a| a.kind == kind && a.card_id.as_deref() == Some(id.as_str())).unwrap().clone();
            let original = serde_json::to_string(&g).unwrap();
            let mut invalid = action.clone();
            invalid.bottom = Some(vec![]);
            assert_eq!(g.apply(0, invalid).unwrap_err(), expected, "{kind}");
            assert_eq!(serde_json::to_string(&g).unwrap(), original);
            assert_eq!(serde_json::to_value(g.legal_actions(0)).unwrap(), serde_json::to_value(actions).unwrap());
            g.apply(0, action).unwrap();
        }
    }

    fn game(mode: &str) -> Game {
        let mut g = Game::new(
            "test".into(),
            "INVITE".into(),
            mode.into(),
            "A".into(),
            "watchers".into(),
            7323,
        )
        .unwrap();
        for seat in 1..g.capacity() {
            g.join(
                format!("P{seat}"),
                ["watchers", "hunters", "keepers", "reclaimers"][seat].into(),
            )
            .unwrap();
        }
        for p in &mut g.players {
            p.ready = true;
        }
        g.apply(0, Action::new("start")).unwrap();
        while let Some(p) = g.pending.clone() {
            g.apply(
                p.seat,
                Action {
                    choice_id: Some(p.choice.id),
                    selected: Some(vec![]),
                    ..Action::new("choose")
                },
            )
            .unwrap();
        }
        g.first_team = 0;
        g.begin_window(Window::Action(0));
        g
    }
    fn board(g: &mut Game, id: &str, seat: usize, region: usize) -> String {
        let c = g.make_card(id, seat);
        let instance = c.id.clone();
        g.regions[region].cards.push(c);
        instance
    }
    fn hand(g: &mut Game, id: &str, seat: usize) -> String {
        let c = g.make_card(id, seat);
        let instance = c.id.clone();
        g.players[seat].hand.push(c);
        instance
    }
    fn resource(g: &mut Game, seat: usize, color: &str, amount: usize) {
        for _ in 0..amount {
            let c = g.make_card(color, seat);
            g.players[seat].assets.push(c);
        }
    }
    fn region_effect_fixture(g: &mut Game, definition: &str) {
        let c = g.make_card(definition, 0);
        let source = g.source_snapshot(&c, None);
        let spec = rules::definition(definition).abilities[0].clone();
        if !spec.modes.is_empty() {
            g.declare_trigger(Declaration {
                actor: 0,
                source,
                ability: spec,
            })
            .unwrap();
        } else {
            let frame = g.make_frame(0, source, &spec, vec![], vec![], None);
            g.effects.push_back(Effect::Frame {
                frame: Box::new(frame),
            });
        }
    }
    fn move_fixture(g: &mut Game, target: &str, region: usize) {
        // Explicit operation fixture; no character is granted an invented ability.
        g.move_on_board_instance(target, region);
    }
    fn pass_stack(g: &mut Game) {
        let mut n = 0;
        while !g.stack.is_empty() && g.pending.is_none() {
            n += 1;
            assert!(n < 100);
            let seat = g
                .living(g.priority_team)
                .into_iter()
                .find(|s| !g.passed.contains(s))
                .unwrap();
            g.apply(seat, Action::new("pass")).unwrap();
        }
    }
    fn select(g: &mut Game, selected: Vec<String>) {
        let p = g.pending.clone().unwrap();
        g.apply(
            p.seat,
            Action {
                choice_id: Some(p.choice.id),
                selected: Some(selected),
                ..Action::new("choose")
            },
        )
        .unwrap();
    }
    fn accept(g: &mut Game) {
        select(g, vec!["accept".into()]);
        pass_stack(g);
    }
    #[test]
    fn catalog_is_restricted_real_complete_and_decks_are_legal() {
        let c = catalog::catalog();
        crate::unit_support::assert_current_serial_catalog();
        let active = c
            .cards
            .iter()
            .map(|d| d.id.clone())
            .collect::<BTreeSet<_>>();
        assert_eq!(
            active,
            rules::definitions()
                .keys()
                .filter(|id| c.cards.iter().any(|card| card.id == **id))
                .cloned()
                .collect::<BTreeSet<_>>()
        );
        assert!(active.contains("DQJC116"));
        assert_eq!(c.decks.len(), 13);
        for id in ["JC012", "JC025", "JC039", "JC053", "XQ39"] {
            assert!(c.decks[9..].iter().any(|d| d.cards.iter().any(|e| e.card_id == id)));
        }
        for deck in &c.decks {
            let draft = crate::deck::preset(&deck.id).unwrap();
            assert_eq!(deck.card_count, 50);
            assert_eq!(draft.cards.iter().map(|x| x.count).sum::<usize>(), 50);
            if deck.id == "keepers" {
                assert_eq!(
                    deck.cards
                        .iter()
                        .find(|e| e.card_id == "JC125")
                        .unwrap()
                        .count,
                    14
                );
            }
            for e in &deck.cards {
                assert!(e.card_id == "JC125" || e.count <= 3);
                assert_ne!(card(&e.card_id).kind, "region");
            }
        }
        assert_eq!(card("LC23").unique, true);
        assert!(card("JC125").text.contains("数量没有限制"));
        let expected = (107..=116)
            .map(|n| (format!("DQJC{n}"), 1))
            .collect::<BTreeMap<_, _>>();
        assert_eq!(
            c.world
                .iter()
                .map(|e| (e.card_id.clone(), e.count))
                .collect::<BTreeMap<_, _>>(),
            expected
        );
        let mut g = game("duel");
        let mut actual = BTreeMap::new();
        for card in g.regions.iter().map(|r| &r.card).chain(g.world.iter()) {
            *actual.entry(card.definition.clone()).or_insert(0) += 1;
        }
        assert_eq!(actual, expected);
        let before = serde_json::to_string(&g).unwrap();
        assert!(std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            g.make_card("unreviewed-world-card", 0)
        }))
        .is_err());
        assert_eq!(serde_json::to_string(&g).unwrap(), before);
    }
    #[test]
    fn asset_view_shows_print_without_character_stats() {
        let mut g = game("duel");
        let id = hand(&mut g, "JC097", 0);
        g.apply(0, Action { card_id: Some(id), ..Action::new("asset") }).unwrap();
        for seat in 0..2 {
            let v = &g.view(seat).assets[0];
            assert_eq!(v.card_id.as_deref(), Some("JC097"));
            assert_eq!(v.name, card("JC097").name);
            assert_eq!(v.text.as_ref(), Some(&card("JC097").text));
            assert!(v.cost.is_none() && v.icons.is_none() && v.defense.is_none() && v.wounds.is_none());
        }
    }

    #[test]
    fn xg06_view_offers_one_optional_trigger_before_domain_selection() {
        let mut g = game("duel");
        resource(&mut g, 0, "JC001", 2);
        let id = hand(&mut g, "XG06", 0);
        let play = g.view(0).legal_actions.into_iter()
            .find(|a| a.action.kind == "play" && a.action.card_id.as_ref() == Some(&id)).unwrap();
        g.apply(0, play.action).unwrap();
        pass_stack(&mut g);
        let choice = g.view(0).pending_choice.unwrap();
        assert_eq!(choice.kind, "trigger");
        assert_eq!(choice.allow_decline, Some(true));
        assert_eq!(choice.options.len(), 1);
        assert_eq!(choice.options[0].id, "accept");
        select(&mut g, vec!["accept".into()]);
        pass_stack(&mut g);
        assert!(g.view(0).pending_choice.unwrap().options.len() > 1);
    }

    #[test]
    fn palace_cannot_play_a_stealth_character_sealed_on_own_society() {
        let mut g = game("duel");
        board(&mut g, "BQ100", 0, 0);
        resource(&mut g, 0, "JC097", 5);
        for definition in ["JC097", "JC125"] {
            let c = g.make_card(definition, 0);
            g.seal_card_on_valid_host(c, 0, "society:p0");
        }
        let deploy = |i: usize| Action {
            card_id: Some(g.sealed_cards[i].card.id.clone()), region: Some(0), ..Action::new("deploy")
        };
        let stealth = deploy(0);
        let ordinary = deploy(1);
        let legal = g.view(0).legal_actions;
        assert!(!legal.iter().any(|a| a.action.card_id == stealth.card_id));
        assert!(legal.iter().any(|a| a.action == ordinary));
        assert_eq!(g.apply(0, stealth).unwrap_err(), "隐匿角色不能正面打出");
        g.apply(0, ordinary).unwrap();
    }

    #[test]
    fn spectator_sees_public_cards_but_no_hand_hidden_print_or_deck_top() {
        let mut g = game("teams");
        board(&mut g, "LC01", 0, 1);
        resource(&mut g, 0, "LC01", 1);
        let source = hand(&mut g, "JC104", 0);
        g.apply(0, Action { card_id: Some(source), region: Some(0), ..Action::new("conceal") }).unwrap();
        assert!(g.view(0).private_deck_top.is_some());
        let room = crate::room::RoomEnvelope::from_game(g);
        let public = room.spectator_view(123);
        let text = serde_json::to_string(&public).unwrap();
        assert_eq!(public.regions[1].characters[0].card_id.as_deref(), Some("LC01"));
        assert_eq!(public.assets[0].card_id.as_deref(), Some("LC01"));
        assert_eq!(public.regions[0].characters[0].name, "暗藏者");
        assert!(!text.contains("JC104") && !text.contains("占卜师"));
        assert!(public.private_deck_top.is_none() && public.private_inspections.is_empty());
        assert!(public.hand.is_empty() && public.revealed_hands.is_empty() && public.your_deck.is_none());
        assert!(public.legal_actions.is_empty() && !public.can_pause && public.practice.is_none());
        for p in &room.players {
            assert_eq!(public.players[p.seat].hand_count, p.hand.len());
            for c in p.hand.iter().chain(p.deck.first()) {
                assert!(!text.contains(&c.definition));
                assert!(!text.contains(&format!("\"{}\"", c.id)));
            }
        }
    }
    #[test]
    fn hidden_information_projection_and_reveal_identity() {
        let mut g = game("teams");
        resource(&mut g, 0, "JC125", 4);
        let id = board(&mut g, "LC23", 0, 1);
        g.board_mut(&id).unwrap().face_down = true;
        for viewer in [1, 2, 3] {
            let v = g.view(viewer);
            let c = &v.regions[1].characters[0];
            assert_eq!(c.name, "暗藏者");
            assert!(
                c.card_id.is_none()
                    && c.text.is_none()
                    && c.cost.is_none()
                    && c.icons.is_none()
                    && c.color.is_none()
                    && c.magic.is_none()
            );
            assert_eq!(v.hand.len(), 6);
            assert_eq!(v.hand[0].owner, player_id(viewer));
        }
        assert_eq!(g.icons(g.board(&id).unwrap().1, 1).influence, 1);
        g.board_mut(&id).unwrap().exhausted = true;
        g.apply(
            0,
            Action {
                card_id: Some(id.clone()),
                ..Action::new("reveal")
            },
        )
        .unwrap();
        assert!(g.board(&id).is_none());
        pass_stack(&mut g);
        let c = &g.regions[1].cards[0];
        assert_ne!(c.id, id);
        assert!(c.exhausted);
        assert!(!c.face_down);
    }
    #[test]
    fn next_batch_owl_uses_controller_mind_two_and_temporary_icons_only() {
        assert_eq!(card("JC001").cost, 1);
        assert_eq!(card("JC001").loyalty, vec!["黄色"]);
        assert_eq!(card("JC001").subtypes, vec!["鸟", "魔宠"]);
        let mut g = game("teams");
        let owl = board(&mut g, "JC001", 1, 2);
        g.board_mut(&owl).unwrap().controller = 0;
        resource(&mut g, 1, "JC003", 2); // Owner assets grant no controller condition.
        assert_eq!(g.icons(g.board(&owl).unwrap().1, 2).investigation, 0);
        resource(&mut g, 0, "JC003", 1);
        assert_eq!(g.icons(g.board(&owl).unwrap().1, 2).investigation, 0);
        resource(&mut g, 0, "JC003", 1);
        for a in &mut g.players[0].assets {
            a.exhausted = true;
        }
        assert_eq!(
            g.icons(g.board(&owl).unwrap().1, 2),
            Icons {
                investigation: 1,
                combat: 0,
                influence: 1
            }
        );
        g.first_team = 1;
        assert_eq!(g.icons(g.board(&owl).unwrap().1, 2), Icons::default());
        g.first_team = 0;
        g.board_mut(&owl).unwrap().face_down = true;
        for viewer in [1, 2, 3] {
            let v = g.view(viewer);
            let c = v.regions[2]
                .characters
                .iter()
                .find(|c| c.instance_id == owl)
                .unwrap();
            assert!(c.card_id.is_none() && c.icons.is_none() && c.name == "暗藏者");
        }
        assert_eq!(
            g.view(0).regions[2]
                .characters
                .iter()
                .find(|c| c.instance_id == owl)
                .unwrap()
                .card_id
                .as_deref(),
            Some("JC001")
        );
        let saved = serde_json::to_string(&g).unwrap();
        let mut g: Game = serde_json::from_str(&saved).unwrap();
        assert_eq!(
            g.icons(g.board(&owl).unwrap().1, 2),
            Icons {
                influence: 1,
                ..Icons::default()
            }
        );
        g.board_mut(&owl).unwrap().face_down = false;
        g.board_mut(&owl).unwrap().exhausted = true;
        assert_eq!(g.icons(g.board(&owl).unwrap().1, 2), Icons::default());
    }
    #[test]
    fn next_batch_owl_equipment_host_predicate_blocks_without_blocking_other_targets() {
        let mut g = game("duel");
        let owl = board(&mut g, "JC001", 0, 0);
        let equipment = g.make_card("BQ022", 0);
        let source = g.source_snapshot(&equipment, None);
        let mut host = rules::definition("BQ022")
            .attachment
            .as_ref()
            .unwrap()
            .host
            .clone();
        // Explicit primitive fixture: relax BQ022's Human/Vampire restriction solely
        // to isolate equipment immunity. The published BQ022 definition stays exact.
        host.subtypes_any.clear();
        assert!(!g.valid_binding(0, &source, &host, &owl));
        let spell = g.make_card("XQ03", 0);
        let snapshot = g.source_snapshot(&spell, None);
        let target = &rules::definition("XQ03").abilities[0].targets[0];
        assert!(g.valid_binding(0, &snapshot, target, &owl));
        let ordinary = board(&mut g, "JC125", 0, 0);
        assert!(g.valid_binding(0, &source, &host, &ordinary));
        let equipment_id = hand(&mut g, "BQ022", 0);
        resource(&mut g, 0, "JC125", 1);
        let actions = g.view(0).legal_actions;
        assert!(!actions.iter().any(|a| a.action.kind == "play"
            && a.action.card_id.as_deref() == Some(equipment_id.as_str())
            && a.action.target_id.as_deref() == Some(owl.as_str())));
        assert!(actions.iter().any(|a| a.action.kind == "play"
            && a.action.card_id.as_deref() == Some(equipment_id.as_str())
            && a.action.target_id.as_deref() == Some(ordinary.as_str())));
    }
    #[test]
    fn next_batch_skeleton_deploy_pays_four_and_enter_targets_all_sides_in_same_region() {
        assert_eq!(card("BQ083").cost, 4);
        assert_eq!(card("BQ083").loyalty, vec!["黑色", "黑色", "黑色"]);
        assert_eq!(card("BQ083").society, card("JC085").society);
        let mut g = game("teams");
        let victims = (0..4)
            .map(|seat| board(&mut g, "JC125", seat, 2))
            .collect::<Vec<_>>();
        let outside = board(&mut g, "JC125", 3, 3);
        let hidden = board(&mut g, "JC125", 1, 2);
        g.board_mut(&hidden).unwrap().face_down = true;
        let friendly_barrier = board(&mut g, "JZ08", 1, 2);
        let protected = board(&mut g, "JZ08", 2, 2);
        assert!(!g.is_enemy(0, g.board(&friendly_barrier).unwrap().1));
        assert!(g.is_enemy(0, g.board(&protected).unwrap().1));
        resource(&mut g, 0, "JC085", 3);
        resource(&mut g, 0, "JC125", 1);
        let source = hand(&mut g, "BQ083", 0);
        g.apply(
            0,
            Action {
                card_id: Some(source.clone()),
                region: Some(2),
                ..Action::new("deploy")
            },
        )
        .unwrap();
        assert_eq!(g.resources(0), 0);
        assert!(g.board(&source).is_none());
        assert_eq!(g.view(3).stack.last().unwrap().region, Some(2));
        pass_stack(&mut g);
        let new_source = g.regions[2]
            .cards
            .iter()
            .find(|c| c.definition == "BQ083")
            .unwrap()
            .id
            .clone();
        assert_ne!(new_source, source);
        let options = &g.pending.as_ref().unwrap().choice.options;
        for id in victims.iter().chain([&new_source, &friendly_barrier]) {
            assert!(options.iter().any(|o| o.id == *id));
        }
        for id in [&outside, &hidden, &protected] {
            assert!(!options.iter().any(|o| o.id == *id));
        }
        let saved = serde_json::to_string(&g).unwrap();
        let mut g: Game = serde_json::from_str(&saved).unwrap();
        select(&mut g, vec![victims[3].clone()]);
        assert!(g.board(&victims[3]).is_some()); // The trigger is respondable, never immediate.
        assert_eq!(
            g.stack.last().unwrap().frame.as_ref().unwrap().targets[0].id,
            victims[3]
        );
        pass_stack(&mut g);
        assert!(g.board(&victims[3]).is_none());
        assert_eq!(g.players[3].graveyard.last().unwrap().definition, "JC125");
        assert_eq!(g.resources(0), 0);
        assert!(g.board(&new_source).is_some());
    }
    #[test]
    fn next_batch_skeleton_cannot_deploy_without_loyalty_and_hidden_deploy_does_not_trigger() {
        let mut g = game("duel");
        resource(&mut g, 0, "JC125", 4);
        let source = hand(&mut g, "BQ083", 0);
        let victim = board(&mut g, "JC125", 1, 0);
        let before = serde_json::to_string(&g).unwrap();
        assert!(g
            .apply(
                0,
                Action {
                    card_id: Some(source.clone()),
                    region: Some(0),
                    ..Action::new("deploy")
                }
            )
            .unwrap_err()
            .contains("忠诚"));
        assert_eq!(serde_json::to_string(&g).unwrap(), before);
        g.apply(
            0,
            Action {
                card_id: Some(source),
                region: Some(0),
                ..Action::new("conceal")
            },
        )
        .unwrap();
        assert!(g.pending.is_none() && g.stack.is_empty() && g.board(&victim).is_some());
        assert_eq!(g.resources(0), 3);
        assert!(g.regions[0]
            .cards
            .iter()
            .any(|c| c.definition == "BQ083" && c.face_down));
    }
    #[test]
    fn next_batch_skeleton_trigger_can_decline_and_revalidates_after_target_or_source_hides() {
        for hide_source in [false, true] {
            let mut g = game("duel");
            let victim = board(&mut g, "JC125", 1, 0);
            resource(&mut g, 0, "JC085", 4);
            resource(&mut g, 1, "JC063", 4);
            let killer = hand(&mut g, "BQ083", 0);
            let chase = hand(&mut g, "JC063", 1);
            g.apply(
                0,
                Action {
                    card_id: Some(killer),
                    region: Some(0),
                    ..Action::new("deploy")
                },
            )
            .unwrap();
            pass_stack(&mut g);
            let source = g.regions[0]
                .cards
                .iter()
                .find(|c| c.definition == "BQ083")
                .unwrap()
                .id
                .clone();
            let mut declined = g.clone();
            select(&mut declined, vec![]);
            assert!(
                declined.pending.is_none()
                    && declined.stack.is_empty()
                    && declined.board(&victim).is_some()
            );
            select(&mut g, vec![victim.clone()]);
            g.apply(0, Action::new("pass")).unwrap();
            g.apply(
                1,
                Action {
                    card_id: Some(chase),
                    target_id: Some(if hide_source {
                        source.clone()
                    } else {
                        victim.clone()
                    }),
                    option: Some("hide".into()),
                    ..Action::new("play")
                },
            )
            .unwrap();
            let encoded = serde_json::to_string(&g).unwrap();
            let mut g: Game = serde_json::from_str(&encoded).unwrap();
            pass_stack(&mut g);
            assert_eq!(g.resources(0), 0);
            assert_eq!(
                g.players[1]
                    .graveyard
                    .iter()
                    .any(|c| c.definition == "JC125"),
                hide_source
            );
            if hide_source {
                assert!(g.board(&source).is_none());
                assert!(g.regions[0]
                    .cards
                    .iter()
                    .any(|c| c.definition == "BQ083" && c.face_down));
            } else {
                assert!(g.regions[0]
                    .cards
                    .iter()
                    .any(|c| c.definition == "JC125" && c.face_down));
            }
        }
    }

    #[test]
    fn semantic_scope_friend_enemy_and_barrier_use_controller_team_not_owner() {
        // Explicit control primitives; the admitted pool has no takeover card.
        let mut g = game("teams");
        let aura = board(&mut g, "JC059", 2, 0);
        g.board_mut(&aura).unwrap().controller = 0;
        let friend = board(&mut g, "JC125", 2, 0);
        g.board_mut(&friend).unwrap().controller = 1;
        let enemy = board(&mut g, "JC125", 0, 0);
        g.board_mut(&enemy).unwrap().controller = 2;
        assert_eq!(g.defense(g.board(&friend).unwrap().1, 0), 2);
        assert_eq!(g.defense(g.board(&enemy).unwrap().1, 0), 1);
        assert_eq!(g.defense(g.board(&aura).unwrap().1, 0), 2);
        let friendly_barrier = board(&mut g, "JZ08", 2, 1);
        g.board_mut(&friendly_barrier).unwrap().controller = 1;
        let enemy_barrier = board(&mut g, "JZ08", 0, 1);
        g.board_mut(&enemy_barrier).unwrap().controller = 2;
        assert!(g.targetable(0, g.board(&friendly_barrier).unwrap().1));
        assert!(!g.targetable(0, g.board(&enemy_barrier).unwrap().1));
        let elite = board(&mut g, "JC016", 2, 2);
        g.board_mut(&elite).unwrap().controller = 0;
        let teammate = board(&mut g, "JC125", 2, 2);
        g.board_mut(&teammate).unwrap().controller = 1;
        let hidden_enemy = board(&mut g, "JC125", 0, 2);
        g.board_mut(&hidden_enemy).unwrap().controller = 2;
        g.board_mut(&hidden_enemy).unwrap().face_down = true;
        assert_eq!(g.icons(g.board(&elite).unwrap().1, 2).influence, 1);
        g.board_mut(&hidden_enemy).unwrap().face_down = false;
        assert_eq!(g.icons(g.board(&elite).unwrap().1, 2).influence, 0);
    }

    #[test]
    fn semantic_scope_knuckles_return_to_equipment_controller() {
        let mut g = game("teams");
        let host = board(&mut g, "LC22", 2, 4);
        g.board_mut(&host).unwrap().controller = 0;
        let mut equipment = g.make_card("BQ022", 3);
        equipment.controller = 1;
        let old = equipment.id.clone();
        g.attachments.push(Attachment {
            card: equipment,
            host_id: host.clone(),
        });
        let chase = hand(&mut g, "JC063", 0);
        resource(&mut g, 0, "JC063", 2);
        g.apply(
            0,
            Action {
                card_id: Some(chase),
                target_id: Some(host.clone()),
                option: Some("hide".into()),
                ..Action::new("play")
            },
        )
        .unwrap();
        let mut g: Game = serde_json::from_str(&serde_json::to_string(&g).unwrap()).unwrap();
        pass_stack(&mut g);
        assert!(g.attachments.is_empty());
        let returned = g.players[1]
            .hand
            .iter()
            .find(|c| c.definition == "BQ022")
            .unwrap();
        assert_ne!(returned.id, old);
        assert_eq!((returned.owner, returned.controller), (3, 1));
        for seat in [0, 2, 3] {
            assert!(!g
                .view(seat)
                .hand
                .iter()
                .any(|c| c.card_id.as_deref() == Some("BQ022")));
        }
        let hidden = g.regions[4]
            .cards
            .iter()
            .find(|c| c.definition == "LC22")
            .unwrap();
        assert!(hidden.face_down && hidden.id != host);
        assert_eq!((hidden.owner, hidden.controller), (2, 0));
        assert!(g.resources(0) == 0);
    }

    #[test]
    fn semantic_scope_your_grave_is_personal_for_recovery_and_summon() {
        for definition in ["JC086", "JC092"] {
            let mut g = game("teams");
            let mut ids = vec![];
            for seat in 0..3 {
                let c = g.make_card("LC20", seat);
                ids.push(c.id.clone());
                g.players[seat].graveyard.push(c);
            }
            let source = hand(&mut g, definition, 0);
            resource(&mut g, 0, "JC085", 2);
            resource(&mut g, 0, "JC014", 1);
            if definition == "JC086" {
                g.apply(
                    0,
                    Action {
                        card_id: Some(source),
                        region: Some(0),
                        ..Action::new("deploy")
                    },
                )
                .unwrap();
                pass_stack(&mut g);
                assert_eq!(
                    g.pending
                        .as_ref()
                        .unwrap()
                        .choice
                        .options
                        .iter()
                        .map(|o| o.id.clone())
                        .collect::<Vec<_>>(),
                    vec![ids[0].clone()]
                );
                for id in &ids[1..] {
                    let before = serde_json::to_string(&g).unwrap();
                    let choice = g.pending.as_ref().unwrap().choice.id.clone();
                    assert!(g
                        .apply(
                            0,
                            Action {
                                choice_id: Some(choice),
                                selected: Some(vec![id.clone()]),
                                ..Action::new("choose")
                            }
                        )
                        .is_err());
                    assert_eq!(serde_json::to_string(&g).unwrap(), before);
                }
                select(&mut g, vec![ids[0].clone()]);
                pass_stack(&mut g);
                let returned = g.players[0]
                    .hand
                    .iter()
                    .find(|c| c.definition == "LC20")
                    .unwrap();
                assert_ne!(returned.id, ids[0]);
                assert_eq!((returned.owner, returned.controller), (0, 0));
            } else {
                for id in &ids[1..] {
                    let before = serde_json::to_string(&g).unwrap();
                    assert!(g
                        .apply(
                            0,
                            Action {
                                card_id: Some(source.clone()),
                                region: Some(4),
                                target_id: Some(id.clone()),
                                ..Action::new("play")
                            }
                        )
                        .is_err());
                    assert_eq!(serde_json::to_string(&g).unwrap(), before);
                }
                g.apply(
                    0,
                    Action {
                        card_id: Some(source),
                        region: Some(4),
                        target_id: Some(ids[0].clone()),
                        ..Action::new("play")
                    },
                )
                .unwrap();
                pass_stack(&mut g);
                let entered = g.regions[4]
                    .cards
                    .iter()
                    .find(|c| c.definition == "LC20")
                    .unwrap();
                assert!(entered.face_down && entered.id != ids[0]);
                assert_eq!((entered.owner, entered.controller), (0, 0));
            }
            for seat in 1..3 {
                assert_eq!(g.players[seat].graveyard[0].id, ids[seat]);
            }
        }
    }

    #[test]
    fn rescue_forecast_rescue_printed_fields_public_deploy_and_one_asset_cost() {
        let d = card("JC075");
        assert_eq!((d.cost, d.defense), (1, Some(1)));
        assert_eq!(d.loyalty, vec!["白色"]);
        assert_eq!(d.subtypes, vec!["人类", "医疗员"]);
        assert_eq!(d.magic_icon, rules::MagicIcon::None);
        assert_eq!(d.permanent_icons.influence, 1);
        assert_eq!(d.temporary_icons, Icons::default());
        assert!(d.rule_traits.public);
        let mut g = game("teams");
        let source = hand(&mut g, "JC075", 0);
        resource(&mut g, 0, "JC075", 2);
        let before = serde_json::to_string(&g).unwrap();
        assert!(g
            .apply(
                0,
                Action {
                    card_id: Some(source.clone()),
                    region: Some(0),
                    ..Action::new("conceal")
                }
            )
            .is_err());
        assert_eq!(serde_json::to_string(&g).unwrap(), before);
        let mut no_loyalty = g.clone();
        no_loyalty.players[0].assets.clear();
        resource(&mut no_loyalty, 0, "JC125", 2);
        let before = serde_json::to_string(&no_loyalty).unwrap();
        assert!(no_loyalty
            .apply(
                0,
                Action {
                    card_id: Some(source.clone()),
                    region: Some(0),
                    ..Action::new("deploy")
                }
            )
            .is_err());
        assert_eq!(serde_json::to_string(&no_loyalty).unwrap(), before);
        g.apply(
            0,
            Action {
                card_id: Some(source.clone()),
                region: Some(0),
                ..Action::new("deploy")
            },
        )
        .unwrap();
        assert_eq!(g.resources(0), 1);
        pass_stack(&mut g);
        let deployed = g.regions[0]
            .cards
            .iter()
            .find(|c| c.definition == "JC075")
            .unwrap();
        assert_ne!(deployed.id, source);
        assert!(!deployed.face_down && !deployed.exhausted);
        assert!(g.pending.is_none());
    }

    #[test]
    fn rescue_forecast_rescue_pays_and_exhausts_returns_to_owner_and_recycles_equipment() {
        let mut g = game("teams");
        let source = board(&mut g, "JC075", 0, 0);
        // Explicit control/ownership primitive: no control-transfer card is admitted.
        let target = board(&mut g, "LC21", 2, 4);
        g.board_mut(&target).unwrap().controller = 0;
        let equipment = g.make_card("BQ022", 3);
        g.attachments.push(Attachment {
            card: equipment,
            host_id: target.clone(),
        });
        let teammate = board(&mut g, "JC001", 1, 4);
        let enemy = board(&mut g, "JC125", 0, 1);
        g.board_mut(&enemy).unwrap().controller = 2;
        let hidden = board(&mut g, "JC125", 0, 0);
        g.board_mut(&hidden).unwrap().face_down = true;
        resource(&mut g, 0, "JC125", 2);
        let action = |id: String| Action {
            card_id: Some(source.clone()),
            target_id: Some(id),
            ability_id: Some("rescue".into()),
            ..Action::new("activate")
        };
        for id in [source.clone(), teammate.clone(), enemy, hidden] {
            let before = serde_json::to_string(&g).unwrap();
            assert!(g.apply(0, action(id)).is_err());
            assert_eq!(serde_json::to_string(&g).unwrap(), before);
        }
        g.apply(0, action(target.clone())).unwrap();
        assert_eq!(g.resources(0), 0);
        assert!(g.board(&source).unwrap().1.exhausted);
        assert!(g.board(&target).is_some());
        let mut g: Game = serde_json::from_str(&serde_json::to_string(&g).unwrap()).unwrap();
        pass_stack(&mut g);
        assert!(g.board(&target).is_none());
        let returned = g.players[2]
            .hand
            .iter()
            .find(|c| c.definition == "LC21")
            .unwrap();
        assert_ne!(returned.id, target);
        assert_eq!((returned.owner, returned.controller), (2, 2));
        assert!(!returned.face_down && !returned.exhausted);
        assert!(g.attachments.is_empty());
        assert!(g.players[3].hand.iter().any(|c| c.definition == "BQ022"));
        assert!(g.board(&source).unwrap().1.exhausted);
        assert!(!g.board(&teammate).unwrap().1.face_down);
    }

    #[test]
    fn rescue_forecast_rescue_costs_are_atomic_and_response_hide_invalidates_the_old_target() {
        let mut g = game("teams");
        let source = board(&mut g, "JC075", 0, 0);
        let target = board(&mut g, "JC088", 0, 4);
        let chase = hand(&mut g, "JC063", 2);
        resource(&mut g, 0, "JC125", 2);
        resource(&mut g, 2, "JC063", 2);
        let action = Action {
            card_id: Some(source.clone()),
            target_id: Some(target.clone()),
            ability_id: Some("rescue".into()),
            ..Action::new("activate")
        };
        for assets in 0..2 {
            let mut failed = g.clone();
            failed.players[0].assets.truncate(assets);
            let before = serde_json::to_string(&failed).unwrap();
            assert!(failed.apply(0, action.clone()).is_err());
            assert_eq!(serde_json::to_string(&failed).unwrap(), before);
        }
        let mut exhausted = g.clone();
        exhausted.board_mut(&source).unwrap().exhausted = true;
        let before = serde_json::to_string(&exhausted).unwrap();
        assert!(exhausted.apply(0, action.clone()).is_err());
        assert_eq!(serde_json::to_string(&exhausted).unwrap(), before);
        g.apply(0, action).unwrap();
        while g.priority_team != 1 {
            let seat = g
                .living(g.priority_team)
                .into_iter()
                .find(|s| !g.passed.contains(s))
                .unwrap();
            g.apply(seat, Action::new("pass")).unwrap();
        }
        g.apply(
            2,
            Action {
                card_id: Some(chase),
                target_id: Some(target.clone()),
                option: Some("hide".into()),
                ..Action::new("play")
            },
        )
        .unwrap();
        while g.stack.len() > 1 {
            let seat = g
                .living(g.priority_team)
                .into_iter()
                .find(|s| !g.passed.contains(s))
                .unwrap();
            g.apply(seat, Action::new("pass")).unwrap();
        }
        let fresh = g.regions[4]
            .cards
            .iter()
            .find(|c| c.definition == "JC088")
            .unwrap()
            .id
            .clone();
        assert_ne!(fresh, target);
        let mut g: Game = serde_json::from_str(&serde_json::to_string(&g).unwrap()).unwrap();
        pass_stack(&mut g);
        let stayed = g.board(&fresh).unwrap().1;
        assert!(stayed.face_down);
        assert_eq!(g.resources(0), 0);
        assert!(g.board(&source).unwrap().1.exhausted);
    }

    #[test]
    fn rescue_forecast_forecast_three_is_private_orders_both_ends_and_does_not_draw() {
        let d = card("JC104");
        assert_eq!((d.cost, d.defense), (2, Some(1)));
        assert_eq!(d.loyalty, vec!["紫色"]);
        assert_eq!(d.subtypes, vec!["人类", "法师"]);
        assert_eq!(d.magic_icon, rules::MagicIcon::Other("星辰".into()));
        assert_eq!(d.permanent_icons, Icons::default());
        assert_eq!(d.temporary_icons.investigation, 1);
        assert!(!d.rule_traits.public);
        let mut g = game("teams");
        let source = hand(&mut g, "JC104", 0);
        g.players[0].deck.clear();
        for definition in ["JC006", "XQ03", "JC125", "JZ08", "LC21"] {
            let c = g.make_card(definition, 0);
            g.players[0].deck.push(c);
        }
        let original = g.players[0]
            .deck
            .iter()
            .map(|c| c.id.clone())
            .collect::<Vec<_>>();
        let hand_count = g.players[0].hand.len() - 1;
        resource(&mut g, 0, "JC104", 2);
        g.apply(
            0,
            Action {
                card_id: Some(source),
                region: Some(0),
                ..Action::new("deploy")
            },
        )
        .unwrap();
        pass_stack(&mut g);
        assert_eq!(g.pending.as_ref().unwrap().choice.kind, "trigger");
        accept(&mut g);
        let pending = g.pending.clone().unwrap();
        assert_eq!(pending.choice.kind, "investigation");
        assert_eq!(
            pending
                .choice
                .options
                .iter()
                .map(|o| o.id.clone())
                .collect::<Vec<_>>(),
            original[..3]
        );
        for viewer in 1..4 {
            let v = g.view(viewer);
            assert!(v.pending_choice.is_none());
            for id in &original {
                assert!(!serde_json::to_string(&v).unwrap().contains(id));
            }
        }
        for (top, bottom) in [
            (vec![original[0].clone()], vec![]),
            (
                vec![original[0].clone(), original[0].clone()],
                original[1..3].to_vec(),
            ),
            (original[..3].to_vec(), vec!["foreign".into()]),
        ] {
            let before = serde_json::to_string(&g).unwrap();
            assert!(g
                .apply(
                    0,
                    Action {
                        choice_id: Some(pending.choice.id.clone()),
                        top: Some(top),
                        bottom: Some(bottom),
                        ..Action::new("choose")
                    }
                )
                .is_err());
            assert_eq!(serde_json::to_string(&g).unwrap(), before);
        }
        let mut g: Game = serde_json::from_str(&serde_json::to_string(&g).unwrap()).unwrap();
        assert_eq!(g.pending.as_ref().unwrap().choice.options.len(), 3);
        g.apply(
            0,
            Action {
                choice_id: Some(pending.choice.id),
                top: Some(vec![original[2].clone(), original[0].clone()]),
                bottom: Some(vec![original[1].clone()]),
                ..Action::new("choose")
            },
        )
        .unwrap();
        assert_eq!(
            g.players[0]
                .deck
                .iter()
                .map(|c| c.id.clone())
                .collect::<Vec<_>>(),
            [
                original[2].clone(),
                original[0].clone(),
                original[3].clone(),
                original[4].clone(),
                original[1].clone()
            ]
        );
        assert_eq!(g.players[0].hand.len(), hand_count);
        assert_eq!(g.resources(0), 0);
        assert!(g.pending.is_none());
    }

    #[test]
    fn rescue_forecast_forecast_can_decline_and_handles_short_or_empty_decks_without_draw() {
        for length in 0..=3 {
            let mut g = game("duel");
            let source = hand(&mut g, "JC104", 0);
            g.players[0].deck.truncate(length);
            let original = g.players[0]
                .deck
                .iter()
                .map(|c| c.id.clone())
                .collect::<Vec<_>>();
            let hand_count = g.players[0].hand.len() - 1;
            resource(&mut g, 0, "JC104", 2);
            g.apply(
                0,
                Action {
                    card_id: Some(source),
                    region: Some(0),
                    ..Action::new("deploy")
                },
            )
            .unwrap();
            pass_stack(&mut g);
            let mut declined = g.clone();
            select(&mut declined, vec![]);
            assert!(declined.pending.is_none());
            assert_eq!(
                declined.players[0]
                    .deck
                    .iter()
                    .map(|c| c.id.clone())
                    .collect::<Vec<_>>(),
                original
            );
            accept(&mut g);
            if length > 0 {
                let pending = g.pending.clone().unwrap();
                assert_eq!(pending.choice.options.len(), length);
                g.apply(
                    0,
                    Action {
                        choice_id: Some(pending.choice.id),
                        top: Some(vec![]),
                        bottom: Some(original.iter().rev().cloned().collect()),
                        ..Action::new("choose")
                    },
                )
                .unwrap();
                assert_eq!(
                    g.players[0]
                        .deck
                        .iter()
                        .map(|c| c.id.clone())
                        .collect::<Vec<_>>(),
                    original.iter().rev().cloned().collect::<Vec<_>>()
                );
            }
            assert!(g.pending.is_none());
            assert_eq!(g.players[0].hand.len(), hand_count);
            assert_eq!(g.status, "playing");
            assert!(!g.players[0].eliminated);
        }
    }

    #[test]
    fn rescue_forecast_forecast_waits_for_normal_reveal_after_secret_deployment() {
        let mut g = game("duel");
        let source = hand(&mut g, "JC104", 0);
        resource(&mut g, 0, "JC104", 3);
        g.apply(
            0,
            Action {
                card_id: Some(source),
                region: Some(0),
                ..Action::new("conceal")
            },
        )
        .unwrap();
        pass_stack(&mut g);
        assert!(g.pending.is_none());
        assert_eq!(g.resources(0), 2);
        let opponent = g.view(1);
        assert!(opponent.stack.is_empty());
        assert_eq!(opponent.log.last().unwrap().text, format!("A 秘密派遣至{}", opponent.regions[0].name));
        let concealed = opponent.regions[0].characters.last().unwrap();
        assert_eq!((concealed.region, concealed.card_id.as_deref()), (Some(0), None));
        let hidden = g.regions[0]
            .cards
            .iter()
            .find(|c| c.definition == "JC104")
            .unwrap()
            .id
            .clone();
        g.apply(
            0,
            Action {
                card_id: Some(hidden),
                ..Action::new("reveal")
            },
        )
        .unwrap();
        assert_eq!(g.resources(0), 0);
        assert_eq!(g.view(1).stack.last().unwrap().region, Some(0));
        pass_stack(&mut g);
        accept(&mut g);
        let resolving = g.view(1).stack.pop().unwrap();
        assert_eq!((resolving.resolution_state.as_str(), resolving.region), ("resolving", Some(0)));
        let pending = g.pending.clone().unwrap();
        assert_eq!(pending.choice.options.len(), 3);
        let top = pending
            .choice
            .options
            .iter()
            .map(|o| o.id.clone())
            .collect();
        g.apply(
            0,
            Action {
                choice_id: Some(pending.choice.id),
                top: Some(top),
                bottom: Some(vec![]),
                ..Action::new("choose")
            },
        )
        .unwrap();
        assert!(g.pending.is_none() && g.stack.is_empty());
    }

    #[test]
    fn rescue_forecast_two_cards_are_legal_custom_deck_cards_and_shuffle_into_normal_start() {
        let mut draft = crate::deck::preset("watchers").unwrap();
        draft.id = "rescue-forecast-legal".into();
        draft.name = "白紫有限混搭".into();
        draft
            .cards
            .iter_mut()
            .find(|e| e.card_id == "JC125")
            .unwrap()
            .count -= 6;
        for id in ["JC075", "JC104"] {
            draft.cards.push(catalog::DeckEntry {
                card_id: id.into(),
                count: 3,
            });
        }
        assert!(crate::deck::validate(draft.clone()).is_ok());
        for id in ["JC075", "JC104"] {
            assert_eq!(card(id).deck_copy_limit, Some(3));
            let mut invalid = draft.clone();
            invalid
                .cards
                .iter_mut()
                .find(|e| e.card_id == id)
                .unwrap()
                .count = 4;
            invalid
                .cards
                .iter_mut()
                .find(|e| e.card_id == "JC125")
                .unwrap()
                .count -= 1;
            assert!(crate::deck::validate(invalid).unwrap_err().contains("同名"));
        }
        let mut g = Game::new_with_deck(
            "local".into(),
            "LOCAL".into(),
            "teams".into(),
            "P0".into(),
            draft.clone(),
            5531,
        )
        .unwrap();
        for seat in 1..4 {
            g.join_with_deck(format!("P{seat}"), draft.clone()).unwrap();
        }
        for seat in 0..4 {
            g.apply(seat, Action::new("ready")).unwrap();
        }
        g.apply(0, Action::new("start")).unwrap();
        for p in &g.players {
            assert_eq!(p.hand.len() + p.deck.len(), 50);
            for id in ["JC075", "JC104"] {
                assert_eq!(
                    p.hand
                        .iter()
                        .chain(&p.deck)
                        .filter(|c| c.definition == id)
                        .count(),
                    3
                );
            }
        }
    }

    #[test]
    fn fire_scholar_fire_has_exact_printed_fields_and_standard_region_payment() {
        assert_eq!(card("JC047").cost, 3);
        assert_eq!(card("JC047").loyalty, vec!["红色"]);
        assert_eq!(card("JC047").subtypes, vec!["灾难"]);
        let mut g = game("teams");
        let source = hand(&mut g, "JC047", 0);
        resource(&mut g, 0, "JC042", 3);
        let legal = g
            .view(0)
            .legal_actions
            .into_iter()
            .filter(|a| a.action.kind == "play" && a.action.card_id.as_deref() == Some(&source))
            .collect::<Vec<_>>();
        assert_eq!(
            legal
                .iter()
                .filter_map(|a| a.action.region)
                .collect::<BTreeSet<_>>(),
            (0..5).collect()
        );
        let play = Action {
            card_id: Some(source.clone()),
            region: Some(2),
            ..Action::new("play")
        };
        let mut rejected = g.clone();
        rejected.players[0].assets[0].exhausted = true;
        let before = serde_json::to_string(&rejected).unwrap();
        assert!(rejected.apply(0, play.clone()).is_err());
        assert_eq!(serde_json::to_string(&rejected).unwrap(), before);
        let mut wrong_loyalty = g.clone();
        wrong_loyalty.players[0].assets.clear();
        resource(&mut wrong_loyalty, 0, "JC125", 3);
        let before = serde_json::to_string(&wrong_loyalty).unwrap();
        assert!(wrong_loyalty.apply(0, play.clone()).is_err());
        assert_eq!(serde_json::to_string(&wrong_loyalty).unwrap(), before);
        g.apply(0, play).unwrap();
        assert_eq!(g.resources(0), 0);
        assert_eq!(g.stack.len(), 1);
        let mut responding = g.clone();
        let second = hand(&mut responding, "JC047", 2);
        resource(&mut responding, 2, "JC042", 3);
        let before = serde_json::to_string(&responding).unwrap();
        assert!(responding
            .apply(
                2,
                Action {
                    card_id: Some(second),
                    region: Some(2),
                    ..Action::new("play")
                }
            )
            .is_err());
        assert_eq!(serde_json::to_string(&responding).unwrap(), before);
    }
    #[test]
    fn fire_scholar_fire_damages_all_visible_seats_and_barriers_only_in_its_region() {
        let mut g = game("teams");
        let source = hand(&mut g, "JC047", 0);
        resource(&mut g, 0, "JC042", 3);
        let doomed = (0..4)
            .map(|seat| board(&mut g, if seat == 2 { "JZ08" } else { "JC125" }, seat, 2))
            .collect::<Vec<_>>();
        g.board_mut(&doomed[0]).unwrap().controller = 1;
        let survivor = board(&mut g, "JC059", 3, 2);
        for id in &doomed {
            let (region, card) = g.board(id).unwrap();
            let prior_damage = g.defense(card, region) - 1;
            g.board_mut(id).unwrap().damage = prior_damage;
        }
        let hidden = board(&mut g, "JC125", 2, 2);
        g.board_mut(&hidden).unwrap().face_down = true;
        let outside = board(&mut g, "JC125", 2, 3);
        let equip = g.make_card("BQ022", 1);
        let equip_id = equip.id.clone();
        g.attachments.push(Attachment {
            card: equip,
            host_id: doomed[0].clone(),
        });
        let survivor_equipment = g.make_card("BQ022", 3);
        g.attachments.push(Attachment {
            card: survivor_equipment,
            host_id: survivor.clone(),
        });
        g.apply(
            0,
            Action {
                card_id: Some(source),
                region: Some(2),
                ..Action::new("play")
            },
        )
        .unwrap();
        let encoded = serde_json::to_string(&g).unwrap();
        let mut g: Game = serde_json::from_str(&encoded).unwrap();
        pass_stack(&mut g);
        for (seat, id) in doomed.iter().enumerate() {
            assert!(g.board(id).is_none());
            assert!(g.players[seat]
                .graveyard
                .iter()
                .any(|c| c.definition == if seat == 2 { "JZ08" } else { "JC125" }));
        }
        assert_eq!(g.board(&survivor).unwrap().1.damage, 1);
        assert_eq!(g.board(&hidden).unwrap().1.damage, 0);
        assert!(
            g.board(&outside).is_some(),
            "Damage must stay in the selected region"
        );
        assert_eq!(g.board(&outside).unwrap().1.damage, 0);
        assert_eq!(g.attachments.len(), 1);
        assert_eq!(g.attachments[0].host_id, survivor);
        let returned = g.players[1]
            .hand
            .iter()
            .find(|c| c.definition == "BQ022")
            .unwrap();
        assert_ne!(returned.id, equip_id);
        assert!(g.players[0]
            .graveyard
            .iter()
            .any(|c| c.definition == "JC047"));
    }
    #[test]
    fn fire_scholar_fire_collects_current_characters_after_a_response_hide() {
        let mut g = game("teams");
        let source = hand(&mut g, "JC047", 0);
        resource(&mut g, 0, "JC042", 3);
        let victim = board(&mut g, "JC125", 2, 2);
        let neighbor = board(&mut g, "JC125", 3, 2);
        let chase = hand(&mut g, "JC063", 2);
        resource(&mut g, 2, "JC056", 2);
        g.apply(
            0,
            Action {
                card_id: Some(source),
                region: Some(2),
                ..Action::new("play")
            },
        )
        .unwrap();
        g.apply(0, Action::new("pass")).unwrap();
        g.apply(1, Action::new("pass")).unwrap();
        g.apply(
            2,
            Action {
                card_id: Some(chase),
                target_id: Some(victim.clone()),
                option: Some("hide".into()),
                ..Action::new("play")
            },
        )
        .unwrap();
        pass_stack(&mut g);
        assert!(g.board(&victim).is_none());
        assert!(g.board(&neighbor).is_none());
        let hidden = g.regions[2].cards.iter().find(|c| c.owner == 2).unwrap();
        assert!(hidden.face_down && hidden.id != victim);
        assert_eq!(hidden.damage, 0);
        assert_eq!(g.resources(0), 0);
    }
    #[test]
    fn fire_scholar_scholar_filters_printed_spell_cost_then_reveals_and_shuffles() {
        assert_eq!(card("JC007").cost, 4);
        assert_eq!(card("JC007").loyalty, vec!["黄色", "黄色"]);
        assert_eq!(card("JC007").subtypes, vec!["人类", "学者"]);
        assert_eq!(card("JC007").defense, Some(1));
        assert_eq!(card("JC007").permanent_icons.influence, 1);
        assert_eq!(card("JC007").temporary_icons.investigation, 1);
        assert_eq!(card("JC007").temporary_icons.influence, 1);
        let mut g = game("teams");
        let source = hand(&mut g, "JC007", 0);
        resource(&mut g, 0, "JC003", 4);
        g.players[0].deck = [
            "JC006", "XQ03", "JC092", "JC049", "JC047", "JC063", "JC125", "JC003",
        ]
        .into_iter()
        .map(|id| g.make_card(id, 0))
        .collect();
        let expected = g.players[0].deck[..4]
            .iter()
            .map(|c| c.id.clone())
            .collect::<BTreeSet<_>>();
        let picked = g.players[0].deck[1].id.clone();
        g.apply(
            0,
            Action {
                card_id: Some(source),
                region: Some(0),
                ..Action::new("deploy")
            },
        )
        .unwrap();
        pass_stack(&mut g);
        accept(&mut g);
        let pending = g.pending.clone().unwrap();
        assert_eq!(pending.choice.kind, "search");
        assert_eq!(
            pending
                .choice
                .options
                .iter()
                .map(|o| o.id.clone())
                .collect::<BTreeSet<_>>(),
            expected
        );
        for seat in 1..4 {
            let v = g.view(seat);
            assert!(v.pending_choice.is_none());
            let text = serde_json::to_string(&v).unwrap();
            for id in &expected {
                assert!(!text.contains(id));
            }
        }
        let invalid = g.players[0].deck[5].id.clone();
        let before = serde_json::to_string(&g).unwrap();
        assert!(g
            .apply(
                0,
                Action {
                    choice_id: Some(pending.choice.id),
                    selected: Some(vec![invalid]),
                    ..Action::new("choose")
                }
            )
            .is_err());
        assert_eq!(serde_json::to_string(&g).unwrap(), before);
        let random = g.random;
        let encoded = serde_json::to_string(&g).unwrap();
        let mut g: Game = serde_json::from_str(&encoded).unwrap();
        select(&mut g, vec![picked.clone()]);
        let found = g.players[0]
            .hand
            .iter()
            .find(|c| c.definition == "XQ03")
            .unwrap();
        assert_ne!(found.id, picked);
        assert!(!g.players[0].deck.iter().any(|c| c.id == picked));
        assert_ne!(g.random, random);
        for seat in 0..4 {
            assert!(g
                .view(seat)
                .log
                .iter()
                .any(|line| line.text.contains("展示检索的 力场束缚")));
        }
        assert_eq!(g.resources(0), 0);
    }
    #[test]
    fn fire_scholar_scholar_can_decline_entry_and_empty_search_still_shuffles() {
        for decline in [true, false] {
            let mut g = game("teams");
            let source = hand(&mut g, "JC007", 0);
            resource(&mut g, 0, "JC003", 4);
            g.players[0].deck = ["JC125", "JC003", "JC125"]
                .into_iter()
                .map(|id| g.make_card(id, 0))
                .collect();
            g.apply(
                0,
                Action {
                    card_id: Some(source),
                    region: Some(0),
                    ..Action::new("deploy")
                },
            )
            .unwrap();
            pass_stack(&mut g);
            let random = g.random;
            let deck = g.players[0].deck.clone();
            if decline {
                select(&mut g, vec![]);
                assert_eq!(g.random, random);
                assert_eq!(
                    serde_json::to_string(&g.players[0].deck).unwrap(),
                    serde_json::to_string(&deck).unwrap()
                );
            } else {
                accept(&mut g);
                assert_ne!(g.random, random);
                assert_eq!(g.players[0].deck.len(), 3);
            }
            assert!(g.pending.is_none() && g.stack.is_empty());
            assert_eq!(g.resources(0), 0);
        }
    }
    #[test]
    fn fire_scholar_scholar_secret_deployment_waits_for_normal_reveal_entry() {
        let mut g = game("teams");
        let source = hand(&mut g, "JC007", 0);
        resource(&mut g, 0, "JC003", 6);
        g.players[0].deck = ["JC006", "JC125"]
            .into_iter()
            .map(|id| g.make_card(id, 0))
            .collect();
        g.apply(
            0,
            Action {
                card_id: Some(source),
                region: Some(0),
                ..Action::new("conceal")
            },
        )
        .unwrap();
        pass_stack(&mut g);
        assert!(g.pending.is_none());
        assert_eq!(g.resources(0), 5);
        let hidden = g.regions[0]
            .cards
            .iter()
            .find(|c| c.definition == "JC007")
            .unwrap()
            .id
            .clone();
        g.apply(
            0,
            Action {
                card_id: Some(hidden),
                ..Action::new("reveal")
            },
        )
        .unwrap();
        pass_stack(&mut g);
        accept(&mut g);
        assert_eq!(g.pending.as_ref().unwrap().choice.kind, "search");
        assert_eq!(g.resources(0), 1);
    }

    #[test]
    fn fire_scholar_scholar_filter_accepts_books_and_legacy_spells_but_uses_printed_cost() {
        let mut g = game("duel");
        let source = g.make_card("JC007", 0);
        let rules::Op::Plan(reference) = &rules::definition("JC007").abilities[0].ops[0] else { panic!() };
        let filter = &reference.search().filter;
        for id in ["XQ03", "JC092", "JC063", "JC125"] {
            let subject = g.make_card(id, 0);
            assert_eq!(filter.matches(&g, &source, &subject, false), matches!(id, "XQ03" | "JC092"));
        }
    }

    #[test]
    fn control_pair_gate_requires_a_visible_character_with_any_magic_domain() {
        assert_eq!(card("JC006").cost, 2);
        assert_eq!(card("JC006").loyalty, vec!["黄色"]);
        assert_eq!(card("JC006").subtypes, vec!["法术", "异界"]);
        assert_eq!(card("JC006").magic_icon, rules::MagicIcon::Mind);
        let mut g = game("teams");
        let source = hand(&mut g, "JC006", 0);
        resource(&mut g, 0, "JC003", 2);
        let accepted = [
            board(&mut g, "JC001", 0, 0),
            board(&mut g, "JC002", 1, 1),
            board(&mut g, "JC085", 2, 2),
            board(&mut g, "BQ083", 3, 4),
        ];
        g.board_mut(&accepted[0]).unwrap().exhausted = true;
        let plain = board(&mut g, "JC125", 2, 3);
        let hidden = board(&mut g, "JC001", 1, 4);
        g.board_mut(&hidden).unwrap().face_down = true;
        let equipment = g.make_card("BQ022", 2);
        let equipment_id = equipment.id.clone();
        g.attachments.push(Attachment {
            card: equipment,
            host_id: accepted[1].clone(),
        });
        let targets = g
            .view(0)
            .legal_actions
            .iter()
            .filter(|a| {
                a.action.kind == "play" && a.action.card_id.as_deref() == Some(source.as_str())
            })
            .filter_map(|a| a.action.target_id.clone())
            .collect::<BTreeSet<_>>();
        assert_eq!(targets, accepted.iter().cloned().collect());
        for target in [plain, hidden, equipment_id] {
            let before = serde_json::to_string(&g).unwrap();
            assert!(g
                .apply(
                    0,
                    Action {
                        card_id: Some(source.clone()),
                        target_id: Some(target),
                        ..Action::new("play")
                    }
                )
                .is_err());
            assert_eq!(serde_json::to_string(&g).unwrap(), before);
        }
    }
    #[test]
    fn control_pair_gate_pays_two_returns_to_owner_and_recycles_normal_attachment() {
        let mut g = game("teams");
        let source = hand(&mut g, "JC006", 0);
        let host = board(&mut g, "JC002", 2, 4);
        g.board_mut(&host).unwrap().controller = 0;
        let equipment = g.make_card("BQ022", 3);
        let equipment_id = equipment.id.clone();
        g.attachments.push(Attachment {
            card: equipment,
            host_id: host.clone(),
        });
        assert!(g.attachment_host_valid(&g.attachments[0]));
        resource(&mut g, 0, "JC085", 2);
        let before = serde_json::to_string(&g).unwrap();
        assert!(g
            .apply(
                0,
                Action {
                    card_id: Some(source.clone()),
                    target_id: Some(host.clone()),
                    ..Action::new("play")
                }
            )
            .unwrap_err()
            .contains("忠诚"));
        assert_eq!(serde_json::to_string(&g).unwrap(), before);
        resource(&mut g, 0, "JC003", 2);
        g.apply(
            0,
            Action {
                card_id: Some(source),
                target_id: Some(host.clone()),
                ..Action::new("play")
            },
        )
        .unwrap();
        assert_eq!(g.resources(0), 2);
        assert!(g.board(&host).is_some());
        let mut g: Game = serde_json::from_str(&serde_json::to_string(&g).unwrap()).unwrap();
        pass_stack(&mut g);
        assert!(g.board(&host).is_none() && g.attachments.is_empty());
        let returned = g.players[2].hand.last().unwrap();
        assert_eq!(
            (
                returned.definition.as_str(),
                returned.owner,
                returned.controller
            ),
            ("JC002", 2, 2)
        );
        assert_ne!(returned.id, host);
        let recycled = g.players[3].hand.last().unwrap();
        assert_eq!(
            (
                recycled.definition.as_str(),
                recycled.owner,
                recycled.controller
            ),
            ("BQ022", 3, 3)
        );
        assert_ne!(recycled.id, equipment_id);
        assert_eq!(g.players[0].graveyard.last().unwrap().definition, "JC006");
        assert_eq!(g.resources(0), 2);
    }
    #[test]
    fn control_pair_gate_revalidates_after_response_hide_without_refunding_payment() {
        let mut g = game("duel");
        let target = board(&mut g, "JC001", 1, 0);
        let gate = hand(&mut g, "JC006", 0);
        let chase = hand(&mut g, "JC063", 1);
        resource(&mut g, 0, "JC003", 2);
        resource(&mut g, 1, "JC063", 2);
        g.apply(
            0,
            Action {
                card_id: Some(gate),
                target_id: Some(target.clone()),
                ..Action::new("play")
            },
        )
        .unwrap();
        g.apply(0, Action::new("pass")).unwrap();
        g.apply(
            1,
            Action {
                card_id: Some(chase),
                target_id: Some(target.clone()),
                option: Some("hide".into()),
                ..Action::new("play")
            },
        )
        .unwrap();
        let mut g: Game = serde_json::from_str(&serde_json::to_string(&g).unwrap()).unwrap();
        pass_stack(&mut g);
        assert!(g.board(&target).is_none());
        let hidden = g.regions[0]
            .cards
            .iter()
            .find(|c| c.definition == "JC001")
            .unwrap();
        assert!(hidden.face_down && hidden.id != target);
        assert!(!g.players[1].hand.iter().any(|c| c.definition == "JC001"));
        assert_eq!(g.resources(0), 0);
        assert_eq!(g.players[0].graveyard.last().unwrap().definition, "JC006");
    }
    #[test]
    fn control_pair_lawyer_is_public_and_hides_only_another_actor_controlled_character() {
        assert_eq!(card("XQ16").cost, 2);
        assert_eq!(card("XQ16").loyalty, vec!["蓝色"]);
        assert_eq!(card("XQ16").subtypes, vec!["人类", "律师"]);
        assert_eq!(card("XQ16").magic_icon, rules::MagicIcon::None);
        assert_eq!(card("XQ16").permanent_icons.influence, 1);
        let mut g = game("teams");
        let source = hand(&mut g, "XQ16", 0);
        let own = board(&mut g, "JC088", 0, 2);
        let ally = board(&mut g, "JC001", 2, 4);
        g.board_mut(&ally).unwrap().controller = 0;
        let enemy = board(&mut g, "JC085", 0, 1);
        g.board_mut(&enemy).unwrap().controller = 2;
        let public_ally = board(&mut g, "LC21", 1, 3);
        g.board_mut(&public_ally).unwrap().controller = 0;
        let teammate = board(&mut g, "JC085", 1, 4);
        let hidden = board(&mut g, "JC125", 1, 0);
        g.board_mut(&hidden).unwrap().face_down = true;
        resource(&mut g, 0, "XQ16", 2);
        let before = serde_json::to_string(&g).unwrap();
        assert!(g
            .apply(
                0,
                Action {
                    card_id: Some(source.clone()),
                    region: Some(0),
                    ..Action::new("conceal")
                }
            )
            .is_err());
        assert_eq!(serde_json::to_string(&g).unwrap(), before);
        g.apply(
            0,
            Action {
                card_id: Some(source.clone()),
                region: Some(0),
                ..Action::new("deploy")
            },
        )
        .unwrap();
        assert_eq!(g.resources(0), 0);
        pass_stack(&mut g);
        let new_source = g.regions[0]
            .cards
            .iter()
            .find(|c| c.definition == "XQ16")
            .unwrap()
            .id
            .clone();
        assert_ne!(source, new_source);
        let pending = g.pending.clone().unwrap();
        let targets = pending
            .choice
            .options
            .iter()
            .map(|o| o.id.clone())
            .collect::<BTreeSet<_>>();
        assert_eq!(
            targets,
            [own, ally.clone(), public_ally.clone()]
                .into_iter()
                .collect()
        );
        for target in [new_source.clone(), enemy, hidden, teammate.clone()] {
            let before = serde_json::to_string(&g).unwrap();
            assert!(g
                .apply(
                    0,
                    Action {
                        choice_id: Some(pending.choice.id.clone()),
                        selected: Some(vec![target]),
                        ..Action::new("choose")
                    }
                )
                .is_err());
            assert_eq!(serde_json::to_string(&g).unwrap(), before);
        }
        // Public forbids secret deployment; a legal effect may still hide it.
        let mut public_branch = g.clone();
        select(&mut public_branch, vec![public_ally.clone()]);
        pass_stack(&mut public_branch);
        assert!(public_branch.board(&public_ally).is_none());
        assert!(public_branch.regions[3]
            .cards
            .iter()
            .any(|c| c.definition == "LC21" && c.face_down));
        select(&mut g, vec![ally.clone()]);
        assert!(g.board(&ally).is_some());
        let mut g: Game = serde_json::from_str(&serde_json::to_string(&g).unwrap()).unwrap();
        pass_stack(&mut g);
        assert!(g.board(&ally).is_none());
        let fresh = g.regions[4]
            .cards
            .iter()
            .find(|c| c.definition == "JC001")
            .unwrap();
        assert!(fresh.face_down && fresh.id != ally);
        assert_eq!((fresh.owner, fresh.controller), (2, 0));
        for viewer in 0..4 {
            let view = g.view(viewer);
            let c = view.regions[4]
                .characters
                .iter()
                .find(|c| c.instance_id == fresh.id)
                .unwrap();
            assert_eq!(
                c.card_id.as_deref(),
                if viewer == 0 { Some("JC001") } else { None }
            );
        }
        assert!(g.board(&new_source).is_some());
        assert!(!g.board(&teammate).unwrap().1.face_down);
    }
    #[test]
    fn control_pair_lawyer_can_decline_and_without_another_friend_has_no_trigger_choice() {
        for with_friend in [false, true] {
            let mut g = game("duel");
            let enemy = board(&mut g, "JC001", 1, 0);
            let friend = with_friend.then(|| board(&mut g, "JC125", 0, 1));
            let source = hand(&mut g, "XQ16", 0);
            resource(&mut g, 0, "XQ16", 2);
            g.apply(
                0,
                Action {
                    card_id: Some(source),
                    region: Some(0),
                    ..Action::new("deploy")
                },
            )
            .unwrap();
            pass_stack(&mut g);
            if with_friend {
                select(&mut g, vec![]);
            }
            assert!(g.pending.is_none() && g.stack.is_empty());
            assert!(g.board(&enemy).is_some());
            if let Some(friend) = friend {
                assert!(!g.board(&friend).unwrap().1.face_down);
            }
            assert_eq!(g.resources(0), 0);
        }
    }
    #[test]
    fn control_pair_lawyer_revalidates_after_enemy_response_without_rehiding_new_instance() {
        let mut g = game("teams");
        let target = board(&mut g, "JC001", 1, 4);
        g.board_mut(&target).unwrap().controller = 0;
        let lawyer = hand(&mut g, "XQ16", 0);
        let chase = hand(&mut g, "JC063", 2);
        resource(&mut g, 0, "XQ16", 2);
        resource(&mut g, 2, "JC063", 2);
        g.apply(
            0,
            Action {
                card_id: Some(lawyer),
                region: Some(0),
                ..Action::new("deploy")
            },
        )
        .unwrap();
        pass_stack(&mut g);
        select(&mut g, vec![target.clone()]);
        for seat in [0, 1] {
            g.apply(seat, Action::new("pass")).unwrap();
        }
        g.apply(
            2,
            Action {
                card_id: Some(chase),
                target_id: Some(target.clone()),
                option: Some("hide".into()),
                ..Action::new("play")
            },
        )
        .unwrap();
        // Resolve only the response, then retain the old target guard in a saved frame.
        while g.stack.len() > 1 {
            let seat = g
                .living(g.priority_team)
                .into_iter()
                .find(|s| !g.passed.contains(s))
                .unwrap();
            g.apply(seat, Action::new("pass")).unwrap();
        }
        let fresh = g.regions[4]
            .cards
            .iter()
            .find(|c| c.definition == "JC001")
            .unwrap()
            .id
            .clone();
        assert_ne!(fresh, target);
        let mut g: Game = serde_json::from_str(&serde_json::to_string(&g).unwrap()).unwrap();
        pass_stack(&mut g);
        assert_eq!(g.regions[4].cards[0].id, fresh);
        assert!(g.regions[4].cards[0].face_down);
        assert_eq!(g.resources(0), 0);
    }

    #[test]
    fn control_pair_lawyer_rejects_target_control_transferred_to_teammate_during_response() {
        // Explicit primitive arrangement: the current pool has no control-transfer card.
        let mut g = game("teams");
        let target = board(&mut g, "JC001", 0, 4);
        let lawyer = hand(&mut g, "XQ16", 0);
        resource(&mut g, 0, "XQ16", 2);
        g.apply(
            0,
            Action {
                card_id: Some(lawyer),
                region: Some(0),
                ..Action::new("deploy")
            },
        )
        .unwrap();
        pass_stack(&mut g);
        select(&mut g, vec![target.clone()]);
        g.board_mut(&target).unwrap().controller = 1;
        let mut g: Game = serde_json::from_str(&serde_json::to_string(&g).unwrap()).unwrap();
        pass_stack(&mut g);
        let stayed = g.board(&target).unwrap().1;
        assert!(!stayed.face_down);
        assert_eq!((stayed.owner, stayed.controller), (0, 1));
        assert_eq!(g.resources(0), 0);
    }

    #[test]
    fn assassin_reveal_uses_printed_cost_guard_for_all_four_owners_in_its_region() {
        let mut g = game("teams");
        let source = board(&mut g, "JC088", 0, 2);
        g.board_mut(&source).unwrap().face_down = true;
        let accepted = [
            board(&mut g, "JC125", 0, 2),
            board(&mut g, "JC084", 1, 2),
            board(&mut g, "JC085", 2, 2),
            board(&mut g, "JC084", 3, 2),
        ];
        let expensive = board(&mut g, "JC086", 2, 2);
        // A payment modifier cannot turn an expensive print into a legal target.
        g.modifiers.push(CostModifier {
            paid_reveal: false,
            actor: 2,
            filter: rules::CardFilter::Any,
            amount: 20,
            expires_turn: g.turn,
            uses: 1,
        });
        assert_eq!(g.effective_cost(2, g.board(&expensive).unwrap().1), 0);
        let hidden = board(&mut g, "JC084", 2, 2);
        g.board_mut(&hidden).unwrap().face_down = true;
        let outside = board(&mut g, "JC084", 3, 3);
        resource(&mut g, 0, "JC088", 3);
        g.apply(
            0,
            Action {
                card_id: Some(source.clone()),
                ..Action::new("reveal")
            },
        )
        .unwrap();
        pass_stack(&mut g);
        let pending = g.pending.as_ref().unwrap();
        assert_eq!(pending.choice.kind, "trigger");
        assert_eq!(
            pending
                .choice
                .options
                .iter()
                .map(|o| o.id.clone())
                .collect::<BTreeSet<_>>(),
            accepted.iter().cloned().collect()
        );
        assert_eq!(card("JC125").cost, 0);
        assert_eq!(card("JC085").cost, 2);
        assert!(card("JC086").cost > 2);
        select(&mut g, vec![accepted[3].clone()]);
        assert_eq!(
            g.stack.last().unwrap().frame.as_ref().unwrap().targets[0]
                .spec
                .printed_cost_max,
            Some(2)
        );
        let json = serde_json::to_string(&g).unwrap();
        let mut g: Game = serde_json::from_str(&json).unwrap();
        pass_stack(&mut g);
        assert!(g.board(&accepted[3]).is_none());
        assert_eq!(g.players[3].graveyard.last().unwrap().definition, "JC084");
        for id in accepted
            .iter()
            .take(3)
            .chain([&expensive, &hidden, &outside].into_iter())
        {
            assert!(g.board(id).is_some());
        }

        let mut ordinary = game("duel");
        let victim = board(&mut ordinary, "JC085", 1, 0);
        let source = hand(&mut ordinary, "JC088", 0);
        resource(&mut ordinary, 0, "JC088", 3);
        ordinary
            .apply(
                0,
                Action {
                    card_id: Some(source),
                    region: Some(0),
                    ..Action::new("deploy")
                },
            )
            .unwrap();
        pass_stack(&mut ordinary);
        assert!(ordinary.pending.is_none() && ordinary.board(&victim).is_some());
    }

    #[test]
    fn assassin_paid_hide_preserves_exhaustion_and_returns_attachment_to_its_owner() {
        let mut g = game("duel");
        let source = board(&mut g, "JC088", 0, 0);
        g.board_mut(&source).unwrap().exhausted = true;
        resource(&mut g, 0, "JC088", 1);
        let rejected = serde_json::to_string(&g).unwrap();
        let action = Action {
            card_id: Some(source.clone()),
            ability_id: Some("hide-self".into()),
            ..Action::new("activate")
        };
        assert!(g.apply(0, action.clone()).is_err());
        assert_eq!(serde_json::to_string(&g).unwrap(), rejected);
        resource(&mut g, 0, "JC088", 1);
        let equipment = g.make_card("BQ022", 1);
        g.attachments.push(Attachment {
            card: equipment,
            host_id: source.clone(),
        });
        g.apply(0, action).unwrap();
        assert_eq!(g.resources(0), 0);
        assert!(g.board(&source).is_some());
        pass_stack(&mut g);
        assert!(g.board(&source).is_none());
        let hidden = g.regions[0]
            .cards
            .iter()
            .find(|c| c.definition == "JC088")
            .unwrap();
        assert!(hidden.face_down && hidden.exhausted);
        assert_eq!(hidden.controller, 0);
        assert!(g.attachments.is_empty());
        assert_eq!(g.players[1].hand.last().unwrap().definition, "BQ022");
        assert!(!g
            .legal_actions(0)
            .iter()
            .any(|a| a.action.kind == "activate" && a.action.card_id.as_ref() == Some(&hidden.id)));
    }

    #[test]
    fn assassin_reveal_target_that_hides_in_response_is_not_destroyed_or_repaid() {
        let mut g = game("duel");
        let source = board(&mut g, "JC088", 0, 0);
        g.board_mut(&source).unwrap().face_down = true;
        let target = board(&mut g, "JC085", 1, 0);
        resource(&mut g, 0, "JC088", 3);
        resource(&mut g, 1, "JC063", 4);
        let hide = hand(&mut g, "JC063", 1);
        g.apply(
            0,
            Action {
                card_id: Some(source),
                ..Action::new("reveal")
            },
        )
        .unwrap();
        pass_stack(&mut g);
        select(&mut g, vec![target.clone()]);
        g.apply(0, Action::new("pass")).unwrap();
        g.apply(
            1,
            Action {
                card_id: Some(hide),
                target_id: Some(target.clone()),
                option: Some("hide".into()),
                ..Action::new("play")
            },
        )
        .unwrap();
        pass_stack(&mut g);
        assert!(g.board(&target).is_none());
        let saved = g.regions[0]
            .cards
            .iter()
            .find(|c| c.definition == "JC085")
            .unwrap();
        assert_ne!(saved.id, target);
        assert!(saved.face_down);
        assert_eq!(g.resources(0), 0);
        assert!(!g.players[1]
            .graveyard
            .iter()
            .any(|c| c.definition == "JC085"));
    }

    #[test]
    fn assassin_reveal_can_decline_or_have_no_target_and_keeps_exhaustion() {
        for exhausted in [false, true] {
            for eligible in [false, true] {
                let mut g = game("duel");
                let old_source = board(&mut g, "JC088", 0, 0);
                let source = g.board_mut(&old_source).unwrap();
                source.face_down = true;
                source.exhausted = exhausted;
                let victim = board(&mut g, if eligible { "JC085" } else { "JC086" }, 1, 0);
                resource(&mut g, 0, "JC088", 3);
                g.apply(
                    0,
                    Action {
                        card_id: Some(old_source.clone()),
                        ..Action::new("reveal")
                    },
                )
                .unwrap();
                assert_eq!(g.resources(0), 0); // Paid before the response window.
                assert!(g.board(&old_source).is_none());
                pass_stack(&mut g);
                if eligible {
                    assert_eq!(g.pending.as_ref().unwrap().choice.min, Some(0));
                    select(&mut g, vec![]);
                }
                assert!(g.pending.is_none() && g.stack.is_empty());
                assert!(g.board(&victim).is_some());
                let face_up = g.regions[0]
                    .cards
                    .iter()
                    .find(|c| c.definition == "JC088")
                    .unwrap();
                assert_ne!(face_up.id, old_source);
                assert!(!face_up.face_down);
                assert_eq!(face_up.exhausted, exhausted);
                assert_eq!(g.resources(0), 0);
            }
        }
    }

    #[test]
    fn assassin_self_hide_responds_to_its_trigger_without_cancelling_the_paid_frame() {
        let mut g = game("teams");
        let old_source = board(&mut g, "JC088", 0, 0);
        g.board_mut(&old_source).unwrap().face_down = true;
        let victim = board(&mut g, "JC085", 3, 0);
        resource(&mut g, 0, "JC088", 5);
        g.apply(
            0,
            Action {
                card_id: Some(old_source),
                ..Action::new("reveal")
            },
        )
        .unwrap();
        assert_eq!(g.resources(0), 2);
        pass_stack(&mut g);
        select(&mut g, vec![victim.clone()]);
        let face_up = g.regions[0]
            .cards
            .iter()
            .find(|c| c.definition == "JC088")
            .unwrap()
            .id
            .clone();
        g.apply(
            0,
            Action {
                card_id: Some(face_up.clone()),
                ability_id: Some("hide-self".into()),
                ..Action::new("activate")
            },
        )
        .unwrap();
        assert_eq!(g.resources(0), 0);
        assert!(g.board(&face_up).is_some()); // Effect waits on the stack; payment does not.
        assert_eq!(g.stack.len(), 2);
        assert!(
            matches!(&g.stack.last().unwrap().frame.as_ref().unwrap().already_paid[..], [PaidCost::Assets(ids)] if ids.len() == 2)
        );
        let mut g: Game = serde_json::from_str(&serde_json::to_string(&g).unwrap()).unwrap();
        pass_stack(&mut g);
        assert!(g.board(&face_up).is_none() && g.board(&victim).is_none());
        assert_eq!(g.players[3].graveyard.last().unwrap().definition, "JC085");
        let hidden = g.regions[0]
            .cards
            .iter()
            .find(|c| c.definition == "JC088")
            .unwrap();
        assert!(hidden.face_down);
        assert_ne!(hidden.id, face_up);
        assert_eq!(g.resources(0), 0);
        for seat in 0..4 {
            let view = serde_json::to_value(g.view(seat)).unwrap();
            let projected = view["regions"][0]["characters"]
                .as_array()
                .unwrap()
                .iter()
                .find(|c| c["instanceId"] == hidden.id)
                .unwrap();
            if seat == 0 {
                assert_eq!(projected["cardId"], "JC088");
            } else {
                assert_eq!(projected["name"], "暗藏者");
                for secret in [
                    "cardId", "text", "cost", "icons", "defense", "color", "magic",
                ] {
                    assert!(projected.get(secret).is_none());
                }
            }
        }
    }

    #[test]
    fn assassin_self_hide_uses_controller_payment_and_privacy_after_control_transfer() {
        let mut g = game("teams");
        // Synthetic control transfer: the admitted pool has no control-stealing card.
        let source = board(&mut g, "JC088", 1, 0);
        g.board_mut(&source).unwrap().controller = 0;
        resource(&mut g, 0, "JC088", 2);
        resource(&mut g, 1, "JC088", 2);
        g.apply(
            0,
            Action {
                card_id: Some(source.clone()),
                ability_id: Some("hide-self".into()),
                ..Action::new("activate")
            },
        )
        .unwrap();
        assert_eq!((g.resources(0), g.resources(1)), (0, 2));
        pass_stack(&mut g);
        let hidden = &g.regions[0].cards[0];
        assert_eq!((hidden.owner, hidden.controller), (1, 0));
        assert!(hidden.face_down);
        assert_ne!(hidden.id, source);
        assert_eq!(
            g.view(0).regions[0].characters[0].card_id.as_deref(),
            Some("JC088")
        );
        for seat in 1..4 {
            assert!(g.view(seat).regions[0].characters[0].card_id.is_none());
        }
    }

    #[test]
    fn detective_only_reveal_triggers_once_can_decline_and_handles_exhausted_or_no_target() {
        let mut deployed = game("duel");
        let hidden = board(&mut deployed, "LC21", 1, 0);
        deployed.board_mut(&hidden).unwrap().face_down = true;
        let detective = hand(&mut deployed, "JC058", 0);
        resource(&mut deployed, 0, "JC058", 3);
        deployed
            .apply(
                0,
                Action {
                    card_id: Some(detective),
                    region: Some(0),
                    ..Action::new("deploy")
                },
            )
            .unwrap();
        pass_stack(&mut deployed);
        assert!(deployed.pending.is_none()); // Ordinary face-up deployment is not Reveal.
        assert!(deployed.board(&hidden).is_some());

        for (has_target, exhausted) in [(true, false), (true, true), (false, false), (false, true)]
        {
            let mut g = game("duel");
            // Explicit initial layout; every declaration and choice below is an Action.
            let detective = board(&mut g, "JC058", 0, 0);
            let c = g.board_mut(&detective).unwrap();
            c.face_down = true;
            c.exhausted = exhausted;
            let target = has_target.then(|| {
                let id = board(&mut g, "LC21", 1, 0);
                g.board_mut(&id).unwrap().face_down = true;
                id
            });
            resource(&mut g, 0, "JC058", 3);
            g.apply(
                0,
                Action {
                    card_id: Some(detective.clone()),
                    ..Action::new("reveal")
                },
            )
            .unwrap();
            assert!(g.pending.is_none()); // The Reveal card must first resolve.
            pass_stack(&mut g);
            let revealed = g.regions[0]
                .cards
                .iter()
                .find(|c| c.definition == "JC058")
                .unwrap();
            assert_ne!(revealed.id, detective);
            assert!(!revealed.face_down);
            assert_eq!(revealed.exhausted, exhausted);
            assert_eq!(g.resources(0), 0);
            if let Some(target) = target {
                let pending = g.pending.as_ref().unwrap();
                assert_eq!(pending.choice.kind, "trigger");
                assert_eq!(pending.choice.options.len(), 1);
                assert_eq!(pending.choice.options[0].id, target);
                assert_eq!(pending.choice.allow_decline, Some(true));
                select(&mut g, vec![]);
                assert!(g.board(&target).is_some());
            } else {
                assert!(g.pending.is_none()); // No legal hidden target means no declaration.
            }
            assert!(g.stack.is_empty() && g.effects.is_empty() && g.pending.is_none());
        }
    }
    #[test]
    fn detective_targets_all_sides_same_region_without_private_leaks_or_hidden_death() {
        let mut g = game("teams");
        let detective = board(&mut g, "JC058", 0, 2);
        g.board_mut(&detective).unwrap().face_down = true;
        let own = board(&mut g, "JC125", 0, 2);
        let teammate = board(&mut g, "LC21", 1, 2);
        let enemy = board(&mut g, "XQ12", 2, 2);
        let distant = board(&mut g, "LC20", 3, 1);
        let already_revealing = board(&mut g, "JC125", 3, 2);
        for id in [&own, &teammate, &enemy, &distant, &already_revealing] {
            g.board_mut(id).unwrap().face_down = true;
        }
        let face_up = board(&mut g, "LC23", 2, 2);
        resource(&mut g, 0, "JC058", 3);
        resource(&mut g, 3, "JC125", 1);
        for seat in [0, 1] {
            g.apply(seat, Action::new("pass")).unwrap();
        }
        g.apply(
            3,
            Action {
                card_id: Some(already_revealing.clone()),
                ..Action::new("reveal")
            },
        )
        .unwrap();
        let revealing_stack_card = g.stack[0].card.as_ref().unwrap().id.clone();
        for seat in [2, 3] {
            g.apply(seat, Action::new("pass")).unwrap();
        }
        g.apply(
            0,
            Action {
                card_id: Some(detective),
                ..Action::new("reveal")
            },
        )
        .unwrap();
        for seat in [0, 1, 2, 3] {
            g.apply(seat, Action::new("pass")).unwrap();
        }
        assert_eq!(g.stack.len(), 1); // The earlier Reveal is still a stack card, not a hidden entity.
        let choice = g.pending.as_ref().unwrap().choice.clone();
        assert_eq!(
            choice
                .options
                .iter()
                .map(|o| o.id.clone())
                .collect::<BTreeSet<_>>(),
            BTreeSet::from([own.clone(), teammate.clone(), enemy.clone()])
        );
        for excluded in [
            &distant,
            &face_up,
            &already_revealing,
            &revealing_stack_card,
        ] {
            assert!(choice.options.iter().all(|o| o.id != *excluded));
        }
        for id in [&teammate, &enemy] {
            let c = choice
                .options
                .iter()
                .find(|o| o.id == *id)
                .unwrap()
                .card
                .as_ref()
                .unwrap();
            assert_eq!(c.name, "暗藏者");
            assert!(c.card_id.is_none() && c.text.is_none() && c.cost.is_none());
        }
        assert_eq!(
            choice
                .options
                .iter()
                .find(|o| o.id == own)
                .unwrap()
                .card
                .as_ref()
                .unwrap()
                .card_id
                .as_deref(),
            Some("JC125")
        );
        for viewer in [1, 2, 3] {
            let view = g.view(viewer);
            assert!(view.pending_choice.is_none());
            assert_eq!(view.waiting_choice.unwrap().player_id, "p0");
        }
        let before = serde_json::to_string(&g).unwrap();
        assert!(g
            .apply(
                0,
                Action {
                    choice_id: Some(choice.id.clone()),
                    selected: Some(vec![face_up]),
                    ..Action::new("choose")
                }
            )
            .is_err());
        assert_eq!(serde_json::to_string(&g).unwrap(), before);

        for (target, owner) in [(own, 0), (teammate, 1), (enemy, 2)] {
            let mut branch = Game::from_persisted(&before).unwrap();
            select(&mut branch, vec![target.clone()]);
            for viewer in 0..4 {
                let view = branch.view(viewer);
                let summary = &view.stack.last().unwrap().target_summaries[0];
                assert!(summary.label.starts_with("暗藏者·"));
                assert_eq!(summary.kind, "hidden");
                assert!(summary.valid);
            }
            for seat in [0, 1, 2, 3] {
                branch.apply(seat, Action::new("pass")).unwrap();
            }
            assert_eq!(branch.stack.len(), 1); // Full-team passing resolves only the top ability.
            assert!(branch.pending.is_none()); // XQ12 is hidden, so its printed Death does not trigger.
            assert!(branch.board(&target).is_none());
            assert_eq!(branch.players[owner].graveyard.len(), 1);
            assert_ne!(branch.players[owner].graveyard[0].id, target);
            assert!(!branch.players[owner].graveyard[0].face_down);
            pass_stack(&mut branch);
            assert!(branch.pending.is_none());
        }
    }
    #[test]
    fn detective_target_reveal_cancels_without_refund_but_source_death_keeps_effect() {
        for kill_source in [false, true] {
            let mut g = game("duel");
            let detective = board(&mut g, "JC058", 0, 0);
            g.board_mut(&detective).unwrap().face_down = true;
            let target = board(&mut g, if kill_source { "XQ12" } else { "LC21" }, 1, 0);
            g.board_mut(&target).unwrap().face_down = true;
            resource(&mut g, 0, "JC058", 3);
            let murder = if kill_source {
                resource(&mut g, 1, "JC091", 3);
                Some(hand(&mut g, "JC091", 1))
            } else {
                resource(&mut g, 1, "JC125", card("LC21").cost as usize);
                None
            };
            g.apply(
                0,
                Action {
                    card_id: Some(detective),
                    ..Action::new("reveal")
                },
            )
            .unwrap();
            pass_stack(&mut g);
            let source = g.regions[0]
                .cards
                .iter()
                .find(|c| c.definition == "JC058")
                .unwrap()
                .id
                .clone();
            select(&mut g, vec![target.clone()]);
            assert_eq!(g.stack.len(), 1);
            g.apply(0, Action::new("pass")).unwrap();
            let response = if let Some(murder) = murder {
                Action {
                    card_id: Some(murder),
                    target_id: Some(source.clone()),
                    ..Action::new("play")
                }
            } else {
                Action {
                    card_id: Some(target.clone()),
                    ..Action::new("reveal")
                }
            };
            g.apply(1, response).unwrap();
            if !kill_source {
                let summary = &g.view(0).stack[0].target_summaries[0];
                assert_eq!(summary.status, "missing"); // Declaration already removed the old hidden entity.
                assert!(!summary.valid);
            }
            g.apply(1, Action::new("pass")).unwrap();
            g.apply(0, Action::new("pass")).unwrap();
            assert_eq!(g.stack.len(), 1);
            assert_eq!(g.resources(0), 0);
            assert_eq!(g.resources(1), 0);
            if kill_source {
                assert!(g.board(&source).is_none());
                assert!(g.view(1).stack[0].target_summaries[0].valid);
            }
            let persisted = serde_json::to_string(&g).unwrap();
            let mut resumed = Game::from_persisted(&persisted).unwrap();
            assert_eq!(serde_json::to_string(&resumed).unwrap(), persisted);
            pass_stack(&mut resumed);
            assert!(resumed.stack.is_empty() && resumed.pending.is_none());
            if kill_source {
                assert!(resumed.board(&target).is_none());
                assert_eq!(resumed.players[0].graveyard[0].definition, "JC058");
                assert_eq!(resumed.players[1].graveyard.len(), 2); // Murder then the destroyed hidden XQ12.
            } else {
                assert!(resumed.players[1].graveyard.is_empty());
                let new_target = resumed.regions[0]
                    .cards
                    .iter()
                    .find(|c| c.definition == "LC21")
                    .unwrap();
                assert_ne!(new_target.id, target);
                assert!(!new_target.face_down);
                assert!(resumed
                    .log
                    .iter()
                    .any(|e| e.text.contains("坚毅的刑警：原目标") && e.text.contains("费用不退")));
            }
        }
    }
    #[test]
    fn teams_require_all_passes_and_own_action_resets_pass_records() {
        let mut g = game("teams");
        g.apply(0, Action::new("pass")).unwrap();
        assert_eq!(g.priority_team, 0);
        assert!(g.passed.contains(&0));
        let id = g.players[1].hand[0].id.clone();
        g.apply(
            1,
            Action {
                card_id: Some(id),
                ..Action::new("asset")
            },
        )
        .unwrap();
        assert!(g.passed.is_empty());
        g.apply(0, Action::new("pass")).unwrap();
        g.apply(1, Action::new("pass")).unwrap();
        assert_eq!(g.priority_team, 1);
        g.apply(2, Action::new("pass")).unwrap();
        assert_eq!(g.window, Some(Window::Action(0)));
        g.apply(3, Action::new("pass")).unwrap();
        assert_eq!(g.window, Some(Window::Action(1)));
    }
    #[test]
    fn distance_public_restriction_and_rejected_command_are_noop() {
        let mut g = game("teams");
        resource(&mut g, 0, "JC014", 5);
        let public = hand(&mut g, "JC014", 0);
        let before = serde_json::to_string(&g).unwrap();
        assert!(g
            .apply(
                0,
                Action {
                    card_id: Some(public.clone()),
                    region: Some(4),
                    ..Action::new("deploy")
                }
            )
            .is_err());
        assert_eq!(serde_json::to_string(&g).unwrap(), before);
        assert!(g
            .apply(
                0,
                Action {
                    card_id: Some(public),
                    region: Some(0),
                    ..Action::new("conceal")
                }
            )
            .is_err());
        assert_eq!(serde_json::to_string(&g).unwrap(), before);
    }
    #[test]
    fn extra_influence_contest_offers_a_new_fast_window() {
        let mut g = crate::unit_support::game();
        g.regions[0].card = g.make_card("DQWM005", 0);
        let hidden = crate::unit_support::field(&mut g, "JC125", 0);
        g.board_mut(&hidden).unwrap().face_down = true;
        let can_reveal = |g: &Game| g.legal_actions(0).iter().any(|legal|
            legal.action.kind == "reveal" && legal.action.card_id.as_deref() == Some(hidden.as_str()));

        g.open_region_contest(0, 2);
        assert!(can_reveal(&g));
        for _ in 0..4 { crate::unit_support::pass(&mut g); }
        assert_eq!(g.window, Some(Window::After(0, 2)));
        assert_eq!(g.influence_contests[0].completed, 1);
        for _ in 0..4 { crate::unit_support::pass(&mut g); }
        assert_eq!(g.window, Some(Window::Before(0, 2)));
        assert_eq!(g.influence_contests[0].completed, 1);
        assert!(can_reveal(&g));
        crate::unit_support::act(&mut g, 0, Action { card_id: Some(hidden), ..Action::new("reveal") });
        crate::unit_support::top(&mut g);
        for _ in 0..4 { crate::unit_support::pass(&mut g); }
        assert_eq!(g.influence_contests[0].completed, 2);
    }

    #[test]
    fn empty_district_with_extra_influence_completes_both_contests() {
        let mut g = crate::unit_support::game();
        g.regions[0].card = g.make_card("DQWM005", 0);
        board(&mut g, "JC125", 0, 1);
        g.open_region_contest(0, 2);
        g.drive().unwrap();
        assert_eq!(g.window, Some(Window::Before(1, 0)));
        let progress = &g.influence_contests[0];
        assert_eq!((progress.completed, progress.ended), (2, true));
    }
    #[test]
    fn region_attachment_alone_keeps_its_investigation_window() {
        let mut g = crate::unit_support::game();
        let card = g.make_card("JC120", 0);
        g.attachments.push(Attachment { card, host_id: g.regions[0].card.id.clone() });
        g.open_region_contest(0, 0);
        g.drive().unwrap();
        assert_eq!(g.window, Some(Window::Before(0, 0)));
        assert_eq!(g.contest_counts(0, 0), [1, 0]);
    }
    #[test]
    fn regional_contest_log_follows_play_order() {
        let mut g = game("duel");
        let district = card(&g.regions[0].card.definition);
        let name = &district.name;
        let threshold = district.threshold.unwrap();
        let points = district.points.unwrap();
        let next = g.regions[1].card.name();
        board(&mut g, "LC23", 0, 0);
        board(&mut g, "LC22", 1, 0);
        g.place_influence(0, 0, threshold - 1);
        for _ in 0..64 {
            if g.window == Some(Window::After(1, 0)) { break; }
            let (seat, action) = if g.pending.is_some() {
                bot_choice(&g)
            } else {
                (g.priority_team, Action::new("pass"))
            };
            g.apply(seat, action).unwrap();
        }
        let view = g.view(1);
        let mut notes = view.log.iter().map(|entry| entry.text.as_str());
        println!("{}", notes.clone().collect::<Vec<_>>().join("\n"));
        for expected in [
            "全场 · 机动：无人参与，跳过".into(),
            format!("{name} · 调查对抗开始"),
            format!("{name} · 调查：团队1 1 对 团队2 0，团队1 胜（预测至多 1 张，抽 1 张）"),
            format!("{name} · 战斗对抗开始"),
            format!("{name} · 战斗：团队1 1 对 团队2 1，平局"),
            format!("{name} · 势力对抗开始"),
            format!("{name} · 势力：团队1 1 对 团队2 0，团队1 胜（放置 1 个势力标志）"),
            format!("{name} · 势力：团队1 放置 1 个势力标志（{threshold}/{threshold}）"),
            format!("{name} · 控制：团队1 取得控制，计分前可进行快速行动"),
            format!("{name} · 计分：A 将地区收入计分区，团队1 +{points} 分（共 {points} 分）"),
            format!("{next} · 调查：无人参与，跳过"),
        ] {
            assert!(notes.any(|note| note == expected), "缺少或顺序有误：{expected}");
        }
    }
    #[test]
    fn icon_difference_investigation_sorts_then_draws_one() {
        let mut g = game("duel");
        board(&mut g, "LC24", 0, 0);
        board(&mut g, "LC24", 0, 0);
        let hand_before = g.players[0].hand.len();
        let deck_before = g.players[0].deck.len();
        g.begin_window(Window::Before(0, 0));
        g.close_window().unwrap();
        g.drive().unwrap();
        let p = g.pending.clone().unwrap();
        assert_eq!(p.choice.kind, "investigation");
        assert_eq!(p.choice.amount, Some(4));
        let ids = p
            .choice
            .options
            .iter()
            .map(|c| c.id.clone())
            .collect::<Vec<_>>();
        let expected = card(&g.players[0].deck[3].definition).id.clone();
        g.apply(
            0,
            Action {
                choice_id: Some(p.choice.id),
                top: Some(vec![ids[3].clone()]),
                bottom: Some(ids[..3].to_vec()),
                ..Action::new("choose")
            },
        )
        .unwrap();
        assert_eq!(g.players[0].hand.len(), hand_before + 1);
        assert_eq!(g.players[0].deck.len(), deck_before - 1);
        assert_eq!(g.players[0].hand.last().unwrap().definition, expected);
    }
    #[test]
    fn combat_difference_kill_guard_simultaneous_damage_and_barrier() {
        let mut g = game("duel");
        board(&mut g, "JC016", 0, 0);
        let guard = board(&mut g, "LC21", 1, 0);
        let target = board(&mut g, "LC24", 1, 0);
        let barrier = board(&mut g, "JZ08", 1, 0);
        g.board_mut(&guard).unwrap().exhausted = true;
        g.begin_window(Window::Before(0, 1));
        g.close_window().unwrap();
        g.drive().unwrap();
        let p = g.pending.clone().unwrap();
        assert_eq!(p.choice.amount, Some(2));
        assert!(g.log.iter().any(|entry| entry.text.ends_with("团队1 胜（待分配战斗伤害 2 点）")));
        let before = serde_json::to_string(&g).unwrap();
        assert!(g
            .apply(
                0,
                Action {
                    choice_id: Some(p.choice.id.clone()),
                    allocations: Some(BTreeMap::from([(target.clone(), 2)])),
                    ..Action::new("choose")
                }
            )
            .is_err());
        assert_eq!(serde_json::to_string(&g).unwrap(), before);
        g.apply(
            0,
            Action {
                choice_id: Some(p.choice.id),
                allocations: Some(BTreeMap::from([(guard.clone(), 1), (barrier.clone(), 1)])),
                ..Action::new("choose")
            },
        )
        .unwrap();
        assert!(g.board(&guard).is_none() && g.board(&barrier).is_none());
        assert!(g.board(&target).is_some());
    }
    #[test]
    fn influence_difference_cancels_enemy_and_privilege_requires_contribution() {
        let mut g = game("duel");
        board(&mut g, "LC23", 0, 0);
        board(&mut g, "LC22", 0, 0);
        g.regions[0].influence = [0, 1];
        g.begin_window(Window::Before(0, 2));
        g.close_window().unwrap();
        g.drive().unwrap();
        assert_eq!(g.regions[0].influence, [1, 0]);
        assert!(g.log.iter().any(|entry| entry.text.contains("放置 2 个势力标志，其中 1 个与团队2 的标志抵消（1/")));
        g.begin_window(Window::Before(1, 0));
        resource(&mut g, 0, "JC125", 2);
        assert!(g.apply(0, Action::new("privilege")).is_err());
        board(&mut g, "LC20", 0, 1);
        board(&mut g, "JC003", 1, 1);
        g.apply(0, Action::new("privilege")).unwrap();
        assert!(g.log.iter().any(|entry| entry.text.contains("团队1 1 对 团队2 1，团队1 凭先手特权获胜")));
        assert!(g.privilege_used);
        assert_eq!(g.pending.as_ref().unwrap().choice.amount, Some(1));
    }
    #[test]
    fn board_move_primitive_preserves_entity_without_enter_or_unique_events() {
        // Explicit primitive fixture: LC20 has no card ability that moves itself.
        let mut g = game("duel");
        board(&mut g, "JC059", 0, 0);
        board(&mut g, "JC059", 0, 1);
        let counselor = board(&mut g, "LC20", 0, 0);
        let c = g.board_mut(&counselor).unwrap();
        c.exhausted = true;
        c.damage = 1;
        let original = serde_json::to_string(g.board(&counselor).unwrap().1).unwrap();

        move_fixture(&mut g, &counselor, 1);
        let (region, c) = g.board(&counselor).unwrap();
        assert_eq!(region, 1);
        assert_eq!(serde_json::to_string(c).unwrap(), original);
        assert!(
            g.effects.is_empty(),
            "moving must not declare LC20's Enter ability"
        );

        let before_same_region = serde_json::to_string(&g).unwrap();
        move_fixture(&mut g, &counselor, 1);
        assert_eq!(serde_json::to_string(&g).unwrap(), before_same_region);

        let unique = board(&mut g, "LC23", 0, 0);
        move_fixture(&mut g, &unique, 1);
        assert!(g.effects.is_empty(), "moving must not re-run Unique checks");

        g.enter_triggers(0, "LC20", &counselor, false);
        assert_eq!(g.effects.len(), 1);
        assert!(matches!(
            g.effects.front(),
            Some(Effect::Declare { declaration })
                if declaration.ability.event == Some(Event::Enter)
        ));
        g.enter_triggers(0, "LC23", &unique, true);
        assert!(g
            .effects
            .iter()
            .any(|effect| matches!(effect, Effect::Unique { .. })));
        assert!(g.effects.iter().any(|effect| matches!(
            effect,
            Effect::Declare { declaration }
                if declaration.ability.event == Some(Event::Reveal)
        )));
    }

    #[test]
    fn surgeon_is_public_and_heal_pays_two_assets_and_exhausts_source_atomically() {
        let mut g = game("duel");
        let doctor = hand(&mut g, "LC19", 0);
        let target = board(&mut g, "JC059", 0, 0);
        g.board_mut(&target).unwrap().wounds = 1;
        resource(&mut g, 0, "JC125", 6);

        let before_conceal = serde_json::to_string(&g).unwrap();
        assert!(g
            .apply(
                0,
                Action {
                    card_id: Some(doctor.clone()),
                    region: Some(0),
                    ..Action::new("conceal")
                }
            )
            .is_err());
        assert_eq!(serde_json::to_string(&g).unwrap(), before_conceal);
        g.apply(
            0,
            Action {
                card_id: Some(doctor),
                region: Some(0),
                ..Action::new("deploy")
            },
        )
        .unwrap();
        pass_stack(&mut g);
        let doctor = g.regions[0]
            .cards
            .iter()
            .find(|c| c.definition == "LC19")
            .unwrap()
            .id
            .clone();
        let heal = Action {
            card_id: Some(doctor.clone()),
            target_id: Some(target.clone()),
            ability_id: Some("heal".into()),
            ..Action::new("activate")
        };
        let before_payment = g.resources(0);
        g.apply(0, heal.clone()).unwrap();
        assert_eq!(g.resources(0), before_payment - 2);
        assert!(g.board(&doctor).unwrap().1.exhausted);
        assert_eq!(g.board(&target).unwrap().1.wounds, 1);
        pass_stack(&mut g);
        assert_eq!(g.board(&target).unwrap().1.wounds, 0);

        let before_repeat = serde_json::to_string(&g).unwrap();
        let error = g.apply(0, heal).unwrap_err();
        assert!(error.contains("横置"));
        assert_eq!(serde_json::to_string(&g).unwrap(), before_repeat);
    }

    #[test]
    fn heal_entry_angru_and_witch_card_abilities() {
        let mut g = game("duel");
        let doctor = board(&mut g, "LC19", 0, 0);
        let target = board(&mut g, "JC059", 0, 0);
        g.board_mut(&target).unwrap().wounds = 1;
        resource(&mut g, 0, "JC125", 10);
        g.apply(
            0,
            Action {
                card_id: Some(doctor),
                target_id: Some(target.clone()),
                ..Action::new("activate")
            },
        )
        .unwrap();
        pass_stack(&mut g);
        assert_eq!(g.board(&target).unwrap().1.wounds, 0);
        g.board_mut(&target).unwrap().wounds = 1;
        let counselor = board(&mut g, "LC20", 0, 0);
        g.enter_triggers(0, "LC20", &counselor, false);
        g.drive().unwrap();
        select(&mut g, vec![target.clone()]);
        pass_stack(&mut g);
        assert_eq!(g.board(&target).unwrap().1.wounds, 0);
        let ang = board(&mut g, "LC23", 0, 0);
        g.enter_triggers(0, "LC23", &ang, true);
        g.drive().unwrap();
        select(&mut g, vec![target.clone()]);
        pass_stack(&mut g);
        assert!(g.board(&target).unwrap().1.exhausted && g.board(&ang).unwrap().1.exhausted);
        let witch = board(&mut g, "LC24", 0, 0);
        g.enter_triggers(0, "LC24", &witch, false);
        g.drive().unwrap();
        accept(&mut g);
        assert_eq!(g.pending.as_ref().unwrap().choice.amount, Some(2));
    }
    #[test]
    fn watchers_target_category_locks_and_shield_terminates() {
        let mut g = game("duel");
        let source = board(&mut g, "JC003", 0, 0);
        let target = board(&mut g, "JC125", 1, 1);
        resource(&mut g, 0, "JC125", 5);
        g.apply(
            0,
            Action {
                card_id: Some(source.clone()),
                target_id: Some(target.clone()),
                ..Action::new("activate")
            },
        )
        .unwrap();
        assert!(g.board(&source).unwrap().1.exhausted);
        g.board_mut(&target).unwrap().shield = 1;
        pass_stack(&mut g);
        assert!(!g.board(&target).unwrap().1.exhausted);
        assert_eq!(g.board(&target).unwrap().1.shield, 0);
        let keeper = board(&mut g, "JC002", 0, 1);
        g.enter_triggers(0, "JC002", &keeper, true);
        g.drive().unwrap();
        select(&mut g, vec![target.clone()]);
        let (_, c) = g.remove_board(&target).unwrap();
        let mut c = g.fresh(c);
        c.face_down = true;
        g.regions[1].cards.push(c);
        pass_stack(&mut g);
        assert!(!g.regions[1].cards.last().unwrap().exhausted);
    }
    #[test]
    fn mobility_adjacent_only_and_preserves_entity() {
        let mut g = game("teams");
        let id = board(&mut g, "JC014", 0, 2);
        board(&mut g, "JC059", 0, 2);
        board(&mut g, "JC059", 0, 3);
        g.board_mut(&id).unwrap().damage = 1;
        g.begin_window(Window::Mobility);
        let (r, c) = g.board(&id).unwrap();
        let source = g.source_snapshot(c, Some(r));
        g.emit_event(0, source, Event::ConfrontationStart);
        g.drive().unwrap();
        let p = g.pending.as_ref().unwrap();
        assert_eq!(
            p.choice
                .options
                .iter()
                .map(|x| x.id.as_str())
                .collect::<Vec<_>>(),
            vec!["region:1", "region:3"]
        );
        select(&mut g, vec!["region:3".into()]);
        assert_eq!(g.view(2).stack.last().unwrap().region, Some(2));
        pass_stack(&mut g);
        assert_eq!(g.board(&id).unwrap().0, 3);
        assert!(g.log.iter().any(|entry| entry.text == format!("{} · 机动：{} 移至{}",
            g.regions[2].card.name(), card("JC014").name, g.regions[3].card.name())));
        assert_eq!(g.board(&id).unwrap().1.damage, 1);
    }
    #[test]
    fn police_security_and_chase_apply_printed_rules() {
        let mut g = game("duel");
        let hidden = board(&mut g, "LC23", 1, 0);
        g.board_mut(&hidden).unwrap().face_down = true;
        let police = board(&mut g, "JC056", 0, 0);
        g.enter_triggers(0, "JC056", &police, false);
        g.drive().unwrap();
        accept(&mut g);
        assert!(g.board(&hidden).unwrap().1.exhausted);
        let security = board(&mut g, "JC059", 0, 0);
        assert_eq!(g.defense(g.board(&police).unwrap().1, 0), 2);
        assert_eq!(g.defense(g.board(&security).unwrap().1, 0), 2);
        let barrier = board(&mut g, "JZ08", 1, 0);
        let spell = hand(&mut g, "JC063", 0);
        resource(&mut g, 0, "JC056", 5);
        assert!(g
            .apply(
                0,
                Action {
                    card_id: Some(spell.clone()),
                    target_id: Some(barrier),
                    option: Some("hide".into()),
                    ..Action::new("play")
                }
            )
            .is_err());
        g.apply(
            0,
            Action {
                card_id: Some(spell),
                target_id: Some(police.clone()),
                option: Some("hide".into()),
                ..Action::new("play")
            },
        )
        .unwrap();
        pass_stack(&mut g);
        assert!(g.board(&police).is_none());
        assert!(g.regions[0]
            .cards
            .iter()
            .any(|c| c.definition == "JC056" && c.face_down));
    }

    #[test]
    fn all_transaction_effects_and_recursion_death_choice() {
        let mut g = game("duel");
        let c = g.make_card("LC21", 1);
        let grave = c.id.clone();
        g.players[1].graveyard.push(c);
        let funeral = hand(&mut g, "XQ49", 0);
        resource(&mut g, 0, "JC125", 5);
        let n = g.players[0].hand.len();
        g.apply(
            0,
            Action {
                card_id: Some(funeral),
                target_id: Some(grave.clone()),
                ..Action::new("play")
            },
        )
        .unwrap();
        pass_stack(&mut g);
        assert_eq!(g.players[0].hand.len(), n);
        assert!(g.players[1].graveyard.iter().all(|c| c.id != grave));
        assert_eq!(g.players[1].deck.last().unwrap().definition, "LC21");
        let target = board(&mut g, "LC20", 1, 0);
        resource(&mut g, 0, "JC002", 3);
        let spell = hand(&mut g, "XQ03", 0);
        g.apply(
            0,
            Action {
                card_id: Some(spell),
                target_id: Some(target.clone()),
                ..Action::new("play")
            },
        )
        .unwrap();
        pass_stack(&mut g);
        assert!(g.board(&target).unwrap().1.exhausted);
        let spell = hand(&mut g, "JC118", 0);
        g.apply(
            0,
            Action {
                card_id: Some(spell),
                region: Some(0),
                ..Action::new("play")
            },
        )
        .unwrap();
        pass_stack(&mut g);
        assert!(g.regions[0].skip);
        let c = g.make_card("LC22", 0);
        let grave = c.id.clone();
        g.players[0].graveyard.push(c);
        resource(&mut g, 0, "JC086", 4);
        let necro = hand(&mut g, "JC092", 0);
        g.apply(
            0,
            Action {
                card_id: Some(necro),
                target_id: Some(grave),
                region: Some(2),
                ..Action::new("play")
            },
        )
        .unwrap();
        pass_stack(&mut g);
        assert!(g.regions[2]
            .cards
            .iter()
            .any(|c| c.definition == "LC22" && c.face_down));
        let corpse = g.make_card("LC20", 0);
        let corpse_id = corpse.id.clone();
        g.players[0].graveyard.push(corpse);
        let thief = board(&mut g, "JC086", 0, 2);
        g.enter_triggers(0, "JC086", &thief, false);
        g.drive().unwrap();
        select(&mut g, vec![corpse_id]);
        pass_stack(&mut g);
        assert_eq!(g.players[0].hand.last().unwrap().definition, "LC20");
        let slave = board(&mut g, "XQ12", 0, 2);
        g.damage(BTreeMap::from([(slave, 1)])).unwrap();
        g.drive().unwrap();
        select(&mut g, vec!["p1".into()]);
        pass_stack(&mut g);
        assert_eq!(g.pending.as_ref().unwrap().seat, 1);
        assert_eq!(g.pending.as_ref().unwrap().choice.kind, "discard");
    }

    #[test]
    fn normal_hide_resolution_projects_concealed_print_to_controller_instead_of_owner() {
        let mut g = game("duel");
        // Synthetic control transfer: no admitted card can naturally perform it.
        // The hide transition and subsequent projection use normal engine paths.
        let target = board(&mut g, "LC22", 1, 0);
        g.board_mut(&target).unwrap().controller = 0;
        let spell = hand(&mut g, "JC063", 0);
        resource(&mut g, 0, "JC056", 5);
        g.apply(
            0,
            Action {
                card_id: Some(spell),
                target_id: Some(target),
                option: Some("hide".into()),
                ..Action::new("play")
            },
        )
        .unwrap();
        pass_stack(&mut g);
        let controlled = g.regions[0]
            .cards
            .iter()
            .find(|c| c.definition == "LC22")
            .unwrap();
        assert_eq!((controlled.owner, controlled.controller), (1, 0));
        assert!(controlled.face_down);
        let mine = g.view(0);
        let former_owner = g.view(1);
        assert_eq!(
            mine.regions[0].characters[0].card_id.as_deref(),
            Some("LC22")
        );
        assert!(former_owner.regions[0].characters[0].card_id.is_none());
        assert!(former_owner.regions[0].characters[0].text.is_none());
        assert_eq!(former_owner.regions[0].characters[0].name, "暗藏者");
    }
    #[test]
    fn won_region_returns_cards_ordered_and_retreat_hand_no_death() {
        let mut g = game("duel");
        let a = board(&mut g, "LC21", 0, 0);
        let b = board(&mut g, "LC20", 0, 0);
        let retreat = board(&mut g, "JC016", 0, 0);
        let old_deck = g.players[0].deck.len();
        g.effect(Effect::Bottom { seat: 0, region: 0 }).unwrap();
        assert!(g.board(&retreat).is_none());
        assert_eq!(g.players[0].hand.last().unwrap().definition, "JC016");
        let p = g.pending.clone().unwrap();
        g.apply(
            0,
            Action {
                choice_id: Some(p.choice.id),
                bottom: Some(vec![b.clone(), a.clone()]),
                ..Action::new("choose")
            },
        )
        .unwrap();
        assert_eq!(g.players[0].deck.len(), old_deck + 2);
        assert_eq!(g.players[0].deck[old_deck].definition, "LC20");
        assert_eq!(g.players[0].deck[old_deck + 1].definition, "LC21");
        assert_ne!(g.players[0].deck[old_deck].id, b);
        assert!(g.players[0].graveyard.is_empty());
    }
    #[test]
    fn unique_mandatory_sacrifice_and_world_effects() {
        let mut g = game("duel");
        let first = board(&mut g, "LC23", 0, 0);
        let second = board(&mut g, "LC23", 0, 1);
        g.enter_triggers(0, "LC23", &second, false);
        g.drive().unwrap();
        assert_eq!(g.pending.as_ref().unwrap().choice.min, Some(1));
        select(&mut g, vec![first]);
        assert_eq!(g.players[0].graveyard.last().unwrap().definition, "LC23");
        region_effect_fixture(&mut g, "DQJC107");
        g.drive().unwrap();
        let selected = g.pending.as_ref().unwrap().choice.options[4].id.clone();
        let definition = g.players[0].deck[4].definition.clone();
        select(&mut g, vec![selected]);
        assert_eq!(g.players[0].deck[0].definition, definition);
        let other = g.pending.as_ref().unwrap().choice.options[0].id.clone();
        select(&mut g, vec![other]);
        region_effect_fixture(&mut g, "DQJC112");
        g.drive().unwrap();
        let h = g.players[0].hand.len();
        let pick = g.players[0].hand[0].id.clone();
        select(&mut g, vec![pick]);
        assert_eq!(g.players[0].hand.len(), h);
        select(&mut g, vec![]);
        region_effect_fixture(&mut g, "DQJC114");
        g.drive().unwrap();
        select(&mut g, vec!["discard".into()]);
        pass_stack(&mut g);
        assert_eq!(g.pending.as_ref().unwrap().choice.min, Some(2));
        let ids = g.pending.as_ref().unwrap().choice.options[..2]
            .iter()
            .map(|x| x.id.clone())
            .collect();
        select(&mut g, ids);
        let ids = g.pending.as_ref().unwrap().choice.options[..2]
            .iter()
            .map(|x| x.id.clone())
            .collect();
        select(&mut g, ids);
        let hidden = board(&mut g, "JC125", 1, 1);
        g.board_mut(&hidden).unwrap().face_down = true;
        let chara = board(&mut g, "JC125", 1, 1);
        region_effect_fixture(&mut g, "DQJC113");
        g.drive().unwrap();
        assert!(g.board(&chara).is_none());
        assert!(g.board(&hidden).is_some());
    }
    fn bot_choice(g: &Game) -> (usize, Action) {
        let p = g.pending.as_ref().unwrap();
        let mut a = Action {
            choice_id: Some(p.choice.id.clone()),
            ..Action::new("choose")
        };
        match p.resolution {
            ChoiceResolution::Forecast { .. }
            | ChoiceResolution::Frame {
                choice: FrameChoice::Forecast { .. },
                ..
            } => {
                a.top = Some(p.choice.options.iter().map(|o| o.id.clone()).collect());
                a.bottom = Some(vec![]);
            }
            ChoiceResolution::Bottom { .. } => {
                a.bottom = Some(p.choice.options.iter().map(|o| o.id.clone()).collect())
            }
            ChoiceResolution::Damage { region, .. } => {
                let amount = p.choice.amount.unwrap();
                let guards = p
                    .choice
                    .options
                    .iter()
                    .filter(|o| {
                        g.board(&o.id)
                            .is_some_and(|(_, c)| c.definition == "LC21" || c.definition == "LC22")
                    })
                    .collect::<Vec<_>>();
                let mut allocations = BTreeMap::new();
                let mut remaining = amount;
                for guard in guards {
                    if remaining > 0 {
                        allocations.insert(guard.id.clone(), 1);
                        remaining -= 1;
                    }
                }
                if remaining > 0 {
                    let id = p.choice.options[0].id.clone();
                    *allocations.entry(id).or_default() += remaining;
                }
                a.allocations = Some(allocations);
                let _ = region;
            }
            _ => {
                a.selected = Some(
                    p.choice
                        .options
                        .iter()
                        .take(p.choice.min.unwrap_or(0))
                        .map(|o| o.id.clone())
                        .collect(),
                )
            }
        };
        (p.seat, a)
    }
    #[test]
    fn mobility_first_team_resolves_before_rear_team_and_responses_resolve_lifo() {
        let mut g = game("teams");
        let first = board(&mut g, "JC014", 0, 1);
        let rear = board(&mut g, "JC014", 2, 2);
        let exhausted = board(&mut g, "JC014", 1, 3);
        g.board_mut(&exhausted).unwrap().exhausted = true;
        g.begin_window(Window::Action(1));
        g.close_window().unwrap();
        g.drive().unwrap();
        assert_eq!(g.pending.as_ref().unwrap().seat, 0);
        select(&mut g, vec!["region:0".into()]);
        assert!(g.pending.is_none());
        assert_eq!(g.stack.len(), 1);
        assert_eq!(g.board(&rear).unwrap().0, 2);
        // Put an actual response above the already-declared move.
        resource(&mut g, 0, "JC002", 3);
        let spell = hand(&mut g, "XQ03", 0);
        g.apply(
            0,
            Action {
                card_id: Some(spell),
                target_id: Some(first.clone()),
                ..Action::new("play")
            },
        )
        .unwrap();
        for seat in [0, 1, 2, 3] {
            g.apply(seat, Action::new("pass")).unwrap();
        }
        assert_eq!(g.stack.len(), 1);
        assert!(g.board(&first).unwrap().1.exhausted);
        assert_eq!(g.board(&first).unwrap().0, 1);
        assert!(g.pending.is_none());
        pass_stack(&mut g);
        assert_eq!(g.board(&first).unwrap().0, 0);
        assert!(g.board(&first).unwrap().1.exhausted);
        assert_eq!(g.pending.as_ref().unwrap().seat, 2);
        select(&mut g, vec!["region:3".into()]);
        pass_stack(&mut g);
        assert_eq!(g.board(&rear).unwrap().0, 3);
        assert!(g.pending.is_none());
    }
    #[test]
    fn local_targets_revalidate_and_events_enter_graveyard_after_effect() {
        let mut g = game("duel");
        let doctor = board(&mut g, "LC19", 0, 0);
        let target = board(&mut g, "JC059", 0, 0);
        g.board_mut(&target).unwrap().wounds = 1;
        resource(&mut g, 0, "JC125", 5);
        g.apply(
            0,
            Action {
                card_id: Some(doctor),
                target_id: Some(target.clone()),
                ..Action::new("activate")
            },
        )
        .unwrap();
        move_fixture(&mut g, &target, 1);
        pass_stack(&mut g);
        assert_eq!(g.board(&target).unwrap().1.wounds, 1);
        let spell = hand(&mut g, "JC118", 0);
        g.apply(
            0,
            Action {
                card_id: Some(spell),
                region: Some(1),
                ..Action::new("play")
            },
        )
        .unwrap();
        let item = g.stack.pop().unwrap();
        g.resolve_stack(item).unwrap();
        assert!(!g.regions[1].skip);
        assert!(g.players[0]
            .graveyard
            .iter()
            .all(|c| c.definition != "JC118"));
        g.drive().unwrap();
        assert!(g.regions[1].skip);
        assert_eq!(g.players[0].graveyard.last().unwrap().definition, "JC118");
    }
    #[test]
    fn funeral_target_recovered_in_response_cancels_draw_without_refunding_cost() {
        let mut g = game("duel");
        // Initial layout fixture: a graveyard character and an already concealed thief.
        // All changes after this setup use the same Actions as the live service.
        let corpse = g.make_card("LC20", 1);
        let old_target = corpse.id.clone();
        g.players[1].graveyard.push(corpse);
        let thief = board(&mut g, "JC086", 1, 0);
        g.board_mut(&thief).unwrap().face_down = true;
        resource(&mut g, 0, "JC125", 2);
        resource(&mut g, 1, "JC086", 3);
        let funeral = hand(&mut g, "XQ49", 0);
        let actor_hand_before = g.players[0].hand.len();
        let target_deck_before = g.players[1].deck.len();
        let target_hand_before = g.players[1].hand.len();

        g.apply(
            0,
            Action {
                card_id: Some(funeral),
                target_id: Some(old_target.clone()),
                ..Action::new("play")
            },
        )
        .unwrap();
        let item = serde_json::to_value(g.view(1).stack.last().unwrap()).unwrap();
        assert!(item.get("region").is_none());
        assert_eq!(g.resources(0), 1);
        g.apply(0, Action::new("pass")).unwrap();
        g.apply(
            1,
            Action {
                card_id: Some(thief),
                ..Action::new("reveal")
            },
        )
        .unwrap();
        pass_stack(&mut g);
        assert_eq!(g.pending.as_ref().unwrap().seat, 1);
        assert_eq!(g.stack.len(), 1); // Funeral is still waiting under the entry trigger.
        select(&mut g, vec![old_target.clone()]);
        pass_stack(&mut g);

        assert!(g.stack.is_empty() && g.pending.is_none());
        assert!(g.players[1].graveyard.iter().all(|c| c.id != old_target));
        assert_eq!(g.players[1].hand.len(), target_hand_before + 1);
        let recovered = g.players[1].hand.last().unwrap();
        assert_eq!(recovered.definition, "LC20");
        assert_ne!(recovered.id, old_target);
        assert_eq!(g.players[1].deck.len(), target_deck_before); // No Funeral move to deck.
        assert_eq!(g.players[0].hand.len(), actor_hand_before - 1); // No attached draw.
        assert_eq!(g.resources(0), 1); // The accepted cost remains paid.
        assert_eq!(g.players[0].graveyard.last().unwrap().definition, "XQ49");
    }
    #[test]
    fn response_hide_and_reveal_reenters_with_new_identity_old_spell_cannot_hit() {
        let mut g = game("duel");
        // Initial layout fixture; the response, flip, departure and reentry use Actions.
        let old_target = board(&mut g, "LC20", 1, 0);
        resource(&mut g, 0, "JC002", 2);
        resource(&mut g, 1, "JC063", 4);
        let binding = hand(&mut g, "XQ03", 0);
        let chase = hand(&mut g, "JC063", 1);
        g.apply(
            0,
            Action {
                card_id: Some(binding),
                target_id: Some(old_target.clone()),
                ..Action::new("play")
            },
        )
        .unwrap();
        g.apply(0, Action::new("pass")).unwrap();
        g.apply(
            1,
            Action {
                card_id: Some(chase),
                target_id: Some(old_target.clone()),
                option: Some("hide".into()),
                ..Action::new("play")
            },
        )
        .unwrap();
        g.apply(1, Action::new("pass")).unwrap();
        g.apply(0, Action::new("pass")).unwrap(); // Only Chase resolves.
        assert_eq!(g.stack.len(), 1);
        assert!(g.board(&old_target).is_none());
        let hidden = g.regions[0].cards[0].id.clone();
        assert_ne!(hidden, old_target);
        assert!(g.board(&hidden).unwrap().1.face_down);

        g.apply(0, Action::new("pass")).unwrap();
        g.apply(
            1,
            Action {
                card_id: Some(hidden.clone()),
                ..Action::new("reveal")
            },
        )
        .unwrap();
        assert!(g.board(&hidden).is_none()); // The character has left the board for the stack.
        assert!(g.regions[0].cards.is_empty());
        assert_eq!(g.stack.len(), 2);
        g.apply(1, Action::new("pass")).unwrap();
        g.apply(0, Action::new("pass")).unwrap(); // Only Reveal resolves and declares its trigger.
        assert_eq!(g.stack.len(), 1);
        assert_eq!(g.pending.as_ref().unwrap().seat, 1);
        select(&mut g, vec![]); // Decline the optional LC20 entry trigger.
        let reentered = g.regions[0].cards[0].id.clone();
        assert_ne!(reentered, hidden);
        assert_ne!(reentered, old_target);
        assert!(!g.board(&reentered).unwrap().1.face_down);
        pass_stack(&mut g);

        assert_eq!(g.regions[0].cards.len(), 1);
        assert_eq!(g.regions[0].cards[0].id, reentered);
        assert!(!g.regions[0].cards[0].exhausted); // Old XQ03 does not target the new entity.
        assert_eq!(g.resources(0), 0);
        assert_eq!(g.resources(1), 0);
        assert_eq!(g.players[0].graveyard.last().unwrap().definition, "XQ03");
        assert_eq!(g.players[1].graveyard.last().unwrap().definition, "JC063");
    }
    #[test]
    fn murder_response_sacrifices_disciple_as_cost_and_independent_reduction_resolves() {
        let mut g = game("duel");
        // Initial layout fixture; every declaration, payment, response and resolution is an Action.
        let disciple = board(&mut g, "JC042", 0, 0);
        resource(&mut g, 0, "JC042", 2);
        resource(&mut g, 1, "JC091", 3);
        let murder = hand(&mut g, "JC091", 1);
        let future = hand(&mut g, "JC049", 0);
        g.apply(0, Action::new("pass")).unwrap();
        g.apply(
            1,
            Action {
                card_id: Some(murder),
                target_id: Some(disciple.clone()),
                ..Action::new("play")
            },
        )
        .unwrap();
        g.apply(1, Action::new("pass")).unwrap();
        g.apply(
            0,
            Action {
                card_id: Some(disciple.clone()),
                ..Action::new("activate")
            },
        )
        .unwrap();
        assert!(g.board(&disciple).is_none());
        assert_eq!(g.players[0].graveyard.len(), 1); // Sacrifice is a paid cost.
                                                     // Cost reduction resolves immediately; it never offers its own response window.
        assert_eq!(g.modifiers.len(), 1);
        assert_eq!(g.modifiers[0].actor, 0);
        assert_eq!(g.stack.len(), 1); // Only the original Murder remains on the stack.
        assert_eq!(g.stack[0].card.as_ref().unwrap().definition, "JC091");
        assert!(g.pending.is_none());
        let view = g.view(1);
        assert_eq!(view.stack[0].target_summaries[0].status, "missing");
        assert!(!view.stack[0].target_summaries[0].valid);
        let restored = Game::from_persisted(&serde_json::to_string(&g).unwrap()).unwrap();
        assert_eq!(
            serde_json::to_string(&restored).unwrap(),
            serde_json::to_string(&g).unwrap()
        );
        g.apply(0, Action::new("pass")).unwrap();
        g.apply(1, Action::new("pass")).unwrap();
        assert!(g.stack.is_empty()); // One full pass round resolves the original Murder.
        assert_eq!(g.modifiers.len(), 1);
        assert_eq!(g.modifiers[0].actor, 0);
        assert_eq!(g.resources(1), 0); // Failed Murder does not refund its three assets.
        assert_eq!(g.players[1].graveyard.last().unwrap().definition, "JC091");
        assert_eq!(g.players[0].graveyard.len(), 1); // Original target was not destroyed again.
        let discounted = g
            .view(0)
            .hand
            .into_iter()
            .find(|c| c.instance_id == future)
            .unwrap();
        assert_eq!(discounted.effective_cost, Some(0));
        assert!(g
            .log
            .iter()
            .any(|entry| entry.text.contains("整个卡牌或能力效果取消")));
    }
    #[test]
    fn disciple_reduction_on_empty_stack_is_immediate_and_restores_without_repayment() {
        let mut g = game("duel");
        let disciple = board(&mut g, "JC042", 0, 0);
        let action = Action {
            card_id: Some(disciple.clone()),
            ..Action::new("activate")
        };
        assert!(g.stack.is_empty());
        let priority = g.priority_team;
        let window = g.window.clone();
        g.apply(0, action.clone()).unwrap();
        assert_eq!(g.modifiers.len(), 1);
        assert_eq!(g.modifiers[0].actor, 0);
        assert!(g.stack.is_empty());
        assert!(g.effects.is_empty());
        assert!(g.pending.is_none());
        assert_eq!(g.priority_team, priority);
        assert_eq!(g.window, window);
        assert!(g.passed.is_empty());
        assert!(g.board(&disciple).is_none());
        assert_eq!(g.players[0].graveyard.len(), 1);

        let serialized = serde_json::to_string(&g).unwrap();
        let mut restored = Game::from_persisted(&serialized).unwrap();
        assert!(restored.apply(0, action).is_err());
        assert_eq!(serde_json::to_string(&restored).unwrap(), serialized);
    }
    #[test]
    fn immediate_policy_keeps_cost_death_trigger_responsive_and_choice_resumable() {
        let mut g = game("duel");
        let target = board(&mut g, "LC21", 1, 0);
        let fee = board(&mut g, "XQ12", 1, 0);
        g.board_mut(&fee).unwrap().controller = 0;
        resource(&mut g, 0, "JC002", 2);
        let spell = hand(&mut g, "XQ03", 0);
        g.apply(
            0,
            Action {
                card_id: Some(spell),
                target_id: Some(target.clone()),
                ..Action::new("play")
            },
        )
        .unwrap();
        let lower_stack_id = g.stack[0].id.clone();
        // Explicit primitive contract fixture: XQ12 has its real Death trigger,
        // but this synthetic paid program is not an additional released card ability.
        // JC042 itself has no Death trigger in the supported pool.
        let (region, c) = g.board(&fee).unwrap();
        let source = g.source_snapshot(c, Some(region));
        let spec = rules::definition("JC042").abilities[0].clone();
        let paid = g
            .pay_ability_costs(0, &source, &spec, &Action::new("activate"))
            .unwrap();
        assert!(matches!(
            &paid[..],
            [PaidCost::Sacrificed {
                controller: 0,
                owner: 1,
                ..
            }]
        ));
        let frame = g.make_frame(0, source, &spec, vec![], paid, None);
        g.dispatch_frame(
            frame,
            "不可响应的原语测试".into(),
            None,
            spec.response_policy,
        );
        g.settle_deaths();
        g.drive().unwrap();
        assert_eq!(g.modifiers.len(), 1);
        assert_eq!(g.stack.len(), 1);
        assert_eq!(g.stack[0].id, lower_stack_id);
        assert!(g.board(&fee).is_none());
        assert_eq!(g.players[1].graveyard.len(), 1);
        let pending = g.pending.as_ref().unwrap();
        assert_eq!(pending.seat, 0); // Death belongs to the last controller, not the owner.
        let ChoiceResolution::Declare { declaration, .. } = &pending.resolution else {
            panic!("fee death must retain its independent declaration");
        };
        assert_eq!(declaration.ability.event, Some(Event::Death));
        assert_eq!(
            declaration.ability.response_policy,
            rules::ResponsePolicy::Respondable
        );
        let serialized = serde_json::to_string(&g).unwrap();
        let mut restored = Game::from_persisted(&serialized).unwrap();
        assert_eq!(serde_json::to_string(&restored).unwrap(), serialized);
        select(&mut restored, vec!["p1".into()]);
        assert_eq!(restored.stack.len(), 2); // Death gets its own normal response window.
        assert_eq!(restored.stack[0].id, lower_stack_id);
        assert_eq!(restored.players[1].graveyard.len(), 1);
        restored.apply(0, Action::new("pass")).unwrap();
        restored.apply(1, Action::new("pass")).unwrap();
        assert_eq!(restored.stack.len(), 1);
        assert_eq!(restored.stack[0].id, lower_stack_id);
        let pending = restored.pending.as_ref().unwrap();
        assert_eq!(pending.seat, 1);
        let ChoiceResolution::Frame { frame, .. } = &pending.resolution else {
            panic!("death discard must retain its resumable frame");
        };
        assert!(matches!(frame.guard, GuardState::Accepted));
        assert_eq!(frame.cursor, 1);
        let discarded = pending.choice.options[0].id.clone();
        let serialized = serde_json::to_string(&restored).unwrap();
        let mut resumed = Game::from_persisted(&serialized).unwrap();
        assert_eq!(serde_json::to_string(&resumed).unwrap(), serialized);
        select(&mut resumed, vec![discarded]);
        assert!(resumed.pending.is_none());
        assert_eq!(resumed.modifiers.len(), 1); // No repeated immediate effect or sacrifice.
        assert_eq!(resumed.players[1].graveyard.len(), 2);
        assert_eq!(resumed.stack.len(), 1);
        pass_stack(&mut resumed);
        assert!(resumed.board(&target).unwrap().1.exhausted);
        assert_eq!(resumed.players[1].graveyard.len(), 2);
    }
    #[test]
    fn bottom_to_hand_insufficient_cards_does_not_draw_or_eliminate_and_pays_controlled_cost() {
        for remaining in 0..=1 {
            let mut g = game("duel");
            // Initial fixture includes a character owned by the opponent but controlled by the caster.
            let sacrifice = board(&mut g, "LC21", 1, 0);
            g.board_mut(&sacrifice).unwrap().controller = 0;
            resource(&mut g, 0, "JC042", 2);
            let spell = hand(&mut g, "JC049", 0);
            g.players[0].deck.truncate(remaining);
            let hand_before = g.players[0].hand.len();
            let old_bottom = g.players[0].deck.last().map(|c| c.id.clone());
            let legal = g
                .legal_actions(0)
                .into_iter()
                .find(|a| {
                    a.action.card_id.as_deref() == Some(&spell)
                        && a.action.cost_selected.as_ref() == Some(&vec![sacrifice.clone()])
                })
                .unwrap();
            assert!(legal.label.contains("称职的保镖") && legal.label.contains(&sacrifice));
            g.apply(0, legal.action).unwrap();
            assert!(g.board(&sacrifice).is_none());
            assert_eq!(g.resources(0), 0);
            pass_stack(&mut g);
            assert!(!g.players[0].eliminated);
            assert_eq!(g.status, "playing");
            assert_eq!(g.players[0].hand.len(), hand_before - 1 + remaining);
            assert!(g.players[0].deck.is_empty());
            if let Some(old) = old_bottom {
                assert_ne!(g.players[0].hand.last().unwrap().id, old);
            }
            assert_eq!(g.players[1].graveyard.last().unwrap().definition, "LC21");
            assert_eq!(g.players[0].graveyard.last().unwrap().definition, "JC049");
        }
    }
    #[test]
    fn invalid_additional_sacrifice_rolls_back_assets_modifier_and_every_state_field() {
        let mut g = game("duel");
        let disciple = board(&mut g, "JC042", 0, 0);
        let enemy = board(&mut g, "LC21", 1, 0);
        resource(&mut g, 0, "JC042", 2);
        let spell = hand(&mut g, "JC049", 0);
        g.apply(
            0,
            Action {
                card_id: Some(disciple),
                ..Action::new("activate")
            },
        )
        .unwrap();
        pass_stack(&mut g);
        let before = serde_json::to_string(&g).unwrap();
        assert!(g
            .apply(
                0,
                Action {
                    card_id: Some(spell),
                    cost_selected: Some(vec![enemy]),
                    ..Action::new("play")
                }
            )
            .is_err());
        assert_eq!(serde_json::to_string(&g).unwrap(), before);
        assert_eq!(g.modifiers[0].uses, 1);
        assert_eq!(g.resources(0), 2);
    }
    #[test]
    fn reduction_only_face_up_play_matches_society_or_blood_loyalty_and_expires() {
        let mut g = game("duel");
        let disciple = board(&mut g, "JC042", 0, 0);
        let hidden = board(&mut g, "LC23", 0, 1);
        g.board_mut(&hidden).unwrap().face_down = true;
        let target = board(&mut g, "LC21", 1, 0);
        resource(&mut g, 0, "JC042", 4);
        resource(&mut g, 0, "JC002", 2);
        resource(&mut g, 0, "JC091", 2);
        let nonmatching = hand(&mut g, "XQ03", 0);
        let blood = hand(&mut g, "JZ54", 0);
        g.apply(
            0,
            Action {
                card_id: Some(disciple),
                ..Action::new("activate")
            },
        )
        .unwrap();
        pass_stack(&mut g);
        g.apply(
            0,
            Action {
                card_id: Some(nonmatching),
                target_id: Some(target),
                ..Action::new("play")
            },
        )
        .unwrap();
        pass_stack(&mut g);
        assert_eq!(g.modifiers[0].uses, 1);
        let resources = g.resources(0);
        g.apply(
            0,
            Action {
                card_id: Some(hidden),
                ..Action::new("reveal")
            },
        )
        .unwrap();
        assert_eq!(g.resources(0), resources - 3);
        pass_stack(&mut g);
        select(&mut g, vec![]);
        assert_eq!(g.modifiers[0].uses, 1);
        let resources = g.resources(0);
        g.apply(
            0,
            Action {
                card_id: Some(blood),
                target_id: Some("p0".into()),
                ..Action::new("play")
            },
        )
        .unwrap();
        assert_eq!(g.resources(0), resources);
        assert_eq!(g.modifiers[0].uses, 0);
        pass_stack(&mut g);
        let id = g.pending.as_ref().unwrap().choice.options[0].id.clone();
        select(&mut g, vec![id]);
        // A separate no-red-assets fixture verifies reduction never supplies loyalty.
        let mut no_loyalty = game("duel");
        let source = board(&mut no_loyalty, "JC042", 0, 0);
        let spell = hand(&mut no_loyalty, "JC049", 0);
        let fee = board(&mut no_loyalty, "LC21", 0, 0);
        no_loyalty
            .apply(
                0,
                Action {
                    card_id: Some(source),
                    ..Action::new("activate")
                },
            )
            .unwrap();
        pass_stack(&mut no_loyalty);
        let before = serde_json::to_string(&no_loyalty).unwrap();
        assert!(no_loyalty
            .apply(
                0,
                Action {
                    card_id: Some(spell),
                    cost_selected: Some(vec![fee]),
                    ..Action::new("play")
                }
            )
            .is_err());
        assert_eq!(serde_json::to_string(&no_loyalty).unwrap(), before);
        let turn = no_loyalty.turn;
        while no_loyalty.turn == turn && no_loyalty.status == "playing" {
            if no_loyalty.pending.is_some() {
                let (seat, a) = bot_choice(&no_loyalty);
                no_loyalty.apply(seat, a).unwrap();
            } else {
                let seat = no_loyalty
                    .living(no_loyalty.priority_team)
                    .into_iter()
                    .find(|s| !no_loyalty.passed.contains(s))
                    .unwrap();
                no_loyalty.apply(seat, Action::new("pass")).unwrap();
            }
        }
        assert!(no_loyalty.modifiers.is_empty());
    }
    #[test]
    fn effect_sacrifice_private_choice_restores_accepted_guard_and_current_control() {
        let mut g = game("duel");
        let sacrifice = board(&mut g, "LC20", 0, 0);
        g.board_mut(&sacrifice).unwrap().controller = 1;
        resource(&mut g, 0, "JC091", 2);
        let spell = hand(&mut g, "JZ54", 0);
        g.apply(
            0,
            Action {
                card_id: Some(spell),
                target_id: Some("p1".into()),
                ..Action::new("play")
            },
        )
        .unwrap();
        pass_stack(&mut g);
        let pending = g.pending.clone().unwrap();
        assert_eq!(pending.seat, 1);
        assert_eq!(pending.choice.min, Some(1));
        let ChoiceResolution::Frame { frame, .. } = &pending.resolution else {
            panic!("generic frame continuation required")
        };
        assert!(matches!(frame.guard, GuardState::Accepted));
        assert_eq!(frame.cursor, 1);
        assert_eq!(frame.already_paid.len(), 1);
        assert!(g.view(0).pending_choice.is_none());
        assert_eq!(
            g.view(0).stack.last().unwrap().target_summaries[0].status,
            "guardAccepted"
        );
        let mut restored = Game::from_persisted(&serde_json::to_string(&g).unwrap()).unwrap();
        let a = Action {
            choice_id: Some(pending.choice.id),
            selected: Some(vec![sacrifice.clone()]),
            ..Action::new("choose")
        };
        g.apply(1, a.clone()).unwrap();
        restored.apply(1, a).unwrap();
        assert_eq!(
            serde_json::to_string(&g).unwrap(),
            serde_json::to_string(&restored).unwrap()
        );
        assert!(g.board(&sacrifice).is_none());
        assert_eq!(g.resources(0), 0);
        assert_eq!(g.players[0].graveyard.len(), 2);
    }
    #[test]
    fn source_leaves_after_angru_trigger_target_exhaust_still_resolves() {
        let mut g = game("duel");
        let source = board(&mut g, "LC23", 0, 0);
        g.board_mut(&source).unwrap().face_down = true;
        let target = board(&mut g, "LC21", 1, 0);
        resource(&mut g, 0, "JC125", 3);
        resource(&mut g, 1, "JC091", 3);
        let murder = hand(&mut g, "JC091", 1);
        g.apply(
            0,
            Action {
                card_id: Some(source),
                ..Action::new("reveal")
            },
        )
        .unwrap();
        pass_stack(&mut g);
        let revealed = g.regions[0]
            .cards
            .iter()
            .find(|c| c.controller == 0)
            .unwrap()
            .id
            .clone();
        select(&mut g, vec![target.clone()]);
        g.apply(0, Action::new("pass")).unwrap();
        g.apply(
            1,
            Action {
                card_id: Some(murder),
                target_id: Some(revealed.clone()),
                ..Action::new("play")
            },
        )
        .unwrap();
        g.apply(1, Action::new("pass")).unwrap();
        g.apply(0, Action::new("pass")).unwrap();
        assert!(g.board(&revealed).is_none());
        assert!(!g.board(&target).unwrap().1.exhausted);
        pass_stack(&mut g);
        assert!(g.board(&target).unwrap().1.exhausted);
    }
    #[test]
    fn teams_both_teammates_can_respond_and_reduction_belongs_to_fixed_actor() {
        let mut g = game("teams");
        let first = board(&mut g, "JC042", 0, 0);
        let teammate = board(&mut g, "JC042", 1, 2);
        resource(&mut g, 2, "JC091", 3);
        let murder = hand(&mut g, "JC091", 2);
        for seat in [0, 1] {
            g.apply(seat, Action::new("pass")).unwrap();
        }
        g.apply(
            2,
            Action {
                card_id: Some(murder),
                target_id: Some(first.clone()),
                ..Action::new("play")
            },
        )
        .unwrap();
        for seat in [2, 3] {
            g.apply(seat, Action::new("pass")).unwrap();
        }
        g.apply(
            0,
            Action {
                card_id: Some(first),
                ..Action::new("activate")
            },
        )
        .unwrap();
        g.apply(0, Action::new("pass")).unwrap();
        assert!(g.passed.contains(&0));
        g.apply(
            1,
            Action {
                card_id: Some(teammate),
                ..Action::new("activate")
            },
        )
        .unwrap();
        assert!(g.passed.is_empty());
        assert_eq!(g.priority_team, 0);
        assert_eq!(g.stack.len(), 1); // Immediate reductions add no responsive objects.
        assert_eq!(g.modifiers.len(), 2);
        for seat in [0, 1, 2, 3] {
            g.apply(seat, Action::new("pass")).unwrap();
        }
        assert!(g.stack.is_empty());
        assert_eq!(
            g.modifiers.iter().map(|m| m.actor).collect::<Vec<_>>(),
            vec![0, 1]
        );
        assert_eq!(g.players[0].graveyard.len(), 1);
        assert_eq!(g.players[1].graveyard.len(), 1);
        assert_eq!(g.resources(2), 0);
    }
    #[test]
    fn sacrifice_defense_aura_immediately_kills_zero_defense_character_at_stable_point() {
        let mut g = game("duel");
        let aura = board(&mut g, "JC059", 1, 0);
        let patient = board(&mut g, "LC20", 1, 0);
        g.board_mut(&patient).unwrap().wounds = 1;
        assert_eq!(g.defense(g.board(&patient).unwrap().1, 0), 1);
        resource(&mut g, 0, "JC091", 2);
        let ritual = hand(&mut g, "JZ54", 0);
        g.apply(
            0,
            Action {
                card_id: Some(ritual),
                target_id: Some("p1".into()),
                ..Action::new("play")
            },
        )
        .unwrap();
        pass_stack(&mut g);
        select(&mut g, vec![aura]);
        assert!(g.board(&patient).is_none());
        assert_eq!(g.players[1].graveyard.len(), 2);
        assert_eq!(g.players[0].graveyard.last().unwrap().definition, "JZ54");
    }
    #[test]
    fn private_forecast_and_damage_choices_roundtrip_without_leaking() {
        let mut g = game("teams");
        g.effects.push_back(Effect::Forecast {
            seat: 1,
            amount: 3,
            draw: true,
        });
        g.drive().unwrap();
        let private = g.view(1).pending_choice.unwrap();
        for viewer in [0, 2, 3] {
            let v = g.view(viewer);
            assert!(v.pending_choice.is_none());
            assert_eq!(v.waiting_choice.unwrap().player_id, "p1");
            let public = serde_json::to_string(&g.view(viewer)).unwrap();
            for option in &private.options {
                assert!(!public.contains(&option.id));
            }
        }
        let mut restored: Game = serde_json::from_str(&serde_json::to_string(&g).unwrap()).unwrap();
        let (seat, action) = bot_choice(&g);
        g.apply(seat, action.clone()).unwrap();
        restored.apply(seat, action).unwrap();
        assert_eq!(
            serde_json::to_string(&g).unwrap(),
            serde_json::to_string(&restored).unwrap()
        );
        board(&mut g, "JC059", 2, 0);
        g.effects.push_back(Effect::Damage {
            seat: 0,
            region: 0,
            amount: 2,
            wound_sources: vec![],
        });
        g.drive().unwrap();
        let mut restored: Game = serde_json::from_str(&serde_json::to_string(&g).unwrap()).unwrap();
        let (seat, action) = bot_choice(&g);
        g.apply(seat, action.clone()).unwrap();
        restored.apply(seat, action).unwrap();
        assert_eq!(
            serde_json::to_string(&g).unwrap(),
            serde_json::to_string(&restored).unwrap()
        );
    }
    #[test]
    fn simultaneous_death_triggers_are_declared_first_team_then_rear_team() {
        let mut g = game("teams");
        g.first_team = 1;
        let rear = board(&mut g, "XQ12", 0, 0);
        let first = board(&mut g, "XQ12", 2, 4);
        g.damage(BTreeMap::from([(rear, 1), (first, 1)])).unwrap();
        g.drive().unwrap();
        assert_eq!(g.pending.as_ref().unwrap().seat, 2);
        select(&mut g, vec!["p0".into()]);
        assert_eq!(g.pending.as_ref().unwrap().seat, 0);
        select(&mut g, vec!["p2".into()]);
        assert_eq!(
            g.stack.iter().map(|s| s.controller).collect::<Vec<_>>(),
            vec![2, 0]
        );
    }
    #[test]
    fn each_start_phase_draws_exactly_one_per_living_player() {
        let mut g = game("teams");
        let counts = g
            .players
            .iter()
            .map(|p| (p.hand.len(), p.deck.len()))
            .collect::<Vec<_>>();
        g.begin_window(Window::Prepare);
        g.close_window().unwrap();
        g.drive().unwrap();
        assert_eq!(g.window, Some(Window::Draw));
        for (p, (hand, deck)) in g.players.iter().zip(counts) {
            assert_eq!(p.hand.len(), hand + 1);
            assert_eq!(p.deck.len(), deck - 1);
        }
        g.effects.push_back(Effect::Damage {
            seat: 0,
            region: 0,
            amount: 1,
            wound_sources: vec![],
        });
        board(&mut g, "LC20", 2, 0);
        g.drive().unwrap();
        assert_eq!(
            g.pending.as_ref().unwrap().choice.allow_decline,
            Some(false)
        );
    }
    #[test]
    fn team_elimination_removes_owned_zones_and_stack_but_preserves_score() {
        let mut g = game("teams");
        let score = g.make_card("DQJC107", 0);
        g.players[0].score_cards.push(score);
        board(&mut g, "LC23", 0, 0);
        resource(&mut g, 0, "JC125", 4);
        let card = hand(&mut g, "LC20", 0);
        g.apply(
            0,
            Action {
                card_id: Some(card),
                region: Some(0),
                ..Action::new("deploy")
            },
        )
        .unwrap();
        g.players[0].deck.clear();
        g.draw(0, 1).unwrap();
        assert!(g.players[0].eliminated);
        assert_eq!(g.status, "playing");
        assert_eq!(g.view(1).players[0].score, 4);
        assert!(g.stack.iter().all(|s| s.controller != 0));
        assert!(g
            .regions
            .iter()
            .all(|r| r.cards.iter().all(|c| c.owner != 0)));
        assert!(g.players[0].hand.is_empty() && g.players[0].assets.is_empty());
        g.apply(1, Action::new("pass")).unwrap();
        assert_eq!(g.priority_team, 1);
    }
    #[test]
    fn deterministic_complete_duel_and_team_games_and_restart() {
        for mode in ["duel", "teams"] {
            let mut g = game(mode);
            let initial = g.clone();
            let mut replay = initial.clone();
            let mut transcript = vec![];
            for move_no in 0..20000 {
                if g.status == "finished" {
                    break;
                }
                let (seat, action) = if g.pending.is_some() {
                    bot_choice(&g)
                } else {
                    let team = g.priority_team;
                    let seat = g
                        .living(team)
                        .into_iter()
                        .find(|s| !g.passed.contains(s))
                        .unwrap();
                    let actions = g.legal_actions(seat);
                    let action = if team == 0 {
                        actions
                            .iter()
                            .find(|a| {
                                a.action.kind == "asset"
                                    && a.action.card_id.as_ref().is_some_and(|id| {
                                        g.players[seat].hand.iter().any(|c| {
                                            c.id == *id && card(&c.definition).kind == "spell"
                                        })
                                    })
                            })
                            .or_else(|| actions.iter().find(|a| a.action.kind == "asset"))
                            .or_else(|| actions.iter().find(|a| a.action.kind == "deploy"))
                            .or_else(|| actions.iter().find(|a| a.action.kind == "conceal"))
                            .or_else(|| actions.iter().find(|a| a.action.kind == "pass"))
                    } else {
                        actions.iter().find(|a| a.action.kind == "pass")
                    }
                    .unwrap()
                    .action
                    .clone();
                    (seat, action)
                };
                g.apply(seat, action.clone())
                    .unwrap_or_else(|e| panic!("move {move_no} {mode} {action:?}: {e}"));
                transcript.push((seat, action));
            }
            assert_eq!(g.status, "finished", "mode {mode}, turn {}", g.turn);
            assert!(g.winner_team.is_some());
            for (seat, action) in transcript {
                replay.apply(seat, action).unwrap();
            }
            assert_eq!(
                serde_json::to_string(&g).unwrap(),
                serde_json::to_string(&replay).unwrap()
            );
            let old_random = g.random;
            g.apply(0, Action::new("restart")).unwrap();
            assert_ne!(g.random, old_random);
            assert_ne!(
                g.players[0]
                    .hand
                    .iter()
                    .map(|c| &c.definition)
                    .collect::<Vec<_>>(),
                initial.players[0]
                    .hand
                    .iter()
                    .map(|c| &c.definition)
                    .collect::<Vec<_>>()
            );
            replay.apply(0, Action::new("restart")).unwrap();
            assert_eq!(
                serde_json::to_string(&g).unwrap(),
                serde_json::to_string(&replay).unwrap()
            );
            assert_eq!(g.status, "playing");
            assert_eq!(g.turn, 1);
            assert_eq!(g.pending.as_ref().unwrap().choice.kind, "mulligan");
            assert!(g.players.iter().all(|p| p.score_cards.is_empty()));
        }
    }
}
