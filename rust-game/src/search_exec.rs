//! Actor-private deck and top-N choices. Read the candidates in deck order at the
//! prompt and again at commitment, before moving any card or consuming RNG.
use crate::{
    catalog::card,
    effect_plan::{Entity, MissingHost, MissingRegion, PlanRef, SearchDestination, SearchSpec},
    engine::RuleResult,
    model::*,
};

impl SearchSpec {
    fn zone<'a>(&self, game: &'a Game, frame: &ResolutionFrame, graveyard: bool) -> &'a [Card] {
        let player = &game.players[self.player(frame)];
        if graveyard { &player.graveyard } else { &player.deck }
    }

    fn player(&self, frame: &ResolutionFrame) -> usize {
        if self.each_player { frame.steps[frame.cursor - 1].context } else { frame.actor }
    }

    fn attach_host<'a>(&self, game: &'a Game, frame: &'a ResolutionFrame, target: Option<usize>) -> Option<&'a str> {
        match target {
            Some(slot) => Some(&frame.targets[slot].id),
            None => game.original_region(&frame.source).map(|r| game.regions[r].card.id.as_str()),
        }
    }

    fn candidates<'a>(
        &self,
        game: &'a Game,
        frame: &ResolutionFrame,
        inspected: Option<&[String]>,
        cost_limit: Option<usize>,
        graveyard: bool,
    ) -> Vec<&'a Card> {
        self.zone(game, frame, graveyard).iter()
            .filter(|c| inspected.is_none_or(|ids| ids.contains(&c.id)))
            .filter(|c| !self.cost_equals_x || card(&c.definition).cost == frame.paid_assets())
            .filter(|c| cost_limit.is_none_or(|n| card(&c.definition).cost as usize <= n))
            .filter(|c| self.filter.matches(game, &frame.source.card, &c.revealed_face(), false))
            .filter(|c| match self.destination {
                SearchDestination::Attach { target } => (!graveyard || !game.graveyard_locked()) && self.attach_host(game, frame, target).is_some_and(|host|
                    game.attachment_fits(c, host)),
                _ => true,
            })
            .collect()
    }
    fn bounds(&self, game: &Game, frame: &ResolutionFrame, hits: usize) -> (usize, usize) {
        let seat = self.player(frame);
        let secrecy = game.players[seat].society_zone.secrecy;
        let (min, max) = self.bounds_if.as_ref().filter(|b| game.plan_condition(&b.condition, seat, &frame.source, frame.chosen_region))
            .map_or((self.min, self.max), |b| (b.min, b.max));
        let extra = if self.extra_on_mystic_win > 0 && game.won_frame_mystic(frame) { self.extra_on_mystic_win } else { 0 };
        if let Some(n) = self.count_with_secrecy.filter(|_| secrecy > 0) { return (n.min(hits), n.min(hits)); }
        (
            (min + extra).min(hits),
            if self.fixed_max {
                max + extra
            } else {
                (max + extra).min(hits)
            },
        )
    }
}

impl Game {
    fn search_host(&self, host: Entity, frame: &ResolutionFrame) -> bool {
        let id = host.id(frame);
        self.seal_host_valid(id)
            && match host {
                Entity::Host {} | Entity::Observed {} | Entity::Target { .. } => true,
                Entity::Source {} => self
                    .board(id)
                    .is_some_and(|(_, c)| c.definition == frame.source.card.definition),
            }
    }

    pub(crate) fn own_search_forbidden(&self) -> bool {
        self.attachments.iter().any(|a| !a.card.face_down && self.text_rules(&a.card).modifiers.iter()
            .any(|m| matches!(m, crate::rules::StaticModifier::Prohibit(crate::effect_plan::Prohibition::SearchOwnDeck {}))))
    }

    pub(crate) fn skip_own_search(&mut self, seat: usize) -> bool {
        let forbidden = self.own_search_forbidden();
        if forbidden { self.shuffle_player(seat); }
        forbidden
    }

