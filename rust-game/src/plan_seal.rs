use crate::{
    effect_plan::{PlanRef, SealFrom, SealHost, PlaceFrom},
    engine::RuleResult,
    model::{Card, ChoiceOption, ChoiceResolution, FrameChoice, Game, ResolutionFrame},
};

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct GraveReturn {
    pub owner: usize,
    pub instance: String,
    pub region: Option<String>,
}

impl Game {
    pub(crate) fn grave_returns(&mut self, source: &crate::model::SourceSnapshot, instance: &str) {
        if source.card.return_exhausted_turn == Some(self.turn) {
            let dead = GraveReturn { owner: source.card.owner, instance: instance.into(),
                region: source.source_region_instance.clone() };
            self.effects.push_back(crate::model::Effect::ReturnCharacter { dead, exhausted: true });
        }
        if source.card.philosopher_stones == 0 { return; }
        let mut source = source.clone();
        source.observed_instance = Some(instance.into());
        let ability = crate::rules::definition("JC124").abilities.iter()
            .find(|a| a.event == Some(crate::rules::Event::MarkedDeath)).unwrap().clone();
        self.effects.push_back(crate::model::Effect::Declare { declaration: crate::model::Declaration {
            actor: source.card.controller, source, ability,
        } });
    }

    pub(crate) fn return_dead_character(&mut self, dead: &GraveReturn, exhausted: bool) {
        if self.graveyard_locked() { return; }
        let region = self.regions.iter().position(|r| !r.vacant && Some(&r.card.id) == dead.region.as_ref());
        let card = self.players.get(dead.owner).and_then(|p| p.graveyard.iter().position(|c| c.id == dead.instance));
        if let (Some(region), Some(index)) = (region, card) {
            let c = self.take_grave_observed(dead.owner, index);
            self.place_character(c, dead.owner, region, false, exhausted);
        }
    }

