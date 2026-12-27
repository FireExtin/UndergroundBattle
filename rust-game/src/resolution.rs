//! Shared declaration, payment, target guard and resumable finite operation interpreter.
use crate::{
    catalog::card,
    engine::RuleResult,
    model::*,
    rules::{self, *},
};
use std::collections::{BTreeMap, BTreeSet};

impl Game {
    pub(crate) fn immobile(&self, c: &Card) -> bool {
        !c.face_down && (self.text_rules(c).modifiers.iter().any(|m| matches!(m, StaticModifier::CannotMove))
            || self.host_prohibited(&c.id, |p| matches!(p, crate::effect_plan::Prohibition::HostMovement {})))
    }
    // The operation beneath authenticated movement programs. It preserves the
    // existing entity and attachments, and emits EnterRegion only. Primitive
    // unit fixtures call this operation rather than inventing a legal ability.
    pub(crate) fn move_on_board_instance(&mut self, id: &str, region: usize) -> bool {
        if !self.board(id).is_some_and(|(from, c)| self.may_move_to(c, from, region)) { return false; }
        self.move_group(&[id], region);
        true
    }

    pub(crate) fn may_move_to(&self, c: &Card, from: usize, to: usize) -> bool {
        from != to && !self.attached_character(&c.id) && !self.immobile(c) && !self.jc064_blocks_character(c, to)
    }