    pub(crate) fn start_search(
        &mut self,
        frame: ResolutionFrame,
        reference: PlanRef,
        spec: &SearchSpec,
    ) -> RuleResult<()> {
        let actor = spec.player(&frame);
        if self.players[actor].eliminated || spec.condition.as_ref().is_some_and(|c|
            !self.plan_condition(c, actor, &frame.source, None)) {
            return self.resolve_frame(frame);
        }
        if spec.or_graveyard {
            let mut options = vec![ChoiceOption { id: "graveyard".into(), label: "墓地".into(), card: None }];
            if !self.own_search_forbidden() { options.push(ChoiceOption { id: "deck".into(), label: "牌库".into(), card: None }); }
            self.choice(actor, "searchZone", "选择检索的区域".into(), options, 1, 1, None,
                ChoiceResolution::Frame { frame: Box::new(frame), choice: FrameChoice::SearchZone { reference } });
            return Ok(());
        }
        if self.skip_own_search(actor) {
            return self.resolve_frame(frame);
        }
        let limit = if spec.advancement_as_top_and_cost {
            Some(frame.source.card.advancement_markers as usize)
        } else if spec.cost_by_society_seals {
            let (base, options) = self.society_seal_weights(actor, None);
            if !options.is_empty() {
                let n = options.len();
                self.choice(actor, "anchorWeight", "选择本次计为两张的精神锚点".into(), options, 0, n, None,
                    ChoiceResolution::Frame { frame: Box::new(frame), choice: FrameChoice::SearchWeight { reference, base } });
                return Ok(());
            }
            Some(base)
        } else if spec.cost_by_sacrifices {
            Some(frame.already_paid.iter().find_map(|p| match p {
                PaidCost::SacrificedCharacters(ids) => Some(ids.len()), _ => None,
            }).unwrap_or(0))
        } else { None };
        self.offer_search(frame, reference, spec, limit, false)
    }

    pub(crate) fn offer_search(&mut self, mut frame: ResolutionFrame, reference: PlanRef, spec: &SearchSpec, cost_limit: Option<usize>, graveyard: bool) -> RuleResult<()> {
        let actor = spec.player(&frame);
        let event = frame.source.search_event.take();
        let skip = match &spec.destination {
            SearchDestination::OriginalRegion { target: Some(slot), missing: MissingRegion::Cancel {}, .. }
                if !self.valid_bound_target(actor, &frame.source, &frame.targets[*slot]) => return self.resolve_frame(frame),
            SearchDestination::OriginalRegion {
                missing: MissingRegion::SkipAndShuffle { journal },
                ..
            } if self.original_region(&frame.source).is_none() => Some(journal),
            SearchDestination::OriginalRegion {
                missing: MissingRegion::Skip { journal, .. },
                ..
            } if self.original_region(&frame.source).is_none() => {
                self.note(journal.clone());
                return self.resolve_frame(frame);
            }
            SearchDestination::Sealed { host, missing } if !self.search_host(*host, &frame) => {
                match missing {
                    MissingHost::Cancel {} => return self.resolve_frame(frame),
                    MissingHost::SkipAndShuffle { journal } => Some(journal),
                }
            }
            _ => None,
        };
        if let Some(journal) = skip {
            self.shuffle_player(actor);
            self.note(journal.replace("{actor}", &self.players[actor].name));
            return self.resolve_frame(frame);
        }
        let deck = spec.zone(self, &frame, graveyard);
        if spec.skip_empty_deck && deck.is_empty() {
            return self.resolve_frame(frame);
        }
        let top = spec.top_if_higher_secrecy.filter(|_| self.plan_condition(
            &crate::effect_plan::PlanCondition::HigherSecrecy {}, actor, &frame.source, None)).or(spec.top).or_else(|| spec.advancement_as_top_and_cost.then(|| cost_limit.unwrap()));
        let inspected_ids = deck
            .iter()
            .take(top.unwrap_or(0))
            .map(|c| c.id.clone())
            .collect::<Vec<_>>();
        let hits = spec.candidates(self, &frame, top.map(|_| inspected_ids.as_slice()), cost_limit, graveyard);
        if hits.is_empty() {
            if let Some(journal) = &spec.no_match_journal {
                self.shuffle_player(actor);
                self.note(journal.replace("{actor}", &self.players[actor].name));
                return self.resolve_frame(frame);
            }
        }
        let description = if hits.is_empty() {
            spec.empty_description
                .as_ref()
                .or(spec.description.as_ref())
        } else {
            spec.description.as_ref()
        };
        let (min, max) = spec.bounds(self, &frame, hits.len());
        let options = hits
            .into_iter()
            .map(|c| self.option(c, actor, None, None))
            .collect();
        self.choice(
            actor,
            &spec.choice_meta.kind,
            spec.choice_meta.title.clone(),
            options,
            min,
            max,
            None,
            ChoiceResolution::Frame {
                frame: Box::new(frame),
                choice: FrameChoice::PlanSearch {
                    reference,
                    inspected_ids,
                    graveyard,
                    cost_limit,
                    event,
                },
            },
        );
        let prompt = &mut self.pending.as_mut().unwrap().choice;
        prompt.allow_decline = Some(spec.allow_decline || spec.bounds_if.is_some() && min == 0);
        if let Some(description) = description {
            prompt.description.clone_from(description);
        }
        Ok(())
    }

