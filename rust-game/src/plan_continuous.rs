use crate::{
    catalog::card,
    effect_plan::{plans, DomainScope, Grant, GrantedKeyword, Prohibition, Recipients},
    model::{Card, Game},
    rules::{self, Definition, StaticModifier},
};

pub(crate) fn grants(c: &Card) -> &'static [Grant] {
    plans().get(&c.definition).map_or(&[], |p| p.grants.as_slice())
}

pub(crate) fn discounts_society_seals(c: &Card) -> bool {
    grants(c).iter().any(|g| matches!(g, Grant::DiscountPerSocietySeal {}))
}

impl Game {
    pub(crate) fn can_terminate(&self, item: &crate::model::StackItem) -> bool {
        item.card.as_ref().is_none_or(|c| !rules::definition(&c.definition).modifiers.iter()
            .any(|m| matches!(m, StaticModifier::Prohibit(Prohibition::TerminatePlay {}))))
            && !self.stack_warded(item.controller)
    }

    fn stack_warded(&self, controller: usize) -> bool {
        self.in_play_cards().into_iter().any(|(_, c)| c.controller == controller && !c.face_down
            && self.text_rules(c).modifiers.iter()
                .any(|m| matches!(m, StaticModifier::Prohibit(Prohibition::TerminateControlledStack {}))))
    }

    pub(crate) fn entry_marker_grant(&self, c: &Card, marker: crate::batch4_markers::MarkerKind) -> u32 {
        use crate::batch4_markers::MarkerKind;
        grants(c).iter().filter_map(|grant| match (marker, grant) {
            (MarkerKind::Time, Grant::Keyword { keyword: GrantedKeyword::Time(n), to: Recipients::SelfWithSecrecy, lose: false })
            | (MarkerKind::Shield, Grant::Keyword { keyword: GrantedKeyword::Shield(n), to: Recipients::SelfWithSecrecy, lose: false }) => Some(*n),
            _ => None,
        }).filter(|_| !c.face_down && self.players.get(c.controller).is_some_and(|p| p.society_zone.secrecy > 0) && !self.text_blanked(c)).sum()
    }

    pub(crate) fn graveyard_locked(&self) -> bool {
        self.attachments.iter().any(|a| !a.card.face_down && self.text_rules(&a.card).modifiers.iter()
            .any(|m| matches!(m, StaticModifier::Prohibit(Prohibition::Graveyard {}))))
    }

    pub(crate) fn locked_grave_reference(&self, source: &Card) -> bool {
        self.graveyard_locked() && matches!(self.bq095_own_reference(source), crate::bq095::Destination::Graveyard(_))
    }

    pub(crate) fn exposure_bonus(&self, c: &Card) -> (u32, u32) {
        grants(c).iter().find_map(|g| match g {
            Grant::PerExposure { combat, defense } if !self.text_blanked(c) && !c.face_down => {
                let n: u32 = self.players.iter().filter(|p| !p.eliminated).map(|p| p.society_zone.exposure).sum();
                Some((combat * n, defense * n))
            }
            _ => None,
        }).unwrap_or_default()
    }