    pub(crate) fn plan_seal(
        &mut self,
        frame: ResolutionFrame,
        actor: usize,
        from: SealFrom,
        host: SealHost,
        all: bool,
        optional: bool,
        required_for_next: bool,
        filter: Option<&crate::effect_plan::PlanFilter>,
        control_subtype: Option<String>,
        wound_host_if_subtype: Option<&str>,
    ) -> RuleResult<()> {
        let host = match host {
            SealHost::TargetOwnerSociety { slot } => format!("society:p{}", self.in_play(&frame.targets[slot].id).unwrap().1.owner),
            SealHost::OwnSociety {} => format!("society:p{actor}"),
            SealHost::Source {} => frame.source.card.id.clone(),
            SealHost::Target { slot } => frame.targets[slot].region_instance.clone().unwrap_or_else(|| frame.targets[slot].id.clone()),
        };
        if !self.seal_host_valid(&host) { return Ok(()); }
        let from_hand = crate::plan_exec::hand_ability(&frame.source.card.definition, &frame.ability_key);
        let card = match from {
            SealFrom::MatchingCharacters => {
                let ids: Vec<_> = (0..self.regions.len()).flat_map(|r| self.region_characters(r))
                    .filter(|c| filter.unwrap().matches(self, &frame.source.card, c, false)).map(|c| c.id.clone()).collect();
                for id in ids {
                    if let Some((_, c)) = self.leave_in_play(&id) { self.seal_card_on_valid_host(c, actor, &host); }
                }
                return self.resolve_frame(frame);
            }
            SealFrom::PlayedSpell => {
                let instance = frame.source.observed_instance.as_ref().unwrap();
                if let Some(spell) = self.stack.iter_mut().find(|s| s.card.as_ref().is_some_and(|c| c.id == *instance)) {
                    let original = spell.frame.as_mut().unwrap();
                    original.steps.push(crate::model::Step { context: actor, op: crate::rules::Op::StoreResolvedSpell {
                        instance: instance.clone(), host: Some(host.clone()) } });
                } else if let Some(i) = self.effects.iter().position(|e| matches!(e,
                    crate::model::Effect::FinishPlayedSpell { card } if card.id == *instance)) {
                    if let crate::model::Effect::FinishPlayedSpell { card } = self.effects.remove(i).unwrap() {
                        self.seal_card_on_valid_host(card, actor, &host);
                    }
                }
                return self.resolve_frame(frame);
            }
            SealFrom::Resolving => {
                if !frame.source.card.spell_copy {
                    self.choice(actor, "sealResolving", "可将此牌封印于目标地区".into(),
                        vec![ChoiceOption { id: "seal".into(), label: "封印".into(), card: None }], 0, 1, None,
                        ChoiceResolution::Frame { frame: Box::new(frame), choice: FrameChoice::SealResolving { host } });
                }
                return Ok(());
            }
            SealFrom::Target => self.take_entity(&frame.targets[0].id, &frame),
            SealFrom::ObservedRumor => self.take_intercepted_rumor(frame.source.observed_instance.as_deref().unwrap()),
            SealFrom::Shown => self.take_shown_card(actor, frame.source.observed_instance.as_deref().unwrap()),
            SealFrom::SourceSeal => {
                let seal = self.sealed_cards.iter_mut().find(|s| s.card.id == frame.targets[0].id).unwrap();
                seal.host_id.clone_from(&host);
                seal.card.face_down = false;
                let card = seal.card.clone();
                let wounds = wound_host_if_subtype.is_some_and(|s| crate::catalog::card(&card.definition).subtypes.iter().any(|t| t == s));
                let previous = self.effects.len();
                self.emit_card_sealed(self.source_snapshot(&card, None), actor, &host);
                self.batch3_register_entry_order(&host, previous);
                if wounds { self.place_wounds([(host, 1)].into())?; }
                return self.resolve_frame(frame);
            }
            SealFrom::GraveSource => {
                let src = &frame.source.card;
                if !self.bq095_reference_cards(src).iter().any(|c| c.id == src.id) {
                    return Ok(());
                }
                Some(self.bq095_take_reference(src, &src.id)?)
            }
            SealFrom::Hand | SealFrom::HandFaceDown => {
                let options: Vec<_> = self.players[actor].hand.iter()
                    .filter(|c| filter.is_none_or(|f| f.matches(self, &frame.source.card, c, false)))
                    .map(|c| self.option(c, actor, None, None)).collect();
                if options.is_empty() {
                    return if optional || required_for_next { Ok(()) } else { self.resolve_frame(frame) };
                }
                let (title, choice) = if matches!(from, SealFrom::HandFaceDown) {
                    ("将一张手牌背面封印", FrameChoice::SealFaceDown { host })
                } else {
                    ("选择要封印的手牌", FrameChoice::SealHand { host })
                };
                self.choice(actor, "handSeal", title.into(), options, usize::from(!optional), 1, None,
                    ChoiceResolution::Frame { frame: Box::new(frame), choice });
                return Ok(());
            }
            SealFrom::DeckTop if all => {
                for card in std::mem::take(&mut self.players[actor].deck) {
                    self.seal_card_on_valid_host(card, actor, &host);
                }
                return self.resolve_frame(frame);
            }
            SealFrom::Graveyard if all => {
                let ids: Vec<_> = self.bq095_reference_cards(&frame.source.card).iter()
                    .filter(|c| filter.is_none_or(|f| f.matches(self,&frame.source.card,c,false)))
                    .map(|c| c.id.clone()).collect();
                for id in ids {
                    let c = self.bq095_take_reference(&frame.source.card, &id)?;
                    self.seal_card_on_valid_host(c, actor, &host);
                }
                return self.resolve_frame(frame);
            }
            SealFrom::DeckTop => {
                let deck = &mut self.players[actor].deck;
                (!deck.is_empty()).then(|| deck.remove(0))
            }
            SealFrom::Source if from_hand => Some(frame.source.card.clone()),
            SealFrom::Source => self.leave_board(&frame.source.card.id).map(|(_, c)| c),
            SealFrom::Graveyard => {
                let options = self
                    .bq095_reference_cards(&frame.source.card)
                    .iter()
                    .filter(|c| filter.is_none_or(|f| f.matches(self, &frame.source.card, c, false)))
                    .map(|c| self.option(c, actor, None, None))
                    .collect::<Vec<_>>();
                if !options.is_empty() {
                    self.choice(
                        actor,
                        "graveSeal",
                        "选择一张本人墓地牌封印在目标上".into(),
                        options,
                        1,
                        1,
                        None,
                        ChoiceResolution::Frame {
                            frame: Box::new(frame),
                            choice: FrameChoice::PlanGraveSeal {
                                host,
                                control_subtype,
                            },
                        },
                    );
                    return Ok(());
                }
                return Ok(());
            }
        };
        if let Some(c) = card {
            if !self.seal_card_on_valid_host(c, actor, &host) && required_for_next { return Ok(()); }
            // A character can seal itself on itself. Its departure releases those seals.
            if matches!(from, SealFrom::Source) && !from_hand && !self.seal_host_valid(&host) {
                self.return_sealed_cards(&host);
            }
        } else if required_for_next { return Ok(()); }
        self.resolve_frame(frame)
    }