    pub(crate) fn finish_search(
        &mut self,
        frame: &ResolutionFrame,
        spec: &SearchSpec,
        inspected: &[String],
        cost_limit: Option<usize>,
        selected: &[String],
        graveyard: bool,
    ) -> RuleResult<()> {
        let actor = spec.player(&frame);
        let region = match &spec.destination {
            SearchDestination::OriginalRegion {
                target: Some(slot), ..
            } => {
                let target = &frame.targets[*slot];
                target
                    .public
                    .region
                    .filter(|_| self.valid_bound_target(actor, &frame.source, target))
            }
            SearchDestination::OriginalRegion { missing, .. } => {
                let region = self.original_region(&frame.source);
                if let MissingRegion::Skip { error, .. } = missing {
                    region.ok_or_else(|| error.clone())?;
                }
                region
            }
            _ => None,
        };
        let hits = spec.candidates(self, frame, (spec.top.is_some() || spec.advancement_as_top_and_cost || spec.top_if_higher_secrecy.is_some() && !inspected.is_empty()).then_some(inspected), cost_limit, graveyard);
        let (min, max) = spec.bounds(self, &frame, hits.len());
        if !(min..=max).contains(&selected.len()) {
            return Err("请选择提示数量的牌".into());
        }
        if !selected.iter().all(|id| hits.iter().any(|c| c.id == *id)) {
            return Err("请选择当前可检索的牌".into());
        }
        if let (SearchDestination::ChoosePlacement { host }, [id]) = (&spec.destination, selected) {
            let host = host.map(|i| frame.targets[i].id.clone());
            let mut options = vec![ChoiceOption { id: "hand".into(), label: "置于手中".into(), card: None }];
            if host.is_some() { options.push(ChoiceOption { id: "seal".into(), label: "封印在原目标上".into(), card: None }); }
            if self.original_region(&frame.source).is_some() { options.push(ChoiceOption { id: "hidden".into(), label: "暗置于原地区".into(), card: None }); }
            self.choice(actor, "searchPlacement", "为检索的角色选择去向".into(), options, 1, 1, None,
                ChoiceResolution::Frame { frame: Box::new(frame.clone()), choice: FrameChoice::SearchPlacement { card: id.clone(), host } });
            return Ok(());
        }
        let mut top_after_shuffle = None;
        let mut entered = Vec::new();
        for id in selected {
            let i = spec.zone(self, frame, graveyard)
                .iter()
                .position(|c| c.id == *id)
                .unwrap();
            match &spec.destination {
                SearchDestination::TaskRegion {} => {
                    let card = self.players[actor].deck.remove(i);
                    self.place_task_region(card, actor);
                }
                SearchDestination::MostEnemies {} => {
                    let counts: Vec<_> = self.regions.iter().enumerate().filter(|(_, r)| !r.vacant).map(|(r, _)|
                        (r, self.region_characters(r).filter(|c| !c.face_down && self.is_enemy(actor, c)).count())).collect();
                    let maximum = counts.iter().map(|(_, n)| *n).max().unwrap();
                    let leaders: Vec<_> = counts.into_iter().filter(|(_, n)| *n == maximum).map(|(r, _)| r).collect();
                    if leaders.len() > 1 {
                        let options = leaders.into_iter().map(|r| ChoiceOption { id: r.to_string(),
                            label: card(&self.regions[r].card.definition).name.clone(), card: None }).collect();
                        self.choice(actor, "mostEnemies", "选择敌方角色最多的地区".into(), options, 1, 1, None,
                            ChoiceResolution::Frame { frame: Box::new(frame.clone()), choice: FrameChoice::MostEnemies { card: id.clone() } });
                        return Ok(());
                    }
                    let c = self.players[actor].deck.remove(i);
                    self.place_character(c, actor, leaders[0], false, false);
                }
                SearchDestination::ChoosePlacement { .. } => {}
                SearchDestination::DeckTop { reveal, after_shuffle } => {
                    let c = self.players[actor].deck.remove(i);
                    let message = reveal.replace("{card}", &card(&c.definition).name);
                    if !after_shuffle { self.note(message.clone()); }
                    top_after_shuffle = Some((c, after_shuffle.then_some(message)));
                }
                SearchDestination::OwnSociety {} => {
                    let c = self.players[actor].deck.remove(i);
                    self.seal_card_on_valid_host(c, actor, &format!("society:p{actor}"));
                }
                SearchDestination::OwnerGrave {} => {
                    let c = self.players[actor].deck.remove(i);
                    let c = self.reset_zone_card(c);
                    self.note(format!(
                        "{} 将检索的 {} 置于其拥有者墓地",
                        self.players[actor].name,
                        card(&c.definition).name
                    ));
                    self.commit_owner_grave(c.clone(), None);
                    self.observe_black_deck_to_graveyard(actor, &[c]);
                }
                SearchDestination::OriginalRegion {
                    hidden,
                    slow,
                    reveal,
                    missing,
                    ..
                } => {
                    if *reveal
                        && (region.is_some()
                            || !matches!(missing, MissingRegion::KeepUnrevealed {}))
                    {
                        self.note(format!(
                            "{} 展示检索的 {}",
                            self.players[actor].name,
                            card(&self.players[actor].deck[i].definition).name
                        ));
                    }
                    if let Some(r) = region {
                        let c = self.players[actor].deck.remove(i);
                        if spec.advancement_as_top_and_cost {
                            self.place_character(c, actor, r, false, false);
                            continue;
                        }
                        let mut c = self.reset_zone_card(c);
                        c.controller = actor;
                        c.face_down = *hidden;
                        if *slow {
                            self.apply_hidden_entry_slow(&mut c, r);
                        }
                        if !hidden {
                            entered.push((c.definition.clone(), c.id.clone()));
                        }
                        self.regions[r].cards.push(c);
                    }
                }
                SearchDestination::Attach { target } => {
                    let c = if graveyard { self.take_grave_observed(actor, i) } else { self.players[actor].deck.remove(i) };
                    let mut c = self.reset_zone_card(c);
                    c.controller = actor;
                    self.note(format!(
                        "{} 展示并结附检索的 {}",
                        self.players[actor].name,
                        card(&c.definition).name
                    ));
                    let host = spec.attach_host(self, &frame, *target).unwrap().to_owned();
                    self.attach_card(c, &host);
                }
                SearchDestination::ActorHand { reveal, preserve_state } => {
                    let c = self.players[actor].deck.remove(i);
                    self.note(
                        reveal
                            .replace("{card}", &card(&c.definition).name)
                            .replace("{actor}", &self.players[actor].name),
                    );
                    let c = if *preserve_state { self.fresh(c) } else { self.reset_zone_card(c) };
                    self.players[actor].hand.push(c);
                }
                SearchDestination::Sealed { host, .. } => {
                    let c = self.players[actor].deck.remove(i);
                    if self.search_host(*host, frame) {
                        self.seal_card_on_valid_host(c, actor, host.id(frame));
                    } else {
                        let c = self.reset_zone_card(c);
                        if !self.players[c.owner].eliminated {
                            self.commit_owner_grave(c, None);
                        }
                        self.note("已选封印牌的原载体失效，置入拥有者墓地".into());
                    }
                }
            }
        }
        for (definition, id) in entered {
            self.enter_triggers(actor, &definition, &id, false);
        }
        match &spec.remainder {
            Some(crate::effect_plan::SearchRemainder::Graveyard) =>
                self.mill_cards_with_cause(actor, inspected.len() - selected.len(), Some(frame))?,
            Some(crate::effect_plan::SearchRemainder::RandomBottom) => {
                let mut remainder: Vec<_> = self.players[actor].deck.drain(..inspected.len() - selected.len()).collect();
                self.shuffle(&mut remainder);
                self.players[actor].deck.extend(remainder);
            }
            None if !graveyard => self.shuffle_player(actor),
            None => {}
        }
        if let Some((c, reveal)) = top_after_shuffle {
            if let Some(message) = reveal { self.note(message); }
            self.players[actor].deck.insert(0, c);
        }
        if let Some(journal) = &spec.completion_journal {
            self.note(
                journal
                    .replace("{source}", &card(&frame.source.card.definition).name)
                    .replace("{actor}", &self.players[actor].name),
            );
        }
        Ok(())
    }
}