    fn move_group(&mut self, ids: &[&str], region: usize) {
        let mut entered = Vec::new();
        for &id in ids {
            let (from, c) = self.remove_board(id).unwrap();
            if self.window == Some(Window::Mobility) {
                let name = if c.face_down { "暗藏者" } else { c.name() };
                self.note(format!("{} · 机动：{name} 移至{}", self.regions[from].card.name(), self.regions[region].card.name()));
            }
            if !c.face_down {
                entered.push(c.id.clone());
                entered.extend(self.attachments.iter().filter(|a| a.card.definition == "BQ026" && a.host_id == id && !a.card.face_down)
                    .map(|a| a.card.id.clone()));
            }
            self.regions[region].cards.push(c);
        }
        for &id in ids {
            let moved = self.board(id).unwrap().1.clone();
            self.observe_plan_event(crate::effect_plan::ObservedEvent::Move, &moved);
        }
        for id in entered {
            let (_, c) = self.board(&id).unwrap();
            self.emit_event(c.controller, self.source_snapshot(c, Some(region)), Event::EnterRegion);
        }
    }
    // Shared with XQ24; preserve the existing single-character Hide cleanup,
    // identity reset, orientation and region rather than creating a second rule.
    pub(crate) fn hide_in_place(&mut self, id: &str) -> bool {
        self.hide_in_place_successor(id).is_some()
    }
    // Return the actual newly allocated object for effects that explicitly
    // continue to refer to the card after it has become a new hidden entity.
    pub(crate) fn hide_in_place_successor(&mut self, id: &str) -> Option<Card> {
        self.hide_in_place_successor_in_batch(id, None, false)
    }
    pub(crate) fn hide_in_place_successor_in_batch(&mut self, id: &str, event: Option<&str>, blink: bool) -> Option<Card> {
        if self.board(id).is_some_and(|(_, c)| self.locked_prohibition(c, |p| matches!(p, crate::effect_plan::Prohibition::FlipLocked {}))) {
            return None;
        }
        if blink {
            let books: Vec<_> = self.attachments.iter().filter(|a| a.host_id == id && !a.card.face_down
                && self.text_rules(&a.card).abilities.iter().any(|s| s.event == Some(Event::HostBlink)))
                .map(|a| self.source_snapshot(&a.card, self.attachment_region(a))).collect();
            for source in books {
                self.awaiting_collection.insert(source.card.id.clone());
                self.emit_event(source.card.controller, source, Event::HostBlink);
            }
        }
        let observation = self.board(id).filter(|(_, c)| self.printed_as(c, "JC054") && !c.face_down).map(|(r, c)| {
            let baseline = self.control_baselines.iter().find(|b| b.target_instance == id).cloned();
            let base_seat = baseline.as_ref().map_or(c.controller, |b| b.controller);
            (self.source_snapshot(c, Some(r)), baseline, self.players[base_seat].eliminated)
        });
        let controller = self.controller_after_reset(id);
        if let Some((r, c)) = self.leave_board(id) {
            let mut c = self.fresh(c);
            if self.generated_disappears(&c) { return None; }
            if let Some(controller) = controller { c.controller = controller; }
            c.face_down = true;
            self.apply_hidden_entry_slow(&mut c, r);
            c.damage = 0;
            c.wounds = 0;
            c.shield = 0;
            self.regions[r].cards.push(c.clone());
            if let Some((source, baseline, eliminated)) = observation {
                self.jc054_observe_hide(source, c.clone(), baseline, eliminated, event);
            }
            return Some(c);
        }
        None
    }
    fn attachment_host_matches(
        &self,
        actor: usize,
        id: &str,
        condition: &AttachmentHostCondition,
    ) -> bool {
        let Some(attachment) = self.attachments.iter().find(|a| a.card.id == id) else {
            return false;
        };
        let live_society = self.society_host_seat(&attachment.host_id).is_some() && self.attachment_host_valid(attachment);
        if self.attachment_region(attachment).is_none() && !live_society && !self.awaiting_collection.contains(id) {
            return false;
        }
        match condition {
            AttachmentHostCondition::CQ24Host { .. } => false, // handled before zone dispatch below
            AttachmentHostCondition::CharacterOrActorAssetDomain { magic } => {
                self.board(&attachment.host_id).is_some_and(|(_, host)| {
                    !host.face_down && host.is_character()
                }) || self.actor_has_asset_domain(actor, magic, 1)
            }
        }
    }
    fn frame_region(&self, frame: &ResolutionFrame, region: RegionRef) -> Option<usize> {
        let region = match region {
            RegionRef::SourceRegion => frame.source.region,
            RegionRef::Chosen => frame.chosen_region,
            RegionRef::Target(i) => frame
                .targets
                .get(i)
                .and_then(|t| t.id.strip_prefix("region:"))
                .and_then(|s| s.parse().ok()),
        };
        region.filter(|r| self.region_live(*r))
    }
    // Non-target queries deliberately do not apply targetability, barriers or shields.
    fn matching_board(&self, frame: &ResolutionFrame, selector: &BoardSelector) -> Vec<String> {
        self.in_play_cards()
            .into_iter()
            .filter(|(r, c)| {
                let d = card(&c.definition);
                let kind = match selector.kind {
                    EntityKind::Any => true,
                    EntityKind::Character => !c.face_down && c.is_character(),
                    EntityKind::Attachment => (!c.face_down || crate::batch4_plans::secret(c)) && crate::catalog::has_kind(d, "attachment"),
                    EntityKind::Hidden => c.face_down && !crate::batch4_plans::is_plan(c),
                    EntityKind::CharacterOrHidden => !crate::batch4_plans::is_plan(c) && (c.face_down || c.is_character()),
                };
                let relation = match selector.relation {
                    Relation::Any => true,
                    Relation::ControlledByActor => c.controller == frame.actor,
                    Relation::OwnedByActor => c.owner == frame.actor,
                    Relation::FriendlyTeam => self.team(frame.actor) == self.team(c.controller),
                    Relation::EnemyTeam => self.is_enemy(frame.actor, c),
                };
                kind && relation
                    && selector
                        .region
                        .is_none_or(|wanted| self.frame_region(frame, wanted).is_some_and(|wanted| *r == Some(wanted)))
                    && selector
                        .subtype
                        .as_ref()
                        .is_none_or(|s| !c.face_down && self.current_subtypes(c).contains(s))
            })
            .map(|(_, c)| c.id.clone())
            .collect()
    }
    pub(crate) fn rule_action_candidates(
        &self,
        actor: usize,
        c: &Card,
        region: Option<usize>,
        kind: &str,
        free: bool,
    ) -> Vec<(Action, String)> {
        if c.definition=="CQ28" && kind=="play" { return vec![(Action{card_id:Some(c.id.clone()),..Action::new("play")},"咒欲之门：先声明两次同项及目标".into())]; }
        let source = self.source_snapshot(c, region);
        let waived = free || kind == "play" && self.free_printed_play(actor, c);
        let mut result = vec![];
        let retained = c.copy_original.iter().filter(|id| *id != &c.definition)
            .flat_map(|id| &rules::definition(id).abilities).filter(|a| a.key == "copy-character");
        for ability in rules::definition(&c.definition)
            .abilities
            .iter().chain(retained)
            .filter(|a| a.event.is_none() && !crate::plan_exec::ability_plan(&c.definition, &a.key).is_some_and(|p| p.activation == crate::effect_plan::Activation::HostAction))
            .filter(|a| {
                !(kind == "play" && a.activation_only) && !(kind == "activate" && a.play_only)
            })
        {
            if crate::action_declaration::needs_declaration(c, ability) {
                result.push((Action { card_id: Some(c.id.clone()), ability_id: Some(ability.key.clone()), ..Action::new(kind) },
                    if kind == "play" { c.name().clone() } else { ability.label.clone() }));
                continue;
            }
            {
                let slots = crate::plan_exec::active_targets(c, &ability.key, &ability.targets);
                let targets = slots
                    .first()
                    .map(|s| {
                        self.binding_options(actor, &source, s)
                            .into_iter()
                            .map(Some)
                            .collect::<Vec<_>>()
                    })
                    .unwrap_or_else(|| vec![None]);
                let regions = if ability.ops
                    .iter()
                    .any(|op| matches!(op, Op::Move(_, Destination::HiddenInChosenRegion)|Op::MSJC16Revive))
                {
                    (0..self.regions.len()).filter(|&r| self.region_live(r)).map(Some).collect()
                } else {
                    vec![None]
                };
                let select = ability.costs.iter().find_map(|cost| match cost {
                    Cost::Plan(reference) => match reference.cost() {
                        crate::effect_plan::PlanCost::ExhaustCharacter { count: Some(_), .. } | crate::effect_plan::PlanCost::ExhaustCharacter { discount_each: true, .. } | crate::effect_plan::PlanCost::ExhaustCharacter { optional: true, .. } => None,
                        c @ (crate::effect_plan::PlanCost::SacrificeCharacters { count: Some(1), .. } | crate::effect_plan::PlanCost::SacrificeAsset {} | crate::effect_plan::PlanCost::DiscardHand { .. } | crate::effect_plan::PlanCost::BottomGrave { .. } | crate::effect_plan::PlanCost::BottomSeals { .. } | crate::effect_plan::PlanCost::SealCards { .. } | crate::effect_plan::PlanCost::ExhaustAttachment { .. } | crate::effect_plan::PlanCost::ExhaustCharacter { .. }) => Some(c),
                        _ => None,
                    },
                    _ => None,
                });
                let costs = if waived { vec![None] } else if let Some(cost) = select {
                    let cards = self.plan_cost_cards(cost, actor, &source);
                    cards.iter().map(|c| Some(vec![c.id.clone()])).collect()
                } else if ability
                    .costs
                    .iter()
                    .any(|c| matches!(c, Cost::SacrificeSelectedControlledCharacter | Cost::SacrificeSelectedOtherLocalControlledCharacter))
                {
                    let local_other = ability.costs.iter().any(|cost| matches!(cost, Cost::SacrificeSelectedOtherLocalControlledCharacter));
                    self.in_play_cards().into_iter()
                        .filter(|(r, c)| {
                            c.controller == actor
                                && !c.face_down
                                && c.is_character()
                                && (!local_other || (*r == source.region && c.id != source.card.id))
                        })
                        .map(|(_, c)| Some(vec![c.id.clone()]))
                        .collect()
                } else if ability.costs.iter().any(|c|matches!(c,Cost::WM063Discard)){
                    self.players[actor].hand.iter().filter(|c|crate::wm063::cost_card(&ability.key,c)).map(|c|Some(vec![c.id.clone()])).collect()
                } else if ability.costs.iter().any(|c|matches!(c,Cost::MSWM02MediaDiscard)){
                    self.players[actor].hand.iter().filter(|c|self.mswm02_media(c)).map(|c|Some(vec![c.id.clone()])).collect()
                } else if ability.costs.iter().any(|c|matches!(c,Cost::BQ045ExhaustTentacle)){
                    self.bq045_cost_candidates(actor).into_iter().map(|id|Some(vec![id])).collect()
                } else if ability.costs.iter().any(|c| matches!(c, Cost::MSWM01ExhaustSpecter)) {
                    self.mswm01_candidates(actor).iter().map(|c|Some(vec![c.id.clone()])).collect()
                } else if ability.costs.iter().any(|c| matches!(c, Cost::IndustryExhaustOther)) {
                    self.industry_cost_candidates(actor,&source.card.id).into_iter().map(|id|Some(vec![id])).collect()
                } else if ability.costs.iter().any(|c| matches!(c, Cost::BQ036SacrificeAttachment)) {
                    self.bq036_contest_cost_candidates(actor).into_iter().map(|id| Some(vec![id])).collect()
                } else if ability.costs.iter().any(|c| matches!(c, Cost::JZ39SacrificeDemon)) {
                    self.jz39_demons(actor).into_iter().map(|id| Some(vec![id])).collect()
                } else if let Some(required) = ability.costs.iter().find_map(|cost| if let Cost::SacrificeControlledSubtype(subtypes) = cost { Some(subtypes) } else { None }) {
                    self.regions.iter().flat_map(|r| &r.cards).filter(|c| !c.face_down && c.controller == actor
                        && c.is_character() && required.iter().any(|s| self.current_subtypes(c).contains(s)))
                        .map(|c| Some(vec![c.id.clone()])).collect()
                } else if ability.costs.iter().any(|c| matches!(c, Cost::RemoveOneTimeFromSource | Cost::Batch3RemoveTime)) {
                    self.wm034_time_payments(&source).into_iter().map(|p| Some(vec![p.carrier.id])).collect()
                } else if ability.costs.iter().any(|c| matches!(c, Cost::RemoveOneTimeFromSelectedControlledCard)) {
                    self.jc044_time_payments(actor).into_iter().map(|p| Some(vec![p.carrier.id])).collect()
                } else if ability
                    .costs
                    .iter()
                    .any(|c| matches!(c, Cost::DiscardSelectedHandCard))
                {
                    self.players[actor]
                        .hand
                        .iter()
                        .map(|c| Some(vec![c.id.clone()]))
                        .collect()
                } else {
                    vec![None]
                };
                for target in &targets {
                    for region in &regions {
                        for cost in &costs {
                            let mut a = Action {
                                card_id: Some(c.id.clone()),
                                ability_id: Some(ability.key.clone()),
                                region: *region,
                                cost_selected: cost.clone(),
                                ..Action::new(kind)
                            };
                            if let Some(t) = target {
                                if slots[0].zone == Zone::Region {
                                    a.region =
                                        t.id.strip_prefix("region:").and_then(|s| s.parse().ok());
                                } else {
                                    a.target_id = Some(t.id.clone());
                                }
                            }
                            a.amount = self.activation_amount_range(&a).map(|r| r.max);
                            let label = format!(
                                "{}：{}{}{}",
                                card(&c.definition).name,
                                ability.label,
                                target
                                    .as_ref()
                                    .map(|t| format!(
                                        " → {}{}{} [{}]",
                                        t.label,
                                        t.card
                                            .as_ref()
                                            .and_then(|c| c.region)
                                            .map(|r| format!("·地区{}", r + 1))
                                            .unwrap_or_default(),
                                        t.card
                                            .as_ref()
                                            .and_then(|c| c.owner.strip_prefix('p'))
                                            .and_then(|s| s.parse::<usize>().ok())
                                            .map(|p| format!("·拥有者{}", self.players[p].name))
                                            .unwrap_or_default(),
                                        t.id
                                    ))
                                    .unwrap_or_default(),
                                if select.is_some() && !waived {
                                    format!("（支付：{}）", cost.as_deref().unwrap().join("、"))
                                } else if ability.costs.iter().any(|c|matches!(c,Cost::MSWM01ExhaustSpecter|Cost::BQ045ExhaustTentacle)) {
                                    format!("（费用：横置{}）",cost.iter().flatten().filter_map(|id|self.board(id).map(|(r,c)|format!("{}·地区{} [{}]",card(&c.definition).name,r+1,id))).collect::<Vec<_>>().join("、"))
                                } else { cost.as_ref()
                                    .and_then(|ids| ids.first())
                                    .and_then(|id| ability.costs.iter().any(|c| matches!(c, Cost::RemoveOneTimeFromSelectedControlledCard))
                                        .then(|| self.jc044_time_payments(actor).into_iter().find(|p| p.carrier.id == *id)).flatten()
                                        .map(|p| format!("（费用：从{} [{}]移除1个时间标志）", card(&p.carrier.definition).name, p.carrier.id))
                                        .or_else(|| self.players[actor]
                                        .hand
                                        .iter()
                                        .find(|c| c.id == *id)
                                        .filter(|_| ability
                                            .costs
                                            .iter()
                                            .any(|c| matches!(c, Cost::DiscardSelectedHandCard|Cost::MSWM02MediaDiscard|Cost::WM063Discard|Cost::MSWM03Payment)))
                                        .map(|c| format!(
                                            "（费用：弃掉{} [{}]）",
                                            card(&c.definition).name,
                                            c.id
                                        ))
                                        .or_else(|| self.board(id).map(|(r, c)| format!(
                                            "（费用：牺牲{}·地区{} [{}]）",
                                            card(&c.definition).name,
                                            r + 1,
                                            c.id
                                        )))))
                                    .unwrap_or_default() }
                            );
                            result.push((a, label));
                        }
                    }
                }
            }
        }
        result
    }
    pub(crate) fn public_target(
        &self,
        actor: usize,
        source: &SourceSnapshot,
        spec: &TargetSlotSpec,
        id: &str,
    ) -> TargetSummary {
        let asset = matches!(spec.zone, Zone::AttachmentOrAsset | Zone::CharacterAttachmentOrAsset)
            .then(|| self.asset_location(id))
            .flatten();
        let located = asset
            .map(|(s, i)| (None, &self.players[s].assets[i]))
            .or_else(|| self.in_play(id))
            .or_else(|| self.sealed_cards.iter().find(|s| s.card.id == id).map(|s| (None, &s.card)))
            .or_else(|| {
                self.bq095_target_graves(&source.card,spec).into_iter()
                    .find(|c| c.id == id)
                    .map(|c| (None, c))
            });
        let (label, kind, owner, controller, region) = if let Some((region, c)) = located {
            let label = if asset.is_some() {
                "资产".into()
            } else if crate::batch4_plans::secret(c) {
                "秘密计划".into()
            } else if c.face_down {
                format!("暗藏者·{}", self.players[c.controller].name)
            } else {
                card(&c.definition).name.clone()
            };
            (
                label,
                if asset.is_some() {
                    "asset"
                } else if crate::batch4_plans::secret(c) {
                    "attachment"
                } else if c.face_down {
                    "hidden"
                } else {
                    if (spec.kind == EntityKind::Attachment || matches!(spec.zone, Zone::AttachmentOrAsset | Zone::CharacterAttachmentOrAsset)) && crate::catalog::has_kind(card(&c.definition), "attachment") { "attachment" } else { card(&c.definition).kind.as_str() }
                }
                .into(),
                self.players.get(c.owner).map(|p| player_id(p.seat)),
                self.players.get(c.controller).map(|p| player_id(p.seat)),
                region,
            )
        } else if let Some(item) = self.stack.iter().find(|s| matches!(spec.zone, Zone::StackCard | Zone::StackItem) && s.id == id) {
            (item.label.clone(), "stackCard".into(), item.card.as_ref().map(|c| player_id(c.owner)), Some(player_id(item.controller)), None)
        } else if let Some(seat) = self.society_host_seat(id) {
            (format!("{}的秘社", self.players[seat].name), "society".into(),
                Some(player_id(seat)), Some(player_id(seat)), None)
        } else if let Some(seat) = id
            .strip_prefix('p')
            .and_then(|s| s.parse::<usize>().ok())
            .filter(|s| *s < self.players.len())
        {
            (
                self.players[seat].name.clone(),
                "player".into(),
                None,
                Some(player_id(seat)),
                None,
            )
        } else if let Some(r) = id
            .strip_prefix("region:")
            .and_then(|s| s.parse::<usize>().ok())
            .filter(|r| self.region_live(*r))
        {
            (
                card(&self.regions[r].card.definition).name.clone(),
                "region".into(),
                None,
                None,
                Some(r),
            )
        } else {
            ("目标".into(), "unknown".into(), None, None, None)
        };
        TargetSummary {
            instance_id: id.into(),
            label,
            kind,
            owner,
            controller,
            region,
            valid: self.valid_binding(actor, source, spec, id),
            status: "valid".into(),
            invalid_reason: None,
        }
    }
    pub(crate) fn target_summary(
        &self,
        frame: &ResolutionFrame,
        target: &BoundTarget,
    ) -> TargetSummary {
        let mut summary = target.public.clone();
        if (matches!(target.spec.zone, Zone::AttachmentOrAsset | Zone::CharacterAttachmentOrAsset)
            && self.asset_location(&target.id).is_some())
            || self.in_play(&target.id).is_some()
            || self.bq095_target_graves(&frame.source.card,&target.spec).iter().any(|c|c.id==target.id)
        {
            let current = self.public_target(frame.actor, &frame.source, &target.spec, &target.id);
            summary.owner = current.owner;
            summary.controller = current.controller;
            summary.region = current.region;
            if summary.kind != "hidden" {
                summary.label = current.label;
                summary.kind = current.kind;
            }
        }
        if matches!(frame.guard, GuardState::Accepted) {
            summary.valid = true;
            summary.status = "guardAccepted".into();
            return summary;
        }
        summary.valid = self.valid_bound_target(frame.actor, &frame.source, target);
        if !summary.valid {
            let present = match target.spec.zone {
                Zone::AttachmentOrAsset => {
                    self.asset_location(&target.id).is_some()
                        || self.attachments.iter().any(|a| a.card.id == target.id)
                }
                Zone::CharacterAttachmentOrAsset => self.in_play(&target.id).is_some() || self.asset_location(&target.id).is_some(),
                Zone::StackCard | Zone::StackItem => self.stack.iter().any(|s| s.id == target.id),
                Zone::SourceSeals | Zone::SocietySeals => self.sealed_cards.iter().any(|s| s.card.id == target.id),
                Zone::Board | Zone::BoardOrOwnSociety => self.in_play(&target.id).is_some() || self.society_host_seat(&target.id).is_some(),
                Zone::Society => self.society_host_seat(&target.id).is_some(),
                Zone::Graveyard => self.bq095_target_graves(&frame.source.card,&target.spec).iter().any(|c|c.id==target.id),
                Zone::Region => target.id.strip_prefix("region:")
                    .and_then(|r| r.parse::<usize>().ok())
                    .and_then(|r| self.regions.get(r))
                    .is_some_and(|r| !r.vacant && target.region_instance.as_ref().is_none_or(|id| r.card.id == *id)),
                Zone::Player => true,
            };
            summary.status = if present { "changed" } else { "missing" }.into();
            summary.invalid_reason = Some(
                if present {
                    "目标不再满足地区、类别或操控条件"
                } else {
                    "原目标已离场"
                }
                .into(),
            );
        }
        summary
    }
    pub(crate) fn frame_view(
        &self,
        frame: &ResolutionFrame,
        spectator: bool,
        deploy_region: Option<usize>,
        label: String,
        state: &str,
    ) -> StackView {
        // A hidden-front trigger does not reveal its print through metadata.
        let concealed = spectator && frame.source.card.face_down;
        let hidden_trap = concealed || (frame.source.card.definition=="JZ26" && frame.source.card.face_down
            && frame.ability_key=="batch3-jz26-trap") || crate::batch4_plans::secret(&frame.source.card);
        StackView {
            id: frame.frame_id.clone(),
            label: if concealed { "暗牌效果".into() } else { label },
            controller: player_id(frame.actor),
            region: deploy_region.or(frame.chosen_region).or(frame.source.region)
                .or_else(|| match frame.targets.as_slice() {
                    [target] if target.spec.zone == Zone::Region => target.public.region,
                    _ => None,
                }),
            card_id: (!hidden_trap).then(||frame.source.card.definition.clone()),
            target_id: frame.targets.first().map(|t| t.id.clone()),
            ability_id: (!hidden_trap).then(||frame.ability_key.clone()),
            targets: frame.targets.iter().map(|t| t.id.clone()).collect(),
            target_summaries: frame
                .targets
                .iter()
                .map(|t| self.target_summary(frame, t))
                .collect(),
            resolution_state: state.into(),
        }
    }
    pub(crate) fn source_snapshot(&self, c: &Card, region: Option<usize>) -> SourceSnapshot {
        SourceSnapshot {
            observed_spell: None, observed_instance: None,
            search_event: None,
            death_echo: None,
            dead_host: None, event_amount: None, combat_icons_at_death: None, observed_marker: None, observed_exposure: None,
            observed_death: None,
                                        observed_mobility_grant: None,            card: {
                let mut snapshot = c.clone();
                snapshot.text_was_blank = self.text_blanked(c);
                if c.definition == "JZ30" && !c.face_down && self.board(&c.id).is_some() {
                    snapshot.time_markers = self.effective_time_markers(c);
                }
                snapshot
            },
            region,
            source_region_instance: if crate::effect_plan::plans().get(&c.definition).is_some_and(|p| p.capture_region) || c.definition==crate::bq047::ID || matches!(c.definition.as_str(),"LC04"|"CQ12"|"CQ13"|"WM026"|"ZHWM026"|"BQ044"|"WM031"|"JC028"|"JC097"|"TK008"|"TK001"|"TK009") || c.definition==crate::bq045::ID || c.definition==crate::bq058::ID || c.definition==crate::bq056::ID || c.definition==crate::bq055::ID || c.definition==crate::bq046::ID || c.definition==crate::bq086::ID || c.definition==crate::cq09::ID || c.definition==crate::cq10::ID || c.definition==crate::bq084::ID || crate::next20_black_wraiths::CARDS.contains(&c.definition.as_str()) || crate::next20_blue_vampires::CARDS.contains(&c.definition.as_str()) || c.definition=="BQ057" || c.definition=="CQ18" || crate::import20_industry::CARDS.contains(&c.definition.as_str()) || c.definition == crate::import20_carmen::ID || c.definition == crate::import20_tattoo::ID || c.definition == crate::import20_cultist::ID || crate::import20_broker::CARDS.contains(&c.definition.as_str()) || crate::import20_vampires::CARDS.contains(&c.definition.as_str()) || crate::import20_observers::CARDS.contains(&c.definition.as_str()) || crate::batch4_vampires::CARDS.contains(&c.definition.as_str()) || crate::batch3::IMPLEMENTING.contains(&c.definition.as_str()) || crate::batch4::IMPLEMENTING.contains(&c.definition.as_str()) || crate::pack_a_contest::CARDS.contains(&c.definition.as_str()) || matches!(c.definition.as_str(), "BQ077" | "BQ085" | "CQ26" | "XG27" | "JZ24" | "JZ43" | "JZ44" | "JZ45" | "XQ24" | "WM059" | "BQ078" | "XQ18" | "JZ30" | "BQ028" | "BQ030" | "JC061" | "JC087" | "JC094" | "WM056" | "WM023" | "JC046" | "JC054" | "JC095" | "BQ035" | "JZ46" | "JC057" | "JC044" | "JC066" | "JC041" | "JC035" | "JC043" | "BQ054" | "JC048" | "WM034" | "BQ091" | "BQ094" | "JZ57" | "JC038" | "JZ33" | "JZ52" | "JC040" | "JZ23" | "JC051" | "JC055" | "JZ32" | "JZ34" | "JZ41" | "WM039" | "WM040") {
                region.and_then(|r| self.regions.get(r)).filter(|r| !r.vacant).map(|r| r.card.id.clone())
            } else { None },
            attachment_host_instance: (crate::effect_plan::plans().get(&c.definition).is_some_and(|p| p.capture_host || matches!(p.attach_to, Some(crate::effect_plan::AttachmentHost::CharacterOrOwnSociety | crate::effect_plan::AttachmentHost::OwnCharacterOrOwnSociety))) || crate::batch4_plans::is_plan(c) || c.definition=="WM031" || c.definition=="WM027" || c.definition=="XG20" || c.definition=="CQ19" || crate::import20_industry::CARDS.contains(&c.definition.as_str()) || c.definition == crate::import20_tattoo::ID || matches!(c.definition.as_str(), "WM063" | "BQ095" | "BQ052" | "BQ039" | "WM028" | "WM044" | "BQ038" | "JZ40" | "JZ56" | "XQ15" | "BQ067" | "JZ38" | "BQ041" | "XG12" | "JZ39" | "BQ026" | "XQ26" | "JC064" | "XG28" | "XQ39" | "JC090" | "WM038" | "JZ46" | "JC035" | "JC048" | "BQ091" | "JC068" | "BQ094" | "JZ57" | "JC033" | "JC034" | "JZ29" | "JC039" | "JC053" | "JZ41") || rules::definition(&c.definition)
                .abilities
                .iter()
                .any(|a| {
                    a.ops
                        .iter()
                        .any(|op| matches!(op, Op::ModifyAttachmentHostUntilTurnEnd))
                }))
                .then(|| {
                    self.attachments
                        .iter()
                        .find(|a| a.card.id == c.id)
                        .map(|a| a.host_id.clone())
                })
                .flatten(),
            play_source: None,
        }
    }
    pub(crate) fn filter_card(&self, filter: &CardFilter, c: &Card) -> bool {
        filter.matches(card(&c.definition))
    }
    fn enemy_character_discount(&self, actor: usize, c: &Card) -> u32 {
        crate::plan_continuous::grants(c).iter().filter_map(|g| match g {
            crate::effect_plan::Grant::DiscountPerEnemy { filter } => Some((0..self.regions.len())
                .flat_map(|r| self.region_characters(r))
                .filter(|enemy| self.is_enemy(actor, enemy) && filter.matches(self, c, enemy, false))
                .count() as u32),
            _ => None,
        }).sum()
    }
    pub(crate) fn record_play_cost(&mut self, actor: usize, c: &Card, reveal: bool) {
        if !reveal {
            for m in &mut self.modifiers {
                if m.actor == actor && matches!(m.filter, CardFilter::EquipmentForHostSubtitle(_)) && m.filter.matches(card(&c.definition)) { m.uses = 0; }
            }
            for subtype in &card(&c.definition).subtypes {
                if let Some(seats) = self.played_subtypes.get_mut(subtype) { seats[actor] = true; }
            }
        }
        if let Some(seats) = card(&c.definition).subtitle.as_ref().and_then(|s| self.played_subtitles.get_mut(s)) { seats[actor] = true; }
        if let Some(costs) = &mut self.highest_played_cost {
            costs[actor] = costs[actor].max(card(&c.definition).cost);
        }
    }
    fn play_discount(&self, actor: usize, c: &Card, reveal: bool) -> u32 {
        self.scored_core_discount(actor, c) + self.regions.iter().flat_map(|r| &r.cards)
            .filter(|s| s.controller == actor && !s.face_down && !self.text_blanked(s))
            .flat_map(|s| crate::plan_continuous::grants(s).iter().filter_map(|g| match g {
                crate::effect_plan::Grant::DiscountPlayOrReveal { filter, amount }
                    if filter.matches(self, s, c, false) => Some(*amount),
                crate::effect_plan::Grant::DiscountPlay { filter, amount, first_at_least, first_subtype, first_subtitle, condition }
                    if first_at_least.map_or(first_subtitle.is_some() || !reveal, |n| self.highest_played_cost.unwrap()[actor] < n && card(&c.definition).cost >= n)
                        && first_subtitle.as_ref().is_none_or(|s| !self.played_subtitles[s][actor] && card(&c.definition).subtitle.as_ref() == Some(s))
                        && first_subtype.as_ref().is_none_or(|subtype| !self.played_subtypes[subtype][actor] && card(&c.definition).subtypes.contains(subtype))
                        && condition.as_ref().is_none_or(|p| self.plan_condition(p, actor, &self.source_snapshot(s, None), None))
                        && filter.as_ref().is_none_or(|f| f.matches(self, s, c, false)) => Some(*amount),
                _ => None,
            })).sum::<u32>()
    }
    pub(crate) fn effective_cost(&self, actor: usize, c: &Card) -> u32 {
        let play_discount = self.play_discount(actor, c, false);
        let domain_discount: u32 = self.attachments.iter().map(|a| &a.card)
            .filter(|s| s.controller == actor && !s.face_down && !s.exhausted && s.chosen_domain.as_ref().is_some_and(|v| v == &card(&c.definition).magic) && !self.text_blanked(s))
            .flat_map(|s| crate::plan_continuous::grants(s).iter().filter_map(|g| match g {
                crate::effect_plan::Grant::DiscountChosenDomain { filter, amount } if filter.matches(self, s, c, false) => Some(*amount),
                _ => None,
            })).sum();
        let secrecy_discount = if crate::plan_continuous::grants(c).iter().any(|g| matches!(g, crate::effect_plan::Grant::DiscountPerSecrecy {})) { self.players[actor].society_zone.secrecy } else { 0 };
        let seal_discount = if crate::plan_continuous::discounts_society_seals(c) { self.society_seals(actor) as u32 } else { 0 };
        card(&c.definition).cost.saturating_sub(self.named_discount(actor,c)).saturating_sub(domain_discount + play_discount).saturating_sub(self.enemy_character_discount(actor, c)).saturating_sub(seal_discount).saturating_sub(secrecy_discount).saturating_sub(if c.definition==crate::jz42::ID{4*self.destroyed_region_count()}else{0}).saturating_sub(self.bq050_reduction(actor,c)).saturating_sub(self.bq055_reduction(actor,c)).saturating_sub(self.wm024_cost_reduction(actor, c)).saturating_sub(self.xg27_curse_reduction(actor, c)).saturating_sub(if matches!(c.definition.as_str(), "JZ33" | "XG14" | "XG15") { 2 * self.destroyed_region_count() } else { 0 }).saturating_sub(
            self.modifiers
                .iter()
                .filter(|m| {
                    m.actor == actor
                        && m.uses > 0
                        && m.expires_turn == self.turn
                        && !matches!(m.filter, CardFilter::EquipmentForHostSubtitle(_)) && self.filter_card(&m.filter, c)
                })
                .map(|m| m.amount)
                .sum(),
        )
    }
    pub(crate) fn paid_reveal_cost(&self, actor: usize, c: &Card) -> u32 {
        card(&c.definition).cost.saturating_sub(self.play_discount(actor, c, true)).saturating_sub(self.named_discount(actor,c)).saturating_sub(self.enemy_character_discount(actor, c)).saturating_sub(self.bq055_reduction(actor,c)).saturating_sub(self.wm024_cost_reduction(actor, c)).saturating_sub(self.wm025_reveal_reduction(actor, c)).saturating_sub(self.jc033_reveal_reduction(actor)).saturating_sub(
            self.modifiers
                .iter()
                .filter(|m| {
                    m.paid_reveal
                        && m.actor == actor
                        && m.uses > 0
                        && m.expires_turn == self.turn
                        && !matches!(m.filter, CardFilter::EquipmentForHostSubtitle(_)) && self.filter_card(&m.filter, c)
                })
                .map(|m| m.amount)
                .sum(),
        )
    }
    pub(crate) fn pay_printed(
        &mut self,
        actor: usize,
        c: &Card,
        face_up_play: bool,
    ) -> RuleResult<Vec<PaidCost>> {self.pay_printed_reduced(actor,c,face_up_play,false,0)}
    pub(crate) fn pay_printed_reduced(&mut self,actor:usize,c:&Card,face_up_play:bool,honor_rest:bool,reduction:u32)->RuleResult<Vec<PaidCost>> {
        self.msjz03_allow_play(actor,c)?;
        let rest=self.core_zones.iter().find(|z|z.owner==actor&&z.card.as_ref().is_some_and(|core|core.id==c.id)).map_or(0,|z|z.rest);
        let honor=if honor_rest {if !face_up_play||rest==0{return Err("名誉休整支付只适用于有休整标志的核心区派遣".into());}let needed=rest.checked_mul(2).ok_or("休整名誉溢出")?;let before=self.players[actor].honor;if before<needed{return Err("休整名誉不足".into());}Some(PaidCost::CoreRestHonor{before,rest})}else{None};
        let amount = if face_up_play {
            self.effective_cost(actor, c).checked_add(if honor_rest {0}else{rest.checked_mul(2).ok_or("核心休整费用溢出")?}).ok_or("核心休整费用溢出")?
        } else {
            self.paid_reveal_cost(actor, c)
        };
        let payment = self.capture_money(actor, amount.saturating_sub(reduction), PaidCost::Assets)?;
        let used = self
            .modifiers
            .iter()
            .enumerate()
            .filter(|(_, m)| {
                m.actor == actor
                    && m.uses > 0
                    && m.expires_turn == self.turn
                    && self.filter_card(&m.filter, c)
                    && !matches!(m.filter, CardFilter::EquipmentForHostSubtitle(_)) && (face_up_play || m.paid_reveal)
            })
            .map(|(i, _)| i)
            .collect::<Vec<_>>();
        for i in used {
            self.modifiers[i].uses -= 1;
        }
        let mut paid=vec![payment];if let Some(receipt)=honor{self.players[actor].honor-=rest*2;paid.push(receipt);}Ok(paid)
    }
    pub(crate) fn ability_for_action(
        &self,
        definition: &str,
        a: &Action,
    ) -> RuleResult<AbilitySpec> {
        if definition=="CQ13" && *a!=(Action{card_id:a.card_id.clone(),ability_id:a.ability_id.clone(),..Action::new("activate")}){return Err("薇儿丹迪行动不接受额外目标或费用载荷".into());}
        if definition==crate::msjz03::ID{crate::msjz03::action(a)?;}
        if definition==crate::jz42::ID{crate::jz42::action(a)?;}
        crate::import20_observers::validate_action(definition, a)?;
        crate::import20_contest::validate_action(definition, a)?;
        crate::import20_industry::validate_action(definition,a)?;
        if definition == "WM043" { crate::wm043::validate_action(a)?; }
        crate::next20_blue_gray::validate_action(definition, a)?;
        if definition==crate::jc053::ID&&*a!=(Action{card_id:a.card_id.clone(),ability_id:a.ability_id.clone(),target_id:if a.kind=="play"{a.target_id.clone()}else{None},..Action::new(&a.kind)}){return Err("鸣钟徽记只声明原来源、能力及结附宿主".into());}
        if definition == "WM023" && *a != (Action {
            card_id: a.card_id.clone(), ability_id: a.ability_id.clone(), region: a.region,
            ..Action::new(&a.kind)
        }) {
            return Err("WM023行动只声明一个地区，不声明手牌目标或额外选项".into());
        }
        if definition == "WM056" && *a != (Action {
            card_id: a.card_id.clone(),
            ability_id: a.ability_id.clone(),
            ..Action::new(&a.kind)
        }) {
            return Err("WM056移动势力行动不声明目标、地区或额外选择".into());
        }
        if definition == "XQ39" && *a != (Action {
            card_id: a.card_id.clone(), ability_id: a.ability_id.clone(), target_id: a.target_id.clone(),
            ..Action::new(&a.kind)
        }) {
            return Err("方碑印记仅声明本牌、印刷能力及其单个目标".into());
        }
        let mut candidates = rules::definition(definition)
            .abilities
            .iter()
            .filter(|s| s.event.is_none())
            .filter(|s| {
                !(a.kind == "play" && s.activation_only) && !(a.kind == "activate" && s.play_only)
            });
        let spec = if let Some(key) = &a.ability_id {
            candidates.find(|s| s.key == *key)
        } else {
            let first = candidates.next();
            if candidates.next().is_some() {
                return Err("请选择具体能力".into());
            }
            first
        }
        .ok_or("该牌无可发动的行动能力")?;
        let mut spec = spec.clone();
        crate::society::ensure_activation_condition(definition, &spec.key)?;
        if let Some(maximum) = crate::plan_exec::ability_plan(definition, &spec.key).and_then(|p| p.maximum_modes) {
            let selected = a.selected.as_deref().ok_or("请选择模式")?;
            let chosen: Vec<_> = spec.modes.iter().filter(|m| selected.contains(&m.key)).collect();
            if selected.len() > maximum || selected.len() != chosen.len() {
                return Err("请选择规定数量的不同模式".into());
            }
            spec.ops = chosen.into_iter().flat_map(|m| m.ops.clone()).collect();
            spec.modes.clear();
        } else if !spec.modes.is_empty() {
            let mode = spec
                .modes
                .iter()
                .find(|m| a.option.as_deref() == Some(&m.key))
                .ok_or("请选择模式")?;
            spec.targets = mode.targets.clone();
            spec.ops = mode.ops.clone();
            spec.modes.clear();
        }
        Ok(spec)
    }
    pub(crate) fn check_timing(&self, actor: usize, spec: &AbilitySpec) -> RuleResult<()> {
        if !self.can_fast(actor) {
            return Err("当前没有快速行动权".into());
        }
        match spec.timing {
            Timing::Standard if !self.can_standard(actor) => Err("该能力为标准行动".into()),
            Timing::ActionFast if !matches!(self.window, Some(Window::Action(_))) => {
                Err("该能力只可在行动阶段发动".into())
            }
            _ => Ok(()),
        }
    }
    pub(crate) fn valid_binding(
        &self,
        actor: usize,
        source: &SourceSnapshot,
        spec: &TargetSlotSpec,
        id: &str,
    ) -> bool {
        if spec.zone==Zone::Society&&!self.xq13_path_entry(actor,&source.card){return false;}
        if matches!(spec.attachment_host_condition, Some(AttachmentHostCondition::CQ24Host { .. })) {
            return self.cq24_host_binding(actor, source, spec, id);
        }
        if spec.predicate == Some(TargetPredicate::Next20XG25AdjacentEnemy) { return self.xg25_adjacent_target(actor,source,id); }
        if spec.zone == Zone::BoardOrOwnSociety && self.society_host_seat(id) == Some(actor) {
            return true;
        }
        match spec.zone {
            Zone::StackCard => self.stack.iter().find(|s| s.id == id).is_some_and(|s| s.card.as_ref().is_some_and(|c|
                !c.face_down && !crate::plan_exec::hand_ability(&c.definition, &s.frame.as_ref().unwrap().ability_key)
                    && match &spec.predicate {
                        Some(TargetPredicate::Plan(p)) => p.filter().matches(self, &source.card, c, false),
                        _ => true,
                    })),
            Zone::Society => self.society_host_seat(id).is_some_and(|seat| match spec.relation {
                Relation::Any => true,
                Relation::ControlledByActor | Relation::OwnedByActor => seat == actor,
                Relation::FriendlyTeam => self.team(seat) == self.team(actor),
                Relation::EnemyTeam => self.team(seat) != self.team(actor),
            }),
            Zone::CharacterAttachmentOrAsset | Zone::AttachmentOrAsset => {
                let magic = |c: &Card| !spec.requires_magic || self.current_magic_count(c) > 0;
                if let Some(TargetPredicate::Plan(reference)) = &spec.predicate {
                    return self.asset_location(id).is_some_and(|(seat, index)| {
                        let c = &self.players[seat].assets[index];
                        self.targetable(actor, c) && reference.filter().matches(self, &source.card, c, seat == actor && c.controller == actor)
                    });
                }
                self.asset_location(id)
                    .is_some_and(|(s, i)| !self.players[s].assets[i].face_down && magic(&self.players[s].assets[i]) && self.targetable(actor, &self.players[s].assets[i]))
                    || self.board(id).is_some_and(|(_, c)| magic(c) && !c.face_down && (c.definition == "BQ026" || spec.zone == Zone::CharacterAttachmentOrAsset && c.is_character()) && self.targetable(actor, c) && self.bq026_spell_targetable(actor, source, c))
                    || self
                        .attachments
                        .iter()
                        .find(|a| a.card.id == id)
                        .is_some_and(|a| {
                            magic(&a.card) && (!a.card.face_down || crate::batch4_plans::secret(&a.card))
                                && self.attachment_host_valid(a)
                                && self.targetable(actor, &a.card) && self.bq026_spell_targetable(actor, source, &a.card)
                        })
            }
            Zone::Player => id
                .strip_prefix('p')
                .and_then(|s| s.parse::<usize>().ok())
                .is_some_and(|s| {
                    s < self.players.len()
                        && !self.players[s].eliminated
                        && (self.team(actor) == self.team(s) || !self.players[s].grave_barrier)
                        && match spec.relation {
                            Relation::Any => true,
                            Relation::EnemyTeam => self.team(s) != self.team(actor),
                            Relation::FriendlyTeam => self.team(s) == self.team(actor),
                            Relation::ControlledByActor | Relation::OwnedByActor => s == actor,
                        }
                }),
            Zone::Region => id
                .strip_prefix("region:")
                .and_then(|s| s.parse::<usize>().ok())
                .is_some_and(|r| {
                    self.region_live(r)
                        && !matches!(&spec.predicate, Some(TargetPredicate::Plan(p)) if !p.filter().matches(self, &source.card, &self.regions[r].card, false))
                        && spec.subtype.as_ref().is_none_or(|s| self.current_subtypes(&self.regions[r].card).contains(s))
                        && (spec.predicate != Some(TargetPredicate::BQ077WaterRegion)
                            || (source.card.definition == "BQ077" && card(&self.regions[r].card.definition).subtypes.iter().any(|s| s == "水域")))
                        && (spec.predicate != Some(TargetPredicate::CQ13DestroyedRegion) || (source.card.definition == "CQ13" && self.regions[r].destroyed))
                        && (spec.predicate != Some(TargetPredicate::Batch4DestroyedRegion) || (source.card.definition == "XG14" && self.regions[r].destroyed))
                        && (spec.predicate != Some(TargetPredicate::JZ34DestroyedRegion) || (source.card.definition == "JZ34" && self.regions[r].destroyed))
                        && !matches!(&spec.predicate, Some(TargetPredicate::OutsideRegionsOf(ids)) if ids.iter().any(|id| self.board(id).is_some_and(|(from, _)| from == r)))
                        && (spec.range != Range::Mobility
                            || source.region.is_some_and(|from| {
                                self.regions_adjacent(r, from) && !self.immobile(&source.card) && !self.jc064_blocks_character(&source.card, r)
                            }))
                }),
            Zone::StackItem => self.stack.iter().any(|s| s.id == id),
            Zone::SocietySeals => self.sealed_cards.iter().any(|s| s.card.id == id && self.society_host_seat(&s.host_id) == Some(actor)),
            Zone::SourceSeals => self.sealed_cards.iter().any(|s| s.card.id == id && s.host_id == source.card.id),
            Zone::Board | Zone::BoardOrOwnSociety | Zone::Graveyard => {
                let located = if spec.zone != Zone::Graveyard {
                    self.in_play(id)
                } else {
                    self.bq095_target_graves(&source.card,spec).into_iter()
                        .find(|c| c.id == id && (self.team(actor) == self.team(c.owner) || !self.players[c.owner].grave_barrier))
                        .map(|c| (None, c))
                };
                located.is_some_and(|(region, c)| {
                    let d = card(&c.definition);
                    let kind = match spec.kind {
                        EntityKind::Any => true,
                        EntityKind::Character => !c.face_down && c.is_character(),
                        EntityKind::Attachment => (!c.face_down || crate::batch4_plans::secret(c)) && crate::catalog::has_kind(d, "attachment"),
                        EntityKind::Hidden => c.face_down && !crate::batch4_plans::is_plan(c),
                        EntityKind::CharacterOrHidden => !crate::batch4_plans::is_plan(c) && (c.face_down || c.is_character()),
                    };
                    let relation = match spec.relation {
                        Relation::Any => true,
                        Relation::ControlledByActor => c.controller == actor,
                        Relation::OwnedByActor => c.owner == if Self::bq095_own_grave_slot(spec) {self.bq095_reference_seat(&source.card)} else {actor},
                        Relation::FriendlyTeam => self.team(actor) == self.team(c.controller),
                        Relation::EnemyTeam => self.is_enemy(actor, c),
                    };
                    kind && relation
                        && spec
                            .attachment_host_condition
                            .as_ref()
                            .is_none_or(|condition| {
                                self.attachment_host_matches(actor, id, condition)
                            })
                        && (!spec.requires_magic
                            || (!c.face_down && self.current_magic_count(c) > 0))
                        && (!spec.exclude_source || c.id != source.card.id)
                        && (!spec.exclude_attachment_host
                            || self
                                .attachments
                                .iter()
                                .find(|a| a.card.id == source.card.id)
                                .is_some_and(|a| a.host_id != c.id))
                        && (!spec.equipment_host
                            || !self.text_rules(c).traits.cannot_be_equipped)
                        && spec
                            .printed_cost_max
                            .is_none_or(|max| (!c.face_down && d.cost <= max)
                                || (max >= 1 && crate::import20_carmen::secret_plan_cost_target(source, spec, c)))
                        && spec
                            .predicate
                            .as_ref()
                            .is_none_or(|predicate| match predicate {
                                TargetPredicate::BattleParticipants(ids) => ids.contains(&c.id),
                                TargetPredicate::OutsideRegionsOf(_) => false,
                                TargetPredicate::PrintedCost(cost) => d.cost == *cost,
                                TargetPredicate::BQ050EnemySocietyAttachment => self.bq050_attachment(actor,source,&c.id),
                                TargetPredicate::BQ048CoreOrTentacleRegion => self.bq048_region_target(actor,source,&c.id),
                                TargetPredicate::Next20XG25AdjacentEnemy => self.xg25_adjacent_target(actor,source,&c.id),
                                TargetPredicate::PackAOwnGraveCharacter => self.pack_a_grave_target( source, c),
                                TargetPredicate::XQ21MarkedCarrier => self.xq21_target(source, c),
                                TargetPredicate::OtherController => c.controller != actor,
                                TargetPredicate::XQ20MarkerCarrier => self.xq20_target(source, c),
                                TargetPredicate::XG17PersonalPlan => source.card.definition == "XG17" && crate::batch4_plans::is_plan(c) && self.attachments.iter().any(|a| a.card.id == c.id && a.host_id == format!("society:p{actor}") && self.attachment_host_valid(a)),
                                TargetPredicate::MSJC16Death => self.bq095_reference_cards(&source.card).iter().any(|v|v.id==c.id)&&d.magic_icon==MagicIcon::Death,
                                TargetPredicate::BQ088Industry => source.card.definition=="BQ088" && self.bq088_host(actor,c),
                                TargetPredicate::MSBQ03Industry => self.msbq03_industry(actor,source,c),
                                TargetPredicate::BQ086Corpse => self.bq086_corpse(source,c),
                                TargetPredicate::CQ09OwnGraveCharacter => self.cq09_grave_target(source,c),
                                TargetPredicate::BQ084OwnGraveCharacter => self.bq084_grave_target(source,c),
                                TargetPredicate::Batch3OwnGraveCharacter => self.batch3_own_grave_character(actor, source, c),
                                TargetPredicate::WM044HiddenOrSecretPlan => source.card.definition == "WM044" && c.face_down && (crate::batch4_plans::secret(c) || self.board(&c.id).is_some()),
                                TargetPredicate::WM057HiddenOrSecretPlan => source.card.definition == "WM057" && c.face_down && (crate::batch4_plans::secret(c) || self.board(&c.id).is_some()),
                                TargetPredicate::JC039BlueCharacter => source.card.definition == "JC039" && !c.face_down && d.color == "蓝",
                                TargetPredicate::BQ077WaterRegion => false,
                                TargetPredicate::CQ13DestroyedRegion | TargetPredicate::JZ34DestroyedRegion | TargetPredicate::Batch4DestroyedRegion => false,
                                TargetPredicate::JC055CharacterOrAttachment => source.card.definition == "JC055" && !c.face_down && matches!(d.kind.as_str(), "character" | "attachment"),
                                TargetPredicate::JC043SocietyOrOriginalRegion | TargetPredicate::BQ042SocietyOrOriginalRegion => {
                                    matches!(source.card.definition.as_str(), "JC043" | "BQ042") && self.attachments.iter().find(|a| a.card.id == c.id)
                                        .is_some_and(|a| self.attachment_host_valid(a) && (self.society_host_seat(&a.host_id).is_some()
                                            || source.region.and_then(|r| self.regions.get(r)).is_some_and(|r|
                                                !r.vacant && source.source_region_instance.as_ref() == Some(&r.card.id)
                                                    && a.host_id == r.card.id)))
                                }
                                TargetPredicate::HostsGraveAttachment(id) => self.bq095_reference_cards(&source.card).iter()
                                    .find(|a| &a.id == id).is_some_and(|a| self.attachment_fits(a, &c.id)),
                                rules::TargetPredicate::JC015NonHumanPrintedCostAtLeastThree => {
                                    source.card.definition == "JC015"
                                        && !c.face_down
                                        && d.cost >= 3
                                        && !self.current_subtypes(c).iter().any(|s| s == "人类")
                                }
                                rules::TargetPredicate::JZ55UniqueCharacter => {
                                    source.card.definition == "JZ55"
                                        && !c.face_down && d.kind == "character" && d.unique
                                }
                                TargetPredicate::BQ045Locked => source.card.definition==crate::bq045::ID && self.sentinel_has_effective_lock(c),
                                TargetPredicate::WM043LockedTarget => source.card.definition == "WM043" && self.sentinel_has_effective_lock(c),
                                TargetPredicate::SentinelLockedAnchor => source.card.definition == "MSJC14" && self.board(&c.id).is_some() && self.sentinel_has_effective_lock(c),
                                rules::TargetPredicate::JC069LockedAnchor => {
                                    source.card.definition == "JC069" && self.effective_marker_count(c, crate::batch4_markers::MarkerKind::Lock) > 0
                                }
                                TargetPredicate::Plan(reference) => reference.filter().matches(self, &source.card, c, false),
                                rules::TargetPredicate::XG16CharacterOrAttachment => self.xg16_time_target(source, c),
                                rules::TargetPredicate::MSJZ03Carrier => source.card.definition==crate::msjz03::ID && self.msjz03_carrier(c),
                                rules::TargetPredicate::JZ36CharacterOrAttachment => self.jz36_target(source, c),
                                rules::TargetPredicate::JZ40CharacterOrAttachment => self.jz40_target(source, c),
                                rules::TargetPredicate::ClockCharacterOrAttachment => self.clock_time_target(source,c),
                                rules::TargetPredicate::XQ18CharacterOrAttachment => {
                                    self.xq18_character_or_attachment(source, c)
                                }
                                rules::TargetPredicate::OwnCharacterOrIndustry =>
                                    crate::attachment::own_character_or_industry(c, actor),
                                rules::TargetPredicate::JZ45LockedLocalTarget => {
                                    source.card.definition == "JZ45" && self.effective_marker_count(c, crate::batch4_markers::MarkerKind::Lock) > 0
                                }
                            })
                        && (spec.range != Range::ShooterRegion || source.observed_instance.as_deref().and_then(|id| self.board(id))
                            .is_some_and(|(r, shooter)| Some(r) == region && !shooter.face_down && shooter.is_character()
                                && shooter.controller == actor && shooter.id != c.id))
                        && (spec.range != Range::SourceRegion || region == source.region)
                        && (!(spec.range == Range::SourceRegion && source.source_region_instance.is_some()) && !matches!(source.card.definition.as_str(), "JZ43" | "JZ44" | "JZ45" | "WM059" | "JC061" | "JC087" | "JZ46" | "JC066" | "JC041" | "BQ054" | "CQ16") || spec.range != Range::SourceRegion
                            || source.region.and_then(|r| self.regions.get(r))
                                .zip(source.source_region_instance.as_ref())
                                .is_some_and(|(region, instance)| !region.vacant && region.card.id == *instance))
                        && spec.subtype.as_ref().is_none_or(|s| {
                            !c.face_down && self.target_subtypes(c, spec).contains(s)
                        })
                        && (spec.subtypes_any.is_empty()
                            || (!c.face_down
                                && spec
                                    .subtypes_any
                                    .iter()
                                    .any(|s| self.target_subtypes(c, spec).contains(s))))
                        && (spec.zone == Zone::Graveyard || (self.targetable(actor, c) && self.bq026_spell_targetable(actor, source, c) && self.host_domain_targetable(source, c)))
                })
            }
        }
    }
    pub(crate) fn binding_options(
        &self,
        actor: usize,
        source: &SourceSnapshot,
        spec: &TargetSlotSpec,
    ) -> Vec<ChoiceOption> {
        let options: Vec<ChoiceOption> = match spec.zone {
            Zone::StackCard | Zone::StackItem => self.stack.iter().map(|item| ChoiceOption {
                id: item.id.clone(), label: item.label.clone(), card: None,
            }).collect(),
            Zone::SourceSeals | Zone::SocietySeals => self.sealed_cards.iter().map(|s| {
                let view = self.sealed_card_view(&s.card, actor);
                ChoiceOption { id: s.card.id.clone(), label: view.name.clone(), card: Some(view) }
            }).collect(),
            Zone::Society => self.players.iter().map(|p| ChoiceOption {
                id: format!("society:p{}", p.seat), label: format!("{}的秘社", p.name), card: None,
            }).collect(),
            Zone::AttachmentOrAsset | Zone::CharacterAttachmentOrAsset => self
                .attachments
                .iter()
                .filter_map(|a| {
                    self.in_play(&a.card.id)
                        .map(|(r, c)| self.option(c, actor, r, Some("attachment")))
                })
                .chain(self.regions.iter().enumerate().filter(|_| spec.zone == Zone::CharacterAttachmentOrAsset).flat_map(|(r, region)| region.cards.iter().map(move |c| self.option(c, actor, Some(r), None))))
                .chain(
                    self.players
                        .iter()
                        .flat_map(|p| p.assets.iter())
                        .map(|c| self.option(c, actor, None, Some("asset"))),
                )
                .collect(),
            Zone::Board | Zone::BoardOrOwnSociety => self
                .in_play_cards()
                .into_iter()
                .map(|(r, c)| self.option(c, actor, r, None))
                .chain((spec.zone == Zone::BoardOrOwnSociety).then(|| ChoiceOption {
                    id: format!("society:p{actor}"), label: "本方秘社".into(), card: None,
                }))
                .collect(),
            Zone::Graveyard => self.bq095_target_graves(&source.card,spec).into_iter()
                .map(|c| self.option(c, actor, None, None))
                .collect(),
            Zone::Player => self
                .players
                .iter()
                .map(|p| ChoiceOption {
                    id: player_id(p.seat),
                    label: p.name.clone(),
                    card: None,
                })
                .collect(),
            Zone::Region => self
                .regions
                .iter()
                .enumerate()
                .filter(|(_, reg)| !reg.vacant)
                .map(|(r, reg)| ChoiceOption {
                    id: format!("region:{r}"),
                    label: card(&reg.card.definition).name.clone(),
                    card: None,
                })
                .collect(),
        };
        options
            .into_iter()
            .filter(|o| self.valid_binding(actor, source, spec, &o.id))
            .collect()
    }
    pub(crate) fn valid_bound_target(
        &self,
        actor: usize,
        source: &SourceSnapshot,
        target: &BoundTarget,
    ) -> bool {
        let exact_region = Self::requires_region_instance(source, &target.spec);
        self.valid_binding(actor, source, &target.spec, &target.id)
            && (!exact_region
                || target.region_instance.as_ref().is_some_and(|instance| {
                    target
                        .id
                        .strip_prefix("region:")
                        .and_then(|s| s.parse::<usize>().ok())
                        .and_then(|r| self.regions.get(r))
                        .is_some_and(|r| !r.vacant && r.card.id == *instance)
                }))
    }
    fn requires_region_instance(source: &SourceSnapshot, slot: &TargetSlotSpec) -> bool {
        // Canonical granted mobility keeps its shared destination contract,
        // regardless of a recipient's separately pinned native region action.
        slot.zone == Zone::Region && !crate::mobility::canonical_target(slot)
            && (crate::effect_plan::plans().get(&source.card.definition).is_some_and(|p|
                matches!(p.attach_to, Some(crate::effect_plan::AttachmentHost::Region))
                    || p.abilities.iter().any(|a| a.targets.iter().chain(a.modes.iter().flat_map(|m| &m.targets)).any(|t| t.zone == Zone::Region)))
                || (source.card.definition == "CQ24" && matches!(slot.attachment_host_condition, Some(AttachmentHostCondition::CQ24Host { .. }))) || source.card.definition == "XG14" || matches!(source.card.definition.as_str(), "CQ14" | "CQ13" | "MSJZ03" | "JZ53" | "BQ088" | "XG19" | "TK008" | "BQ060" | "BQ065" | "BQ049" | "MSJC16" | "LC16" | "JZ36" | "BQ089" | "MSJC11" | "JC033" | "JC065")
                || (source.card.definition == "JZ34" && slot.predicate == Some(TargetPredicate::JZ34DestroyedRegion))
                || (source.card.definition == "BQ077" && slot.predicate == Some(TargetPredicate::BQ077WaterRegion))
                // WM023's own hand-entry action freezes a region UID. A fully
                // canonical granted mobility destination retains the shared
                // slot contract, independently of the recipient's print.
                || (source.card.definition == "WM023"
                    && !crate::mobility::canonical_target(slot))
                || rules::definition(&source.card.definition)
                    .attachment
                    .as_ref()
                    .is_some_and(|a| a.host.zone == Zone::Region))
    }
    pub(crate) fn bind_action(
        &self,
        actor: usize,
        source: &SourceSnapshot,
        spec: &AbilitySpec,
        a: &Action,
    ) -> RuleResult<Vec<BoundTarget>> {
        if a.kind == "play" && card(&source.card.definition).kind == "attachment" {
            if let Some(reason) = a.target_id.as_deref().and_then(|id| self.attachment_restriction(id, &source.card.definition)) {
                return Err(reason.into());
            }
        }
        if source.card.definition=="BQ088"{return self.bq088_bind(actor,source,a);}
        if source.card.definition=="XG19"{return self.xg19_bind(actor,source,a);}
        if source.card.definition=="BQ050" && spec.targets.len()==2 {return self.bq050_bind(actor,source,spec,a);}
        if source.card.definition=="CQ28" { return self.cq28_bind(actor,source,spec,a); }
        if source.card.definition=="CQ19" { crate::import20_sentinel::validate_action(spec,a)?; }
        if source.card.definition == "CQ24" && spec.targets.len()==2 { return self.cq24_bind(actor,source,spec,a); }
        if source.card.definition == "MSJC14" { return self.sentinel_bind(actor, source, spec, a); }
        if source.card.definition == "JC065" { return self.jc065_bind_action(actor, source, spec, a); }
        if source.card.definition == "JC062" { return self.jc062_bind(actor, source, spec, a); }
        if source.card.definition == "XQ20" { return self.xq20_bind(actor, source, spec, a); }
        let multiple = spec.targets.len() > 1 && (spec.targets[0].zone == Zone::SourceSeals || crate::plan_exec::ability_plan(&source.card.definition, &spec.key).is_some());
        if multiple && a.selected.as_ref().map(Vec::len) != Some(spec.targets.len()) {
            return Err(if spec.targets[0].zone == Zone::SourceSeals {"请选择封印牌和新宿主"} else {"请选择角色和附属"}.into());
        }
        spec.targets
            .iter().enumerate()
            .map(|(i, slot)| {
                let id = if multiple { a.selected.as_ref().unwrap()[i].clone() } else if slot.zone == Zone::Region {
                    format!("region:{}", a.region.ok_or("请选择地区")?)
                } else {
                    a.target_id.clone().ok_or("请选择目标")?
                };
                let mut slot = slot.clone();
                if crate::plan_exec::ability_plan(&source.card.definition, &spec.key)
                    .and_then(|p| p.targets.get(i)).is_some_and(|t| t.cost_equals_x) {
                    slot.predicate = Some(TargetPredicate::PrintedCost(a.amount.unwrap_or(0)));
                }
                if let Some(from) = crate::plan_exec::ability_plan(&source.card.definition, &spec.key)
                    .and_then(|p| p.targets.get(i)).and_then(|t| t.host_of) {
                    slot.predicate = Some(TargetPredicate::HostsGraveAttachment(a.selected.as_ref().unwrap()[from].clone()));
                }
                if slot.range == Range::OtherThanTargets {
                    slot.predicate = Some(TargetPredicate::OutsideRegionsOf(a.selected.as_ref().unwrap()[..i].to_vec()));
                }
                if !self.valid_binding(actor, source, &slot, &id) {
                    return Err("目标不存在或不满足目标条件".into());
                }
                // The FAQ forbids choosing an in-place movement. This is an
                // activation check; later response movement does not add an
                // unprinted distance condition to the target's frame guard.
                if slot.predicate == Some(TargetPredicate::JC069LockedAnchor)
                    && self.board(&source.card.id).zip(self.board(&id))
                        .is_some_and(|((from, _), (to, _))| from == to)
                {
                    return Err("不能原地移动".into());
                }
                let public = self.public_target(actor, source, &slot, &id);
                if multiple && slot.range != Range::OtherThanTargets && slot.zone == Zone::Region
                    && !crate::plan_exec::ability_plan(&source.card.definition, &spec.key).is_some_and(|p| p.independent_targets)
                    && self.board(&a.selected.as_ref().unwrap()[0]).map(|(r, _)| r) == public.region {
                    return Err("不能原地移动".into());
                }
                Ok(BoundTarget {
                    region_instance: Self::requires_region_instance(source, &slot)
                        .then(|| self.regions[public.region.unwrap()].card.id.clone()),
                    id,
                    spec: slot,
                    public,
                })
            })
            .collect()
    }
    pub(crate) fn turn_limit_reached(&self, source: &SourceSnapshot, spec: &AbilitySpec, key: &str) -> bool {
        spec.per_turn_limit.is_some_and(|limit| {
            self.turn_ability_usage.iter().any(|u| {
                u.source_instance == source.card.id
                    && u.ability_key == key
                    && u.turn == self.turn
                    && u.uses >= limit
            })
        })
    }