    pub(crate) fn controlled_character_bonus(&self, c: &Card, select: impl Fn(u32, bool, bool) -> u32 + Copy) -> u32 {
        if c.face_down || !c.is_character() { return 0; }
        self.regions.iter().flat_map(|r| &r.cards).chain(self.attachments.iter().map(|a| &a.card))
            .filter(|s| s.controller == c.controller && !s.face_down)
            .flat_map(|s| grants(s).iter().filter_map(move |g| match g {
                Grant::ControlledCharacters { filter, defense, deny_enemy_targets, lose_combat }
                    if !self.text_blanked(s) && filter.as_ref().is_none_or(|f| f.matches(self, s, c, false)) =>
                    Some(select(*defense, *deny_enemy_targets, *lose_combat)),
                _ => None,
            })).sum()
    }
    pub(crate) fn per_controlled_bonus(&self, c: &Card) -> (crate::model::Icons, u32) {
        let mut icons = crate::model::Icons::default();
        let mut defense = 0;
        if c.face_down || grants(c).is_empty() || self.text_blanked(c) { return (icons, defense); }
        for grant in grants(c) {
            let (n, permanent, per) = match grant {
                Grant::PerControlled { filter, permanent, defense } =>
                    (self.controlled_count(c, c.controller, filter, false), permanent, defense),
                Grant::PerLocalControlled { filter, permanent, defense } => {
                    let count = self.board(&c.id).map_or(0, |(region, _)| {
                        self.region_characters(region).filter(|other| !other.face_down
                            && other.controller == c.controller && filter.matches(self, c, other, false)).count()
                    });
                    (count, permanent, defense)
                }
                Grant::PerSecrecy { permanent, defense } =>
                    (self.players[c.controller].society_zone.secrecy as usize, permanent, defense),
                Grant::PerCharacterAttachment { on_self: Some(filter), permanent, defense } =>
                    (self.attachments.iter().filter(|a| a.host_id == c.id && !a.card.face_down
                        && filter.matches(self, c, &a.card, false)).count(), permanent, defense),
                _ => continue,
            };
            let n = n as u32;
            let permanent: crate::model::Icons = (*permanent).into();
            icons.combat += n * permanent.combat;
            icons.influence += n * permanent.influence;
            icons.investigation += n * permanent.investigation;
            defense += n * per;
        }
        (icons, defense)
    }

    pub(crate) fn character_attachment_bonus(&self, host: &Card) -> (crate::model::Icons, u32) {
        let mut icons = crate::model::Icons::default();
        let mut defense = 0;
        for a in self.attachments.iter().filter(|a| a.host_id == host.id && !a.card.face_down) {
            for grant in grants(&a.card) {
                if let Grant::PerCharacterAttachment { on_self: None, permanent, defense: per } = grant {
                    if self.text_blanked(&a.card) || !self.attachment_host_valid(a) { continue; }
                    let count = self.attachments.iter().filter(|other| other.card.controller == a.card.controller
                        && self.board(&other.host_id).is_some_and(|(_, c)| !c.face_down && c.is_character())).count() as u32;
                    let add: crate::model::Icons = (*permanent).into();
                    icons.combat += count * add.combat;
                    icons.influence += count * add.influence;
                    icons.investigation += count * add.investigation;
                    defense += count * per;
                }
            }
        }
        (icons, defense)
    }

    pub(crate) fn prevents_destruction(&self, id: &str) -> bool {
        self.turn_attribute_modifiers.iter().any(|m| m.target_instance == id && m.expires_turn == self.turn && m.prevents_destruction)
    }

    pub(crate) fn local_plan_defense(&self, c: &Card, region: usize) -> u32 {
        if c.face_down || !c.is_character() { return 0; }
        self.attachments.iter().filter(|a| a.host_id == self.regions[region].card.id && !a.card.face_down && !self.text_blanked(&a.card))
            .flat_map(|a| grants(&a.card).iter().filter_map(move |grant| match grant {
                Grant::LocalDefense { filter, amount } if filter.matches(self, &a.card, c, false) => Some(*amount),
                Grant::DefenseFromInfluence {} if a.card.id == c.id => Some(self.region_influence(&self.regions[region])[self.team(c.controller)]),
                _ => None,
            })).sum()
    }
    pub(crate) fn has_named_seal(&self, host: &str, name: &str) -> bool {
        self.sealed_cards.iter().any(|s| s.host_id == host && !s.card.face_down && card(&s.card.definition).name == name)
    }
    pub(crate) fn fast_attachment(&self, actor: usize, card: &Card) -> bool {
        self.attachments.iter().any(|a| a.card.controller == actor && !a.card.face_down
            && grants(&a.card).iter().any(|g| matches!(g, Grant::FastPlay { filter }
                if !self.text_blanked(&a.card) && filter.matches(self, &a.card, card, false))))
    }