    pub(crate) fn hand_destinations(&self, seat: usize, c: &Card) -> Vec<ChoiceOption> {
        use crate::rules::{self, EntityKind, Range, Relation, Zone};
        let source = self.source_snapshot(c, None);
        let target = |zone| rules::target(zone, EntityKind::Any, Relation::Any, Range::Anywhere);
        if crate::catalog::card(&c.definition).kind == "character" {
            return self.binding_options(seat, &source, &target(Zone::Region));
        }
        let Some(spec) = rules::definition(&c.definition).attachment.as_ref() else { return vec![]; };
        let mut options = self.binding_options(seat, &source, &spec.host);
        if crate::effect_plan::plans().get(&c.definition).is_some_and(|p| matches!(p.attach_to,
            Some(crate::effect_plan::AttachmentHost::CharacterOrOwnSociety | crate::effect_plan::AttachmentHost::OwnCharacterOrOwnSociety))) {
            options.extend(self.binding_options(seat, &source, &rules::target(Zone::Society, EntityKind::Any, Relation::ControlledByActor, Range::Anywhere)));
        }
        options
    }

    pub(crate) fn place_plan_character(&mut self, frame: ResolutionFrame, from: PlaceFrom, region: Option<crate::effect_plan::PlaceRegion>, subtype: Option<&str>, optional: bool, filter: Option<&crate::effect_plan::PlanFilter>) -> RuleResult<()> {
        let actor = frame.actor;
        match from {
            PlaceFrom::EachHand => {
                let seat = frame.steps[frame.cursor - 1].context;
                let options: Vec<_> = self.players[seat].hand.iter()
                    .filter(|c| !self.hand_destinations(seat, c).is_empty())
                    .map(|c| self.option(c, seat, None, None)).collect();
                if !self.players[seat].eliminated && !options.is_empty() {
                    self.choice(seat, "handPermanent", "可从手中放置一个角色或附属".into(), options, 0, 1, None,
                        ChoiceResolution::Frame { frame: Box::new(frame), choice: FrameChoice::HandPermanent });
                    return Ok(());
                }
            }
            PlaceFrom::Hand | PlaceFrom::HandHidden => {
                let hidden = matches!(from, PlaceFrom::HandHidden);
                let options: Vec<_> = self.players[actor].hand.iter()
                    .filter(|c| c.is_character() && filter.is_none_or(|f| f.matches(self, &frame.source.card, c, false)))
                    .map(|c| self.option(c, actor, None, None)).collect();
                if !options.is_empty() {
                    let (label, choice) = if hidden { ("展示一张角色手牌并暗置于目标地区", FrameChoice::PlaceHidden) }
                        else { ("展示一张合格的角色手牌并放置于本地区", FrameChoice::PlaceHand) };
                    self.choice(actor, "showCharacter", label.into(), options,
                        usize::from(!optional), 1, None, ChoiceResolution::Frame { frame: Box::new(frame), choice });
                    return Ok(());
                }
                return self.resolve_frame(frame);
            }
            PlaceFrom::SocietySeals => {
                let host = format!("society:p{actor}");
                let options = self
                    .sealed_cards
                    .iter()
                    .filter(|s| {
                        s.host_id == host && crate::catalog::card(&s.card.definition).kind == "character"
                    })
                    .map(|s| self.option(&s.card, actor, None, None))
                    .collect::<Vec<_>>();
                let targeted = matches!(region, Some(crate::effect_plan::PlaceRegion::Target));
                if (targeted || self.original_region(&frame.source).is_some()) && !options.is_empty() {
                    self.choice(
                        actor,
                        "sealed",
                        if targeted { "选择一个封印角色放到目标地区".into() } else { "可选择一个封印角色放到原地区".into() },
                        options,
                        usize::from(targeted),
                        1,
                        None,
                        ChoiceResolution::Frame {
                            frame: Box::new(frame),
                            choice: FrameChoice::PlaceSeal,
                        },
                    );
                    return Ok(());
                }
            }
            PlaceFrom::FirstDeckCharacter => {
                let hit = self.players[actor].deck.iter().position(|c| crate::catalog::card(&c.definition).kind == "character");
                let shown = hit.map_or(self.players[actor].deck.len(), |i| i + 1);
                if shown > 0 {
                    let names = self.players[actor].deck[..shown].iter().map(|c| c.name().as_str()).collect::<Vec<_>>().join("、");
                    self.note(format!("{} 从库顶依次展示 {}", self.players[actor].name, names));
                }
                let id = &frame.source.card.id;
                let placed = if let (Some(index), Some(r)) = (hit, self.original_region(&frame.source)) {
                    let card = self.players[actor].deck.remove(index);
                    let card = self.reset_zone_card(card);
                    let host = card.id.clone();
                    self.enter_placed_character(card, actor, r, false, false);
                    Some(host)
                } else { None };
                self.awaiting_collection.remove(id);
                if let Some(host) = placed.as_ref().filter(|host| self.attachment_fits(&frame.source.card, host)) {
                    self.set_exhausted(id, true);
                    self.reattach_source(id, host);
                }
                if shown > usize::from(placed.is_some()) { self.shuffle_player(actor); }
                self.settle_attachments();
            }
            PlaceFrom::DeadHost => {
                if self.attachments.iter().any(|a| a.card.id == frame.source.card.id && a.card.controller == actor) {
                    self.choice(actor, "sacrifice", "可以牺牲此附属，将死去的宿主横置移回原地区".into(),
                        vec![ChoiceOption { id: "sacrifice".into(), label: "牺牲".into(), card: None }], 0, 1, None,
                        ChoiceResolution::Frame { frame: Box::new(frame), choice: FrameChoice::ReturnDeadHost });
                    return Ok(());
                }
                self.awaiting_collection.remove(&frame.source.card.id);
                self.settle_attachments();
            }
            PlaceFrom::MarkedGrave => {
                let dead = GraveReturn { owner: frame.source.card.owner, instance: frame.source.observed_instance.clone().unwrap(),
                    region: frame.source.source_region_instance.clone() };
                self.return_dead_character(&dead, false);
            }
            PlaceFrom::GraveTarget { slot } => {
                let region = frame.targets[0].public.region.unwrap();
                let c = self.bq095_take_reference(&frame.source.card, &frame.targets[slot].id)?;
                let mut c = self.reset_zone_card(c);
                c.added_subtype = subtype.map(str::to_owned);
                self.enter_placed_character(c, actor, region, false, false);
            }
            PlaceFrom::LocalHiddenGraveTarget { slot } => {
                if let Some(region) = self.original_region(&frame.source) {
                    self.black_grave_entry(&frame.source.card, actor, &frame.targets[slot].id, region, true, false)?;
                }
            }
            PlaceFrom::GraveSource if region.is_some() => {
                let src = &frame.source.card;
                if let Some(r) = self.original_region(&frame.source) {
                    if self.bq095_reference_cards(src).iter().any(|c| c.id == src.id) {
                        self.black_grave_entry(src, actor, &src.id, r, false, false)?;
                    }
                }
            }
            PlaceFrom::GraveSource => {
                // Unplaced entries use the normal chaos route before enter triggers capture the region.
                if let Some(r) = self.regions.iter().position(|r| !r.vacant) {
                    let src = &frame.source.card;
                    self.black_grave_entry(src, actor, &src.id, r, false, false)?;
                }
            }
        }
        self.resolve_frame(frame)
    }

