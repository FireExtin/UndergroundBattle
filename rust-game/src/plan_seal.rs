use crate::{
    effect_plan::{PlanRef, SealFrom, SealHost, PlaceFrom},
    engine::RuleResult,
    model::{ChoiceOption, ChoiceResolution, FrameChoice, Game, ResolutionFrame},
};

impl Game {
    pub(crate) fn plan_seal(
        &mut self,
        frame: ResolutionFrame,
        from: SealFrom,
        host: SealHost,
        control_subtype: Option<String>,
    ) -> RuleResult<()> {
        let actor = frame.actor;
        let host = match host {
            SealHost::OwnSociety {} => format!("society:p{actor}"),
            SealHost::Source {} => frame.source.card.id.clone(),
            SealHost::Target { slot } => frame.targets[slot].id.clone(),
        };
        let from_hand = crate::plan_exec::hand_ability(&frame.source.card.definition, &frame.ability_key);
        let card = match from {
            SealFrom::GraveSource => {
                let src = &frame.source.card;
                if !self.bq095_reference_cards(src).iter().any(|c| c.id == src.id) {
                    return Ok(());
                }
                Some(self.bq095_take_reference(src, &src.id)?)
            }
            SealFrom::HandFaceDown => {
                if self.seal_host_valid(&host) && !self.players[actor].hand.is_empty() {
                    let options = self.players[actor]
                        .hand
                        .iter()
                        .map(|c| self.option(c, actor, None, None))
                        .collect();
                    self.choice(
                        actor,
                        "handSeal",
                        "将一张手牌背面封印".into(),
                        options,
                        1,
                        1,
                        None,
                        ChoiceResolution::Frame {
                            frame: Box::new(frame),
                            choice: FrameChoice::SealFaceDown { host },
                        },
                    );
                    return Ok(());
                }
                None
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
                None
            }
        };
        if let Some(c) = card {
            self.seal_card_on_valid_host(c, actor, &host);
            // A character can seal itself on itself. Its departure releases those seals.
            if matches!(from, SealFrom::Source) && !from_hand && !self.seal_host_valid(&host) {
                self.return_sealed_cards(&host);
            }
        }
        self.resolve_frame(frame)
    }

    pub(crate) fn place_plan_character(&mut self, frame: ResolutionFrame, from: PlaceFrom) -> RuleResult<()> {
        let actor = frame.actor;
        match from {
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
                if self.original_region(&frame.source).is_some() && !options.is_empty() {
                    self.choice(
                        actor,
                        "sealed",
                        "可选择一个封印角色放到原地区".into(),
                        options,
                        0,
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

    pub(crate) fn offer_free_sealed(&mut self, frame: ResolutionFrame) -> RuleResult<()> {
        use crate::{catalog::card, model::Action, rules};
        let actor = frame.actor;
        let host = &frame.source.card.id;
        let mut revealed = Vec::new();
        for s in self.sealed_cards.iter_mut().filter(|s| &s.host_id == host) {
            s.card.face_down = false;
            revealed.push(s.card.clone());
        }
        let mut options = Vec::new();
        for mut c in revealed {
            self.note(format!("展示封印牌 {}", card(&c.definition).name));
            c.controller = actor;
            let actions = if card(&c.definition).kind == "character" {
                let chaos = rules::definition(&c.definition).traits.chaos
                    || self.msbq02_chaos(&c)
                    || self.wm031_chaos(&c);
                let regions = if chaos {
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
                self.rule_action_candidates(actor, &c, None, "play")
            };
            for (action, label) in actions {
                if self
                    .clone()
                    .apply_command(actor, action.clone(), Some(&c), None)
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
            self.return_sealed_cards(host);
            return self.resolve_frame(frame);
        }
        self.choice(
            actor,
            "freeSealedPlay",
            "可免费打出一张展示的封印牌".into(),
            options,
            0,
            1,
            None,
            ChoiceResolution::Frame {
                frame: Box::new(frame),
                choice: FrameChoice::FreeSealedPlay,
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
            self.apply_command(frame.actor, action, Some(&c), None)?;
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
            label: format!("支付{assets}"),
            card: None,
        };
        self.choice(
            frame.actor,
            "payAssets",
            format!("可支付{assets}发动效果"),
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