    pub(crate) fn pay_ability_costs(
        &mut self,
        actor: usize,
        source: &SourceSnapshot,
        spec: &AbilitySpec,
        a: &Action,
    ) -> RuleResult<Vec<PaidCost>> {
        self.xg13_check_cost(source, a)?;
        self.validate_wm038_activation_cost(actor, source, spec, a)?;
        if spec.key == crate::jc044::ACTIVATE { self.jc044_check_activation(source, a)?; }
        let public = crate::plan_exec::ability_plan(&source.card.definition, &spec.key)
            .is_some_and(|a| a.activation == crate::effect_plan::Activation::PublicAction);
        let usage_key = if public { format!("{}:p{actor}", spec.key) } else { spec.key.clone() };
        if self.turn_limit_reached(source, spec, &usage_key) {
            return Err("此能力本回合已达发动上限".into());
        }
        if spec.once_per_game {
            let used = self
                .society_usage(&source.card.id)
                .ok_or("每局限次能力须来自稳定秘社来源")?;
            if used.contains(&spec.key) {
                return Err("此能力本局已发动过".into());
            }
        }
        let borrowed=self.wm057_capture_borrow(actor,source,spec,a)?;
        let allow_borrow=borrowed.is_some();
        let mut paid = vec![];
        for cost in &spec.costs {
            match cost {
                Cost::Plan(reference) => paid.push(self.pay_plan_cost(actor, source, reference.cost(), a)?),
                Cost::CQ15ReturnSword(g) => paid.push(self.cq15_return_cost(actor,source,g)?),
                Cost::MSJC16SealSeven => paid.push(self.msjc16_pay(actor,source,a)?),
                Cost::MSWM03Payment => paid.push(self.mswm03_pay(actor,source,a)?),
                Cost::WM063Discard => paid.push(self.wm063_pay(actor,source,spec,a)?),
                Cost::MSWM02MediaDiscard => paid.push(self.mswm02_pay(actor,spec,a)?),
                Cost::BQ045ExhaustTentacle => paid.push(self.bq045_pay(actor,source,spec,a)?),
                Cost::JC028Sacrifice => paid.push(self.jc028_pay(actor,source,a)?),
                Cost::CQ27SacrificeThree => paid.push(self.cq27_pay(actor,source,a)?),
                Cost::TK008SacrificeThree => paid.push(self.cq11_pay(actor,a)?),
                Cost::BQ052SacrificeThree => paid.push(self.bq052_pay(actor,source,spec,a)?),
                Cost::MSWM01ExhaustSpecter => paid.push(self.mswm01_pay(actor,spec,a)?),
                Cost::MSJC12ExhaustTrio => paid.push(self.msjc12_pay_trio(actor,source,spec,a)?),
                Cost::MSBQ02Honor => paid.push(self.msbq02_pay_honor(actor,source,spec)?),
                Cost::BQ067Honor => paid.push(self.bq067_pay(actor,source,spec)?),
                Cost::BQ046Honor => paid.push(self.bq046_pay_honor(actor,source,1)?),
                Cost::Honor(n) => {
                    let before = self.players[actor].honor;
                    self.players[actor].honor = before.checked_sub(*n).ok_or("名誉点不足")?;
                    paid.push(PaidCost::Honor { before, amount: *n });
                }
                Cost::RemoveChargeX => paid.push(self.cq19_pay_charge(source,a)?),
                Cost::IndustryExhaustOther => paid.push(self.industry_pay_other(actor,source,a)?),
                Cost::BQ036SacrificeAttachment => paid.push(self.bq036_pay_attachment(actor, a)?),
                Cost::XQ35SealCharacter => paid.push(self.xq35_pay(actor,source,a)?),
                Cost::JZ51SealThreeCorpses => return Err("温迪戈封印费用必须通过墓地专属待选支付".into()),
                Cost::JZ36SacrificeBatch => paid.push(self.jz36_pay(actor, a)?),
                Cost::JZ39SacrificeDemon => paid.push(self.pay_jz39_demon(actor, a)?),
                Cost::JC055RemoveTime => return Err("JC055须通过时间标志支付选择".into()),
                Cost::SacrificeControlledSubtype(subtypes) => paid.push(self.pay_subtype_sacrifice(actor, subtypes, a)?),
                Cost::Batch3RemoveTime => paid.push(PaidCost::Batch3RemovedTime(self.wm034_pay_time(source, a)?)),
                Cost::RemoveOneTimeFromSource => paid.push(PaidCost::SourceRemovedTime(self.wm034_pay_time(source, a)?)),                Cost::RemoveOneTimeFromSelectedControlledCard => paid.push(self.jc044_pay_time(actor, a)?),
                Cost::Assets(n) => {
                    let condition = crate::effect_plan::PlanCondition::ResourcesAtLeast {count: *n};
                    if !self.plan_condition(&condition, actor, source, None) { return Err("可用费用不足".into()); }
                    paid.push(self.capture_available_money(actor, *n, PaidCost::Assets));
                }
                Cost::ExhaustSource => {
                    let ready = crate::effect_plan::PlanCondition::SourceReady {};
                    let controller = if public || allow_borrow { source.card.controller } else { actor };
                    if !self.plan_condition(&ready, controller, source, None) {
                        return Err("来源不可横置支付".into());
                    }
                    self.set_exhausted(&source.card.id, true);
                    paid.push(PaidCost::Exhausted(source.card.id.clone()));
                }
                Cost::DiscardSelectedHandCard => {
                    let ids = a.cost_selected.as_ref().ok_or("请选择弃手牌费用")?;
                    if ids.len() != 1 {
                        return Err("须弃一张自己的手牌".into());
                    }
                    paid.push(self.discard_hand_card(actor, &ids[0])?);
                }
                Cost::SacrificeSource | Cost::SacrificeSelectedControlledCharacter | Cost::SacrificeSelectedOtherLocalControlledCharacter => {
                    let id = if matches!(cost, Cost::SacrificeSource) {
                        source.card.id.clone()
                    } else {
                        let ids = a.cost_selected.as_ref().ok_or("请选择额外牺牲费用")?;
                        if ids.len() != 1 {
                            return Err("须牺牲一个自己操控的角色".into());
                        }
                        ids[0].clone()
                    };
                    let (_, c) = self
                        .in_play(&id)
                        .filter(|(r, c)| {
                            c.controller == actor && !self.text_rules(c).traits.eternal
                                && (!c.face_down || (matches!(cost, Cost::SacrificeSource) && crate::batch4_plans::secret(c)))
                                && (!matches!(cost, Cost::SacrificeSelectedOtherLocalControlledCharacter)
                                    || (*r == source.region && c.id != source.card.id))
                                && (c.is_character()
                                    || (matches!(cost, Cost::SacrificeSource)
                                        && card(&c.definition).kind == "attachment"
                                        && self.attachments.iter().any(|a| a.card.id == c.id)))
                        })
                        .ok_or("牺牲费用须为自己操控的角色")?;
                    paid.push(PaidCost::Sacrificed {
                        old_instance: id.clone(),
                        controller: c.controller,
                        owner: c.owner,
                    });
                    if crate::plan_exec::ability_plan(&source.card.definition, &spec.key)
                        .is_some_and(|a| a.moves_departed_markers(crate::effect_plan::MarkerSource::Sacrificed)) {
                        let markers = self.carried_markers(c);
                        self.departed_markers.insert(id.clone(), markers);
                    }
                    self.remove_dead(&id, RemovalCause::Sacrifice);
                }
            }
        }
        if let Some(permission)=borrowed {paid.push(PaidCost::WM057Borrowed(permission));}
        if spec.once_per_game {
            self.consume_society_usage(&source.card.id, &spec.key)?;
        }
        if spec.per_turn_limit.is_some() {
            self.record_turn_use(&source.card.id, usage_key);
        }
        Ok(paid)
    }

    fn record_turn_use(&mut self, source: &str, key: String) {
        if let Some(usage) = self.turn_ability_usage.iter_mut().find(|u|
            u.turn == self.turn && u.source_instance == source && u.ability_key == key
        ) {
            usage.uses += 1;
        } else {
            self.turn_ability_usage.push(TurnAbilityUsage {
                source_instance: source.into(), ability_key: key, turn: self.turn, uses: 1,
            });
        }
    }

    pub(crate) fn make_frame(
        &self,
        actor: usize,
        source: SourceSnapshot,
        spec: &AbilitySpec,
        targets: Vec<BoundTarget>,
        paid: Vec<PaidCost>,
        chosen_region: Option<usize>,
    ) -> ResolutionFrame {
        let mut steps = vec![];
        for op in &spec.ops {
            if let Op::ForEachLivingPlayer(ops) | Op::ForEachLivingPlayerFromActor(ops) = op {
                let start = if matches!(op, Op::ForEachLivingPlayerFromActor(_)) {
                    actor
                } else {
                    0
                };
                for seat in
                    (0..self.players.len()).map(|offset| (start + offset) % self.players.len())
                {
                    // WM061 retains all original seats, including no-op slots
                    // for eliminated players, so restore can authenticate the
                    // entire printed all-player program after any response.
                    if self.players[seat].eliminated
                        && !(source.card.definition == "WM061" && spec.key == crate::pack_a_contest::EARTH) {
                        continue;
                    }
                    for op in ops {
                        steps.push(Step {
                            context: seat,
                            op: op.clone(),
                        });
                    }
                }
            } else {
                steps.push(Step {
                    context: actor,
                    op: op.clone(),
                });
            }
        }
        for step in &mut steps{if let Op::XG19Resolve{exposure,..}=&mut step.op{*exposure=Some(self.players.iter().map(|p|p.society_zone.exposure).collect());}}
        let (already_paid,resource_payments)=crate::step_resources::unpack_payments(paid);
        ResolutionFrame {
            resource_payments,
            frame_id: String::new(),
            ability_key: spec.key.clone(),
            actor,
            source,
            targets,
            already_paid,
            guard: GuardState::Unchecked,
            cursor: 0,
            steps,
            chosen_region,
        }
    }
    fn copy_spell_targets(&mut self, mut frame: ResolutionFrame, start: usize, changed: bool) {
        let spell = frame.source.observed_spell.as_ref().unwrap();
        for slot in start..spell.targets.len() {
            let bound = &spell.targets[slot];
            let mut options = self.binding_options(spell.actor, &spell.source, &bound.spec);
            // Soul Channel binds two different carriers controlled by the same seat.
            let mut keep = true;
            if bound.spec.predicate == Some(TargetPredicate::XQ20MarkerCarrier) {
                let other = &spell.targets[1 - slot];
                let controller = |id: &str, original: &BoundTarget| {
                    self.in_play(id).map(|(_, c)| player_id(c.controller)).or_else(|| original.public.controller.clone())
                };
                if slot == 0 {
                    let carriers = &options;
                    options = carriers.iter().filter(|o| carriers.iter().any(|p| o.id != p.id && self.in_play(&o.id).unwrap().1.controller == self.in_play(&p.id).unwrap().1.controller)
                        || (o.id != other.id && controller(&o.id,bound) == controller(&other.id,other))).cloned().collect();
                } else {
                    let compatible = |id: &str| other.id != id && controller(&other.id,other) == controller(id,bound);
                    options.retain(|o| compatible(&o.id));
                    keep = !changed || compatible(&bound.id);
                }
            }
            if spell.ability_key == crate::cq14::KEY {
                // The original distribution keeps one distinct district per count.
                let used = |uid: &str| spell.targets[..slot].iter()
                    .any(|t| t.region_instance.as_deref() == Some(uid));
                let district = |o: &ChoiceOption| &self.regions[o.id["region:".len()..].parse::<usize>().unwrap()].card.id;
                options.retain(|o| !used(district(o)));
                keep = !used(bound.region_instance.as_ref().unwrap());
                let needed = spell.targets[slot + 1..].iter().filter(|t| {
                    let uid = t.region_instance.as_ref().unwrap();
                    used(uid) || options.iter().any(|o| district(o) == uid)
                }).count();
                if options.len() <= needed { options.clear(); }
            }
            if card(&spell.source.card.definition).kind == "attachment" {
                options.retain(|o| self.attachment_restriction(&o.id, &spell.source.card.definition).is_none());
            }
            let replaced = bound.region_instance.as_ref().is_some_and(|uid|
                self.regions[bound.public.region.unwrap()].card.id != *uid);
            options.retain(|o| o.id != bound.id || replaced);
            if !options.is_empty() {
                self.choice(frame.actor, "copyTarget", format!("复制目标 {}（原目标：{}）", slot + 1, bound.public.label),
                    options, usize::from(!keep), 1, None, ChoiceResolution::Frame { frame: Box::new(frame), choice: FrameChoice::CopyTarget { slot, changed } });
                return;
            }
        }
        let mut spell = *frame.source.observed_spell.take().unwrap();
        let mut copy = spell.source.card.clone();
        copy.spell_copy = true;
        copy.id = self.id();
        spell.source.card = copy.clone();
        let label = format!("{}的复制", card(&copy.definition).name);
        self.push_frame(spell, label, Some(copy));
        self.effects.push_front(Effect::Frame { frame: Box::new(frame) });
    }
    pub(crate) fn push_frame(
        &mut self,
        mut frame: ResolutionFrame,
        label: String,
        transaction: Option<Card>,
    ) {
        let previous = self.effects.len();
        let observe_disaster = transaction.as_ref().is_some_and(|c| !c.spell_copy);
        let observe_spell = transaction.as_ref().is_some_and(|c| card(&c.definition).kind == "spell");
        let target = frame.targets.first().map(|t| t.id.clone());
        let actor = frame.actor;
        self.push_stack(actor, label, transaction, None, false, target);
        frame.frame_id = self.stack.last().unwrap().id.clone();
        if observe_spell { self.cq07_observe_spell_targets(&frame); }
        self.observe_plan_host_targets(&frame);
        if observe_disaster { self.msbq02_observe_play(&frame); self.pete_observe_attachment(&frame); self.wm058_observe_card(&frame); self.bq034_observe_card(&frame); self.observe_batch4_disaster(&frame); }
        self.bq038_observe_raid(&frame);
        self.batch3_register_entry_order(&frame.frame_id, previous);
        self.record_msbq01_frame(&frame);
        self.stack.last_mut().unwrap().frame = Some(frame);
    }
    pub(crate) fn dispatch_played_card(&mut self, mut frame: ResolutionFrame, label: String, c: Card, policy: ResponsePolicy, from_hand: bool) {
        if from_hand {
            let observers = self.plan_observers(crate::effect_plan::ObservedEvent::PlayFromHand, &c, None, false);
            if !observers.is_empty() && policy == ResponsePolicy::Immediate {
                frame.steps.push(Step { context: frame.actor, op: Op::StoreResolvedSpell { instance: c.id.clone(), host: None } });
            }
            self.effects.extend(observers.into_iter().map(|declaration| Effect::Declare { declaration }));
        }
        self.dispatch_frame(frame, label, Some(c), policy);
    }