    pub(crate) fn destroy_lowest(&mut self, frame: ResolutionFrame) -> RuleResult<()> {
        if let Some(r) = self.original_region(&frame.source) {
            let cards = self
                .region_characters(r)
                .filter(|c| !c.face_down)
                .collect::<Vec<_>>();
            let lowest = cards
                .iter()
                .map(|c| crate::catalog::card(&c.definition).cost)
                .min();
            let options = cards
                .into_iter()
                .filter(|c| Some(crate::catalog::card(&c.definition).cost) == lowest)
                .map(|c| self.option(c, frame.actor, Some(r), None))
                .collect::<Vec<_>>();
            if options.len() == 1 {
                self.destroy_as(frame.actor, &options[0].id);
            } else if !options.is_empty() {
                self.choice(
                    frame.actor,
                    "lowestCost",
                    "选择一个印刷费用最低的角色消灭".into(),
                    options,
                    1,
                    1,
                    None,
                    ChoiceResolution::Frame {
                        frame: Box::new(frame),
                        choice: FrameChoice::DestroyLowest,
                    },
                );
                return Ok(());
            }
        }
        self.resolve_frame(frame)
    }

    pub(crate) fn exchange_dying_seal(&mut self, frame: ResolutionFrame, assets: u32) -> RuleResult<()> {
        let actor = frame.actor;
        let dead = frame.source.observed_instance.as_deref().unwrap();
        if !self.death_replacements.iter().any(|d| d.source.card.id == dead && d.card.is_some()) { return Ok(()); }
        let host = format!("society:p{actor}");
        let others = self.sealed_cards.iter().filter(|s| s.host_id == host)
            .map(|s| self.option(&s.card, actor, None, None)).collect::<Vec<_>>();
        self.seal_pregrave(dead, actor, &host);
        if self.resources(actor) >= assets {
            self.pay(actor, assets)?;
            if !others.is_empty() {
                self.choice(actor, "recoverSeal", "将另一张封印牌置于本人手中".into(), others, 1, 1, None,
                    ChoiceResolution::Frame { frame: Box::new(frame), choice: FrameChoice::RecoverOtherSeal });
                return Ok(());
            }
        }
        self.resolve_frame(frame)
    }

