use crate::{
    catalog::{card, has_kind},
    effect_plan::{InspectZone, SeatAction},
    engine::RuleResult,
    model::*,
    rules::{DeckEnd, Op, PlayerRef},
};

impl SeatAction {
    fn label(self) -> &'static str {
        match self {
            Self::EvenTopAsset => "可将展示的偶数费用牌置入本人资产区",
            Self::WoundLocalCharacter => "选择原地区中本人操控的一个角色受到一点创伤",
            Self::WoundCharacter => "选择本人操控的一个角色受到一点创伤",
            Self::ReturnOtherCharacter => "将其他地区的一个本方角色移回拥有者手中",
            Self::HideCharacter => "令一个本方角色潜伏",
            Self::SealPermanent => "将本方的一个角色或附属封印在来源上",
            Self::SacrificeCharacter => "牺牲一个角色",
            Self::SacrificeForSecrecy => "牺牲一个角色，放置一个隐秘标志",
            Self::SacrificeHidden => "牺牲一个暗藏者",
            Self::SacrificeAsset => "牺牲一个资产",
            Self::RemoveInfluence(_) => "移除本队势力",
            Self::SacrificeAttachment => "牺牲一个附属",
            Self::SacrificeDraw => "牺牲一个附属，然后抓一张牌",
            Self::CharacterAsset => "将一个角色横置并置于本人资产区",
            Self::InfluenceRecover => "移除两个本方势力，将本人墓地目标角色置于手中",
        }
    }
}

impl Game {
    pub(crate) fn seat_grave_options(&self, seat: usize) -> Vec<ChoiceOption> {
        if self.graveyard_locked() { return vec![]; }
        self.players[seat]
            .graveyard
            .iter()
            .filter(|c| c.is_character())
            .map(|c| self.option(c, seat, None, None))
            .collect()
    }

    fn seat_options(
        &self,
        frame: &ResolutionFrame,
        seat: usize,
        action: SeatAction,
    ) -> Vec<ChoiceOption> {
        if action == SeatAction::EvenTopAsset {
            return self.players[seat].deck.first().map(|c| self.option(c, seat, None, None)).into_iter().collect();
        }
        if action == SeatAction::SacrificeAsset {
            return self.players[seat].assets.iter().map(|c| self.option(c, seat, None, None)).collect();
        }
        if let SeatAction::RemoveInfluence(n) = action { return self.influence_options(seat, n); }
        if action == SeatAction::InfluenceRecover {
            let count = 2;
            let team = self.team(seat);
            return self
                .regions
                .iter()
                .enumerate()
                .filter(|(_, r)| !r.vacant)
                .flat_map(|(i, r)| {
                    (0..self.region_influence(r)[team].min(count)).map(move |n| ChoiceOption {
                        id: format!("{i}:{n}"),
                        label: format!("地区{}的第{}个势力", i + 1, n + 1),
                        card: None,
                    })
                })
                .collect();
        }
        self.in_play_cards()
            .into_iter()
            .filter(|(region, c)| {
                if c.controller != seat {
                    return false;
                }
                let d = card(&c.definition);
                let character = !c.face_down && c.is_character();
                let attachment =
                    has_kind(d, "attachment") && (!c.face_down || crate::batch4_plans::secret(c));
                match action {
                    SeatAction::WoundLocalCharacter => character && region.is_some() && *region == self.original_region(&frame.source),
                    SeatAction::WoundCharacter => character,
                    SeatAction::SacrificeHidden => c.face_down && self.board(&c.id).is_some(),
                    SeatAction::SacrificeCharacter | SeatAction::SacrificeForSecrecy => character && region.is_some() && !self.text_rules(c).traits.eternal,
                    SeatAction::HideCharacter => character && self.board(&c.id).is_some(),
                    SeatAction::ReturnOtherCharacter => {
                        character && region.is_some() && *region != frame.source.region
                    }
                    SeatAction::SealPermanent => {
                        (character || attachment) && c.id != frame.source.card.id
                    }
                    SeatAction::SacrificeAttachment | SeatAction::SacrificeDraw => attachment && !self.text_rules(c).traits.eternal,
                    SeatAction::CharacterAsset => character,
                    SeatAction::RemoveInfluence(_) | SeatAction::SacrificeAsset | SeatAction::InfluenceRecover | SeatAction::EvenTopAsset => false,
                }
            })
            .map(|(r, c)| self.option(c, seat, r, None))
            .collect()
    }