    pub(crate) fn dispatch_frame(
        &mut self,
        mut frame: ResolutionFrame,
        label: String,
        transaction: Option<Card>,
        policy: ResponsePolicy,
    ) {
        if crate::plan_exec::ability_plan(&frame.source.card.definition, &frame.ability_key).is_some_and(|p|
            p.per_turn_limit.is_some() && matches!(p.activation, crate::effect_plan::Activation::Observed(_)) && p.costs.is_empty()
        ) {
            self.record_turn_use(&frame.source.card.id, frame.ability_key.clone());
        }
        if let Some(played) = &transaction {
            if !played.face_down { self.record_play_cost(frame.actor, played, false); }
            let observers = self.plan_observers(crate::effect_plan::ObservedEvent::Play, played, None, false);
            for mut declaration in observers {
                if crate::plan_exec::ability_plan(&declaration.source.card.definition, &declaration.ability.key)
                    .is_some_and(|p| p.ops.iter().any(|op| matches!(op, crate::effect_plan::PlanOp::CopySpell {}))) {
                    declaration.source.observed_spell = Some(Box::new(frame.clone()));
                }
                self.effects.push_back(Effect::Declare { declaration });
            }
        }
        match policy {
            ResponsePolicy::Respondable => self.push_frame(frame, label, transaction),
            ResponsePolicy::Immediate => {
                // The same guarded, paid, resumable frame runs without a response
                // window. Independent events emitted by paying its costs remain
                // queued and are declared after this immediate effect completes.
                frame.frame_id = self.id();
                // Preserve the established immediate-card ordering: capture
                // target events now, execute the card without a response item,
                // then declare observers. A later tax finds no stack card.
                if transaction.is_some() { self.msbq02_observe_play(&frame); self.pete_observe_attachment(&frame); self.wm058_observe_card(&frame); self.bq034_observe_card(&frame); }
                if transaction.is_some() { self.observe_batch4_disaster(&frame); }
                if transaction.as_ref().is_some_and(|c| card(&c.definition).kind == "spell") {
                    self.cq07_observe_spell_targets(&frame);
                }
                self.observe_plan_host_targets(&frame);
                self.reset_passes();
                self.note(format!("立即结算（不可响应）：{label}"));
                if let Some(card) = transaction {
                    self.effects.push_front(Effect::Bury { card });
                }
                self.effects.push_front(Effect::Frame {
                    frame: Box::new(frame),
                });
            }
        }
    }
    pub(crate) fn emit_event(&mut self, actor: usize, source: SourceSnapshot, event: Event) {
        if event==Event::Death && source.card.definition==crate::wm026::ID {return;}
        if event == Event::EnterRegion {
            self.observe_plan_event(crate::effect_plan::ObservedEvent::EnterRegion, &source.card);
        }
        if event == Event::Enter {
            self.observe_bq056_core_entry(&source);
            self.observe_rival_entry(&source.card);
            self.observe_plan_event(crate::effect_plan::ObservedEvent::Enter, &source.card);
        }
        if actor == crate::encounter::INDEPENDENT { return; }
        if event == Event::ConfrontationStart {
            if source.card.exhausted || self.attached_character(&source.card.id)
                || self.turn_ability_usage.iter().any(|u| u.ability_key == "mobility"
                    && u.source_instance == source.card.id && u.turn == self.turn) {
                return;
            }
            let ability = if self.gained_keyword(&source.card, crate::effect_plan::GrantedKeyword::Mobility) || !self.text_blanked(&source.card) && crate::mobility::printed(&source.card.definition)
                || source.observed_exposure.is_some() || source.observed_mobility_grant.is_some() {
                crate::mobility::ability()
            } else if let Some(grant) = self.xg12_mobility_grant(&source.card) {
                crate::batch4_shape::mobility_ability(grant)
            } else if let Some(grant) = self.bq049_mobility(&source.card) {
                crate::bq049::mobility_ability(grant)
            } else if let Some(grant) = self.bq058_mobility(&source.card) {
                crate::bq058::mobility_ability(grant)
            } else {
                return;
            };
            let declaration = Declaration { actor, source, ability };
            self.turn_ability_usage.push(TurnAbilityUsage {
                source_instance: declaration.source.card.id.clone(), ability_key: "mobility".into(),
                turn: self.turn, uses: 1,
            });
            self.effects.push_back(Effect::Declare { declaration });
            return;
        }
        // User ruling: freeze successful attachment facts before death cleanup.
        // enter_triggers runs after the attachment's continuous control change.
        if event == Event::Enter
            && self.attachments.iter().any(|a| a.card.id == source.card.id)
        {
            self.observe_attachment_committed(&source.card.id);
            self.observe_bq080_attachment_entry(&source.card.id);
            self.observe_industry_entry(&source);
        }
        if event==Event::Enter && source.card.definition=="CQ13" && !self.msjz03_active(actor){return;}
        if event == Event::Reveal { self.observe_jz29_vampire_reveal(&source);
            self.observe_jz23_vampire_reveal(&source); }
        let granted_raid = event == Event::Reveal && self.emit_jc038_raid(&source);
        let specs = self.text_rules(&source.card).abilities.iter()
            .filter(|s| (s.event == Some(event) || event == Event::Enter && s.event == Some(Event::ConditionMet)) && !(granted_raid && s.key.starts_with("raid-"))).cloned().collect::<Vec<_>>();
        for mut spec in specs {
            let mut source = source.clone();
            if crate::plan_exec::ability_plan(&source.card.definition, &spec.key).is_some_and(|p| p.activation == crate::effect_plan::Activation::CoreInZoneEnter) {
                let Some(c) = self.parked_core(actor) else { continue; };
                source.observed_instance = Some(c.id.clone());
            }
            if source.card.definition==crate::jc097::ID && spec.key==crate::jc097::KEY { spec=self.jc097_reveal_ability(&source.card); }
            if source.card.definition == "WM024" && spec.key == crate::import20_vampires::RAID {
                spec = self.wm024_reveal_ability(&source);
            }
            if spec.key == crate::batch4_spectral::KEY {
                let grants = self.jc038_raid_sources(&source.card).count() as u32;
                if source.card.face_down || self.players[actor].society_zone.secrecy == 0 && grants == 0 { continue; }
                spec.ops = vec![Op::XG11RevealRaid { grants, tiers: 0 }];
            }
            if spec.key == "batch3-bq026-attach" { spec.ops = vec![Op::BQ026Attach { observation: Some(crate::batch3_bats::RegionEntry { event_id: self.id(), turn: self.turn }) }]; }
            if crate::plan_exec::ability_plan(&source.card.definition, &spec.key)
                .and_then(|a| a.condition.as_ref()).is_some_and(|cond| !self.plan_condition(cond, actor, &source, None)) {
                continue;
            }
            self.effects.push_back(Effect::Declare {
                declaration: Declaration {
                    actor,
                    source: source.clone(),
                    ability: spec.clone(),
                },
            });
        }
    }
    pub(crate) fn declare_trigger(&mut self,declaration:Declaration)->RuleResult<()> {
        if self.batch3_entry_order_declare(&declaration) { return Ok(()); }
        self.declare_trigger_ordered(declaration)
    }
    pub(crate) fn declare_trigger_ordered(&mut self, mut declaration: Declaration) -> RuleResult<()> {
        let ability = &declaration.ability;
        if ability.event == Some(Event::PlanObserved) && self.turn_limit_reached(&declaration.source, ability, &ability.key) {
            return Ok(());
        }
        if self.local_abilities_silenced(&declaration.source.card.id) { return Ok(()); }
        if self.cq13_declare(&declaration) || self.bq047_forced(&declaration) || self.wm026_forced(&declaration) || self.wm031_forced(&declaration) || self.bq045_forced(&declaration) || self.msbq02_forced(&declaration) || self.pack_a_forced_declare(&declaration)? || self.omega_forced_declare(&declaration) || self.plan_forced_declare(&declaration)? || self.batch3_forced_declare(&declaration)? || self.batch20_declare_forced(&declaration) || self.next_blue_gray_declare_forced(&declaration)? { return Ok(()); }
        if self.jc054_declare(declaration.clone()) { return Ok(()); }
        if self.jc041_declare(declaration.clone()) { return Ok(()); }
        if self.jc035_declare(declaration.clone()) { return Ok(()); }
        if self.jc046_declare(declaration.clone()) {
            return Ok(());
        }
        if self.bq030_declare(declaration.clone())? {
            return Ok(());
        }
        let actor = declaration.actor;
        let spec = &declaration.ability;
        if self.players[actor].eliminated {
            self.decline_pregrave_declaration(&declaration);
            return Ok(());
        }
        let mandatory = spec.key == crate::lc04::KEY || spec.event == Some(Event::MarkedDeath) || crate::plan_exec::ability_plan(&declaration.source.card.definition, &spec.key).is_some_and(|a| a.mandatory);
        if mandatory && spec.targets.is_empty() && spec.modes.is_empty() {
            let frame = self.make_frame(actor, declaration.source.clone(), spec, vec![], vec![], None);
            self.dispatch_frame(frame, spec.label.clone(), None, spec.response_policy);
            return Ok(());
        }
        if self.death_observer_limit_reached(&declaration) {
            return Ok(());
        }
        let assets = spec.costs.iter().map(|cost| match cost {
            Cost::Assets(n) => *n,
            _ => 0,
        }).sum();
        if assets > 0 && !self.plan_condition(
            &crate::effect_plan::PlanCondition::ResourcesAtLeast { count: assets }, actor, &declaration.source, None,
        ) {
            return Ok(());
        }
        if spec.requires_ready_source
            && !self
                .board(&declaration.source.card.id)
                .is_some_and(|(_, c)| !c.face_down && !c.exhausted)
        {
            return Ok(());
        }
        if crate::bq086::seals_grave_target(spec) && self.binding_options(actor, &declaration.source, &spec.targets[1]).is_empty() { return Ok(()); }
        if (!self.wm044_trigger_available(&declaration) || !self.sentinel_pair_trigger_available(&declaration)) || !self.black_next20_trigger_available(&declaration) || !self.vampire_trigger_available(&declaration) { return Ok(()); }
        let raid_limit = if let [Op::XG11RevealRaid { grants, tiers }] = declaration.ability.ops.as_mut_slice() {
            *tiers = self.players[actor].society_zone.secrecy.min(3);
            if *tiers == 0 && *grants == 0 { return Ok(()); }
            declaration.ability.label = format!("袭击{}", *tiers + *grants);
            Some((*tiers).max(1) as usize)
        } else { None };
        let spec = &declaration.ability;
        let title = format!(
            "{}：{}",
            crate::batch3_trap::source_label(&declaration.source),
            spec.label
        );
        if let Some(max) = crate::plan_exec::ability_plan(&declaration.source.card.definition, &spec.key)
            .and_then(|a| a.maximum_targets)
        {
            let options = self.binding_options(actor, &declaration.source, &spec.targets[0]);
            let max = max.min(options.len());
            if max > 0 {
                self.choice(actor, "trigger", title, options, 0, max, None,
                    ChoiceResolution::Declare { declaration, stage: DeclareChoice::MultipleTargets });
            }
            return Ok(());
        }
        let (options, stage) = if !spec.modes.is_empty() {
            (
                spec.modes
                    .iter()
                    .filter(|m| (!(declaration.source.card.definition == "CQ13" && spec.key == crate::cq13::ENTRY) && (declaration.source.card.definition != "WM057" || spec.key != crate::import20_broker::WIN))
                        || m.targets.first().is_none_or(|t| !self.binding_options(actor, &declaration.source, t).is_empty()))
                    .map(|m| ChoiceOption {
                        id: m.key.clone(),
                        label: m.label.clone(),
                        card: None,
                    })
                    .collect(),
                DeclareChoice::Mode,
            )
        } else if let Some(slot) = spec.targets.first() {
            (
                self.binding_options(actor, &declaration.source, slot),
                raid_limit.map_or(DeclareChoice::Target, |limit| DeclareChoice::RaidTargets { chosen: vec![], limit }),
            )
        } else {
            (
                vec![ChoiceOption {
                    id: "accept".into(),
                    label: "发动触发能力".into(),
                    card: None,
                }],
                DeclareChoice::Accept,
            )
        };
        if !options.is_empty() {
            if spec.event == Some(Event::ConfrontationStart) {
                self.note(format!("{} · 机动对抗开始", self.regions[declaration.source.region.unwrap()].card.name()));
            }
            self.choice(
                actor,
                "trigger",
                title,
                options,
                usize::from(mandatory),
                1,
                None,
                ChoiceResolution::Declare { declaration, stage },
            );
            self.record_pregrave_choice();
        } else {
            self.decline_pregrave_declaration(&declaration);
        }
        Ok(())
    }
    pub(crate) fn choose_declaration(
        &mut self,
        mut declaration: Declaration,
        stage: DeclareChoice,
        selected: Vec<String>,
    ) -> RuleResult<()> {
        if declaration.source.card.definition == crate::import20_carmen::ID && declaration.ability.key == crate::import20_carmen::ENTRY {
            return self.cq24_begin_host(declaration, selected);
        }
        if declaration.source.card.definition=="BQ065" && selected.len()!=1 {return Err("修格斯计划强制选择一个原地区目标".into());}
        let targets = match (stage, selected.first()) {
            (DeclareChoice::AttachmentOrder, _) => return self.bq030_choose(declaration, selected),
            (DeclareChoice::MultipleTargets, Some(_)) => {
                let slot = &declaration.ability.targets[0];
                selected.iter().map(|id| BoundTarget {
                    id: id.clone(), spec: slot.clone(), region_instance: None,
                    public: self.public_target(declaration.actor, &declaration.source, slot, id),
                }).collect()
            }
            (DeclareChoice::Accept, _) if crate::bq030::is_attachment_declaration(&declaration) => return self.bq030_choose(declaration, selected),
            (DeclareChoice::BQ086Host { corpse }, _) => return self.bq086_choose_entry(declaration, Some(corpse), selected),
            (DeclareChoice::Target, _) if crate::bq086::seals_grave_target(&declaration.ability) => return self.bq086_choose_entry(declaration, None, selected),
            (DeclareChoice::RaidTargets { mut chosen, limit }, pick) => {
                if let Some(id) = pick {
                    let slot = &declaration.ability.targets[0];
                    let public = self.public_target(declaration.actor, &declaration.source, slot, id);
                    chosen.push(BoundTarget { id: id.clone(), public, spec: slot.clone(), region_instance: None });
                    if chosen.len() < limit {
                        let options = self.binding_options(declaration.actor, &declaration.source, slot);
                        self.choice(declaration.actor, "trigger", "继续选择袭击目标，或结束选择".into(), options, 0, 1, None,
                            ChoiceResolution::Declare { declaration, stage: DeclareChoice::RaidTargets { chosen, limit } });
                        return Ok(());
                    }
                } else if chosen.is_empty() { return Ok(()); }
                chosen
            }
            (_, None) => {
                if declaration.ability.event == Some(Event::ConfrontationStart) {
                    self.note(format!("{} · 机动：{} 放弃移动", self.regions[declaration.source.region.unwrap()].card.name(),
                        self.players[declaration.actor].name));
                }
                self.decline_pregrave_declaration(&declaration);
                self.wm058_decline(&declaration);
                return Ok(());
            }
            (DeclareChoice::Accept, Some(_)) => vec![],
            (DeclareChoice::Target, Some(selected)) => {
                let slot = declaration.ability.targets[0].clone();
                if !self.valid_binding(declaration.actor, &declaration.source, &slot, selected) {
                    return Err("触发目标已失效".into());
                }
                let public =
                    self.public_target(declaration.actor, &declaration.source, &slot, selected);
                vec![BoundTarget {
                    region_instance: Self::requires_region_instance(&declaration.source, &slot).then(|| selected.strip_prefix("region:").and_then(|s| s.parse::<usize>().ok()).and_then(|r| self.regions.get(r)).map(|r| r.card.id.clone())).flatten(),
                    id: selected.clone(),
                    spec: slot,
                    public,
                }]
            }
            (DeclareChoice::Mode, Some(selected)) => {
                let mode = declaration
                    .ability
                    .modes
                    .iter()
                    .find(|m| m.key == *selected)
                    .ok_or("模式无效")?
                    .clone();
                declaration.ability.label =
                    format!("{}：{}", declaration.ability.label, mode.label);
                declaration.ability.targets = mode.targets;
                declaration.ability.ops = mode.ops;
                declaration.ability.modes.clear();
                if !declaration.ability.targets.is_empty() {
                    return self.declare_trigger(declaration);
                }
                vec![]
            }
        };
        let label = format!(
            "{}：{}",
            crate::batch3_trap::source_label(&declaration.source),
            declaration.ability.label
        );
        let paid = if !declaration.ability.costs.is_empty() || declaration.ability.key == crate::batch4_vampires::ATTACH_DISCARD
            || (declaration.source.card.definition == "JC031" && declaration.ability.event == Some(Event::CharacterDeathObserved)) {
            self.pay_ability_costs(
                declaration.actor,
                &declaration.source,
                &declaration.ability,
                &Action::new("trigger"),
            )?
        } else {
            vec![]
        };
        let frame = self.make_frame(
            declaration.actor,
            declaration.source,
            &declaration.ability,
            targets,
            paid,
            None,
        );
        self.dispatch_frame(frame, label, None, declaration.ability.response_policy);
        Ok(())
    }
    fn frame_entity(frame: &ResolutionFrame, entity: EntityRef) -> Option<&str> {
        match entity {
            EntityRef::Source => Some(&frame.source.card.id),
            EntityRef::Target(slot) => frame.targets.get(slot).map(|t| t.id.as_str()),
        }
    }
    // A discard is neither a play nor a death. Ownership of the graveyard is
    // independent of the player whose hand was used, including paid discards.
    pub(crate) fn discard_hand_card(&mut self, holder: usize, id: &str) -> RuleResult<PaidCost> {
        Ok(self.discard_hand_cards(holder, &[id.into()])?.remove(0))
    }
    pub(crate) fn discard_hand_cards(&mut self, holder: usize, ids: &[String]) -> RuleResult<Vec<PaidCost>> {
        self.discard_hand_cards_inner(holder, ids, true)
    }
    pub(crate) fn discard_hand_cards_no_rumor(&mut self, holder: usize, ids: &[String]) -> RuleResult<Vec<PaidCost>> {
        self.discard_hand_cards_inner(holder, ids, false)
    }
    fn discard_hand_cards_inner(&mut self, holder: usize, ids: &[String], allow_rumor: bool) -> RuleResult<Vec<PaidCost>> {
        let cards = ids.iter().map(|id| self.players[holder].hand.iter().find(|c| c.id == *id).cloned().ok_or_else(|| "弃牌引用失效".into())).collect::<RuleResult<Vec<_>>>()?;
        if ids.iter().collect::<std::collections::BTreeSet<_>>().len() != ids.len() { return Err("弃牌重复".into()); }
        let observers = self.capture_discard_observers(holder);
        let paid = ids.iter().map(|id| self.discard_hand_card_unobserved(holder, id, allow_rumor)).collect::<RuleResult<Vec<_>>>()?;
        self.emit_discard_observed(holder, cards, observers);
        Ok(paid)
    }
    fn discard_hand_card_unobserved(&mut self, holder: usize, id: &str, allow_rumor: bool) -> RuleResult<PaidCost> {
        let c = self.remove_hand(holder, id)?;
        let printed_cost = card(&c.definition).cost;
        let owner = c.owner;
        let old_instance = c.id.clone();
        let mut source = self.source_snapshot(&c, None);
        source.card.controller = holder;
        let wells = self.rumor_interceptors(holder, &c);
        if !wells.is_empty() {
            self.intercept_rumor(c, wells, None);
        } else if allow_rumor && self.rumor_eligible(&c) && !self.players[owner].eliminated {
            self.effects.push_back(Effect::FinishRumor {
                instance: c.id.clone(),
                card: Some(c),
                transfer: None,
            });
        } else {
            let c = self.reset_zone_card(c);
            let discarded = crate::plan_exec::event_plan(&c.definition, crate::effect_plan::Activation::DiscardedToGrave)
                .map(|_| c.id.clone());
            self.commit_owner_grave(c, None);
            if let Some(card) = discarded.and_then(|id| self.players[owner].graveyard.iter().find(|c| c.id == id)) {
                self.emit_event(holder, self.source_snapshot(card, None), Event::DiscardedToGrave);
            }
        }
        self.emit_event(holder, source, Event::HandDiscard);
        Ok(PaidCost::Discarded {
            old_instance,
            holder,
            owner,
            printed_cost,
        })
    }
    fn frame_player(
        &self,
        frame: &ResolutionFrame,
        context: usize,
        player: PlayerRef,
    ) -> usize {
        match player {
            PlayerRef::Actor => frame.actor,
            PlayerRef::Context => context,
            PlayerRef::Target(i) => frame.targets[i].id.strip_prefix('p').unwrap().parse().unwrap(),
        }
    }
    pub(crate) fn move_bottom_to_hand(&mut self, seat: usize, count: usize) {
        for _ in 0..count {
            if let Some(c) = self.players[seat].deck.pop() {
                let c = self.fresh(c);
                self.players[seat].hand.push(c);
            } else {
                break;
            }
        }
    }
    pub(crate) fn reset_zone_card(&mut self, mut c: Card) -> Card {
        c = self.fresh(c);
        c.controller = c.owner;
        c.face_down = false;
        c.exhausted = false;
        c.damage = 0;
        c.wounds = 0;
        c.shield = 0;
        c
    }
    pub(crate) fn remove_dead(&mut self, target: &str, cause: RemovalCause) {
        if let Some((region, c)) = self.in_play(target) {
            self.remove_death_batch(vec![(target.into(), cause, self.source_snapshot(c, region))]);
        }
    }
    pub(crate) fn asset_location(&self, id: &str) -> Option<(usize, usize)> {
        self.players
            .iter()
            .enumerate()
            .find_map(|(s, p)| p.assets.iter().position(|c| c.id == id).map(|i| (s, i)))
    }
    pub(crate) fn remove_dead_with_snapshot(
        &mut self,
        target: &str,
        cause: RemovalCause,
        simultaneous_source: Option<SourceSnapshot>,
        ghoul_sources: Option<&[SourceSnapshot]>,
        cq18_observations: Option<Vec<Declaration>>,
        replace_grave: bool,
        retained_hosts: Vec<SourceSnapshot>,
        benefits: Vec<crate::effect_plan::DeathBenefit>,
    ) -> Option<crate::death_observers::CharacterDeathReceipt> {
        // Host departure can remove an attached control grant. Freeze before it;
        // an already captured simultaneous lethal-set snapshot remains authoritative.
        let snapshot = simultaneous_source.or_else(|| self.in_play(target)
            .map(|(region, c)| self.source_snapshot(c, region)));
        let was_renown = self.in_play(target).is_some_and(|(_, c)| self.has_renown(c));
        if let Some(s)=snapshot.as_ref().filter(|s|s.card.definition==crate::wm026::ID&&!s.card.text_was_blank&&!s.card.face_down&&!self.wm026_waiting(target)) {
            if self.board(target).is_some_and(|(_,c)|c.definition==crate::wm026::ID&&!c.face_down){
                let owner=s.card.owner;self.wm026_capture(s.clone());
                return Some(crate::death_observers::CharacterDeathReceipt{old_instance:target.into(),grave_instance:String::new(),deferred_death:None,owner,was_renown});
            }
        }
        let held = if snapshot.as_ref().is_some_and(|s| !s.card.face_down && !self.text_blanked(&s.card)
            && crate::plan_exec::releases_at_death(&s.card)) {
            let (held, rest) = std::mem::take(&mut self.sealed_cards).into_iter()
                .partition(|s| s.host_id == target);
            self.sealed_cards = rest;
            held
        } else { Vec::new() };
        let retained: Vec<_> = retained_hosts.into_iter().filter(|s| !s.card.text_was_blank
            && self.attachments.iter().any(|a| a.card.id == s.card.id && a.host_id == target)).collect();
        self.awaiting_collection.extend(retained.iter().map(|s| s.card.id.clone()));
        if let Some((_, c)) = self.leave_in_play_observed(target,cq18_observations) {
            self.sealed_cards.extend(held);
            let snapshot = snapshot.unwrap();
            let controller = snapshot.card.controller;
            let character =
                !snapshot.card.face_down && snapshot.card.is_character();
            let owner = c.owner;
            let c = self.reset_zone_card(c);
            for mut host in retained {
                host.dead_host = Some(crate::plan_seal::GraveReturn { owner, instance: c.id.clone(),
                    region: Some(self.regions[snapshot.region.unwrap()].card.id.clone()) });
                self.emit_event(host.card.controller, host, Event::HostDeath);
            }
            let timed = character && snapshot.card.time_markers > 0 && self.text_rules(&snapshot.card).abilities.iter()
                .any(|a| a.event == Some(Event::TimedDeath));
            let observes_grave = timed || replace_grave || self.grave_seal_subtype(&c).is_some();
            let deferred = character && (snapshot.card.definition == "XG25" || observes_grave);
            let core_return=self.selected_core_card(&c);
            let grave_instance = if deferred||core_return||c.is_generated()||c.owner == crate::encounter::INDEPENDENT { String::new() } else { c.id.clone() };
            let mut snapshot = snapshot;
            if character {
                let combat_region = snapshot.region.filter(|_| matches!(cause, RemovalCause::EnemyDestroy | RemovalCause::Combat));
                if self.all_character_deaths || combat_region.is_some() {
                    if let Some(deaths) = &mut self.region_deaths {
                        deaths.push((controller, crate::plan_seal::GraveReturn { owner, instance: c.id.clone(),
                            region: combat_region.map(|r| self.regions[r].card.id.clone()) }));
                    }
                }
            }
            if let Some(region) = snapshot.region.filter(|_| character) {
                if snapshot.card.return_exhausted_turn == Some(self.turn) || snapshot.card.philosopher_stones > 0 {
                    snapshot.source_region_instance = Some(self.regions[region].card.id.clone());
                    if !grave_instance.is_empty() { self.grave_returns(&snapshot, &grave_instance); }
                }
            }
            if deferred { self.hold_pregrave_death(&snapshot, c, observes_grave); }
            else if core_return {self.defer_core_departure(snapshot.clone(),c,crate::core_zone::Destination::Grave);}
            else { self.commit_owner_grave(c, ghoul_sources); }
            self.note(format!(
                "{}：{}",
                card(&snapshot.card.definition).name,
                match cause {
                    RemovalCause::Sacrifice => "牺牲",
                    RemovalCause::Destroy | RemovalCause::EnemyDestroy => "消灭",
                    RemovalCause::Lethal | RemovalCause::Combat => "死亡",
                }
            ));
            if character {
                for (index, benefit) in benefits.into_iter().enumerate() {
                    use crate::effect_plan::DeathBenefit;
                    let (key, label, op) = match benefit {
                        DeathBenefit::Draw(count) => ("death-draw", "死亡时抓牌", Op::Draw { player: PlayerRef::Actor, count, end: DeckEnd::Top }),
                        DeathBenefit::Mill(count) => ("death-mill", "死亡时将库顶牌置入墓地", Op::MoveDeckTopToGraveyard { player: PlayerRef::Actor, count }),
                    };
                    let mut ability = rules::ability(key, label, Timing::Fast, vec![], vec![], vec![op], Some(Event::Death));
                    ability.observed_subject = Some(format!("{}:{index}", snapshot.card.id));
                    self.effects.push_back(Effect::Declare { declaration: Declaration { actor: controller, source: snapshot.clone(), ability } });
                }
                if timed { self.emit_event(controller, snapshot.clone(), Event::TimedDeath); }
                self.emit_event(controller, snapshot, Event::Death);
                return Some(crate::death_observers::CharacterDeathReceipt {
                    old_instance: target.into(),
                    grave_instance,
                    deferred_death: deferred.then(|| target.to_owned()),
                    owner,
                    was_renown,
                });
            }
        }
        None
    }
    pub(crate) fn take_entity(&mut self, id: &str, frame:&ResolutionFrame) -> Option<Card> {
        if frame.targets.iter().any(|t|t.id==id && Self::bq095_own_grave_slot(&t.spec)) {return self.bq095_take_reference(&frame.source.card,id).ok();}
        if let Some((_, c)) = self.leave_in_play(id) {
            return Some(c);
        }
        for seat in 0..self.players.len() {
            if let Some(i) = self.players[seat].graveyard.iter().position(|c| c.id == id) {
                return Some(self.take_grave_observed(seat,i));
            }
        }
        None
    }
    pub(crate) fn accept_frame_guard(&mut self, frame: &mut ResolutionFrame) -> bool {
        use crate::effect_plan::{Activation, PlanCondition};
        if matches!(frame.guard, GuardState::Unchecked) {
            let plan = crate::plan_exec::ability_plan(&frame.source.card.definition, &frame.ability_key);
            let independent = plan.is_some_and(|a| a.independent_targets);
            if !independent && frame
                .targets
                .iter()
                .any(|t| !self.valid_bound_target(frame.actor, &frame.source, t))
                || plan
                    .filter(|a| a.activation == Activation::HostDeath && matches!(a.condition, Some(PlanCondition::SourceReady {}))
                        || matches!(a.activation, Activation::AfterBattle | Activation::Sealed | Activation::EnemyDraw | Activation::ShownAfter)
                        || matches!(a.condition, Some(PlanCondition::LossControl {} | PlanCondition::GraveAtLeast { .. } | PlanCondition::SecrecyAtLeast { .. } | PlanCondition::NamedSeal { .. } | PlanCondition::SourceSubtype { .. }))
                        || a.activation == Activation::Enter && matches!(a.condition, Some(PlanCondition::AssetDomain { .. } | PlanCondition::Secrecy {} | PlanCondition::NoExposure {}))
                        || a.activation == Activation::EndStep && a.ops.iter().any(|op| matches!(op, crate::effect_plan::PlanOp::WinRegion {})))
                    .and_then(|a| a.condition.as_ref())
                    .is_some_and(|c| !self.plan_condition(c, frame.actor, &frame.source, frame.chosen_region))
                || plan.is_some_and(|a| matches!(a.condition, Some(PlanCondition::LossControl {})))
                    && self.in_play(&frame.source.card.id).is_none()
                || !self.xg19_targets_current(frame)
                || frame.source.card.definition == "XQ20" && !self.xq20_pair_current(frame)
            {
                frame.guard = GuardState::Cancelled;
                if frame.source.card.definition=="BQ065"&&frame.ability_key==crate::batch4_plans::COMPLETE&&self.attachments.iter().any(|a|a.card.id==frame.source.card.id){self.bq065_cancelled.push(frame.clone());}
                self.note(format!(
                    "{}：原目标{}已离场或不再满足目标条件，整个卡牌或能力效果取消；费用不退",
                    card(&frame.source.card.definition).name,
                    frame
                        .targets
                        .iter()
                        .map(|t| t.public.label.as_str())
                        .collect::<Vec<_>>()
                        .join("、")
                ));
                return false;
            }
            for target in frame.targets.iter().filter(|_| !independent) {
                if matches!(target.spec.zone, Zone::Board | Zone::BoardOrOwnSociety | Zone::AttachmentOrAsset | Zone::CharacterAttachmentOrAsset)
                    && self.shield_stops(frame.actor, &target.id)
                {
                    frame.guard = GuardState::Cancelled;
                    return false;
                }
            }
            frame.guard = GuardState::Accepted;
        }
        if matches!(frame.guard, GuardState::Cancelled) {
            return false;
        }
        true
    }
    fn offer_repress_one(&mut self, frame: &ResolutionFrame, seat: usize) -> bool {
        let team = self.team(seat);
        let regions: Vec<_> = self
            .regions
            .iter()
            .enumerate()
            .filter(|(_, r)| !r.vacant && self.region_influence(r)[team] > 0)
            .map(|(r, region)| (r, region.card.id.clone()))
            .collect();
        if !regions.is_empty() {
            let options = regions
                .iter()
                .map(|(r, _)| ChoiceOption {
                    id: format!("region:{r}"),
                    label: format!(
                        "地区{}：{}（本方势力{}）",
                        r + 1,
                        card(&self.regions[*r].card.definition).name,
                        self.region_influence(&self.regions[*r])[team]
                    ),
                    card: None,
                })
                .collect();
            self.choice(
                seat,
                "target",
                "遏制1：选择移除本方势力的地区".into(),
                options,
                1,
                1,
                None,
                ChoiceResolution::Frame {
                    frame: Box::new(frame.clone()),
                    choice: FrameChoice::RepressOne { seat, regions },
                },
            );
            return true;
        }
        false
    }

    pub(crate) fn forecast_frame(&mut self, frame: ResolutionFrame, seat: usize, count: usize) -> RuleResult<()> {
        let options: Vec<_> = self.players[seat]
            .deck
            .iter()
            .take(count)
            .map(|c| self.option(c, seat, None, None))
            .collect();
        let n = options.len();
        if n == 0 {
            return self.resolve_frame(frame);
        }
        self.choice(
            seat,
            "investigation",
            format!("预测 {n}"),
            options,
            n,
            n,
            Some(n as u32),
            ChoiceResolution::Frame {
                frame: Box::new(frame),
                choice: FrameChoice::Forecast { seat },
            },
        );
        Ok(())
    }
    pub(crate) fn resolve_frame(&mut self, frame: ResolutionFrame) -> RuleResult<()> {
        self.continue_frame(frame, false)
    }