    pub(crate) fn plays_from_assets(&self, actor: usize, card: &Card) -> bool {
        grants(card).iter().any(|g| matches!(g, Grant::PlayFromAssets { condition }
            if self.plan_condition(condition, actor, &self.source_snapshot(card, None), None)))
    }

    pub(crate) fn free_printed_play(&self, actor: usize, c: &Card) -> bool {
        self.attachments.iter().filter(|a| a.card.controller == actor && !a.card.face_down)
            .any(|a| grants(&a.card).iter().any(|grant| matches!(grant, Grant::FreePlayWithSeal { name, filter }
                if !self.text_blanked(&a.card) && self.has_named_seal(&a.card.id, name) && filter.matches(self, &a.card, c, false))))
    }
    pub(crate) fn named_discount(&self, actor: usize, c: &Card) -> u32 {
        grants(c).iter().find_map(|g| match g {
            Grant::DiscountIfControlled { filter, amount } if self.in_play_cards().iter().any(|(_, live)|
                !live.face_down && live.controller == actor && filter.matches(self, c, live, false)) => Some(*amount),
            _ => None,
        }).unwrap_or(0)
    }

    pub(crate) fn hand_discount(&mut self, actor: usize, c: &Card, action: &crate::model::Action) -> crate::engine::RuleResult<Option<u32>> {
        if let Some((name, amount)) = grants(c).iter().find_map(|g| match g {
            Grant::SacrificePlayDiscount { name, amount } => Some((name.as_str(), *amount)),
            _ => None,
        }) {
            let eligible = self.attachments.iter().filter(|a| a.card.controller == actor && !a.card.face_down
                && a.card.name() == name && !self.text_rules(&a.card).traits.eternal);
            if let Some(ids) = &action.cost_selected {
                let eligible: std::collections::BTreeSet<_> = eligible.map(|a| &a.card.id).collect();
                if ids.iter().collect::<std::collections::BTreeSet<_>>().len() != ids.len()
                    || ids.iter().any(|id| !eligible.contains(id)) {
                    return Err("请选择不同的本方鲜血附属".into());
                }
                for id in ids { self.remove_dead(id, crate::model::RemovalCause::Sacrifice); }
                return Ok(Some(amount * ids.len() as u32));
            }
            let options: Vec<_> = eligible.map(|a| self.option(&a.card, actor, self.attachment_region(a), None)).collect();
            if options.is_empty() { return Ok(Some(0)); }
            let cost = if action.kind == "reveal" { self.paid_reveal_cost(actor, c) } else { self.effective_cost(actor, c) };
            let min = cost.saturating_sub(self.resources(actor)).div_ceil(amount) as usize;
            let max = options.len();
            if min > max { return Err("可用费用与可牺牲鲜血不足".into()); }
            self.choice(actor, "sacrificeCost", "选择本次牺牲的鲜血附属".into(), options, min, max, None,
                crate::model::ChoiceResolution::PlanCostSelection { action: action.clone() });
            return Ok(None);
        }
        let Some(filter) = grants(c).iter().find_map(|g| match g { Grant::RevealHandDiscount { filter } => Some(filter), _ => None })
            else { return Ok(Some(0)); };
        let hand = &self.players[actor].hand;
        if let Some(ids) = &action.cost_selected {
            let mut seen = std::collections::BTreeSet::new();
            let mut reduction = 0;
            let mut names = vec![];
            for id in ids {
                let shown = hand.iter().find(|h| h.id == *id && h.id != c.id).filter(|_| seen.insert(id)).ok_or("请选择不同的本人手牌展示")?;
                reduction += u32::from(filter.matches(self, c, shown, false));
                names.push(card(&shown.definition).name.as_str());
            }
            if !names.is_empty() { self.note(format!("{} 展示 {}", self.players[actor].name, names.join("、"))); }
            Ok(Some(reduction))
        } else {
            let options: Vec<_> = hand.iter().filter(|h| h.id != c.id).map(|h| self.option(h, actor, None, None)).collect();
            let cost = if action.kind == "reveal" { self.paid_reveal_cost(actor,c) } else { self.effective_cost(actor,c) };
            let eligible = hand.iter().filter(|h| h.id != c.id && filter.matches(self,c,h,false)).count();
            if cost.saturating_sub(eligible as u32) > self.resources(actor) { return Err("可用费用与可展示手牌不足".into()); }
            let max = options.len();
            self.choice(actor, "showHand", "选择要公开展示的手牌".into(), options, 0, max, None,
                crate::model::ChoiceResolution::PlanCostSelection { action: action.clone() });
            Ok(None)
        }
    }