    pub(crate) fn seat_modes(
        &mut self,
        frame: &ResolutionFrame,
        seat: usize,
        actions: &[SeatAction],
        choose_one: bool,
    ) -> bool {
        if let [action] = actions {
            return self.seat_selection(frame, seat, *action, None);
        }
        if self.players[seat].eliminated {
            return false;
        }
        let options = actions
            .iter()
            .enumerate()
            .filter(|(_, a)| {
                let options = self.seat_options(frame, seat, **a);
                if **a == SeatAction::InfluenceRecover {
                    options.len() >= 2 && !self.seat_grave_options(seat).is_empty()
                } else if let SeatAction::RemoveInfluence(n) = a {
                    options.len() >= *n
                } else {
                    (choose_one && **a == SeatAction::SacrificeCharacter) || !options.is_empty()
                }
            })
            .map(|(i, a)| ChoiceOption {
                id: i.to_string(),
                label: a.label().into(),
                card: None,
            })
            .collect::<Vec<_>>();
        if options.is_empty() {
            return false;
        }
        let max = if choose_one { 1 } else { options.len() };
        self.choice(
            seat,
            "seatModes",
            if choose_one { "选择一项" } else { "选择一项或多项，按印刷顺序执行" }.into(),
            options,
            1,
            max,
            None,
            ChoiceResolution::Frame {
                frame: Box::new(frame.clone()),
                choice: FrameChoice::SeatModes {
                    choices: actions.into(),
                },
            },
        );
        true
    }

    pub(crate) fn insert_seat_modes(
        frame: &mut ResolutionFrame,
        seat: usize,
        modes: Vec<SeatAction>,
        grave_target: Option<&String>,
    ) {
        frame.steps.splice(
            frame.cursor..frame.cursor,
            modes.into_iter().map(|action| Step {
                context: seat,
                op: Op::SeatAction {
                    action,
                    grave_target: grave_target.cloned(),
                },
            }),
        );
    }

    pub(crate) fn seat_selection(
        &mut self,
        frame: &ResolutionFrame,
        seat: usize,
        action: SeatAction,
        grave_target: Option<String>,
    ) -> bool {
        if self.players[seat].eliminated
            || (action == SeatAction::SealPermanent && !self.seal_host_valid(&frame.source.card.id))
        {
            return false;
        }
        if grave_target.as_ref().is_some_and(|id| {
            action == SeatAction::InfluenceRecover
                && (self.graveyard_locked() || !self.players[seat].graveyard.iter().any(|c| &c.id == id))
        }) {
            return false;
        }
        if action == SeatAction::EvenTopAsset {
            if self.players.iter().take(seat).all(|p| p.eliminated) {
                for s in 0..self.players.len() {
                    let p = &self.players[s];
                    if let Some(c) = p.deck.first().filter(|_| !p.eliminated) {
                        self.note(format!("{} 展示库顶 {}", p.name, card(&c.definition).name));
                    }
                }
            }
            if self.players[seat].deck.first().is_some_and(|c| card(&c.definition).cost % 2 == 1) {
                self.shuffle_player(seat);
                return false;
            }
        }
        let options = self.seat_options(frame, seat, action);
        let count = match action {
            SeatAction::InfluenceRecover => 2,
            SeatAction::RemoveInfluence(n) => n,
            _ => 1,
        };
        if options.len() < count {
            return false;
        }
        self.choice(
            seat,
            "seatSelection",
            action.label().into(),
            options,
            if action == SeatAction::EvenTopAsset { 0 } else { count },
            count,
            None,
            ChoiceResolution::Frame {
                frame: Box::new(frame.clone()),
                choice: FrameChoice::SeatSelection {
                    action,
                    grave_target,
                },
            },
        );
        true
    }