    pub(crate) fn finish_revival_play(&mut self, frame: ResolutionFrame, selected: Option<&String>) -> RuleResult<()> {
        if let Some(id) = selected {
            let action: crate::model::Action = serde_json::from_str(id).unwrap();
            let card = action.card_id.as_deref().unwrap();
            let c = if action.kind == "reveal" { self.board(card).unwrap().1.clone() }
                else { self.players[frame.actor].hand.iter().find(|c| c.id == card).unwrap().clone() };
            self.apply_command(frame.actor, action, Some(&c), None, None)?;
        }
        self.resolve_frame(frame)
    }

    pub(crate) fn offer_free_play(&mut self, frame: ResolutionFrame, revival: bool) -> RuleResult<()> {
        use crate::{catalog::card, model::Action};
        let actor = frame.actor;
        let host = &frame.source.card.id;
        let mut revealed = Vec::new();
        if revival {
            let limit = self.players[actor].society_zone.revival;
            revealed.extend(self.players[actor].hand.iter().filter(|c| card(&c.definition).cost <= limit).cloned());
            revealed.extend(self.regions.iter().flat_map(|r| &r.cards).filter(|c| c.controller == actor && c.face_down && card(&c.definition).kind == "character" && card(&c.definition).cost <= limit).cloned());
        }
        for s in self.sealed_cards.iter_mut().filter(|s| !revival && &s.host_id == host) {
            s.card.face_down = false;
            revealed.push(s.card.clone());
        }
        let mut options = Vec::new();
        for mut c in revealed {
            if !revival { self.note(format!("展示封印牌 {}", card(&c.definition).name)); }
            c.controller = actor;
            let actions = if c.face_down { vec![(Action { card_id: Some(c.id.clone()), ..Action::new("reveal") }, "现身".into())] } else if card(&c.definition).kind == "character" {
                let regions = if self.enters_with_chaos(&c) {
                    vec![None]
                } else {
                    (0..self.regions.len()).map(Some).collect()
                };
                regions
                    .into_iter()
                    .map(|region| {
                        (
                            Action {
                                card_id: Some(c.id.clone()),
                                region,
                                ..Action::new("deploy")
                            },
                            region.map_or_else(|| "混乱进场".into(), |r| format!("地区{}", r + 1)),
                        )
                    })
                    .collect()
            } else {
                self.rule_action_candidates(actor, &c, None, "play", true)
            };
            for (action, label) in actions {
                if self
                    .clone()
                    .apply_command(actor, action.clone(), Some(&c), None, None)
                    .is_ok()
                {
                    options.push(ChoiceOption {
                        id: serde_json::to_string(&action).unwrap(),
                        label: format!("免费打出 {} · {label}", card(&c.definition).name),
                        card: Some(self.sealed_card_view(&c, actor)),
                    });
                }
            }
        }
        if options.is_empty() {
            if !revival { self.return_sealed_cards(host); }
            return self.resolve_frame(frame);
        }
        self.choice(
            actor,
            if revival { "freeRevivalPlay" } else { "freeSealedPlay" },
            if revival { "可免费打出手牌或令暗藏者现身" } else { "可免费打出一张展示的封印牌" }.into(),
            options,
            0,
            1,
            None,
            ChoiceResolution::Frame {
                frame: Box::new(frame),
                choice: if revival { FrameChoice::FreeRevivalPlay } else { FrameChoice::FreeSealedPlay },
            },
        );
        Ok(())
    }