    pub(crate) fn society_grants(&self, seat: usize) -> &[Grant] {
        self.players[seat].society_zone.card.as_ref().filter(|c| !self.text_blanked(c)).map_or(&[], grants)
    }

    pub(crate) fn host_domain_targetable(&self, source: &crate::model::SourceSnapshot, target: &Card) -> bool {
        (card(&source.card.definition).magic_icon != rules::MagicIcon::Death
            && self.granted_domain(&source.card) != Some("死亡"))
            || !target.is_character() || !self.host_prohibited(&target.id, |p| matches!(p, Prohibition::HostDeathDomainTarget {}))
    }

    pub(crate) fn host_abilities_suppressed(&self, id: &str) -> bool {
        self.host_prohibited(id, |p| matches!(p, Prohibition::HostAbilities {}))
    }

    pub(crate) fn host_prohibited(&self, id: &str, rule: impl Fn(&Prohibition) -> bool) -> bool {
        self.attachments.iter().any(|a| a.host_id == id && !a.card.face_down
            && rules::definition(&a.card.definition).modifiers.iter().any(|m|
                matches!(m, StaticModifier::Prohibit(p) if rule(p)))
            && !self.text_blanked(&a.card))
    }

    pub(crate) fn text_blanked(&self, c: &Card) -> bool {
        self.printed_text_blanked(c) || self.host_abilities_suppressed(&c.id)
    }

    pub(crate) fn printed_text_blanked(&self, c: &Card) -> bool {
        c.text_was_blank || self.turn_attribute_modifiers.iter().any(|m| m.target_instance == c.id && m.blank_text && m.expires_turn == self.turn)
            || self.attachments.iter().any(|a| {
                a.host_id == c.id
                    && !a.card.face_down
                    && rules::definition(&a.card.definition)
                        .modifiers
                        .iter()
                        .any(|m| matches!(m, StaticModifier::Prohibit(Prohibition::HostPrintedText {})))
                    && !self.host_abilities_suppressed(&a.card.id)
            })
    }

    pub(crate) fn printed_as(&self, c: &Card, definition: &str) -> bool {
        c.definition == definition && !self.text_blanked(c)
    }