    pub(crate) fn apply_seat_selection(
        &mut self,
        frame: &mut ResolutionFrame,
        seat: usize,
        action: SeatAction,
        grave_target: Option<String>,
        selected: Vec<String>,
    ) -> RuleResult<()> {
        if action == SeatAction::EvenTopAsset && selected.is_empty() { return Ok(()); }
        let id = &selected[0];
        match action {
            SeatAction::EvenTopAsset => {
                let c = self.players[seat].deck.remove(0);
                let mut c = self.reset_zone_card(c);
                c.controller = seat;
                self.players[seat].assets.push(c);
            }
            SeatAction::WoundLocalCharacter | SeatAction::WoundCharacter => { self.place_wounds([(id.clone(), 1)].into())?; }
            SeatAction::ReturnOtherCharacter => self.return_hand(id),
            SeatAction::HideCharacter => { self.hide_in_place(id); }
            SeatAction::SacrificeForSecrecy => {
                self.remove_dead(id, RemovalCause::Sacrifice);
                self.add_society_markers(seat, 0, 1);
            }
            SeatAction::SealPermanent => {
                let (_, c) = self.leave_in_play(id).unwrap();
                if frame.source.card.definition != "CQ33" || !c.is_character() || !self.generated_disappears(&c) {
                    self.seal_card_on_valid_host(c, seat, &frame.source.card.id);
                }
            }
            SeatAction::SacrificeAsset => {
                let c = self.take_play_asset(seat, id);
                let c = self.reset_zone_card(c);
                self.commit_owner_grave(c, None);
            }
            SeatAction::SacrificeCharacter | SeatAction::SacrificeHidden | SeatAction::SacrificeAttachment => { self.remove_dead(id, RemovalCause::Sacrifice); }
            SeatAction::SacrificeDraw => {
                self.remove_dead(id, RemovalCause::Sacrifice);
                frame.steps.insert(
                    frame.cursor,
                    Step {
                        context: seat,
                        op: Op::Draw {
                            player: PlayerRef::Context,
                            count: 1,
                            end: DeckEnd::Top,
                        },
                    },
                );
            }
            SeatAction::CharacterAsset => {
                self.set_exhausted(id, true);
                let (_, c) = self.leave_in_play(id).unwrap();
                if !self.generated_disappears(&c) {
                    let mut c = self.reset_zone_card(c);
                    c.controller = seat;
                    c.exhausted = true;
                    self.players[seat].assets.push(c);
                }
            }
            SeatAction::RemoveInfluence(_) => self.spend_influence(seat, &selected),
            SeatAction::InfluenceRecover => {
                for payment in selected {
                    let (region, _) = payment.split_once(':').unwrap();
                    self.remove_influence_recorded(region.parse().unwrap(), self.team(seat), 1, Some(seat));
                }
                let target = grave_target.unwrap();
                let i = self.players[seat]
                    .graveyard
                    .iter()
                    .position(|c| c.id == target)
                    .unwrap();
                let c = self.take_grave_observed(seat, i);
                let mut c = self.reset_zone_card(c);
                c.controller = seat;
                self.players[seat].hand.push(c);
            }
        }
        Ok(())
    }

    pub(crate) fn inspect_plan_target(
        &mut self,
        frame: ResolutionFrame,
        from: InspectZone,
    ) -> RuleResult<()> {
        let actor = frame.actor;
        let cards = match from {
            InspectZone::CrisisHandTop => {
                self.mark_preparation_resolved(&frame);
                if self.crisis_hand.is_empty() { return self.resolve_frame(frame); }
                self.choice(actor, "inspectCrisis", "可查看危机方手牌区顶一张".into(), vec![
                    ChoiceOption { id: "look".into(), label: "查看".into(), card: None }], 0, 1, None,
                    ChoiceResolution::Frame { frame: Box::new(frame), choice: FrameChoice::InspectCrisis });
                return Ok(());
            }
            InspectZone::Hand => self.players[frame.targets[0].id[1..].parse::<usize>().unwrap()]
                .hand
                .clone(),
            InspectZone::DeckTop => self.players[frame.targets[0].id[1..].parse::<usize>().unwrap()]
                .deck
                .first()
                .cloned()
                .into_iter()
                .collect(),
            InspectZone::Hidden => {
                let target = &frame.targets[0].id;
                self.observe_hidden_inspection(actor, target);
                vec![self.in_play(target).unwrap().1.revealed_face().into_owned()]
            }
        };
        self.show_inspection(frame, &cards)
    }

    pub(crate) fn show_inspection(&mut self, frame: ResolutionFrame, cards: &[Card]) -> RuleResult<()> {
        let actor = frame.actor;
        let preview = cards
            .iter()
            .map(|c| self.card_view(c, actor, None, None))
            .collect();
        self.choice(
            actor,
            "inspect",
            "检视所选牌".into(),
            vec![],
            0,
            0,
            None,
            ChoiceResolution::Frame {
                frame: Box::new(frame),
                choice: FrameChoice::Inspection,
            },
        );
        self.pending.as_mut().unwrap().choice.preview_cards = preview;
        Ok(())
    }
}