    pub(crate) fn continue_frame(&mut self, mut frame: ResolutionFrame, mut hidden_offered: bool) -> RuleResult<()> {

        let preparing = matches!(frame.guard, GuardState::Unchecked)
            && matches!(frame.source.search_event.as_deref(), Some(SearchEvent::Prepare(_)));
        if !self.accept_frame_guard(&mut frame) {
            self.cancel_pregrave_frame(&frame);
            self.jc035_cancel_guarded_frame(&frame);
            if let Some(Step { op: Op::ShuffleGraveyard { source: Some(card) }, .. }) = frame.steps.into_iter().next() {
                self.effects.push_front(Effect::Bury { card });
            }
            return Ok(());
        }
        if preparing { self.mark_preparation_resolved(&frame); }
        while frame.cursor < frame.steps.len() && self.status == "playing" {
            let before_deaths = self.death_instances();
            let step = frame.steps[frame.cursor].clone();
            let skip_plan_op = match &step.op {
                Op::Plan(reference) => match reference.op() {
                    crate::effect_plan::PlanOp::Apply { minimum_advancement: Some(n), .. } | crate::effect_plan::PlanOp::Draw { minimum_advancement: Some(n), .. }
                        if frame.source.card.advancement_markers < *n => true,
                    crate::effect_plan::PlanOp::Apply { if_exhausted_cost: true, .. } =>
                        frame.source.play_source != Some(PlaySource::FreeSealed) && !frame.already_paid.iter().any(|p| matches!(p, PaidCost::ExhaustedCharacters(ids) if !ids.is_empty())),
                    _ => false,
                },
                _ => false,
            };
            if !skip_plan_op && !hidden_offered {
                let offers = self.hidden_step_offers(&frame, &step.op);
                if !offers.is_empty() {
                    self.pause_hidden(offers, crate::batch3_trap::HiddenResume::Frame(frame));
                    return Ok(());
                }
            }
            hidden_offered = false;
            frame.cursor += 1;
            match step.op {
                Op::StoreResolvedSpell { instance, host } => {
                    if host.as_ref().is_none_or(|id| self.seal_host_valid(id)) {
                        if let Some(i) = self.effects.iter().position(|e| matches!(e, Effect::Bury { card } if card.id == instance)) {
                            if let Effect::Bury { card } = self.effects.remove(i).unwrap() {
                                if let Some(host) = host { self.seal_card_on_valid_host(card, frame.actor, &host); }
                                else { self.effects.push_back(Effect::FinishPlayedSpell { card }); }
                            }
                        }
                    }
                }
                Op::ShuffleGraveyard { source } => {
                    let seat = self.frame_player(&frame, step.context, PlayerRef::Target(0));
                    let mut owners = BTreeSet::new();
                    let mut cards = Vec::new();
                    while !self.players[seat].graveyard.is_empty() {
                        cards.push(self.take_grave_observed(seat, 0));
                    }
                    for c in cards.into_iter().chain(source) {
                        let c = self.reset_zone_card(c);
                        owners.insert(c.owner);
                        self.players[c.owner].deck.push(c);
                    }
                    for owner in owners { self.shuffle_player(owner); }
                }
                Op::SeatAction { action, grave_target } => {
                    if self.seat_selection(&frame, step.context, action, grave_target) { return Ok(()); }
                }
                Op::Plan(_) if skip_plan_op => {}
                Op::Plan(reference) => match reference.op() {
                    crate::effect_plan::PlanOp::ExhaustForInfluence { subtype } => {
                        let options: Vec<_> = (0..self.regions.len()).flat_map(|r| self.region_characters(r).map(move |c| (r,c)))
                            .filter(|(_, c)| c.controller == frame.actor && !c.face_down && !c.exhausted && self.current_subtypes(c).contains(subtype))
                            .map(|(r,c)| self.option(c, frame.actor, Some(r), None)).collect();
                        if !options.is_empty() {
                            self.choice(frame.actor, "exhaustForInfluence", "横置一个本方僧侣".into(), options, 1, 1, None,
                                ChoiceResolution::Frame { frame: Box::new(frame), choice: FrameChoice::ExhaustForInfluence });
                            return Ok(());
                        }
                    }
                    crate::effect_plan::PlanOp::ReduceWinScore { amount } => {
                        let team = self.team(frame.actor);
                        let default = self.win_score();
                        let scores = self.team_win_scores.get_or_insert([default; 2]);
                        scores[team] = scores[team].saturating_sub(*amount);
                        self.check_win();
                    }
                    crate::effect_plan::PlanOp::PlayerGraveBarrier {} => self.players[frame.actor].grave_barrier = true,
                    crate::effect_plan::PlanOp::OptionalDraw {} => {
                        self.choice(frame.actor, "optionalDraw", "可以抓一张牌".into(),
                            vec![ChoiceOption { id: "draw".into(), label: "抓一张牌".into(), card: None }], 0, 1, None,
                            ChoiceResolution::Frame { frame: Box::new(frame), choice: FrameChoice::OptionalDraw });
                        return Ok(());
                    }
                    crate::effect_plan::PlanOp::BottomGraveOrSacrifice {} => {
                        let id = &frame.source.card.id;
                        if self.in_play(id).is_some() {
                            let options: Vec<_> = self.bq095_reference_cards(&frame.source.card).iter()
                                .filter(|_| !self.locked_grave_reference(&frame.source.card))
                                .map(|c| self.option(c, frame.actor, None, None)).collect();
                            if options.is_empty() {
                                self.remove_dead(id, RemovalCause::Sacrifice);
                            } else {
                                self.choice(frame.actor, "graveToBottom", "将一张墓地牌置于牌库底，否则牺牲此角色".into(),
                                    options, 0, 1, None, ChoiceResolution::Frame {
                                        frame: Box::new(frame), choice: FrameChoice::BottomGraveOrSacrifice,
                                    });
                                return Ok(());
                            }
                        }
                    }
                    crate::effect_plan::PlanOp::DestroyTargetRegionOnMysticWin { slot } => {
                        let target = &frame.targets[*slot];
                        if self.won_frame_mystic(&frame) && self.valid_bound_target(frame.actor, &frame.source, target) {
                            self.regions[target.public.region.unwrap()].destroyed = true;
                        }
                    }
                    crate::effect_plan::PlanOp::InvokeCore {} => return self.invoke_core(frame),
                    crate::effect_plan::PlanOp::MoveCore { target, ready } => return self.move_mission_core(frame, *target, *ready),
                    crate::effect_plan::PlanOp::DrinkBlood { targets } => {
                        if *targets {
                            let recipients = frame.targets.iter()
                                .filter(|t| self.valid_bound_target(frame.actor, &frame.source, t))
                                .map(|t| t.id.clone()).collect();
                            self.blood_feed_start(frame, crate::batch3_blood::BloodFeedCursor {
                                recipients, cursor: 0, completed: vec![],
                            });
                        } else {
                            self.self_feed_start(frame);
                        }
                        return Ok(());
                    }
                    crate::effect_plan::PlanOp::RemoveCoreRest {} => {
                        if let Some(zone) = self.core_zones.iter_mut().find(|z| z.owner == frame.actor) {
                            zone.rest = zone.rest.saturating_sub(1);
                        }
                    }
                    crate::effect_plan::PlanOp::SacrificeForSecrecy {} => {
                        if self.seat_modes(&frame, frame.actor, &[crate::effect_plan::SeatAction::SacrificeForSecrecy], false) {
                            return Ok(());
                        }
                    }
                    crate::effect_plan::PlanOp::HideControlled { maximum, minimum_advancement } => {
                        if frame.source.card.advancement_markers >= *minimum_advancement {
                            let options: Vec<_> = self.regions.iter().enumerate().flat_map(|(r, region)| {
                                region.cards.iter().map(move |c| (r, c))
                            }).filter(|(_, c)| !c.face_down && c.is_character() && c.controller == frame.actor)
                                .map(|(r, c)| self.option(c, frame.actor, Some(r), None)).collect();
                            let max = options.len().min(*maximum);
                            if max > 0 {
                                self.choice(frame.actor, "hide", "选择要潜伏的本方角色".into(), options, 0, max, None,
                                    ChoiceResolution::Frame { frame: Box::new(frame), choice: FrameChoice::HideControlled });
                                return Ok(());
                            }
                        }
                    }
                    crate::effect_plan::PlanOp::PlaceTopCharacterUntilEnd { target } => {
                        if let Some(card) = self.players[frame.actor].deck.first() {
                            let name = card.name().clone();
                            let options = card.is_character().then(|| self.option(card, frame.actor, None, None));
                            self.note(format!("{} 展示库顶：{name}", self.players[frame.actor].name));
                            if let Some(option) = options {
                                let region = frame.targets[*target].public.region.unwrap();
                                self.choice(frame.actor, "place", "可将展示的角色置入目标地区".into(), vec![option], 0, 1, None,
                                    ChoiceResolution::Frame { frame: Box::new(frame), choice: FrameChoice::PlaceTopCharacterUntilEnd { region } });
                                return Ok(());
                            }
                        }
                    }
                    crate::effect_plan::PlanOp::TakeSecrecyUnlessPaid { target, assets } => {
                        let seat = frame.targets[*target].id.strip_prefix('p').unwrap().parse::<usize>().unwrap();
                        if self.resources(seat) >= *assets {
                            self.choice(seat, "pay", format!("可支付{assets}阻止窃取隐秘"),
                                vec![ChoiceOption { id: "pay".into(), label: format!("支付{assets}"), card: None }],
                                0, 1, None, ChoiceResolution::Frame { frame: Box::new(frame),
                                    choice: FrameChoice::TakeSecrecyUnlessPaid { assets: *assets } });
                            return Ok(());
                        }
                        self.take_secrecy(frame.actor, seat);
                    }
                    crate::effect_plan::PlanOp::OutsideToGrave { card, count } => {
                        for _ in 0..*count {
                            let card = self.make_card(card, frame.actor);
                            self.commit_owner_grave(card, None);
                        }
                    }
                    crate::effect_plan::PlanOp::EnterTransformed { target, face } => {
                        let region = frame.targets[*target].public.region.unwrap();
                        if let Some(index) = self.attachments.iter().position(|a| {
                            a.card.id == frame.source.card.id
                                && a.card.controller == frame.actor
                                && Some(&a.host_id) == frame.source.attachment_host_instance.as_ref()
                        }) {
                            let mut card = self.attachments.remove(index).card;
                            card.copy_original = Some(std::mem::replace(&mut card.definition, face.clone()));
                            self.enter_placed_character(card, frame.actor, region, false, false);
                        } else {
                            return Ok(());
                        }
                    }
                    crate::effect_plan::PlanOp::DeployCore { region } => return self.offer_core_entry(frame, *region),
                    crate::effect_plan::PlanOp::DeployCoreHere {} => {
                        if let Some(region) = self.original_region(&frame.source) {
                            if let Some(core) = self.take_parked_core(frame.actor) {
                                self.place_character(core, frame.actor, region, false, false);
                            }
                        }
                    }
                    crate::effect_plan::PlanOp::CoreToHand {} => {
                        if self.parked_core(frame.actor).is_some() {
                            return self.core_option(frame, "coreToHand", "可以将核心从核心区置于手中", FrameChoice::CoreToHand);
                        }
                    }
                    crate::effect_plan::PlanOp::ShieldCore {} => self.shield_core(frame.actor),
                    crate::effect_plan::PlanOp::ReplaceCore {} => return self.offer_core_replacement(frame),
                    crate::effect_plan::PlanOp::PayHonorDraw { honor } => {
                        if self.players[frame.actor].honor >= *honor {
                            return self.core_option(frame, "payHonor", "支付名誉并抓一张牌", FrameChoice::PayHonorDraw { honor: *honor });
                        }
                    }
                    crate::effect_plan::PlanOp::ExhaustForTokens { subtype, target, token } => return self.exhaust_for_tokens(frame, subtype, *target, *token),
                    crate::effect_plan::PlanOp::ChooseMarker { target, markers } => {
                        self.choice(frame.actor, "marker", "选择要放置的标志".into(), crate::batch4_markers::options(markers),
                            1, 1, None, ChoiceResolution::Frame { frame: Box::new(frame), choice: FrameChoice::ChooseMarker { target: *target } });
                        return Ok(());
                    }
                    crate::effect_plan::PlanOp::GainHonor { amount, society } => {
                        if society.as_ref().is_none_or(|s| self.players[frame.actor].society_zone.card.as_ref().is_some_and(|c| &c.definition == s)) {
                            self.players[frame.actor].honor += amount;
                        }
                    }
                    crate::effect_plan::PlanOp::ReduceThreat {} => {
                        if let Some(threat) = &mut self.campaign_threat { *threat = threat.saturating_sub(1); }
                    }
                    crate::effect_plan::PlanOp::NextInvestigationWin {} => {
                        let ability = rules::definition(&frame.source.card.definition).abilities.iter()
                            .find(|a| a.event == Some(Event::InvestigationWin)).unwrap().clone();
                        self.players[frame.actor].investigation_rewards.push(Declaration { actor: frame.actor, source: frame.source.clone(), ability });
                    }
                    crate::effect_plan::PlanOp::GuessKind {} => {
                        if self.players[frame.actor].deck.is_empty() { continue; }
                        self.choose_printed_kind(frame);
                        return Ok(());
                    }
                    crate::effect_plan::PlanOp::SplitRevealedTop { target } => return self.offer_revealed_top_split(frame, *target),
                    crate::effect_plan::PlanOp::TopToAsset {} => self.put_top_in_assets(frame.actor),
                    crate::effect_plan::PlanOp::FacilityUpkeep {} => return self.facility_upkeep(frame),
                    crate::effect_plan::PlanOp::ChooseRivalSubtypes {} => {
                        if self.in_play(&frame.source.card.id).is_some() {
                            let actor = frame.actor;
                            let enemy = self.living(1 - self.team(actor)).first().copied();
                            self.choose_rival_subtype(frame, actor, enemy);
                            return Ok(());
                        }
                    }
                    crate::effect_plan::PlanOp::GuessCost {} => {
                        self.choice(frame.actor, "guessCost", "猜一个非负印刷费用".into(), vec![], 0, 0, None,
                            ChoiceResolution::Frame { frame: Box::new(frame), choice: FrameChoice::GuessCost });
                        return Ok(());
                    }
                    crate::effect_plan::PlanOp::WaiveBattleDamage {} => {
                        self.effects.retain(|e| !matches!(e, Effect::BattleDamage { id, .. } if Some(id) == frame.source.observed_instance.as_ref()));
                    }
                    crate::effect_plan::PlanOp::ShooterDamage { target } => {
                        let (r, shooter) = self.board(frame.source.observed_instance.as_ref().unwrap()).unwrap();
                        let amount = self.colored_combat(shooter, r, true);
                        self.start_damage([(frame.targets[*target].id.clone(), amount)].into(), false, false, Some(shooter.id.clone()), None)?;
                    }
                    crate::effect_plan::PlanOp::RegionBattle { target } => {
                        self.start_extra_battle(frame.source, frame.targets[*target].public.region.unwrap());
                        return Ok(());
                    }
                    crate::effect_plan::PlanOp::RemoveSecrecy { target, maximum } => {
                        let seat = self.society_host_seat(&frame.targets[*target].id).unwrap();
                        let count = self.players[seat].society_zone.secrecy.min(*maximum);
                        if count > 0 {
                            let options = (1..=count).map(|n| ChoiceOption { id: n.to_string(), label: format!("移除{n}枚隐秘标志"), card: None }).collect();
                            self.choice(frame.actor, "secrecy", "可移除目标秘社上的隐秘标志".into(), options, 0, 1, None,
                                ChoiceResolution::Frame { frame: Box::new(frame), choice: FrameChoice::RemoveSecrecy { seat } });
                            return Ok(());
                        }
                    }
                    crate::effect_plan::PlanOp::AdjustExposure { target } => {
                        if let Some(seat) = self.society_host_seat(&frame.targets[*target].id) {
                            let mut options = vec![ChoiceOption { id: "add".into(), label: "放置暴露".into(), card: None }];
                            if self.players[seat].society_zone.exposure > 0 {
                                options.push(ChoiceOption { id: "remove".into(), label: "移除暴露".into(), card: None });
                            }
                            self.choice(frame.actor, "exposure", "可以调整目标秘社的一个暴露标志".into(), options, 0, 1, None,
                                ChoiceResolution::Frame { frame: Box::new(frame), choice: FrameChoice::AdjustExposure { seat } });
                            return Ok(());
                        }
                    }
                    crate::effect_plan::PlanOp::GainResource {} => self.gain_step_resource(&frame, true),
                    crate::effect_plan::PlanOp::AddSecrecy { .. } => self.add_society_markers(step.context, 0, 1),
                    crate::effect_plan::PlanOp::CopySpell {} => {
                        self.copy_spell_targets(frame, 0, false);
                        return Ok(());
                    }
                    crate::effect_plan::PlanOp::NextShownBonus { amount } => {
                        self.players[frame.actor].next_shown_bonus += amount.unwrap_or(frame.source.card.advancement_markers);
                    }
                    crate::effect_plan::PlanOp::ChooseDomain {} => {
                        if self.in_play(&frame.source.card.id).is_some() {
                            let options = ["心灵", "星辰", "鲜血", "死亡", "神圣"].into_iter().map(|name|
                                ChoiceOption { id: name.into(), label: name.into(), card: None }).collect();
                            self.choice(frame.actor, "domain", "选择一种魔法领域".into(), options, 1, 1, None,
                                ChoiceResolution::Frame { frame: Box::new(frame), choice: FrameChoice::Domain });
                            return Ok(());
                        }
                    }
                    crate::effect_plan::PlanOp::PayToReady { assets } => {
                        let attempt = frame.source.observed_instance.as_ref().unwrap();
                        if let Some((actor, id)) = self.effects.iter().find_map(|e| match e {
                            Effect::FinishReady { attempt: a, actor, target, allowed: true } if a == attempt => Some((*actor, target.as_str())), _ => None,
                        }).filter(|(_, id)| self.board(id).is_some_and(|(_, c)| c.exhausted)) {
                            if self.resources(actor) >= *assets {
                                let choice = FrameChoice::ReadyPayment { attempt: attempt.clone(), assets: *assets };
                                self.choice(actor, "readyPayment", format!("支付{assets}以重置{}", card(&self.board(id).unwrap().1.definition).name),
                                    vec![ChoiceOption { id: "pay".into(), label: format!("支付{assets}"), card: None }], 0, 1, None,
                                    ChoiceResolution::Frame { frame: Box::new(frame), choice });
                                return Ok(());
                            }
                            self.cancel_ready(attempt);
                        }
                    }
                    crate::effect_plan::PlanOp::Form(form) => {
                        if let Some(c) = self.board_mut(&frame.source.card.id) { c.form = Some(form.clone()); }
                    }
                    crate::effect_plan::PlanOp::CollectOnSociety {} => {
                        let book = &frame.source.card.id;
                        self.awaiting_collection.remove(book);
                        if !self.attachments.iter().any(|a| a.card.id == *book && Some(&a.host_id) == frame.source.attachment_host_instance.as_ref())
                            || self.players[frame.actor].eliminated { return Ok(()); }
                        self.reattach_source(book, &format!("society:p{}", frame.actor));
                    }
                    crate::effect_plan::PlanOp::KeywordUntilEnd { slot, keyword } => {
                        let target = frame.targets[*slot].id.clone();
                        let (kind, label, choice) = match keyword {
                            crate::effect_plan::TurnKeyword::Spirit => ("spirit", "灵体", FrameChoice::SpiritUntilEnd { target }),
                            crate::effect_plan::TurnKeyword::Renown => ("renown", "声望", FrameChoice::RenownUntilEnd { target }),
                        };
                        self.choice(frame.actor, kind, format!("{label}直到回合结束"), vec![
                            ChoiceOption { id: "gain".into(), label: format!("获得{label}"), card: None },
                            ChoiceOption { id: "lose".into(), label: format!("失去{label}"), card: None }], 1, 1, None,
                            ChoiceResolution::Frame { frame: Box::new(frame), choice });
                        return Ok(());
                    }
                    crate::effect_plan::PlanOp::RevealLockPayment {} => {
                        let item = frame.source.observed_instance.as_ref().unwrap().clone();
                        if let Some(i) = self.stack.iter().position(|s| s.id == item) {
                            let reveal = &self.stack[i];
                            let count = reveal.frame.as_ref().unwrap().source.card.lock_markers;
                            let seat = reveal.controller;
                            if count > self.resources(seat) { self.bury_stack_card(i); }
                            else if count > 0 {
                                self.choice(seat, "revealLocks", format!("支付{count}使暗藏者现身"), vec![
                                    ChoiceOption { id: "pay".into(), label: format!("支付{count}"), card: None }], 0, 1, None,
                                    ChoiceResolution::Frame { frame: Box::new(frame), choice: FrameChoice::RevealLocks { item, count } });
                                return Ok(());
                            }
                        }
                    }
                    crate::effect_plan::PlanOp::EachPlayer { choices, player, observed_player, choose_one } => {
                        let seat = if *observed_player { frame.source.observed_instance.as_ref().unwrap()[1..].parse().unwrap() }
                            else { player.map_or(step.context, |i| self.frame_player(&frame, step.context, PlayerRef::Target(i))) };
                        if self.seat_modes(&frame, seat, choices, *choose_one) { return Ok(()); }
                    }
                    crate::effect_plan::PlanOp::ShuffleSeals { owners } => {
                        self.shuffle_host_seals(frame.source.observed_instance.as_deref().unwrap_or(&frame.source.card.id), frame.actor, *owners);
                    }
                    crate::effect_plan::PlanOp::WinRegion {} => {
                        if let Some((region, _)) = self.board(&frame.source.card.id) {
                            self.effects.push_back(Effect::Award { seat: frame.actor, region, region_instance: self.regions[region].card.id.clone() });
                        }
                    }
                    crate::effect_plan::PlanOp::Inspect { from } => return self.inspect_plan_target(frame, *from),
                    crate::effect_plan::PlanOp::Shuffle { .. } => self.shuffle_player(frame.targets[0].id[1..].parse().unwrap()),
                    crate::effect_plan::PlanOp::RedrawHand {} => {
                        let seat = frame.actor;
                        let ids: Vec<_> = self.players[seat].hand.iter().map(|c| c.id.clone()).collect();
                        self.effects.push_front(Effect::Frame { frame: Box::new(frame.clone()) });
                        self.discard_effect_cards(seat, &ids, &frame, true)?;
                        return Ok(());
                    }
                    crate::effect_plan::PlanOp::SkipNextExtraDraw {} => self.skip_extra_draws += 1,
                    crate::effect_plan::PlanOp::SealRevealedTop {} => return self.choose_revealed_top_seal(frame),
                    crate::effect_plan::PlanOp::ExhaustAndBarHidden {} => {
                        self.hidden_reveal_barred = true;
                        let ids: Vec<_> = self.regions.iter().flat_map(|r| &r.cards)
                            .filter(|c| c.face_down).map(|c| c.id.clone()).collect();
                        for id in ids { self.orient_card(frame.actor, &id, true); }
                    }
                    crate::effect_plan::PlanOp::MoveToSourceRegion { target } => {
                        if let Some(region) = self.original_region(&frame.source) {
                            self.move_on_board_instance(&frame.targets[*target].id, region);
                        }
                    }
                    crate::effect_plan::PlanOp::DiscardRedraw {} => {
                        frame.steps.insert(frame.cursor, Step { context: step.context, op: Op::Discard {
                            player: PlayerRef::Context, count: None, optional: true, redraw: true } });
                    }
                    crate::effect_plan::PlanOp::DiscountNext { society, equipment_host_subtitle, amount } => {
                        let filter = match society {
                            Some(s) => CardFilter::PrintedSociety(s.clone()),
                            None => CardFilter::EquipmentForHostSubtitle(equipment_host_subtitle.clone().unwrap()),
                        };
                        self.modifiers.push(CostModifier { actor: frame.actor, filter, amount: *amount, expires_turn: self.turn, uses: 1, paid_reveal: society.is_some() });
                    }
                    crate::effect_plan::PlanOp::Draw { condition: Some(condition), .. }
                        if !self.plan_condition(condition, frame.actor, &frame.source, frame.chosen_region) => {}
                    crate::effect_plan::PlanOp::Draw { count, until_hand, source_blades, .. } => {
                        let n = if let Some(limit) = until_hand { limit.saturating_sub(self.players[frame.actor].hand.len()) } else if *source_blades { frame.source.combat_icons_at_death.unwrap() as usize } else { count.unwrap_or(1) };
                        if self.draw_with_frame(frame.actor, n, false, &frame) { return Ok(()); }
                    }
                    crate::effect_plan::PlanOp::ReplaceDraw {} => {
                        let attempt = frame.source.observed_instance.clone().unwrap();
                        if self.effects.iter().any(|e| matches!(e, Effect::FinishDraw { attempt: id, count, .. } if *id == attempt && *count > 0)) {
                            let options: Vec<_> = self.sealed_cards.iter().filter(|s| s.host_id == frame.source.card.id)
                                .map(|s| { let view = self.sealed_card_view(&s.card, frame.actor);
                                    ChoiceOption { id: s.card.id.clone(), label: view.name.clone(), card: Some(view) } }).collect();
                            if !options.is_empty() {
                                self.choice(frame.actor, "drawSeal", "选择取入手牌以替代本次抓牌的封印牌".into(), options, 1, 1, None,
                                    ChoiceResolution::Frame { frame: Box::new(frame), choice: FrameChoice::DrawSeal { attempt } });
                                return Ok(());
                            }
                        }
                    }
                    crate::effect_plan::PlanOp::RepeatHostMarker {} => {
                        let id = frame.source.attachment_host_instance.as_ref().unwrap();
                        self.place_markers(id, frame.source.observed_marker.unwrap(), 1, false);
                    }
                    crate::effect_plan::PlanOp::ProhibitDraw {} => self.players[frame.actor].cannot_draw = true,
                    crate::effect_plan::PlanOp::Seal { from, host, filter, required_for_next, condition, control_until_turn_end_if_subtype, wound_host_if_subtype, each_player, all, optional } => {
                        if condition.as_ref().is_none_or(|c| self.plan_condition(c, frame.actor, &frame.source, None)) {
                            let seat = if *each_player { step.context } else { frame.actor };
                            return self.plan_seal(frame, seat, *from, *host, *all, *optional, *required_for_next, filter.as_ref(), control_until_turn_end_if_subtype.clone(), wound_host_if_subtype.as_deref());
                        }
                    }
                    crate::effect_plan::PlanOp::ChooseHostReadiness { draw_on_exhaust, condition } => {
                        if condition.as_ref().is_some_and(|c| !self.plan_condition(c, frame.actor, &frame.source, None)) { continue; }
                        if *draw_on_exhaust {
                            let host = frame.targets[0].id.clone();
                            if self.board(&host).is_some_and(|(_, c)| !c.exhausted) {
                                self.choice(frame.actor, "hostReadiness", "可横置原宿主，然后抓一张".into(),
                                    vec![ChoiceOption { id: "exhaust".into(), label: "横置".into(), card: None }], 0, 1, None,
                                    ChoiceResolution::Frame { frame: Box::new(frame), choice: FrameChoice::ExhaustDraw { host } });
                                return Ok(());
                            }
                        } else { return self.offer_host_readiness(frame); }
                    }
                    crate::effect_plan::PlanOp::ExchangeDyingSeal { assets } => return self.exchange_dying_seal(frame, *assets),
                    crate::effect_plan::PlanOp::FreePlayByRevival {} => return self.offer_free_play(frame, true),
                    crate::effect_plan::PlanOp::Apply { optional_exhaust_source: true, .. } => {
                        if self.board(&frame.source.card.id).is_some_and(|(_, c)| !c.face_down && !c.exhausted) {
                            self.choice(frame.actor, "exhaustSource", "可以横置来源以消灭目标".into(),
                                vec![ChoiceOption { id: "exhaust".into(), label: "横置".into(), card: None }], 0, 1, None,
                                ChoiceResolution::Frame { frame: Box::new(frame), choice: FrameChoice::ExhaustSource { reference } });
                            return Ok(());
                        }
                    }
                    crate::effect_plan::PlanOp::Apply { draw_instead_if: Some(condition), optional_assets: Some(assets), .. } => {
                        if self.plan_condition(condition, frame.actor, &frame.source, None) {
                            if self.draw_with_frame(frame.actor, 1, false, &frame) { return Ok(()); }
                        } else if !frame.targets.is_empty() {
                            return self.offer_plan_payment(frame, reference, *assets);
                        }
                    }
                    crate::effect_plan::PlanOp::Apply { optional_assets: Some(assets), .. } =>
                        return self.offer_plan_payment(frame, reference, *assets),
                    crate::effect_plan::PlanOp::MysticContest { optional: true, .. } => {
                        if !self.players[frame.actor].eliminated {
                            self.choice(frame.actor, "optionalContest", "可发起一次隐秘对抗".into(), vec![ChoiceOption {
                                id: "contest".into(), label: "发起隐秘对抗".into(), card: None }], 0, 1, None,
                                ChoiceResolution::Frame { frame: Box::new(frame), choice: FrameChoice::OptionalContest });
                            return Ok(());
                        }
                    }
                    crate::effect_plan::PlanOp::MysticContest { paid_time_bonus, divination_bonus, .. } => {
                        let bonus = if *divination_bonus {
                            let count = self.players[frame.actor].society_zone.divination;
                            if count == 0 { continue; }
                            count
                        } else if *paid_time_bonus { frame.already_paid.iter().find_map(|p|
                            if let PaidCost::RemovedTimeCount(n) = p { Some(*n) } else { None }).unwrap() } else { 0 };
                        return self.mystic_contest_start(frame, bonus);
                    }
                    crate::effect_plan::PlanOp::PlaceCharacter { from, region, subtype, optional, condition, filter } => {
                        if condition.as_ref().is_none_or(|c| self.plan_condition(c, frame.actor, &frame.source, None)) {
                            return self.place_plan_character(frame, *from, *region, subtype.as_deref(), *optional, filter.as_ref());
                        }
                    }
                    crate::effect_plan::PlanOp::ReturnOnDeath { target } => {
                        let turn = self.turn;
                        self.board_mut(&frame.targets[*target].id).unwrap().return_exhausted_turn = Some(turn);
                    }
                    crate::effect_plan::PlanOp::ReturnRegionDeaths { target } => {
                        let region = frame.targets[*target].region_instance.clone().unwrap();
                        self.return_regions.push((frame.actor, region));
                    }
                    crate::effect_plan::PlanOp::DestroyLowest {} => return self.destroy_lowest(frame),
                    crate::effect_plan::PlanOp::PlayOneSealed {} => return self.offer_free_play(frame, false),
                    crate::effect_plan::PlanOp::Discard { player, count, .. } => frame.steps.insert(frame.cursor, Step { context: step.context,
                        op: Op::Discard { player: player.map_or(PlayerRef::Actor, PlayerRef::Target), count: Some(*count), redraw: false, optional: false } }),
                    crate::effect_plan::PlanOp::Repress { player: Some(player), .. } => frame.steps.insert(frame.cursor, Step { context: step.context,
                        op: Op::RepressOpponentOne { slot: *player } }),
                    crate::effect_plan::PlanOp::Repress { player: None, count, local_characters } => {
                        let count = local_characters.as_ref().map_or(count.unwrap_or(1), |filter| {
                            self.original_region(&frame.source).map_or(0, |r| self.region_characters(r)
                                .filter(|c| !c.face_down && filter.matches(self, &frame.source.card, c, false)).count())
                        });
                        if count == 0 { continue; }
                        let options = self.players.iter().filter(|p| !p.eliminated).map(|p| ChoiceOption {
                            id: player_id(p.seat), label: p.name.clone(), card: None
                        }).collect();
                        self.choice(frame.actor, "repressPlayer", "选择遏制的玩家".into(), options, 1, 1, None,
                            ChoiceResolution::Frame { frame: Box::new(frame), choice: FrameChoice::RepressPlayer { count } });
                        return Ok(());
                    }
                    crate::effect_plan::PlanOp::Forecast { count, condition, divination_draw, add_investigation, .. } => {
                        if condition.as_ref().is_some_and(|c| !self.plan_condition(c, frame.actor, &frame.source, None)) { continue; }
                        let mut n = count.unwrap_or(self.players[step.context].society_zone.divination as usize);
                        if *add_investigation {
                            n += (0..self.regions.len()).flat_map(|r| self.region_characters(r)
                                .filter(move |c| !c.face_down && c.controller == step.context)
                                .map(move |c| (r,c))).map(|(r,c)| self.investigation_icons(c,r) as usize).sum::<usize>();
                        }
                        if *divination_draw {
                            frame.steps.insert(frame.cursor, Step { context: step.context, op: Op::Draw { player: PlayerRef::Context, count: n, end: DeckEnd::Top } });
                        }
                        return self.forecast_frame(frame, step.context, n);
                    }
                    crate::effect_plan::PlanOp::Apply { effects, revival_if_exhausted, continue_if_destroyed, .. } => {
                        let site = continue_if_destroyed.as_ref().and_then(|filter| {
                            let (r, c) = self.board(&frame.targets[0].id)?;
                            filter.matches(self, &frame.source.card, c, false).then(|| (r, self.regions[r].card.id.clone()))
                        });
                        let offer = revival_if_exhausted.as_ref().is_some_and(|filter| {
                            let (_, target) = self.in_play(&frame.targets[0].id).unwrap();
                            !target.exhausted && filter.matches(self, &frame.source.card, target, false)
                        });
                        self.plan_effects(&frame, effects)?;
                        if continue_if_destroyed.is_some() {
                            if let Some((r, instance)) = site.filter(|_| self.in_play(&frame.targets[0].id).is_none()) {
                                frame.source.region = Some(r);
                                frame.source.source_region_instance = Some(instance);
                            } else { frame.steps.truncate(frame.cursor); }
                        }
                        if offer {
                            self.choice(frame.actor, "revival", "可在本人秘社上放置一个复苏标志".into(),
                                vec![ChoiceOption { id: "add".into(), label: "放置复苏标志".into(), card: None }], 0, 1, None,
                                ChoiceResolution::Frame { frame: Box::new(frame), choice: FrameChoice::AddRevival });
                            return Ok(());
                        }
                    }
                    crate::effect_plan::PlanOp::ChooseRegion { choice_meta, adjacent, move_target, with_source, move_and_hide } => return self.world_region_choice(frame, &choice_meta.kind, &choice_meta.title, *adjacent, *move_target, *move_and_hide, *with_source),
                    crate::effect_plan::PlanOp::Search { spec, .. } => return self.start_search(frame, reference, spec),
                },
                Op::Next20Wraith(program) => match program {
                    crate::next20_black_wraiths::WraithProgram::TigerSearch { .. } => { self.cq25_search_start(frame); return Ok(()); },
                    crate::next20_black_wraiths::WraithProgram::GhostMove { .. } => self.xg25_move(&frame),
                    crate::next20_black_wraiths::WraithProgram::GhostSeal => self.resolve_xg25_death(&frame),
                },
                Op::Next20Blue(program) => match program {
                    crate::next20_blue_vampires::BlueProgram::RandomDiscard => self.bq033_random_discard(&frame)?,
                    crate::next20_blue_vampires::BlueProgram::EntryFeed => { let recipient = frame.source.card.id.clone(); return self.bq034_feed_start(frame, recipient); },
                    crate::next20_blue_vampires::BlueProgram::Counter { .. } => { self.bq034_counter_start(frame); return Ok(()); },
                    crate::next20_blue_vampires::BlueProgram::ShownFeed { .. } => {}
                },
                Op::XQ19FromHand { .. } => self.xq19_place_hand(&frame),
                Op::BQ056Lock{..}=>self.bq056_lock(&frame)?,
                Op::BQ058Evacuate { win } => { self.bq058_evacuate(frame, win.as_deref().unwrap()); return Ok(()); },
                Op::BQ056Repress=>{ self.bq056_repress(frame); return Ok(()); },
                Op::MSBQ02TaskWin{..}=>self.msbq02_task_win(&frame),
                Op::MSBQ02Loss{..}=>self.msbq02_loss(&frame),
                Op::BQ051Sweep=>self.bq051_sweep(&frame),
                Op::BQ045Shield|Op::BQ045Honor=>self.bq045_step(&frame)?,
                Op::InvokeCore => return self.invoke_core(frame),
                Op::BQ048ReadyCore=>self.bq048_ready(&frame),
                Op::MSJZ04Release{..}=>{ self.msjz04_release(frame); return Ok(()); },
                Op::BQ049Sacrifice=>{ self.bq049_sacrifice(frame); return Ok(()); },
                Op::BQ049Grant=>self.bq049_grant(&frame)?,
                Op::BQ049Generate=>self.bq049_generate(&frame),
                Op::BQ061Recover=>{ self.bq061_start(frame); return Ok(()); },
                Op::BQ063Sweep{hide}=>self.bq063_sweep(&frame,hide),
                Op::MSJC16Prepare { .. } | Op::BQ052Prepare { .. } => self.jc035_resolve(&frame)?,
                Op::BQ062Investigation=>{ self.bq062_start(frame); return Ok(()); },
                Op::BQ062Lock=>self.bq062_lock(&frame)?,
                Op::BQ060Shield | Op::BQ060Generate => self.bq060_step(&frame)?,
                Op::BQ067Barrier => self.bq067_grant(&frame),
                Op::CQ27Prepare { .. } => {
                    self.mark_preparation_resolved(&frame);
                    if self.cq27_prepare(&frame) { return Ok(()); }
                }
                Op::CQ27GraveReturn=>self.cq27_return(&frame)?,
                Op::BQ088(crate::bq088::Program::Start{..})=>return self.bq088_start(frame),
                Op::BQ088(crate::bq088::Program::Mill|crate::bq088::Program::Generate)=>self.bq088_step(&frame)?,
                Op::BQ088(crate::bq088::Program::Seal|crate::bq088::Program::Repeat)=>return self.bq088_wait(frame),
                Op::XG19Resolve{mode,..} => self.xg19_step(&frame, mode),
                Op::TK008Destroy => self.cq11_step(&frame),
                Op::BQ052PlaceCore => self.bq052_place_core(&frame),
                Op::BQ063Repress=>{ self.bq063_repress(frame); return Ok(()); },
                Op::CQ28Mode {mode,slot} => self.cq28_resolve_mode(&frame,mode,slot)?,
                Op::CQ15DestroySearch { .. } => { self.cq15_destroy_search(frame); return Ok(()); },
                Op::BQ039BattleDiscard { .. } => return self.batch20_combat_discard_start(frame),
                Op::CQ24TakeAttachment { observation, .. } => self.cq24_take_attachment(&frame, &observation.unwrap()),
                Op::WM064RevealCriminal => self.wm064_reveal_criminal(&frame)?,
                Op::XG20ChooseNumber => { self.xg20_number_start(frame); return Ok(()); },
                Op::PeteTax { .. } => return self.pete_tax_start(frame),
                Op::PeteFromAsset => self.pete_place_from_asset(&frame),
                Op::CQ19AddCharge => self.cq19_add_charge(&frame)?,
                Op::CQ19Fire => self.cq19_fire(&frame)?,
                Op::CQ18EntryLocks => self.cq18_entry_locks(&frame)?,
                Op::CQ18LeaveDraw { .. } => self.cq18_leave_draw(&frame)?,
                Op::IndustryStepResource => self.gain_step_resource(&frame, false),
                Op::IndustryMill { .. } => {self.mill_cards_with_cause(frame.actor,1,Some(&frame))?;},
                Op::IndustryInvestigation { observation } => self.industry_resolve_bonus(&frame, observation.unwrap().host.unwrap().card.id),
                Op::XG13EntryTime { observation } => self.xg13_add_time(&observation.unwrap().entered.card.id),
                Op::BQ064TakeSamples => self.import20_take_samples(frame.actor)?,
                Op::XG11RevealRaid { grants, tiers } => {
                    let moons = tiers.min(self.players[frame.actor].society_zone.secrecy);
                    let count = (moons as usize).max(usize::from(grants > 0)).min(frame.targets.len());
                    let strikes = (0..count).map(|slot| Step { context: frame.actor,
                        op: Op::DamageTarget { slot, amount: u32::from(moons > 0) + if slot == 0 { grants } else { 0 } } });
                    frame.steps.splice(frame.cursor..frame.cursor, strikes);
                }
                Op::BQ053RemoveLossControl => {
                    let n = &mut self.players[frame.actor].society_zone.loss_control;
                    *n = n.saturating_sub(1);
                },
                Op::WM029TurnAura => self.wm029_resolve(&frame),
                Op::JZ56ChooseUndead => self.jz56_choose_start(frame.clone()),
                Op::WM058Tax { .. } => { self.wm058_demand(frame)?; return Ok(()); },
                Op::WM058RemoveEnemyInfluence => self.wm058_reveal(&frame),
                Op::XG17AdvancePlan { .. } => self.xg17_advance_target(&frame),
                Op::XG18RenownPlay { .. } => self.omega_resolve(),
                Op::XG16EntryTime => self.xg16_entry_time(&frame),
                Op::XG16PrepareTime { .. } => self.jc035_resolve(&frame)?,
                Op::BQ038ContestBonus { .. } => return self.bq038_resolve_bonus(frame),
                Op::BQ027ShownFeed { .. } | Op::BQ031WinFeed { .. } | Op::BQ027FeedTarget | Op::BQ032RevealFeed | Op::BQ038RaidFeed { .. } => return self.vampire_feed_start(frame),
                Op::BQ031AttachmentDiscard { .. } => { self.bq031_discard(frame); return Ok(()); },
                Op::MSCQ02 { observation } => self.mscq02_resolve(&frame, observation.unwrap())?,
                Op::MSJC16Mill|Op::MSJC16Revive => self.msjc16_resolve(&frame)?,
                Op::WM026Prepare{..} => self.jc035_resolve(&frame)?,
                Op::BQ095Entry => self.bq095_entry(&frame),
                Op::BQ095Prepare{..} => self.jc035_resolve(&frame)?,
                Op::WM026Transform => self.wm026_transform(&frame),
                Op::WM031Wound { .. } => return self.wm031_continue(frame,crate::wm031::Victims{seat:0,selected:vec![]}),
                Op::MSWM01 { grant } => self.mswm01_resolve(&frame,grant)?,
                Op::MSBQ03 { search } => { self.msbq03_resolve(frame,search); return Ok(()); },
                Op::MSWM02Clear { exposure } => self.mswm02_clear(&frame,exposure),
                Op::MysticContest { actor_bonus } => {
                    if frame.source.card.definition==crate::mswm02::ID{return self.mswm02_start(frame);}
                    if frame.source.card.definition=="WM037" {self.wm037_offer_contest(frame); return Ok(());}
                    return self.mystic_contest_start(frame,actor_bonus);
                },
                Op::WM037ShownTime { .. } | Op::WM043ShownLock { .. } => {}
                Op::MysticWin { .. } => {},
                Op::BQ081GraveBottomDestroy => { self.bq081_entry_start(frame); return Ok(()); },
                Op::WM057Win { .. } => {},
                Op::WM057Repress => { self.wm057_repress_start(frame); return Ok(()); },
                Op::WM057Inspect => { self.wm057_inspect_start(frame); return Ok(()); },
                Op::WM025MysticInfluence { .. } => self.wm025_influence(frame.actor),
                Op::WM024RevealRaid { observation } => self.wm024_raid_resolve(&frame, &observation.unwrap())?,
                Op::MysticDestroyedInfluence => self.pack_a_destroyed_influence(&frame),
                Op::XQ21CopyMarker => return self.xq21_marker_start(frame),
                Op::XQ20MoveMarkers => self.xq20_resolve(&frame)?,
                Op::LC16PrepareSearch { .. } => self.jc035_resolve(&frame)?,
                Op::PayToContinue { assets, loss_control_discount } => {
                    let minimum = if loss_control_discount {
                        assets.saturating_sub(self.players[frame.actor].society_zone.loss_control)
                    } else { assets };
                    let options = (minimum..=assets.min(self.resources(frame.actor)))
                        .map(|n| ChoiceOption { id: n.to_string(), label: format!("支付{n}"), card: None })
                        .collect::<Vec<_>>();
                    if !options.is_empty() {
                        self.choice(frame.actor, "payment", "可以支付费用以继续结算".into(), options, 0, 1, None,
                            ChoiceResolution::Frame { frame: Box::new(frame), choice: FrameChoice::PayToContinue });
                    }
                    return Ok(());
                }
                Op::BQ044Sacrifice => { self.bq044_sacrifice(frame); return Ok(()); },
                Op::BQ086Death { .. } => { self.bq086_sacrifice(frame); return Ok(()); },
                Op::BQ086Seal => self.bq086_seal(&frame)?,
                Op::MSBQ01Seal{..}=>self.resolve_msbq01_seal(&frame),
                Op::JC053Draw=>{ self.jc053_draw_start(frame); return Ok(()); },
                Op::JC028Blood => self.jc028_blood(&frame)?,
                Op::JC097Raid { observation } => self.jc097_raid(&frame, observation.unwrap())?,
                Op::JZ53Generate { .. } => self.jz53_generate(&frame),
                Op::CQ09EndReturn { .. } => self.cq09_return(&frame)?,
                Op::CQ10Entry { .. } => return self.cq10_run(frame, false),
                Op::CQ10Repeat => return self.cq10_repeat(frame),
                Op::CQ10Prepare { .. } => self.jc035_resolve(&frame)?,
                Op::BQ084AnchorEntry => return self.bq084_start(frame),
                Op::XQ35GraveReturn => self.xq35_return(&frame)?,
                Op::JZ51GraveEntry => { self.jz51_grave_entry(frame); return Ok(()); },
                Op::JZ36TimeAndDestroyTargetRegion => self.jz36_resolve(&frame)?,
                Op::JZ40TimeAndDestroyHost => self.jz40_resolve(&frame),
                Op::PlanPlayed { .. } => {},
                Op::PlanAdvance => self.plan_advance(&frame),
                Op::PlanComplete => self.plan_complete(&frame)?,
                Op::XG21RenownSearch => return self.phantom_search_start(frame),
                Op::JZ23RevealReward { observation } => self.jz23_reward(observation.as_ref().unwrap()),
                Op::BQ059EntryShield => { if let Some(c) = self.board_mut(&frame.source.card.id).filter(|c| !c.face_down) { let placement_before = c.shield; let placement_id = c.id.clone(); c.shield = c.shield.saturating_add(2); self.record_board_marker_write(&placement_id, crate::batch4_markers::MarkerKind::Shield, placement_before); } },
                Op::BlackDeckToGraveyard { .. } => self.black_deck_recovery(&frame)?,
                Op::BlackDeathRecovery { observation } => self.black_death_recovery(&frame, observation.as_ref().unwrap())?,
                Op::XQ39GraveCharacterToDeckTop => self.xq39_grave_to_top(&frame)?,
                Op::JC051Badge => { self.jc051_search(frame); return Ok(()); },
                Op::JC055Discount => self.jc055_discount(&frame)?,
                Op::JZ32Hourglass => { self.jz32_search(frame); return Ok(()); },
                Op::JZ34SacrificeDestroy => { self.jz34_enter(frame); return Ok(()); },
                Op::JZ34DeathInfluence { .. } => { if let Some(r) = frame.targets.first().filter(|t| self.valid_bound_target(frame.actor, &frame.source, t)).and_then(|t| t.id.strip_prefix("region:")).and_then(|s| s.parse::<usize>().ok()) { self.place_influence(frame.actor,r,1); } },
                Op::JZ41DamageWound { .. } => self.jz41_wound(&frame),
                Op::WM039Analysis => self.wm039_analysis(&frame),
                Op::WM040Heal => self.wm040_heal(&frame),
                Op::WM040Repress => return self.wm040_repress_start(frame),
                Op::WM042Exposure { add } => self.wm042_exposure(add),
                Op::JC065SacrificeHidden => return self.jc065_sacrifice_start(frame),
                Op::JC065RepressOne => return self.batch20_repress_start(frame),
                Op::JZ29ReturnOnVampireReveal { .. } => {
                    if let Some((_, c)) = self.leave_in_play(&frame.source.card.id) {
                        let c = self.reset_zone_card(c); self.players[c.owner].hand.push(c);
                    }
                }
                Op::JC034CombatDiscard { .. } => return self.batch20_combat_discard_start(frame),
                Op::JC040RepressDiscard { .. } => return self.batch20_repress_start(frame),
                Op::JC038GrantedRaid { grants } => self.jc038_raid_resolve(&frame, &grants)?,
                Op::CQ16LockLocalCharacter => {
                    if let Some(c) = frame.targets.first().and_then(|t| self.board_mut(&t.id)) { let placement_before = c.lock_markers; let placement_id = c.id.clone(); c.lock_markers = c.lock_markers.saturating_add(1); self.record_lock_write(frame.actor, &placement_id, placement_before); }
                }
                Op::BQ080HideForAttachment { .. } => { self.hide_in_place(&frame.source.card.id); }
                Op::JZ57MillAndOptionalDraw => return self.jz57_resolve(frame),
                Op::BQ054LockTarget => {
                    if let Some(c) = frame.targets.first().and_then(|t| self.board_mut(&t.id)) {
                        let placement_before = c.lock_markers; let placement_id = c.id.clone(); c.lock_markers = c.lock_markers.saturating_add(1); self.record_lock_write(frame.actor, &placement_id, placement_before);
                    }
                }
                Op::JZ26Trap { .. } => self.jz26_resolve(&frame)?,
                Op::BQ026Attach { .. } => self.attach_character(&frame, &frame.targets[0].id),
                Op::BQ029SelfFeed { observation } => {
                    if observation.unwrap().extra.is_some() || self.players[frame.actor].society_zone.secrecy > 0 {
                        self.self_feed_start(frame);
                    }
                    return Ok(());
                }
                Op::BQ037FeedPair { observation } => { self.bq037_feed_start(frame, observation.unwrap().entered); return Ok(()); }
                Op::BQ037RevealVampire => { self.bq037_reveal_start(frame); return Ok(()); },
                Op::XQ26Name => { self.xq26_name_start(frame); return Ok(()); },
                Op::XQ26Wanted { observation } => self.xq26_wanted_resolve(&frame,observation.as_ref().unwrap()),
                Op::XG14DisasterInfluence { .. } => self.xg14_influence(&frame),
                Op::XG15DestroyOriginalRegion => self.xg15_destroy_region(&frame),
                Op::JZ38RepeatDeath { observation } => self.statue_repeat_death(&frame, &observation.unwrap())?,
                Op::BQ041BloodDemand { .. } => { self.bq041_demand(frame); return Ok(()); },
                Op::WM060RevealInfluence => self.wm060_reveal_influence(&frame),
                Op::WM060CriminalObservation { .. } => {},
                Op::CQ13Entry{influence} => self.cq13_step(&frame,influence),
                Op::CQ14Summon{counts,..} => self.cq14_step(&frame, &counts),
                Op::CQ12Omen{witness} => self.cq12_step(&frame, witness.unwrap()),
                Op::MSJZ03Time | Op::MSJZ03Generate => self.msjz03_step(&frame)?,
                Op::JZ42Convert => self.jz42_convert(&frame),
                Op::BQ047Entry => { self.bq047_resolve(frame); return Ok(()); },
                Op::MSWM03Resolve => return self.mswm03_resolve(frame),
                Op::WM063Resolve => return self.wm063_resolve(frame),
                Op::WM060RepressTwo => { self.wm060_repress_start(frame); return Ok(()); },
                Op::XG12Reattach => {
                    if let Some(a) = self.attachments.iter().find(|a| a.card.id == frame.source.card.id) {
                        let options = self.in_play_cards().into_iter()
                            .filter(|(_, c)| c.id != a.host_id && self.attachment_fits(&a.card, &c.id))
                            .map(|(r, c)| self.option(c, frame.actor, r, None)).collect::<Vec<_>>();
                        if !options.is_empty() {
                            self.choice(frame.actor, "transferHost", "选择另一个吸血鬼宿主".into(), options, 1, 1, None,
                                ChoiceResolution::Frame { frame: Box::new(frame), choice: FrameChoice::XG12Host });
                            return Ok(());
                        }
                    }
                }
                Op::XG12GrantedMobility { .. } | Op::BQ049Move { .. } | Op::BQ058Move { .. } => {
                    if let Some(region) = self.frame_region(&frame, RegionRef::Target(0)) {
                        self.move_on_board_instance(&frame.source.card.id, region);
                    }
                },
                Op::JZ39EnemySacrifice => return self.jz39_enemy_sacrifice(frame),
                Op::CQ07EnterMoon => {
                    if self.players[frame.actor].society_zone.secrecy == 0 { self.add_society_markers(frame.actor,0,1); }
                },
                Op::CQ07SpellTargeted { .. } => self.draw(frame.actor,1)?,
                Op::WM041PublicPlay { .. } => { self.add_society_markers(frame.actor,1,0); self.draw(frame.actor,1)?; },
                Op::BQ079CorpseIcons { .. } => self.bq079_reward(&frame.source),
                Op::WM035HostDeathDraw { .. } => self.draw(frame.actor, 1)?,
                Op::XQ22Orientation => { self.xq22_orientation_start(frame); return Ok(()); },
                Op::WM027Search { .. } => { self.wm027_start(frame); return Ok(()); },
                Op::WM044Inspect { .. } => { self.wm044_inspect_start(frame)?; return Ok(()); },
                Op::WM044SentinelLock => self.wm044_lock(&frame),
                Op::JC062Inspect => { if self.jc062_inspect_start(frame.clone())? { return Ok(()); } },
                Op::JZ25SealRandomHand => self.jz25_seal_random_hand(&frame)?,
                Op::XG28GraveReturn => self.xg28_return(&frame)?,
                Op::BQ089GraveEntry => self.bq089_reanimate(&frame)?,
                Op::Batch3Prepare { .. } => self.jc035_resolve(&frame)?,
                Op::XG26AttachmentBarrier => self.xg26_grant_barrier(&frame)?,
                Op::WM033ReturnSpellOrDisaster => { self.wm033_start(frame); return Ok(()); },
                Op::JC043DestroyAttachment | Op::BQ042DestroyAttachment => {
                    if let Some(t) = frame.targets.first() { self.destroy_from_frame(&frame, &t.id); }
                }
                Op::JZ33ScorchDestroyedRegions => self.jz33_scorch()?,
                Op::JZ37DestroyWorld => self.jz37_destroy_world(frame.actor),
                Op::JC095ConvertEnemyInfluenceInOriginalRegion => self.jc095_convert_enemy_influence(&frame),
                Op::JZ35SacrificeReturnControlledHosts => self.jz35_resolve(&frame)?,
                Op::WM038AddOneTimeToOriginalHost => self.wm038_add_time(&frame),
                Op::WM023PutUniqueMageOrVampireFromHand => { self.wm023_start(frame); return Ok(()); },
                Op::WM056MoveOneAdjacentInfluence => return self.wm056_start(frame),
                Op::WM062HideCriminalThenOptionalAdjacentMove => return self.wm062_start(frame),
                ref op @ (Op::JC054ConcealBurst { .. } | Op::JC054EndHide { .. }) => self.jc054_resolve(&frame, op)?,
                Op::ClockAddTime => self.clock_add_time(&frame),
                Op::ClockSweep => self.clock_sweep(&frame)?,
                Op::XQ18AddOneTimeToTarget => self.xq18_add_one_time(&frame),
                Op::XQ18ChooseTimeCarrier => return self.xq18_choose_carrier(frame),
                Op::JZ30AddOneTimeToOriginalSource => self.jz30_add_one_time(&frame),
                Op::JZ30ForecastFrozenTime => {
                    if self.jz30_forecast_frozen_time(&frame)? { return Ok(()); }
                }
                Op::BQ028InspectTargetHandAttachments => return self.bq028_inspect_start(frame),
                Op::JZ46InspectHiddenCriminal => return self.jz46_inspect_start(frame),
                Op::JC057InspectTargetHand => return self.jc057_inspect_start(frame),
                Op::JC066SealLocalTargetOnSource => self.jc066_seal_local_target(&frame),
                Op::WM028Prepare { .. } | Op::JC035PreparedInfluence { .. } | Op::Batch20Prepare { .. } | Op::JC055PrepareTime { .. } | Op::BQ085Prepare { .. } => {
                    self.jc035_resolve(&frame)?;
                    if frame.source.card.definition == "WM028" { return self.mystic_contest_start(frame, 0); }
                },
                Op::WM034AddOneTime => { if let Some(c) = self.board_mut(&frame.source.card.id).filter(|c| !c.face_down) { let placement_before = c.time_markers; let placement_id = c.id.clone(); c.time_markers = c.time_markers.saturating_add(1); self.record_board_marker_write(&placement_id, crate::batch4_markers::MarkerKind::Time, placement_before); } }
                Op::WM034DestroyOtherCharacters => self.wm034_destroy_others(&frame),
                Op::JC041RevealOriginalHidden => self.jc041_reveal_hidden(&frame)?,
                Op::BQ030AttachmentDraw { .. } => self.bq030_draw_one(&frame)?,
                Op::BQ078ReturnNamelessCorpse => return self.bq078_return_start(frame),
                Op::JC087HideTargetThenInfluence => self.jc087_hide_then_influence(&frame)?,
                Op::JZ45LockLocalTarget => self.jz45_lock_local_target(&frame)?,
                Op::XQ24HideCheapCharactersInSourceRegion => self.xq24_hide_cheap_characters(&frame),
                Op::SealOneActorHandCardOnTarget => return self.choose_hand_seal(frame),
                Op::DestroyTargetIfSealed => {
                    let host = &frame.targets[0].id;
                    if self.sealed_cards.iter().any(|s| s.host_id == *host) {
                        self.destroy_from_frame(&frame, host);
                    }
                }
                Op::JZ24LocalSacrificeSnapshot => { self.jz24_start(frame); return Ok(()); },
                Op::GainControl {
                    slot,
                    until_source_leaves,
                    subtype_change,
                } => {
                    let target = frame.targets[slot].id.clone();
                    let lifetime = if until_source_leaves {
                        ControlLifetime::SourceLeaves {
                            source_instance: frame.source.card.id.clone(),
                        }
                    } else {
                        ControlLifetime::TurnEnd { turn: self.turn }
                    };
                    self.add_control(&target, frame.actor, lifetime, subtype_change);
                }
                Op::ModifyTargetUntilTurnEnd {
                    slot,
                    defense_bonus,
                    ordinary_icons,
                    grants_renown,
                } => {
                    let target = &frame.targets[slot];
                    self.turn_attribute_modifiers.push(TurnAttributeModifier {
                        kill_bonus: 0,
                        grants_retreat: false,
                        target_instance: target.id.clone(),
                        defense_bonus: defense_bonus as i32,
                        printed_defense_override: None,
                        ordinary_icons,
                        grants_renown,
                        grants_barrier: false, prevents_damage: false,
                        expires_turn: self.turn, ..Default::default()
                    });
                }
                Op::GrantTargetKillUntilTurnEnd { slot } => {
                    self.grant_execution_traits(
                        frame.targets[slot].id.clone(),
                        1,
                        false,
                    );
                }
                Op::GrantRegionRetreatUntilTurnEnd { slot } => {
                    let target = &frame.targets[slot];
                    let region = target
                        .id
                        .strip_prefix("region:")
                        .unwrap().parse::<usize>().unwrap();
                    let recipients: Vec<_> = self.regions[region]
                        .cards
                        .iter()
                        .filter(|c| {
                            c.controller == frame.actor
                                && self.current_permanent_combat(c, region) > 0
                        })
                        .map(|c| c.id.clone())
                        .collect();
                    for id in recipients {
                        self.grant_execution_traits(id, 0, true);
                    }
                }
                Op::JC044AddOneTimeToOriginalSource => self.jc044_add_time(&frame),
                Op::RepressOpponentOne { slot } => {
                    let seat = self.frame_player(&frame, step.context, PlayerRef::Target(slot));
                    if self.offer_repress_one(&frame, seat) { return Ok(()); }
                }
                Op::MoveActorDeckTopToAsset => {
                    let seat = frame.actor;
                    if !self.players[seat].deck.is_empty() {
                        let c = self.players[seat].deck.remove(0);
                        let c = self.reset_zone_card(c);
                        self.note(format!(
                            "{} 将牌库顶的 {} 正面置入资产区",
                            self.players[seat].name,
                            card(&c.definition).name
                        ));
                        self.players[seat].assets.push(c);
                    }
                }
                Op::WoundTarget { slot, amount } => {
                    let id = frame.targets[slot].id.clone();
                    self.place_wounds(BTreeMap::from([(id, amount)]))?;
                }
                Op::DamageTarget { slot, amount } => {
                    let target = &frame.targets[slot];
                    self.damage(std::collections::BTreeMap::from([(
                        target.id.clone(),
                        amount,
                    )]))?;
                }
                Op::WM043Lock => { if let Some(t) = frame.targets.first() { self.wm043_lock(frame.actor, &t.id); } },
                Op::SentinelLock => {
                    if let Some(c) = frame.targets.first().and_then(|t| self.board_mut(&t.id)) { let placement_before = c.lock_markers; let placement_id = c.id.clone(); c.lock_markers = c.lock_markers.saturating_add(1); self.record_lock_write(frame.actor, &placement_id, placement_before); }
                }
                Op::SentinelMove => {
                    let mover = &frame.targets[0].id;
                    if let Some(to) = self.board(&frame.targets[1].id).map(|(r, _)| r) { self.move_on_board_instance(mover, to); }
                }
                Op::JC069LockTarget => {
                    let target = &frame.targets[0];
                    if let Some(c) = self.board_mut(&target.id) {
                        let placement_before = c.lock_markers; let placement_id = c.id.clone(); c.lock_markers = c.lock_markers.saturating_add(1); self.record_lock_write(frame.actor, &placement_id, placement_before);
                    }
                }
                Op::JZ43LockOrDamageLocalTarget => {
                    let target = &frame.targets[0];
                    if self.board(&target.id).is_some_and(|(_, c)| self.effective_marker_count(c, crate::batch4_markers::MarkerKind::Lock) > 0) {
                        self.damage(BTreeMap::from([(target.id.clone(), 1)]))?;
                    } else if let Some(c) = self.board_mut(&target.id) {
                        let placement_before = c.lock_markers; let placement_id = c.id.clone(); c.lock_markers = c.lock_markers.saturating_add(1); self.record_lock_write(frame.actor, &placement_id, placement_before);
                    }
                }
                Op::JC069ChaseLockedTarget => {
                    let target = &frame.targets[0];
                    let destination = self.board(&target.id).map(|(r, _)| r);
                    // Self-reference follows the original board instance. A
                    // leave/flip/reentry gives a new ID and cannot inherit this.
                    if let Some((from, c)) = self.board(&frame.source.card.id)
                        .filter(|(_, c)| !c.face_down && c.is_character())
                    {
                        let id = c.id.clone();
                        if let Some(to) = destination.filter(|to| *to != from) {
                            self.move_on_board_instance(&id, to);
                        }
                        self.turn_attribute_modifiers.push(TurnAttributeModifier {
                            target_instance: id, defense_bonus: 0, kill_bonus: 0,
                            grants_retreat: false, printed_defense_override: None,
                            ordinary_icons: Icons { investigation: 1, ..Default::default() },
                            grants_renown: false, grants_barrier: false, prevents_damage: false, expires_turn: self.turn, ..Default::default()
                        });
                    }
                }
                Op::PreventTargetDamageUntilTurnEnd { slot } => {
                    let target = &frame.targets[slot];
                    self.turn_attribute_modifiers.push(TurnAttributeModifier {
                        target_instance: target.id.clone(),
                        defense_bonus: 0,
                        kill_bonus: 0,
                        grants_retreat: false,
                        printed_defense_override: None,
                        ordinary_icons: Icons::default(),
                        grants_renown: false,
                        grants_barrier: false, prevents_damage: true,
                        expires_turn: self.turn, ..Default::default()
                    });
                }
                Op::ReattachSource { slot } => {
                    let target = &frame.targets[slot];
                    self.reattach_source(&frame.source.card.id, &target.id);
                }
                Op::ModifyAttachmentHostUntilTurnEnd => {
                    if let Some(id) = frame.source.attachment_host_instance.as_ref().filter(|id| {
                        self.board(id).is_some_and(|(_, c)| {
                            !c.face_down && c.is_character()
                        })
                    }) {
                        self.turn_attribute_modifiers.push(TurnAttributeModifier {
                            target_instance: id.clone(),
                            defense_bonus: 0,
                            kill_bonus: 0,
                            grants_retreat: false,
                            printed_defense_override: None,
                            ordinary_icons: Icons {
                                combat: 1,
                                influence: 1,
                                ..Default::default()
                            },
                            grants_renown: false,
                            grants_barrier: false, prevents_damage: false,
                            expires_turn: self.turn, ..Default::default()
                        });
                    }
                }
                Op::SetLocalMagicPrintedDefenseToOneUntilTurnEnd => {
                    let ids = self
                        .matching_board(
                            &frame,
                            &BoardSelector {
                                kind: EntityKind::Character,
                                relation: Relation::Any,
                                region: Some(RegionRef::SourceRegion),
                                subtype: None,
                            },
                        )
                        .into_iter()
                        .filter(|id| {
                            self.board(id).is_some_and(|(_, c)| {
                                self.current_magic_count(c) > 0
                            })
                        })
                        .collect::<Vec<_>>();
                    for id in ids {
                        self.turn_attribute_modifiers.push(TurnAttributeModifier {
                            target_instance: id,
                            defense_bonus: 0,
                            kill_bonus: 0,
                            grants_retreat: false,
                            printed_defense_override: Some(1),
                            ordinary_icons: Icons::default(),
                            grants_renown: false,
                            grants_barrier: false, prevents_damage: false,
                            expires_turn: self.turn, ..Default::default()
                        });
                    }
                }
                Op::JC045AddOneTimeToOriginalSource => {
                    if let Some(live) = self.board_mut(&frame.source.card.id)
                        .filter(|c| matches!(c.definition.as_str(),"JC045"|"TK009") && !c.face_down)
                    {
                        let placement_before = live.time_markers; let placement_id = live.id.clone(); live.time_markers = live.time_markers.saturating_add(1); self.record_board_marker_write(&placement_id, crate::batch4_markers::MarkerKind::Time, placement_before);
                    }
                }
                Op::JC090PlaceOneInfluenceInOriginalAttachedRegion => {
                    if let Some(region) = frame.source.region.filter(|&r| self.regions.get(r)
                        .is_some_and(|region| !region.vacant && frame.source.attachment_host_instance.as_ref() == Some(&region.card.id)
                            && frame.source.source_region_instance.as_ref() == Some(&region.card.id)))
                    {
                        self.place_influence(frame.actor, region, 1);
                    }
                }
                Op::JC031DiscardForObservedDeath => {
                    let seat = self.frame_player(&frame, step.context, PlayerRef::Target(0));
                    if !self.players[seat].eliminated && !self.players[seat].hand.is_empty() && self.allows_effect_discard(frame.actor, seat) {
                        if frame.source.observed_death.as_ref().is_some_and(|d| d.vampire) {
                            let i = self.random_below(self.players[seat].hand.len());
                            let id = self.players[seat].hand[i].id.clone();
                            self.discard_effect_cards(seat, &[id], &frame, false)?;
                        } else {
                            let options = self.players[seat].hand.iter()
                                .map(|c| self.option(c, seat, None, None)).collect();
                            self.choice(seat, "discard", "弃 1 张手牌".into(), options, 1, 1, None,
                                ChoiceResolution::Frame { frame: Box::new(frame),
                                    choice: FrameChoice::Discard { seat, redraw: false } });
                            return Ok(());
                        }
                    }
                }
                Op::PlaceInfluence {
                    region_instance,
                    amount,
                } => {
                    if let Some(region) = frame.source.region.filter(|&region| {
                        self.regions
                            .get(region)
                            .is_some_and(|r| !r.vacant && r.card.id == region_instance)
                    }) {
                        self.place_influence(frame.actor, region, amount);
                        let placed = match frame.ability_key.as_str() {
                            rules::COMBAT_GLORY => Some(crate::effect_plan::ObservedEvent::GloryPlaced),
                            "renown" => Some(crate::effect_plan::ObservedEvent::RenownPlaced),
                            _ => None,
                        };
                        if let Some(event) = placed {
                            for mut declaration in self.plan_observers(event, &frame.source.card, None, false) {
                                declaration.source.region = Some(region);
                                declaration.source.source_region_instance = Some(region_instance.clone());
                                self.effects.push_back(Effect::Declare { declaration });
                            }
                        }
                    }
                }
                Op::IfTargetExhausted {
                    slot,
                    exhausted,
                    ready,
                } => {
                    // Do not capture this state at declaration. The shared frame
                    // guard has already checked identity, range and protection.
                    if let Some((_, target)) = frame
                        .targets
                        .get(slot)
                        .and_then(|target| self.board(&target.id))
                    {
                        let op = if target.exhausted { *exhausted } else { *ready };
                        frame.steps.insert(
                            frame.cursor,
                            Step {
                                context: step.context,
                                op,
                            },
                        );
                    }
                    // Run the selected existing atomic operation without an
                    // extra death-settlement boundary between query and effect.
                    continue;
                }
                Op::Exhaust(entity) => {
                    if let Some(id) = Self::frame_entity(&frame, entity) {
                        self.set_exhausted(id, true);
                    }
                }
                Op::HealWounds(entity) => {
                    if let Some(id) = Self::frame_entity(&frame, entity) {
                        if let Some(c) = self.board_mut(id) {
                            c.wounds = 0;
                        }
                    }
                }
                Op::Move(entity, destination) => {
                    if matches!(destination, Destination::HiddenInChosenRegion)
                        && frame.chosen_region.is_none_or(|r| !self.region_live(r)) {
                        continue;
                    }
                    if let Some(id) = Self::frame_entity(&frame, entity) {
                        if let Some(c) = self.take_entity(id,&frame) {
                            if !matches!(destination, Destination::HiddenInChosenRegion) && self.generated_disappears(&c) { continue; }
                            let mut c = self.reset_zone_card(c);
                            let owner = c.owner;
                            match destination {
                                Destination::OwnerHand => self.players[owner].hand.push(c),
                                Destination::OwnerDeckBottom => self.players[owner].deck.push(c),
                                Destination::HiddenInChosenRegion => {
                                    c.face_down = true;
                                    let r = frame.chosen_region.unwrap();
                                    self.apply_hidden_entry_slow(&mut c, r);
                                    self.regions[r].cards.push(c);
                                }
                            }
                        }
                    }
                }
                Op::Hide(entity) => {
                    if let Some(id) = Self::frame_entity(&frame, entity) {
                        self.hide_in_place(id);
                    }
                }
                Op::MoveOnBoard { entity, region } => {
                    if let (Some(id), Some(region)) = (
                        Self::frame_entity(&frame, entity),
                        self.frame_region(&frame, region),
                    ) {
                        self.move_on_board_instance(id, region);
                    }
                }
                Op::DestroyPublicAttachmentOrAsset { slot } => {
                    let id = frame.targets[slot]
                        .id
                        .clone();
                    if let Some((s, i)) = self.asset_location(&id) {
                        let c = self.players[s].assets.remove(i);
                        self.note(format!("资产{}：消灭", card(&c.definition).name));
                        let c = self.reset_zone_card(c);
                        self.commit_owner_grave(c, None);
                    } else {
                        self.destroy_from_frame(&frame, &id);
                    }
                }
                Op::Destroy(entity) => {
                    if let Some(id) = Self::frame_entity(&frame, entity) {
                        self.destroy_from_frame(&frame, id);
                    }
                }
                Op::DrawIfActorHasInitiative { count } => {
                    if self.team(frame.actor) == self.first_team {
                        if self.draw_with_frame(frame.actor, count, false, &frame) { return Ok(()); }
                    }
                }
                Op::RevealHandAndOfferSourceSacrifice { player } => {
                    let seat = self.frame_player(&frame, step.context, player);
                    let revealed = self.players[seat].hand.clone();
                    self.note(format!(
                        "{} 展示手牌：{}",
                        self.players[seat].name,
                        revealed
                            .iter()
                            .map(|c| card(&c.definition).name.as_str())
                            .collect::<Vec<_>>()
                            .join("、")
                    ));
                    if !revealed.is_empty() && self.allows_effect_discard(frame.actor, seat) {
                        let options = revealed
                            .iter()
                            .map(|c| self.option(c, frame.actor, None, None))
                            .collect();
                        let available = self.board(&frame.source.card.id).is_some_and(|(_, c)| {
                            c.controller == frame.actor
                                && !c.face_down
                                && c.is_character()
                        });
                        self.choice(
                            frame.actor,
                            "revealed-hand-discard",
                            "可选择一张并牺牲好奇的黑客，令该玩家弃牌".into(),
                            options,
                            0,
                            usize::from(available),
                            None,
                            ChoiceResolution::Frame {
                                frame: Box::new(frame),
                                choice: FrameChoice::RevealedHandDiscard { seat, revealed },
                            },
                        );
                        return Ok(());
                    }
                }
                Op::RandomHandToOwnerDeckTop { player } => {
                    let seat = self.frame_player(&frame, step.context, player);
                    if !self.players[seat].hand.is_empty() {
                        let i = self.random_below(self.players[seat].hand.len());
                        let c = self.players[seat].hand.remove(i);
                        let owner = c.owner;
                        self.note(format!(
                            "{} 随机展示 {}，置于其拥有者牌库顶",
                            self.players[seat].name,
                            card(&c.definition).name
                        ));
                        let c = self.reset_zone_card(c);
                        self.players[owner].deck.insert(0, c);
                    }
                }
                Op::MoveDeckTopToGraveyard { player, count } => {
                    let seat = self.frame_player(&frame, step.context, player);
                    self.mill_cards_with_cause(seat, count, Some(&frame))?;
                }
                Op::OfferShuffleIfActorControlsDreamDemon { player } => {
                    if self.regions.iter().flat_map(|r| &r.cards).any(|c| {
                        c.controller == frame.actor
                            && !c.face_down
                            && c.is_character()
                            && self.current_subtypes(c).iter().any(|t| t == "梦魔")
                    }) {
                        let seat = self.frame_player(&frame, step.context, player);
                        self.choice(
                            frame.actor,
                            "optional-shuffle",
                            "是否令目标玩家洗牌？".into(),
                            vec![ChoiceOption {
                                id: "shuffle".into(),
                                label: "洗牌".into(),
                                card: None,
                            }],
                            0,
                            1,
                            None,
                            ChoiceResolution::Frame {
                                frame: Box::new(frame),
                                choice: FrameChoice::OptionalShuffle { seat },
                            },
                        );
                        return Ok(());
                    }
                }
                Op::Draw { player, count, end } => {
                    let seat = self.frame_player(&frame, step.context, player);
                    if self.draw_with_frame(seat, count, end == DeckEnd::Bottom, &frame) { return Ok(()); }
                }
                Op::Forecast { player, count } => {
                    let seat = self.frame_player(&frame, step.context, player);
                    return self.forecast_frame(frame, seat, count);
                }
                Op::Discard {
                    player,
                    count,
                    redraw,
                    optional,
                } => {
                    let seat = self.frame_player(&frame, step.context, player);
                    if !self.players[seat].eliminated && !self.players[seat].hand.is_empty() && self.allows_effect_discard(frame.actor, seat) {
                        let n = count
                            .unwrap_or(self.players[seat].hand.len())
                            .min(self.players[seat].hand.len());
                        let options = self.players[seat]
                            .hand
                            .iter()
                            .map(|c| self.option(c, seat, None, None))
                            .collect();
                        self.choice(
                            seat,
                            "discard",
                            if redraw {
                                "弃任意手牌并抓等量".into()
                            } else {
                                if frame.ability_key == crate::jc041::REVEAL { crate::jc041::DISCARD_TITLE.into() }
                                else { format!("弃 {n} 张手牌") }
                            },
                            options,
                            if optional { 0 } else { n },
                            n,
                            None,
                            ChoiceResolution::Frame {
                                frame: Box::new(frame),
                                choice: FrameChoice::Discard { seat, redraw },
                            },
                        );
                        return Ok(());
                    }
                }
                Op::Search {
                    player,
                    filter,
                    to_top,
                    optional,
                    visibility,
                } => {
                    let seat = self.frame_player(&frame, step.context, player);
                    if !self.players[seat].eliminated && !self.skip_own_search(seat) {
                        let options = self.players[seat]
                            .deck
                            .iter()
                            .filter(|c| self.filter_card(&filter, c))
                            .map(|c| self.option(c, seat, None, None))
                            .collect::<Vec<_>>();
                        if options.is_empty() {
                            self.shuffle_player(seat);
                            self.note(format!(
                                "{} 检索：没有符合条件的牌",
                                self.players[seat].name
                            ));
                        } else {
                            self.choice(
                                seat,
                                "search",
                                "检索并洗牌".into(),
                                options,
                                if optional { 0 } else { 1 },
                                1,
                                None,
                                ChoiceResolution::Frame {
                                    frame: Box::new(frame),
                                    choice: FrameChoice::Search {
                                        seat,
                                        to_top,
                                        visibility,
                                    },
                                },
                            );
                            return Ok(());
                        }
                    }
                }
                Op::SacrificeChosen(player) => {
                    let seat = self.frame_player(&frame, step.context, player);
                    let options = self
                        .regions
                        .iter()
                        .enumerate()
                        .flat_map(|(r, reg)| reg.cards.iter().map(move |c| (r, c)))
                        .filter(|(_, c)| {
                            c.controller == seat
                                && !c.face_down
                                && c.is_character()
                        })
                        .map(|(r, c)| self.option(c, seat, Some(r), None))
                        .collect::<Vec<_>>();
                    if !options.is_empty() {
                        self.choice(
                            seat,
                            "target",
                            "选择一个自己操控的角色牺牲".into(),
                            options,
                            1,
                            1,
                            None,
                            ChoiceResolution::Frame {
                                frame: Box::new(frame),
                                choice: FrameChoice::Sacrifice { seat },
                            },
                        );
                        return Ok(());
                    }
                }
                Op::ExhaustMatching(selector) => {
                    let ids = self.matching_board(&frame, &selector);
                    for id in ids {
                        self.set_exhausted(&id, true);
                    }
                }
                Op::DamageMatching { selector, amount } => {
                    let targets = self
                        .matching_board(&frame, &selector)
                        .into_iter()
                        .map(|id| (id, amount))
                        .collect();
                    self.damage(targets)?;
                }
                Op::SkipRegionThisRound(region) => {
                    if let Some(r) = self.frame_region(&frame, region) {
                        self.regions[r].skip = true;
                    }
                }
                Op::CostReduction { filter, amount } => self.modifiers.push(CostModifier {
                    actor: frame.actor,
                    filter,
                    amount,
                    expires_turn: self.turn,
                    uses: 1,
                    paid_reveal: false,
                }),
                Op::CostReductionOnFaceUpOrPaidReveal { filter, amount } => {
                    self.modifiers.push(CostModifier {
                        actor: frame.actor,
                        filter,
                        amount,
                        expires_turn: self.turn,
                        uses: 1,
                        paid_reveal: true,
                    })
                }
                Op::FreeReveal {
                    player,
                    require_loyalty,
                } => {
                    let seat = self.frame_player(&frame, step.context, player);
                    if self.world_free_reveal_choice(frame.clone(), seat, require_loyalty) {
                        return Ok(());
                    }
                }
                Op::SacrificeAndDraw(player) => {
                    let seat = self.frame_player(&frame, step.context, player);
                    if self.world_sacrifice_choice(frame.clone(), seat) {
                        return Ok(());
                    }
                }
                Op::ChooseRegion => {
                    return self.world_region_choice(frame, "target", "选择墓地角色进入的地区", false, None, false, false);
                }
                Op::GraveyardEntry { player, region } => {
                    let seat = self.frame_player(&frame, step.context, player);
                    let region = self
                        .frame_region(&frame, region)
                        .ok_or("缺少墓地进场地区")?;
                    if self.world_graveyard_choice(frame.clone(), seat, region) {
                        return Ok(());
                    }
                }
                Op::HideMatching {
                    except_subtype,
                    mix_hidden,
                } => self.world_hide(except_subtype.as_deref(), mix_hidden),
                Op::SimultaneousSearch { filter } => {
                    let participants = self
                        .players
                        .iter()
                        .filter(|p| !p.eliminated)
                        .map(|p| p.seat)
                        .collect();
                    self.world_search_next(frame, filter, participants, vec![])?;
                    return Ok(());
                }
                Op::ForEachLivingPlayer(_) | Op::ForEachLivingPlayerFromActor(_) => {
                    return Err("禁止嵌套的玩家遍历声明".into())
                }
            }
            self.mscq02_continuous();
            self.settle_deaths();
            if self.pending.is_some() {
                if frame.cursor < frame.steps.len() { self.effects.push_front(Effect::Frame { frame: Box::new(frame) }); }
                return Ok(());
            }
            if frame.cursor < frame.steps.len() && self.defer_death_caller(frame.clone(), crate::death_continuation::DeathCallerKind::Frame, &before_deaths) { return Ok(()); }
        }
        Ok(())
    }
    pub(crate) fn choose_frame(
        &mut self,
        mut frame: Box<ResolutionFrame>,
        choice: FrameChoice,
        chooser: usize,
        a: Action,
        selected: Vec<String>,
        option_ids: BTreeSet<String>,
    ) -> RuleResult<()> {
        let before_deaths = self.death_instances();
        self.validate_wm036_choice(&frame, chooser, &a, &selected)?;
        self.validate_jc046_choice(&frame, chooser, &a, &selected)?;
        self.validate_jc041_choice(&frame, chooser, &a, &selected)?;
        self.wm060_choice_payload(&frame, chooser, &a)?;
        self.bq041_choice_payload(&frame, chooser, &a)?;
        self.statue_choice_payload(&frame, &choice, chooser, &a)?;
        let after_seat = (frame.cursor < frame.steps.len() && matches!(choice,
            FrameChoice::HandDestination { .. } | FrameChoice::SeatSelection { action: crate::effect_plan::SeatAction::SacrificeAttachment | crate::effect_plan::SeatAction::SacrificeCharacter, .. }))
            .then(|| std::mem::take(&mut self.effects));
        match choice {
            FrameChoice::WM031Victims(v)=>return self.wm031_choose(*frame,v,chooser,&a,&selected),
            FrameChoice::BQ045Core(c)=>return self.bq045_core_choose(*frame,c,chooser,&a,&selected),
            FrameChoice::Next20Wraith(crate::next20_black_wraiths::WraithChoice::TigerSearch) => return self.cq25_search_finish(&frame,chooser,&selected),
            FrameChoice::Next20Blue(choice) => return match choice {
                crate::next20_blue_vampires::BlueChoice::ShownTarget => self.bq034_shown_target(*frame,chooser,&selected),
                crate::next20_blue_vampires::BlueChoice::Blood { recipient } => self.bq034_feed_finish(&frame,&recipient,chooser,&selected),
                crate::next20_blue_vampires::BlueChoice::SacrificeAttachment => self.bq034_counter_finish(&frame,chooser,&selected),
            },
            FrameChoice::CQ15Search { search } => return self.cq15_search_finish(&frame,&search,chooser,&a,&selected),
            FrameChoice::ExhaustSource { reference } => {
                if !selected.is_empty() && self.set_exhausted(&frame.source.card.id, true) { self.plan_effects(&frame, reference.effects())?; }
            }
            FrameChoice::RemoveSecrecy { seat } => {
                if let Some(n) = selected.first() { self.players[seat].society_zone.secrecy -= n.parse::<u32>().unwrap(); }
            }
            FrameChoice::AdjustExposure { seat } => match selected.first().map(String::as_str) {
                Some("add") => self.add_society_markers(seat, 1, 0),
                Some("remove") => self.players[seat].society_zone.exposure -= 1,
                _ => {}
            },
            FrameChoice::SealRevealedTop => {
                if let Some(host) = selected.first() {
                    let card = self.players[chooser].deck.remove(0);
                    self.seal_card_on_valid_host(card, chooser, host);
                }
            }
            FrameChoice::GuessKind => {
                let top = &self.players[chooser].deck[0];
                let guessed = crate::catalog::has_kind(card(&top.definition), &selected[0]);
                self.note(format!("展示库顶的{}", top.name()));
                if guessed {
                    let top = self.players[chooser].deck.remove(0);
                    let top = self.reset_zone_card(top);
                    self.players[chooser].hand.push(top);
                } else {
                    self.effects.push_front(Effect::Frame { frame: frame.clone() });
                    return self.mill_cards_with_cause(chooser, 1, Some(&frame));
                }
            }
            FrameChoice::SplitTopHand { target, shown } => {
                let deck = &mut self.players[chooser].deck;
                let i = deck.iter().position(|c| c.id == selected[0]).unwrap();
                let c = deck.remove(i);
                let c = self.reset_zone_card(c);
                self.players[chooser].hand.push(c);
                return self.choose_revealed_split_seal(*frame, target, shown - 1);
            }
            FrameChoice::SplitTopSeal { target, shown } => {
                let deck = &mut self.players[chooser].deck;
                let i = deck.iter().position(|c| c.id == selected[0]).unwrap();
                let c = deck.remove(i);
                self.seal_card_on_valid_host(c, chooser, &frame.targets[target].id);
                self.effects.push_front(Effect::Frame { frame: frame.clone() });
                return self.mill_cards_with_cause(chooser, shown - 1, Some(&frame));
            }
            FrameChoice::PlaceFacility { index } => {
                let c = self.players[chooser].deck.remove(index);
                let c = self.reset_zone_card(c);
                self.attach_card(c, &selected[0]);
                self.finish_facility_upkeep(&frame, index);
            }
            FrameChoice::RivalSubtype { next } => {
                self.note(format!("{}为远古宿敌选择{}", self.players[chooser].name, selected[0]));
                self.board_mut(&frame.source.card.id).unwrap().rival_subtypes.push(selected[0].clone());
                if let Some(seat) = next {
                    self.choose_rival_subtype(*frame, seat, None);
                    return Ok(());
                }
            }
            FrameChoice::GuessCost => {
                let guess = a.option.as_deref().filter(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
                    .ok_or("须提交一个非负整数")?;
                self.note(format!("{}猜测印刷费用为{guess}", self.players[chooser].name));
                if !self.players[chooser].deck.is_empty() {
                    let c = self.players[chooser].deck.remove(0);
                    let printed = card(&c.definition);
                    self.note(format!("展示库顶的{}", printed.name));
                    let c = self.reset_zone_card(c);
                    if printed.cost_appearance.is_none() && guess.parse::<u32>() == Ok(printed.cost) {
                        self.players[chooser].hand.push(c);
                    } else {
                        self.players[c.owner].deck.push(c);
                    }
                }
            }
            FrameChoice::XG20Number => return self.xg20_number_finish(&frame,chooser,&a),
            FrameChoice::PetePay => return self.pete_pay_finish(*frame,chooser,&a,&selected),
            FrameChoice::PeteDraw => return self.pete_draw_finish(&frame,chooser,&a,&selected),
            FrameChoice::WM037Contest => return self.wm037_choose_contest(*frame,chooser,&a,&selected),
            FrameChoice::WM037TimeTarget => return self.wm037_choose_time(&frame,chooser,&a,&selected),
            FrameChoice::MysticCommit { .. } => return self.mystic_commit(chooser, &selected),
            FrameChoice::MysticReward { .. } => return self.mystic_reward(chooser, &selected),
            FrameChoice::WM058Payment => return self.wm058_payment(*frame, chooser, &a, &selected),
            FrameChoice::BQ041Payment => return self.bq041_pay_complete(*frame, chooser, &a, &selected),
            FrameChoice::WM063Player => return self.wm063_player(&frame,chooser,&a,&selected),
            FrameChoice::WM063Repress {seat,regions} => return self.wm063_finish(chooser,&a,&selected,seat,&regions),
            FrameChoice::WM060Repress { regions } => return self.wm060_repress_complete(&frame, chooser, &a, &regions, &selected),
            FrameChoice::JZ39EnemySacrifice => return self.jz39_finish_sacrifice(&frame, chooser, &a, &selected),
            FrameChoice::JZ56Undead => return self.jz56_choose_finish(&frame, chooser, &a, &selected),
            FrameChoice::BQ027ShownTarget => return self.bq027_choose_shown_target(*frame, chooser, &selected),
            FrameChoice::VampireBlood => return self.vampire_feed_finish(&frame, chooser, &selected),
            FrameChoice::BQ058Destination=>return self.bq058_finish(&frame,chooser,&a,&selected),
            FrameChoice::BQ056Opponent=>return self.bq056_choose_opponent(&frame,chooser,&a,&selected),
            FrameChoice::BQ056Repress{seat,regions}=>return self.bq056_finish(chooser,&a,&selected,seat,&regions),
            FrameChoice::MSBQ03{search}=>return self.msbq03_finish(&frame,search,chooser,&a,&selected),
            FrameChoice::JC053Draw=>return self.jc053_draw_finish(&frame,chooser,&a,&selected),
            FrameChoice::MSJZ04Pay=>{if a!=(Action{choice_id:a.choice_id.clone(),selected:a.selected.clone(),..Action::new("choose")}){return Err("效果支付不能夹带载荷".into());}return self.msjz04_pay(*frame,chooser,&selected);},
            FrameChoice::BQ065Shield{card_id}=>{if a!=(Action{choice_id:a.choice_id.clone(),selected:a.selected.clone(),..Action::new("choose")}){return Err("护盾选择不可夹带载荷".into());}return self.bq065_shield(&frame,chooser,&card_id,&selected);},
            FrameChoice::MSJZ04Release=>{if a!=(Action{choice_id:a.choice_id.clone(),selected:a.selected.clone(),..Action::new("choose")}){return Err("释放不能夹带其他载荷".into());}return self.msjz04_release_finish(&frame,chooser,&selected);},
            FrameChoice::BQ049Sacrifice=>return self.bq049_finish(&frame,chooser,&a,&selected),
            FrameChoice::BQ062Investigation=>return self.bq062_finish(*frame,chooser,&a,&selected),
            FrameChoice::BQ061Recover=>return self.bq061_finish(&frame,chooser,&a,&selected),
            FrameChoice::BQ063Opponent=>return self.bq063_choose_opponent(&frame,chooser,&a,&selected),
            FrameChoice::BQ063Repress{seat,regions}=>return self.bq063_finish(chooser,&a,&selected,seat,&regions),
            FrameChoice::BloodFeed { state } => return self.blood_feed_complete(&frame,state,chooser,&a,&selected),
            FrameChoice::BQ037Reveal => return self.bq037_reveal_complete(&frame,chooser,&a,&selected),
            FrameChoice::XQ26Name => return self.xq26_name_complete(&frame, chooser, &a, &selected),
            FrameChoice::BQ079Upkeep => return self.bq079_upkeep_complete(&frame, chooser, &a, &selected),
            FrameChoice::JC064Upkeep => return self.jc064_upkeep_complete(&frame, chooser, &a, &selected),
            FrameChoice::BQ081GraveCharacter => self.bq081_entry_complete(&frame, chooser, &selected)?,
            FrameChoice::WM057Opponent => return self.wm057_repress_choose(*frame, chooser, &selected),
            FrameChoice::WM057InspectMay => return self.wm057_inspect_choose(*frame, chooser, &selected),
            FrameChoice::WM057Inspection { .. } => self.wm057_inspect_complete(&frame, chooser, &selected)?,
            FrameChoice::XQ22Orientation => self.xq22_orientation_complete(&frame, chooser, &a, &selected)?,
            FrameChoice::WM043ShownTarget => return self.wm043_choose_shown(&frame, chooser, &a, &selected),
            FrameChoice::WM027Player => return self.wm027_choose_player(*frame,chooser,&a,&selected),
            FrameChoice::WM027Card { seat } => self.wm027_choose_card(&frame,seat,chooser,&a,&selected)?,
            FrameChoice::WM044Inspection { .. } => self.wm044_inspect_complete(&frame, chooser, &a, &selected)?,
            FrameChoice::JC062Inspection { .. } => self.jc062_inspect_complete(&frame, chooser, &a, &selected)?,
            FrameChoice::WM033GraveSpell => return self.wm033_finish(&frame, chooser, &a, &selected),
            FrameChoice::JC051Badge => return self.jc051_choose_badge(&frame,&selected),
            FrameChoice::JC051Host { badge } => return self.jc051_finish_attach(&frame,&badge,selected.first().ok_or("请选择徽章宿主")?),
            FrameChoice::JZ32Hourglass => return self.jz32_finish(&frame,&selected),
            FrameChoice::JZ34Sacrifice => return self.jz34_finish_sacrifice(&frame,&selected),
            FrameChoice::WM040Repress { seat, regions, .. } => return self.wm040_repress_complete(seat, &regions, &selected),
            FrameChoice::JC065Sacrifice { seat, region, region_instance } => return self.jc065_sacrifice_complete(*frame, chooser, seat, region, &region_instance, &selected),
            FrameChoice::Batch20Repress { seat, regions } => return self.batch20_repress_complete(&frame, chooser, seat, &regions, &selected),
            FrameChoice::Batch20OptionalDraw => return self.batch20_optional_draw(&frame, chooser, &selected),
            FrameChoice::JC068Upkeep => return self.jc068_upkeep_complete(&frame, chooser, &selected),
            FrameChoice::WM062AdjacentMove { hidden, region, region_instance, destinations, .. } => {
                self.wm062_complete(&frame, chooser, &a, &selected, &hidden, region, &region_instance, &destinations)?;
            }
            FrameChoice::WM023HandEntry => self.wm023_complete(&frame, chooser, &selected)?,
            FrameChoice::XQ18TimeCarrier { target_instance } => {
                self.xq18_remove_from_carrier(&frame, chooser, &target_instance, &selected)?;
            }
            FrameChoice::JZ46InspectHidden { inspected } => {
                self.jz46_inspect_complete(&frame, inspected, chooser, &a, &selected)?;
            }
            FrameChoice::JC057InspectHand { .. } => {
                self.jc057_inspect_complete(&frame, chooser, &a, &selected)?;
            }
            FrameChoice::BQ028InspectAttachments { seat, inspected } => {
                self.bq028_inspect_complete(&frame, seat, inspected, &selected)?;
            }
            FrameChoice::BQ078CorpseReturn => {
                self.bq078_return_complete(&frame, chooser, &selected)?;
            }
            FrameChoice::HideControlled => {
                for id in &selected { self.hide_in_place(id); }
            }
            FrameChoice::PlaceTopCharacterUntilEnd { region } => {
                if !selected.is_empty() {
                    let c = self.players[chooser].deck.remove(0);
                    let mut c = self.reset_zone_card(c);
                    c.hide_at_end = true;
                    self.enter_placed_character(c, chooser, region, false, false);
                }
            }
            FrameChoice::TakeSecrecyUnlessPaid { assets } => {
                if selected.is_empty() { self.take_secrecy(frame.actor, chooser); }
                else { self.capture_money(chooser, assets, PaidCost::Assets)?; }
            }
            FrameChoice::OptionalDraw => {
                if !selected.is_empty() && self.draw_with_frame(chooser, 1, false, &frame) { return Ok(()); }
            }
            FrameChoice::BottomGraveOrSacrifice => {
                if let Some(id) = selected.first() {
                    let c = self.bq095_take_reference(&frame.source.card, id)?;
                    let c = self.reset_zone_card(c);
                    self.players[chooser].deck.push(c);
                } else {
                    self.remove_dead(&frame.source.card.id, RemovalCause::Sacrifice);
                }
            }
            FrameChoice::OptionalContest => if !selected.is_empty() { return self.mystic_contest_start(*frame, 0); },
            FrameChoice::PlaceSeal => if let Some(id) = selected.first() {
                let c = self.take_sealed(id);
                self.place_character(c, frame.actor, frame.targets.iter().find(|t| t.spec.zone == Zone::Region).and_then(|t| t.public.region).or_else(|| self.original_region(&frame.source)).unwrap(), false, false);
            },
            FrameChoice::DestroyLowest => self.destroy_as(frame.actor, &selected[0]),
            FrameChoice::SealFaceDown { host } => {
                let c = self.remove_hand(frame.actor, &selected[0])?;
                self.seal_private(c, frame.actor, &host);
            }
            FrameChoice::HandPermanent => if let Some(id) = selected.first() {
                let c = self.players[chooser].hand.iter().find(|c| c.id == *id).unwrap();
                let options = self.hand_destinations(chooser, c);
                self.choice(chooser, "handDestination", "选择进场地区或结附目标".into(), options, 1, 1, None,
                    ChoiceResolution::Frame { frame, choice: FrameChoice::HandDestination { card: id.clone() } });
                return Ok(());
            },
            FrameChoice::HandDestination { card: id } => {
                let c = self.remove_hand(chooser, &id)?;
                let dest = &selected[0];
                let region = dest.strip_prefix("region:").map(|r| r.parse::<usize>().unwrap());
                if c.is_character() {
                    self.place_character(c, chooser, region.unwrap(), false, false);
                } else {
                    let mut c = self.reset_zone_card(c);
                    c.controller = chooser;
                    let host = region.map_or_else(|| dest.clone(), |r| self.regions[r].card.id.clone());
                    self.attach_card(c, &host);
                }
            }
            FrameChoice::SeatModes { choices } => {
                let modes = choices.into_iter().enumerate().filter(|(i, _)| selected.contains(&i.to_string())).map(|(_, m)| m).collect::<Vec<_>>();
                if modes.contains(&crate::effect_plan::SeatAction::InfluenceRecover) {
                    let options = self.seat_grave_options(chooser);
                    self.choice(chooser, "graveTarget", "选择本人墓地中的目标角色".into(), options, 1, 1, None,
                        ChoiceResolution::Frame { frame, choice: FrameChoice::SeatGraveTarget { modes } });
                    return Ok(());
                }
                Self::insert_seat_modes(&mut frame, chooser, modes, None);
            }
            FrameChoice::SeatGraveTarget { modes } => Self::insert_seat_modes(&mut frame, chooser, modes, selected.first()),
            FrameChoice::SeatSelection { action, grave_target } => self.apply_seat_selection(&mut frame, chooser, action, grave_target, selected)?,
            FrameChoice::AddRevival => {
                if !selected.is_empty() { self.plan_effects(&frame, &[crate::effect_plan::Effect::AddRevival {}])?; }
            }
            FrameChoice::InspectCrisis if !selected.is_empty() => {
                let c = self.crisis_hand[0].clone();
                return self.show_inspection(*frame, &[c]);
            }
            FrameChoice::Inspection | FrameChoice::InspectCrisis => {}
            FrameChoice::FreeRevivalPlay => return self.finish_revival_play(*frame, selected.first()),
            FrameChoice::RecoverOtherSeal => {
                let c = self.take_sealed(&selected[0]);
                let mut c = self.reset_zone_card(c);
                c.controller = chooser;
                self.players[chooser].hand.push(c);
            }
            FrameChoice::ExhaustDraw { host } => {
                if !selected.is_empty() {
                    self.set_exhausted(&host, true);
                    if self.draw_with_frame(chooser, 1, false, &frame) { return Ok(()); }
                }
            }
            FrameChoice::FreeSealedPlay => return self.finish_free_sealed(*frame, selected.first()),
            FrameChoice::ReturnDeadHost => {
                let id = &frame.source.card.id;
                self.awaiting_collection.remove(id);
                if selected.is_empty() {
                    self.settle_attachments();
                } else {
                    self.remove_dead(id, RemovalCause::Sacrifice);
                    let dead = frame.source.dead_host.as_ref().unwrap();
                    if let Some(d) = self.death_replacements.iter_mut().find(|d| d.transition_instance == dead.instance) {
                        d.source.card.return_exhausted_turn = Some(self.turn);
                        d.source.source_region_instance = dead.region.clone();
                    } else if let Some(d) = self.effects.iter_mut().find_map(|e| match e {
                        Effect::CoreReturn { departure } if departure.card.id == dead.instance => Some(departure), _ => None,
                    }) {
                        d.source.card.return_exhausted_turn = Some(self.turn);
                        d.source.source_region_instance = dead.region.clone();
                    } else {
                        self.return_dead_character(dead, true);
                    }
                }
            }
            FrameChoice::RenownUntilEnd { target } => {
                let gain = selected[0] == "gain";
                self.turn_attribute_modifiers.push(TurnAttributeModifier { target_instance: target,
                    grants_renown: gain, loses_renown: !gain, expires_turn: self.turn, ..Default::default() });
            }
            FrameChoice::SpiritUntilEnd { target } => {
                let gain = selected[0] == "gain";
                self.turn_attribute_modifiers.push(TurnAttributeModifier { target_instance: target,
                    grants_spirit: gain, loses_spirit: !gain, expires_turn: self.turn, ..Default::default() });
            }
            FrameChoice::CopyTarget { slot, changed } => {
                let spell = frame.source.observed_spell.as_mut().unwrap();
                if let Some(id) = selected.first() {
                    let target = &mut spell.targets[slot];
                    target.public = self.public_target(spell.actor, &spell.source, &target.spec, id);
                    if target.region_instance.is_some() {
                        target.region_instance = Some(self.regions[target.public.region.unwrap()].card.id.clone());
                    }
                    if target.spec.zone == Zone::Region && spell.chosen_region.is_some() {
                        spell.chosen_region = target.public.region;
                    }
                    target.id.clone_from(id);
                }
                self.copy_spell_targets(*frame, slot + 1, changed || !selected.is_empty());
                return Ok(());
            }
            FrameChoice::Domain => {
                self.ability_source_mut(&frame.source.card.id).unwrap().chosen_domain = Some(selected[0].clone());
            }
            FrameChoice::DrawSeal { attempt } => {
                let c = self.take_sealed(&selected[0]);
                let mut c = self.reset_zone_card(c);
                c.controller = chooser;
                self.players[chooser].hand.push(c);
                for e in &mut self.effects {
                    if let Effect::FinishDraw { attempt: id, count, .. } = e {
                        if *id == attempt { *count = 0; break; }
                    }
                }
            }
            FrameChoice::ReadyPayment { attempt, assets } => {
                if selected.is_empty() { self.cancel_ready(&attempt); } else { self.pay(chooser, assets)?; }
            }
            FrameChoice::RevealLocks { item, count } => {
                if selected.is_empty() {
                    let i = self.stack.iter().position(|s| s.id == item).unwrap();
                    self.bury_stack_card(i);
                } else { self.pay(chooser, count)?; }
            }
            FrameChoice::PayToContinue => {
                let Some(amount) = selected.first() else { return Ok(()); };
                self.pay(chooser, amount.parse().unwrap())?;
            }
            FrameChoice::XG12Host => self.reattach_source(&frame.source.card.id, &selected[0]),
            FrameChoice::PlanPayment { assets, reference } => {
                if !selected.is_empty() {
                    self.pay(frame.actor, assets)?;
                    self.plan_effects(&frame, reference.effects())?;
                }
            }
            FrameChoice::PlanGraveSeal { host, control_subtype } => {
                let c = self.bq095_take_reference(&frame.source.card, &selected[0])?;
                let control = control_subtype.is_some_and(|s| self.current_subtypes(&c).contains(&s));
                self.seal_card_on_valid_host(c, frame.actor, &host);
                if control { self.add_control(&host, frame.actor, ControlLifetime::TurnEnd { turn: self.turn }, SubtypeChange::None); }
            }
            FrameChoice::HostReadiness => {
                if let Some(mode) = selected.first() {
                    let host = frame.source.attachment_host_instance.as_deref().unwrap();
                    self.orient_card(frame.actor, host, mode == "exhaust");
                }
            }
            FrameChoice::SearchZone { reference } => {
                return self.offer_search(*frame, reference.clone(), reference.search(), None, selected[0] == "graveyard");
            }
            FrameChoice::PlanSearch { reference, inspected_ids, cost_limit, graveyard, .. } => {
                self.finish_search(&frame, reference.search(), &inspected_ids, cost_limit, &selected, graveyard)?;
                if self.pending.is_some() { return Ok(()); }
            }
            FrameChoice::MostEnemies { card } => {
                let i = self.players[chooser].deck.iter().position(|c| c.id == card).unwrap();
                let c = self.players[chooser].deck.remove(i);
                self.place_character(c, chooser, selected[0].parse().unwrap(), false, false);
                self.shuffle_player(chooser);
            }
            FrameChoice::SearchPlacement { card, host } => {
                let i = self.players[chooser].deck.iter().position(|c| c.id == card).unwrap();
                let c = self.players[chooser].deck.remove(i);
                match selected[0].as_str() {
                    "seal" => { self.seal_card_on_valid_host(c, chooser, host.as_deref().unwrap()); }
                    "hidden" => {
                        let r = self.original_region(&frame.source).unwrap();
                        let mut c = self.reset_zone_card(c);
                        c.face_down = true;
                        c.controller = chooser;
                        self.apply_hidden_entry_slow(&mut c, r);
                        self.regions[r].cards.push(c);
                    }
                    _ => { let c = self.reset_zone_card(c); self.players[chooser].hand.push(c); }
                }
                self.shuffle_player(chooser);
            }
            FrameChoice::LC16Search => return self.lc16_search_complete(&frame, chooser, &a, &selected),
            FrameChoice::XG21RenownSearch => {
                self.phantom_search_complete(&frame, &selected)?;
                return Ok(());
            }
            FrameChoice::BQ044Core(s)=>return self.bq044_core_choose(*frame,s,&a,&selected),
            FrameChoice::BQ047Assets{chosen}=>return self.bq047_choose(*frame,chosen,chooser,&a,&selected),
            FrameChoice::BQ044Enemy => return self.bq044_enemy_choose(*frame,chooser,&selected),
            FrameChoice::BQ044Sacrifice { seat } => return self.bq044_finish(seat,chooser,&selected),
            FrameChoice::BQ086Sacrifice => return self.bq086_finish_sacrifice(*frame,chooser,&selected),
            FrameChoice::BQ088{repeat}=>return self.bq088_choose(*frame,repeat,chooser,&a,&selected),
            FrameChoice::CQ27Bottom=>self.cq27_bottom(&frame,chooser,&a,&selected)?,
            FrameChoice::CQ10Discard => return self.cq10_discard(*frame,chooser,&selected),
            FrameChoice::BQ084Anchor => return self.bq084_finish(*frame,chooser,&a,&selected),
            FrameChoice::SearchWeight { reference, base } => {
                let limit = base + selected.len();
                return self.offer_search(*frame, reference.clone(), reference.search(), Some(limit), false);
            }
            FrameChoice::ShownWeights { committed, reads, mut bonus } => {
                bonus[chooser] += selected.len() as u32;
                return self.weigh_shown(committed, reads, bonus);
            }
            FrameChoice::ReplaceCore => {
                let new = self.make_core(&selected[0], frame.actor);
                let zone = self.core_zones.iter_mut().find(|z| z.owner == frame.actor).unwrap();
                zone.definition.clone_from(&new.definition);
                zone.card = Some(new);
            }
            FrameChoice::MoveCore { region } => {
                if let Some(id) = selected.first() { self.move_on_board_instance(id, region); }
            }
            FrameChoice::DeployCore { region } => {
                if !selected.is_empty() {
                    let card = self.take_parked_core(frame.actor).unwrap();
                    self.place_character(card, frame.actor, region, false, false);
                }
            }
            FrameChoice::CoreToHand => {
                if !selected.is_empty() {
                    let core = self.take_parked_core(frame.actor).unwrap();
                    let core = self.reset_zone_card(core);
                    self.players[frame.actor].hand.push(core);
                }
            }
            FrameChoice::PayHonorDraw { honor } => {
                if !selected.is_empty() {
                    self.players[frame.actor].honor -= honor;
                    if self.draw_with_frame(frame.actor, 1, false, &frame) { return Ok(()); }
                }
            }
            FrameChoice::ExhaustForTokens { region, token } => {
                for id in &selected { self.orient_card(frame.actor, id, true); }
                for _ in &selected { self.generate_in_region(token, frame.actor, region); }
            }
            FrameChoice::ChooseMarker { target } => {
                let marker = crate::batch4_markers::MarkerKind::ALL.into_iter().find(|m| m.id() == selected[0]).unwrap();
                self.place_board_markers(&frame.targets[target].id, marker, 1);
            }
            FrameChoice::ExhaustForInfluence => {
                let id = &selected[0];
                let r = self.board(id).unwrap().0;
                self.set_exhausted(id, true);
                if self.region_influence(&self.regions[r]) == [0, 0] { self.place_influence(frame.actor, r, 1); }
            }
            FrameChoice::PlaceHand => {
                if let Some(r) = self.original_region(&frame.source) {
                    let c = self.remove_hand(chooser, &selected[0])?;
                    self.note(format!("展示 {}", c.name()));
                    self.place_character(c, chooser, r, false, false);
                }
            }
            FrameChoice::PlaceHidden => {
                if let Some(id) = selected.first() {
                    let region = frame.targets[0].public.region.unwrap();
                    let c = self.remove_hand(chooser, id)?;
                    self.note(format!("展示 {}", card(&c.definition).name));
                    let mut c = self.reset_zone_card(c);
                    c.controller = chooser;
                    c.face_down = true;
                    self.apply_hidden_entry_slow(&mut c, region);
                    self.regions[region].cards.push(c);
                }
            }
            FrameChoice::SealResolving { host } => {
                if !selected.is_empty() {
                    let i = self.effects.iter().position(|e| matches!(e, Effect::Bury { card } if card.id == frame.source.card.id)).unwrap();
                    if let Effect::Bury { card } = self.effects.remove(i).unwrap() {
                        self.seal_card_on_valid_host(card, chooser, &host);
                    }
                }
            }
            FrameChoice::SealHand { host } => {
                let Some(id) = selected.first() else { return Ok(()) };
                let c = self.remove_hand(chooser, id)?;
                self.seal_card_on_valid_host(c, chooser, &host);
            }
            FrameChoice::HandSeal { seat, host_id } => {
                if chooser != seat || frame.actor != seat
                    || frame.targets.first().is_none_or(|t| t.id != host_id) {
                    return Err("封印手牌的选择者无效".into());
                }
                let id = selected.first().ok_or("必须选择一张手牌封印")?;
                self.seal_hand_card(seat, id, &host_id)?;
            }
            FrameChoice::XQ21Marker { kinds } => self.xq21_marker_finish(&frame, &kinds, &selected)?,
            FrameChoice::JZ51EntryRegion { regions } => self.jz51_region_finish(&frame,&regions,&selected)?,
            FrameChoice::JZ24Sacrifice { remaining_players } => {
                return self.jz24_complete(*frame, chooser, remaining_players, &selected);
            }
            FrameChoice::Forecast { seat } => {
                if matches!(frame.source.card.definition.as_str(),"BQ062"|"BQ063") && (chooser!=frame.actor || a!=(Action{choice_id:a.choice_id.clone(),top:a.top.clone(),bottom:a.bottom.clone(),..Action::new("choose")})) {return Err("神话威严预测只接受原玩家完整顶底排列".into());}
                let top = a.top.unwrap_or_default();
                let bottom = a.bottom.unwrap_or_default();
                let all = top.iter().chain(&bottom).cloned().collect::<Vec<_>>();
                if all.iter().cloned().collect::<BTreeSet<_>>() != option_ids
                    || all.len() != option_ids.len()
                {
                    return Err("必须完整排列预测牌".into());
                }
                let mut inspected = std::mem::take(&mut self.players[seat].deck);
                let remainder = inspected.split_off(all.len());
                let mut map = inspected
                    .into_iter()
                    .map(|c| (c.id.clone(), c))
                    .collect::<BTreeMap<_, _>>();
                let mut pile = vec![];
                for id in top {
                    pile.push(map.remove(&id).ok_or("预测牌失效")?);
                }
                pile.extend(remainder);
                for id in bottom {
                    pile.push(map.remove(&id).ok_or("预测牌失效")?);
                }
                self.players[seat].deck = pile;
            }
            FrameChoice::BQ085Upkeep => { self.bq085_upkeep_complete(&frame, &selected)?; return Ok(()); }
            FrameChoice::Discard { seat, redraw } => {
                if frame.cursor < frame.steps.len() { self.effects.push_front(Effect::Frame { frame: frame.clone() }); }
                self.discard_effect_cards(seat, &selected, &frame, redraw)?;
                return Ok(());
            }
            FrameChoice::RevealedHandDiscard { seat, .. } => {
                if let Some(id) = selected.first() {
                    if !self.board(&frame.source.card.id).is_some_and(|(_, c)| {
                        c.controller == frame.actor
                            && !c.face_down
                            && c.is_character()
                    }) {
                        return Err("原来源实例不可作为牺牲支付".into());
                    }
                    if !self.players[seat].hand.iter().any(|c| c.id == *id) {
                        return Err("展示手牌实例已失效".into());
                    }
                    self.remove_dead(&frame.source.card.id, RemovalCause::Sacrifice);
                    if frame.cursor < frame.steps.len() { self.effects.push_front(Effect::Frame { frame: frame.clone() }); }
                    self.discard_effect_cards(seat, std::slice::from_ref(id), &frame, false)?;
                    return Ok(());
                }
            }
            FrameChoice::OptionalShuffle { seat } => {
                if !selected.is_empty() {
                    self.shuffle_player(seat);
                }
            }
            FrameChoice::Search {
                seat,
                to_top,
                visibility,
            } => {
                let c = selected
                    .first()
                    .and_then(|id| self.players[seat].deck.iter().position(|c| c.id == *id))
                    .map(|i| self.players[seat].deck.remove(i));
                if to_top {
                    self.shuffle_player(seat);
                }
                if let Some(c) = c {
                    let c = self.fresh(c);
                    if to_top {
                        self.players[seat].deck.insert(0, c);
                    } else {
                        if visibility == SearchVisibility::Reveal {
                            self.note(format!(
                                "{} 展示检索的 {}",
                                self.players[seat].name,
                                card(&c.definition).name
                            ));
                        } else {
                            self.note(format!("{} 完成私密检索", self.players[seat].name));
                        }
                        self.players[seat].hand.push(c);
                    }
                }
                if !to_top {
                    self.shuffle_player(seat);
                }
            }
            FrameChoice::Sacrifice { seat } => {
                let id = selected.first().ok_or("必须选择角色牺牲")?;
                if !self.board(id).is_some_and(|(_, c)| {
                    c.controller == seat && !c.face_down && c.is_character()
                }) {
                    return Err("牺牲角色已不满足操控条件".into());
                }
                self.remove_dead(id, RemovalCause::Sacrifice);
            }
            FrameChoice::FreeReveal {
                seat,
                require_loyalty,
            } => {
                if let Some(id) = selected.first() {
                    self.world_reveal(seat, id, require_loyalty)?;
                }
            }
            FrameChoice::SacrificeDraw { seat } => {
                let id = selected.first().ok_or("须选择一个角色牺牲")?;
                let (region, c) = self
                    .board(id)
                    .filter(|(_, c)| {
                        c.controller == seat
                            && !c.face_down
                            && c.is_character()
                    })
                    .ok_or("牺牲角色已失效")?;
                let amount = self.defense(c, region) as usize;
                self.remove_dead(id, RemovalCause::Sacrifice);
                if self.draw_with_frame(seat, amount, false, &frame) { return Ok(()); }
            }
            FrameChoice::RepressPlayer { count } => {
                let seat = selected[0][1..].parse().unwrap();
                if count == 1 {
                    if self.offer_repress_one(&frame, seat) { return Ok(()); }
                } else {
                    let available = self.regions.iter().map(|r| self.region_influence(r)[self.team(seat)] as usize).sum();
                    let n = count.min(available);
                    if n > 0 && self.seat_selection(&frame, seat, crate::effect_plan::SeatAction::RemoveInfluence(n), None) { return Ok(()); }
                }
            }
            FrameChoice::RepressOne { seat, regions } => {
                let region = selected
                    .first()
                    .and_then(|id| id.strip_prefix("region:"))
                    .and_then(|s| s.parse::<usize>().ok())
                    .ok_or("缺少遏制地区")?;
                let original = regions
                    .iter()
                    .find(|(r, _)| *r == region)
                    .ok_or("遏制地区不属于原选项")?;
                let team = self.team(seat);
                let _r = self
                    .regions
                    .get(region)
                    .filter(|r| !r.vacant && r.card.id == original.1 && self.region_influence(r)[team] > 0)
                    .ok_or("遏制地区或势力已失效")?;
                self.remove_influence_recorded(region,team,1,Some(seat));
                self.note(format!(
                    "{} 从地区{}移除1个本方势力标志",
                    self.players[seat].name,
                    region + 1
                ));
            }
            FrameChoice::WM056InfluenceOrigin { regions } => {
                self.wm056_move(&frame, chooser, &regions, &selected)?;
            }
            FrameChoice::Region | FrameChoice::MoveSource | FrameChoice::MoveAndHide | FrameChoice::MoveTarget { .. } => {
                let region = selected
                    .first()
                    .and_then(|id| id.strip_prefix("region:"))
                    .and_then(|r| r.parse::<usize>().ok())
                    .filter(|r| self.region_live(*r))
                    .ok_or("地区选择已失效")?;
                if let FrameChoice::MoveTarget { slot, with_source } = choice {
                    let id = &frame.targets[slot].id;
                    let observers = if crate::plan_exec::ability_plan(&frame.source.card.definition, &frame.ability_key).is_some_and(|a| a.activation == crate::effect_plan::Activation::Terror) {
                        self.plan_observers(crate::effect_plan::ObservedEvent::TerrorMove, self.board(id).unwrap().1, None, false)
                    } else { vec![] };
                    if with_source {
                        self.move_group(&[&frame.source.card.id, id], region);
                    } else if self.move_on_board_instance(id, region) {
                        self.effects.extend(observers.into_iter().map(|declaration| Effect::Declare { declaration }));
                    }
                } else if matches!(choice, FrameChoice::MoveSource | FrameChoice::MoveAndHide) {
                    if self.move_on_board_instance(&frame.source.card.id, region) && matches!(choice, FrameChoice::MoveAndHide) {
                        self.hide_in_place(&frame.source.card.id);
                    }
                } else {
                    frame.chosen_region = Some(region);
                }
            }
            FrameChoice::GraveyardEntry { seat, region } => {
                self.world_graveyard_entry(
                    seat,
                    region,
                    selected.first().ok_or("须选择墓地角色")?,
                )?;
            }
            FrameChoice::SimultaneousSearch {
                filter,
                participants,
                mut committed,
            } => {
                let seat = *participants
                    .get(committed.len())
                    .ok_or("检索承诺阶段已失效")?;
                committed.push((seat, selected.first().cloned()));
                self.world_search_next(*frame, filter, participants, committed)?;
                return Ok(());
            }
        }
        if let Some(mut later) = after_seat {
            let lower_stack = self.stack.iter().map(|s| s.id.clone()).collect();
            self.effects.push_back(Effect::NextPlayerStep { frame, lower_stack });
            self.effects.append(&mut later);
            return Ok(());
        }
        if frame.cursor < frame.steps.len() && self.defer_death_caller((*frame).clone(), crate::death_continuation::DeathCallerKind::Frame, &before_deaths) { return Ok(()); }
        self.effects.push_front(Effect::Frame { frame });
        Ok(())
    }
}