    pub(crate) fn text_rules(&self, c: &Card) -> &'static Definition {
        static BLANK: std::sync::LazyLock<Definition> = std::sync::LazyLock::new(Definition::default);
        static KEYWORDS: std::sync::LazyLock<std::collections::BTreeMap<String, Definition>> = std::sync::LazyLock::new(||
            rules::definitions().iter().map(|(id, d)| (id.clone(), Definition { traits: d.traits.clone(), ..Default::default() })).collect());
        if self.printed_text_blanked(c) { &BLANK }
        else if self.host_abilities_suppressed(&c.id) { &KEYWORDS[&c.definition] }
        else { rules::definition(&c.definition) }
    }

    pub(crate) fn attachment_restriction(&self, id: &str, attachment: &str) -> Option<&'static str> {
        let (_, host) = self.board(id).filter(|(_, c)| !c.face_down)?;
        if crate::effect_plan::plans().get(attachment).is_some_and(|p| matches!(p.attach_to, Some(crate::effect_plan::AttachmentHost::NonCoreCharacter)))
            && crate::core_zone::is_core(&host.definition)
        {
            return Some("该附属只能结附于非核心角色");
        }
        let rules = self.text_rules(host);
        let types = &card(attachment).subtypes;
        if rules.modifiers.iter().any(|m| matches!(m, StaticModifier::Prohibit(Prohibition::AttachmentHost { except })
            if !types.iter().any(|s| except.contains(s)))) {
            Some("该角色不能被结附")
        } else {
            (rules.traits.cannot_be_equipped && types.iter().any(|s| s == "装备")).then_some("目标不存在或不满足目标条件")
        }
    }

    pub(crate) fn local_abilities_silenced(&self, instance: &str) -> bool {
        self.host_abilities_suppressed(instance) || self.board(instance).is_some_and(|(region, c)| !c.face_down && c.is_character()
            && self.region_characters(region).any(|s| !s.face_down && self.text_rules(s).modifiers.iter().any(|m|
                matches!(m, StaticModifier::Prohibit(Prohibition::LocalCharacterAbilities { source_ready }) if !source_ready || !s.exhausted))))
    }

    pub(crate) fn active_form<'a>(&self, c: &'a Card) -> Option<&'a crate::effect_plan::Form> {
        c.form.as_ref().filter(|f| !c.face_down && (f.character.is_some() || !self.text_blanked(c)))
    }

    pub(crate) fn enters_slow(&self, c: &Card) -> bool {
        (self.text_rules(c).traits.slow || self.gained_keyword(c, GrantedKeyword::Slow))
            && !(self.players[c.controller].society_zone.secrecy > 0 && !self.text_blanked(c)
                && grants(c).iter().any(|g| matches!(g, Grant::Keyword { keyword: GrantedKeyword::Slow, to: Recipients::SelfWithSecrecy, lose: true })))
    }

    pub(crate) fn loses_keyword(&self, c: &Card, wanted: GrantedKeyword) -> bool {
        for grant in grants(c) {
            if let Grant::Keyword { keyword, to: Recipients::SelfWhen(condition), lose: true } = grant {
                if *keyword == wanted && !self.text_blanked(c) && self.board(&c.id).is_some_and(|(r, _)|
                    self.plan_condition(condition, c.controller, &self.source_snapshot(c, Some(r)), None)) { return true; }
            }
        }
        c.is_character() && self.regions.iter().flat_map(|r| &r.cards).any(|source| !source.face_down
            && grants(source).iter().any(|g| matches!(g, Grant::Keyword { keyword, to: Recipients::AllCharacters, lose: true } if *keyword == wanted))
            && !self.text_blanked(source))
    }

    pub(crate) fn gained_keyword(&self, c: &Card, wanted: GrantedKeyword) -> bool {
        if c.face_down {
            return false;
        }
        let gives = |source: &Card, recipient: &Recipients| {
            grants(source)
                .iter()
                .any(|grant| matches!(grant, Grant::Keyword { keyword, to, lose: false } if keyword == &wanted && to == recipient))
        };
        if self.attachments.iter().any(|a| a.host_id == c.id && !a.card.face_down && (gives(&a.card, &Recipients::Host) || grants(&a.card).iter().any(|g| matches!(g,
            Grant::Keyword { keyword, to: Recipients::HostWhen(cond), lose: false } if *keyword == wanted && self.plan_condition(cond, c.controller, &self.source_snapshot(c, self.attachment_region(a)), None))))
            && !self.text_blanked(&a.card) && self.attachment_host_valid(a)) { return true; }
        if gives(c, &Recipients::SelfWithExposure) && !self.text_blanked(c) && self.players[c.controller].society_zone.exposure > 0 { return true; }
        if gives(c, &Recipients::SelfWithSecrecy)
            && !self.text_blanked(c)
            && self.players[c.controller].society_zone.secrecy > 0
        {
            return true;
        }
        for grant in grants(c) {
            if let Grant::Keyword { keyword, to: Recipients::SelfWhen(condition), lose: false } = grant {
                if *keyword == wanted && !self.text_blanked(c) && self.board(&c.id).is_some_and(|(r, _)| {
                    self.plan_condition(condition, c.controller, &self.source_snapshot(c, Some(r)), None)
                }) { return true; }
            }
        }
        match wanted {
            GrantedKeyword::Mobility => self.active_form(c).is_some_and(|f| f.mobility) || self.turn_attribute_modifiers.iter().any(|m| m.target_instance == c.id && m.expires_turn == self.turn && m.grants_mobility),
            GrantedKeyword::Slow => self.board(&c.id).is_some_and(|(r, _)| self.region_attachment_cards(r).any(|a|
                !a.face_down && !self.text_blanked(a) && gives(a, &Recipients::RegionCharacters))
                || self.region_characters(r).any(|s| !s.face_down && grants(s).iter().any(|g| matches!(g,
                    Grant::Keyword { keyword: GrantedKeyword::Slow, to: Recipients::Local(filter), lose: false }
                        if !self.text_blanked(s) && filter.matches(self, s, c, false))))),
            GrantedKeyword::Retreat => self.active_form(c).is_some_and(|f| f.retreat),
            GrantedKeyword::Barrier => (self.asset_location(&c.id).is_some() || self.attachments.iter().any(|a| a.card.id == c.id))
                && self.in_play_cards().into_iter().any(|(_, source)| source.controller == c.controller && !source.face_down
                    && !self.text_blanked(source) && gives(source, &Recipients::ControlledAttachmentsAndAssets)),
            GrantedKeyword::Shield(_) | GrantedKeyword::Kill(_) | GrantedKeyword::Time(_) | GrantedKeyword::PreventWound | GrantedKeyword::Public | GrantedKeyword::Glory | GrantedKeyword::Cunning | GrantedKeyword::Guard(_) | GrantedKeyword::Stealth | GrantedKeyword::Leader | GrantedKeyword::NonAsset | GrantedKeyword::Wound | GrantedKeyword::Renown => false,
            GrantedKeyword::Spirit => self.regions.iter().enumerate().any(|(r, region)| {
                !region.vacant
                    && gives(&region.card, &Recipients::RegionCharacters)
                    && self.region_characters(r).any(|host| host.id == c.id)
            }),
            GrantedKeyword::Rumor => self.attachments.iter().any(|a| {
                !a.card.face_down
                    && a.card.controller == c.owner
                    && grants(&a.card).iter().any(|grant| {
                        matches!(grant,
                    Grant::Keyword { keyword, to: Recipients::OwnedSubtypes(types), lose: false }
                    if keyword == &wanted && self.current_subtypes(c).iter().any(|s| types.contains(s)))
                    })
                    && !self.host_abilities_suppressed(&a.card.id) && self.attachment_host_valid(a)
            }),
        }
    }

    pub(crate) fn granted_host_subtypes(&self, c: &Card, result: &mut Vec<String>) {
        if card(&c.definition).kind == "region" || c.is_character() {
            for a in self.attachments.iter().filter(|a| !a.card.face_down && a.host_id == c.id && !self.host_abilities_suppressed(&a.card.id)) {
                for grant in grants(&a.card) {
                    if let Grant::HostSubtypes { values } = grant {
                        let p = &crate::effect_plan::plans()[&a.card.definition];
                        if p.host_subtype.as_ref().is_some_and(|s| !result.contains(s))
                            || matches!(p.attach_to, Some(crate::effect_plan::AttachmentHost::OwnCharacter)) && c.controller != a.card.controller { continue; }
                        for value in values {
                            if !result.contains(value) {
                                result.push(value.clone());
                            }
                        }
                    }
                }
            }
        }
    }

    pub(crate) fn society_seal_weights(&self, seat: usize, name: Option<&str>) -> (usize, Vec<crate::model::ChoiceOption>) {
        let double = self.in_play_cards().into_iter().filter(|(_,c)| !c.face_down && c.controller == seat && !self.text_blanked(c))
            .flat_map(|(_,c)| grants(c)).find_map(|g| match g { Grant::DoubleSealCount { name } => Some(name.as_str()), _ => None });
        let host = format!("society:p{seat}");
        let mut n = 0;
        let mut options = vec![];
        for seal in self.sealed_cards.iter().filter(|s| s.host_id == host) {
            let c = &seal.card;
            let printed = (!c.face_down).then(|| card(&c.definition).name.as_str());
            if name.is_some() && name != printed { continue; }
            n += 1;
            if double.is_some() && double == printed { options.push(self.option(c,seat,None,None)); }
        }
        (n, options)
    }

    pub(crate) fn society_seals(&self, actor: usize) -> usize {
        let host = format!("society:p{actor}");
        self.sealed_cards.iter().filter(|s| s.host_id == host).count()
    }

    pub(crate) fn plan_icons(
        &self,
        c: &Card,
        region: usize,
        black: &mut crate::model::Icons,
        white: &mut crate::model::Icons,
    ) {
        use crate::effect_plan::IconRecipients;
        *black = black.add(self.character_attachment_bonus(c).0).add(self.per_controlled_bonus(c).0);
        black.combat += self.exposure_bonus(c).0;
        if !c.face_down && !self.text_blanked(c) {
            for grant in grants(c) {
                match grant {
                    Grant::WhiteInvestigationPerSecrecy {} =>
                        white.investigation += self.players[c.controller].society_zone.secrecy,
                    Grant::InvestigationPerSeal {} =>
                        black.investigation += self.sealed_cards.iter().filter(|s| s.host_id == c.id).count() as u32,
                    _ => {}
                }
            }
        }
        if !c.face_down && !self.text_blanked(c)
            && grants(c).iter().any(|g| matches!(g, Grant::InvestigationPerAdvancement {}))
        {
            white.investigation += self.effective_marker_count(c, crate::batch4_markers::MarkerKind::Advancement);
        }
        if let Some(f) = self.active_form(c) {
            *black = black.add(f.permanent.into());
            *white = white.add(f.temporary.into());
        }
        let district = &self.regions[region].card;
        let attachments = self.attachments.iter().filter(|a| a.host_id == c.id || a.card.id == c.id).map(|a| &a.card);
        let mut convert = false;
        for source in self
            .regions
            .iter()
            .flat_map(|r| &r.cards)
            .filter(|s| s.controller == c.controller)
            .chain(attachments)
            .chain(std::iter::once(district))
            .filter(|s| !s.face_down)
        {
            for grant in grants(source) {
                if let Grant::ConvertWhiteInvestigation { filter } = grant {
                    convert |= source.controller == c.controller && !self.text_blanked(source)
                        && self.players[c.controller].society_zone.secrecy > 0
                        && filter.matches(self, source, c, false);
                }
                if let Grant::Icons {
                    to,
                    condition,
                    permanent,
                    temporary,
                } = grant
                {
                    let applies = match to {
                        IconRecipients::Controlled(filter) => source.controller == c.controller && filter.matches(self,source,c,false),
                        IconRecipients::Region(filter) => source.id == district.id && filter.matches(self,source,c,false),
                        IconRecipients::SelfWhen(cond) => source.id == c.id && self.board(&c.id).is_some_and(|(r, _)|
                            self.plan_condition(cond, c.controller, &self.source_snapshot(c,Some(r)), None)),
                        IconRecipients::Host(filter) => filter.matches(self, source, c, false),
                        IconRecipients::SelfWithSocietySeals(n) => source.id == c.id && {
                            let (cards, anchors) = self.society_seal_weights(c.controller, None);
                            cards + anchors.len() >= *n
                        },
                        IconRecipients::OtherControlledSpirits => source.id != c.id && self.current_spirit(c),
                    };
                    if applies && !self.text_blanked(source) && condition.as_ref().is_none_or(|cond| {
                        let region = self.board(&source.id).map(|(r, _)| r);
                        self.plan_condition(cond, source.controller, &self.source_snapshot(source, region), None)
                    }) {
                        *black = black.add(permanent.unwrap_or_default().into());
                        *white = white.add(temporary.unwrap_or_default().into());
                    }
                }
            }
        }
        if convert {
            black.investigation += std::mem::take(&mut white.investigation);
        }
    }

    pub(crate) fn conceal_mark_grants(&self) -> usize {
        self.attachments
            .iter().filter(|a| !self.host_abilities_suppressed(&a.card.id))
            .filter(|a| {
                !a.card.face_down
                    && grants(&a.card)
                        .iter()
                        .any(|g| matches!(g, Grant::ConcealWithSocietyMarks {}))
                    && self.attachment_host_valid(a)
            })
            .count()
    }

    pub(crate) fn sealed_combat(&self, c: &Card) -> u32 {
        if grants(c).iter().any(|g| matches!(g, Grant::CombatPerSeal {})) && !self.text_blanked(c) {
            self.sealed_cards.iter().filter(|s| s.host_id == c.id).count() as u32
        } else {
            0
        }
    }

    fn sealed_enemy_prohibited(&self, c: &Card, matches: impl Fn(&Prohibition, &Card) -> bool) -> bool {
        !c.face_down
            && c.is_character()
            && self.sealed_cards.iter().any(|s| s.host_id == c.id)
            && self.regions.iter().flat_map(|r| &r.cards).any(|source| {
                !source.face_down
                    && self.is_enemy(source.controller, c)
                    && self
                        .text_rules(source)
                        .modifiers
                        .iter()
                        .any(|m| matches!(m, StaticModifier::Prohibit(p) if matches(p, source)))
            })
    }

    pub(crate) fn domains_suppressed(&self, c: &Card) -> bool {
        self.attachments.iter().any(|a| a.host_id == c.id && !a.card.face_down
            && self.text_rules(&a.card).modifiers.iter().any(|m|
                matches!(m, StaticModifier::Prohibit(Prohibition::Domains { affected: DomainScope::Host, .. }))))
            || self.sealed_enemy_prohibited(c, |p, source| matches!(p,
                Prohibition::Domains { affected: DomainScope::SealedEnemy, source_ready } if !source_ready || !source.exhausted))
    }

    pub(crate) fn locked_prohibition(&self, c: &Card, rule: impl Fn(&Prohibition) -> bool) -> bool {
        self.effective_marker_count(c, crate::batch4_markers::MarkerKind::Lock) > 0
            && self.in_play_cards().iter().any(|(_, source)| !source.face_down &&
                self.text_rules(source).modifiers.iter().any(|m| matches!(m, StaticModifier::Prohibit(p) if rule(p))))
    }

    pub(crate) fn step_ready_prohibited(&self, c: &Card) -> bool {
        self.sealed_enemy_prohibited(c, |p, _| matches!(p, Prohibition::SealedEnemyStepReady {}))
            || self.board(&c.id).is_some_and(|(r, _)| (c.face_down || c.is_character())
                && self.attachments.iter().any(|a| a.host_id == self.regions[r].card.id && !a.card.face_down
                    && self.text_rules(&a.card).modifiers.iter().any(|m| matches!(m, StaticModifier::Prohibit(Prohibition::LocalStepReady {})))))
    }
}