    pub(crate) fn finish_free_sealed(
        &mut self,
        frame: ResolutionFrame,
        selected: Option<&String>,
    ) -> RuleResult<()> {
        if let Some(id) = selected {
            let action: crate::model::Action = serde_json::from_str(id).unwrap();
            let mut c = self
                .sealed_cards
                .iter()
                .find(|s| Some(&s.card.id) == action.card_id.as_ref())
                .unwrap()
                .card
                .clone();
            c.controller = frame.actor;
            self.apply_command(frame.actor, action, Some(&c), None, None)?;
            self.release_seals(&frame.source.card.id, Some(&c.id));
        } else {
            self.return_sealed_cards(&frame.source.card.id);
        }
        self.resolve_frame(frame)
    }

    pub(crate) fn offer_plan_payment(
        &mut self,
        frame: ResolutionFrame,
        reference: PlanRef,
        assets: u32,
    ) -> RuleResult<()> {
        if reference
            .effects()
            .iter()
            .any(|e| matches!(e, crate::effect_plan::Effect::SealDying { .. }))
            && !self.death_replacements.iter().any(|d| {
                Some(&d.source.card.id) == frame.source.observed_instance.as_ref() && d.card.is_some()
            })
            || self.resources(frame.actor) < assets
        {
            return self.resolve_frame(frame);
        }
        let option = ChoiceOption {
            id: "pay".into(),
            label: if assets == 0 { "执行".into() } else { format!("支付{assets}") },
            card: None,
        };
        self.choice(
            frame.actor,
            "payAssets",
            if assets == 0 { "是否执行后续效果".into() } else { format!("可支付{assets}发动效果") },
            vec![option],
            0,
            1,
            None,
            ChoiceResolution::Frame {
                frame: Box::new(frame),
                choice: FrameChoice::PlanPayment { reference, assets },
            },
        );
        Ok(())
    }

    pub(crate) fn offer_host_readiness(&mut self, frame: ResolutionFrame) -> RuleResult<()> {
        let options = [("exhaust", "横置"), ("ready", "重置")]
            .into_iter()
            .map(|(id, label)| ChoiceOption { id: id.into(), label: label.into(), card: None })
            .collect();
        self.choice(
            frame.actor,
            "hostReadiness",
            "可横置或重置原宿主".into(),
            options,
            0,
            1,
            None,
            ChoiceResolution::Frame { frame: Box::new(frame), choice: FrameChoice::HostReadiness },
        );
        Ok(())
    }
}
