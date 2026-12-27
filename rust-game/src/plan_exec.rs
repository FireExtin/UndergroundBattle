//! Lower static programs to the same declaration, payment and target machinery
//! as handwritten rules. Source identity and event context come from the frame.
use crate::{
    catalog::card,
    effect_plan::*,
    engine::RuleResult,
    model::{Action, Card, Declaration, Game, RemovalCause, ResolutionFrame, SourceSnapshot},
    rules::{self, *},
};

impl CardPlan {
    pub(crate) fn add_to(&self, d: &mut Definition) {
        let attach_on_entry = matches!(self.attach_to, Some(AttachmentHost::OnEnterCharacter));
        if let Some(host) = &self.attach_to {
            let (zone, kind, relation) = match host {
                AttachmentHost::OwnHidden => (Zone::Board, EntityKind::Hidden, Relation::ControlledByActor),
                AttachmentHost::OwnCharacterOrIndustry => (Zone::Board, EntityKind::Any, Relation::Any),
                AttachmentHost::OwnCharacter | AttachmentHost::OwnCharacterOrOwnSociety => (Zone::Board, EntityKind::Character, Relation::ControlledByActor),
                AttachmentHost::OnEnterCharacter | AttachmentHost::Character | AttachmentHost::EnemyCharacter | AttachmentHost::NonCoreCharacter | AttachmentHost::CharacterOrOwnSociety => (Zone::Board, EntityKind::Character, Relation::Any),
                AttachmentHost::Attachment => (Zone::Board, EntityKind::Attachment, Relation::Any),
                AttachmentHost::Region => (Zone::Region, EntityKind::Any, Relation::Any),
                AttachmentHost::OwnSociety => (Zone::Society, EntityKind::Any, Relation::ControlledByActor),
            };
            let mut target = rules::target(zone, kind, relation, Range::Anywhere);
            target.subtype.clone_from(&self.host_subtype);
            target.subtypes_any.clone_from(&self.host_subtypes);
            if matches!(host, AttachmentHost::OwnCharacterOrIndustry) {
                target.predicate = Some(TargetPredicate::OwnCharacterOrIndustry);
            }
            *d = rules::attachment_definition(target);
            if matches!(host, AttachmentHost::EnemyCharacter) {
                d.abilities[0].targets[0].relation = Relation::EnemyTeam;
            }
            if let Some(destination) = self.host_leaves {
                d.attachment.as_mut().unwrap().host_leaves = destination;
            }
            if attach_on_entry {
                d.abilities.clear();
            }
            d.attachment.as_mut().unwrap().host_defense_bonus = self.host_defense;
            if matches!(host, AttachmentHost::CharacterOrOwnSociety | AttachmentHost::OwnCharacterOrOwnSociety) {
                let attach = &mut d.abilities[0];
                attach.modes = vec![
                    Mode { key: "borrow".into(), label: "借阅".into(), targets: std::mem::take(&mut attach.targets), ops: vec![] },
                    Mode { key: "collect".into(), label: "收藏".into(), targets: vec![rules::target(Zone::Society,
                        EntityKind::Any, Relation::ControlledByActor, Range::Anywhere)], ops: vec![] },
                ];
            }
        }
        for k in &self.traits {
            match k {
                Keyword::Stealth => d.traits.stealth = true,
                Keyword::Slow => d.traits.slow = true,
                Keyword::Reincarnation => d.traits.reincarnation = true,
                Keyword::Chaos => d.traits.chaos = true,
                Keyword::Wound(n) => d.traits.wound = *n,
                Keyword::SecretPlan => crate::batch4_plans::add_advancement(d, self.advance_response),
                Keyword::Guard(n) => d.traits.guard = *n,
                Keyword::Kill(n) => d.traits.kill = *n,
                Keyword::Time(n) => d.traits.entry_time = *n,
                Keyword::Shield(n) => d.traits.shield = *n,
                Keyword::Immobile => d.modifiers.push(StaticModifier::CannotMove),
                Keyword::UnlimitedCopies => d.traits.unlimited_copies = true,
                Keyword::NonAsset => d.traits.non_asset = true,
                Keyword::Rumor => d.traits.rumor = true,
                Keyword::Spirit => d.traits.spirit = true,
                Keyword::Barrier => d.traits.barrier = true,
                Keyword::CannotBeEquipped => d.traits.cannot_be_equipped = true,
                Keyword::SecrecyBarrier => d.traits.secrecy_barrier = true,
                Keyword::MysticBonus(n) => d.traits.mystic_bonus = *n,
                Keyword::Eternal => d.traits.eternal = true,
                Keyword::Public => d.traits.public = true,
                Keyword::Renown => d.traits.renown = true,
                Keyword::Retreat => d.traits.retreat = true,
            }
        }
        d.modifiers.extend(self.continuous.iter().cloned().map(StaticModifier::Prohibit));
        if let Some(part) = &self.fragment {
            let a = d.abilities.iter_mut().find(|a| a.key == part.key).unwrap();
            if part.activation.is_some() {
                a.event = Some(Event::PlanObserved);
            } else {
                a.ops.insert(part.at, Op::Plan(PlanRef { card: self.id.clone(), ability: None, mode: None, slot: 0 }));
            }
        }
        for (index, a) in self.abilities.iter().enumerate() {
            let reference = |slot, mode| PlanRef {
                card: self.id.clone(),
                ability: Some(index),
                mode, slot,
            };
            let targets = |printed: &[PlanTarget], mode| printed.iter()
                .enumerate()
                .map(|(i, t)| {
                    let mut s = rules::target(t.zone, t.kind, t.relation, t.range.unwrap_or(Range::Anywhere));
                    s.exclude_source = t.exclude_source;
                    s.requires_magic = t.requires_magic;
                    s.subtype.clone_from(&t.subtype);
                    s.predicate = t
                        .filter
                        .as_ref()
                        .map(|_| TargetPredicate::Plan(reference(i, mode)));
                    s
                })
                .collect();
            let costs = a
                .costs
                .iter()
                .enumerate().map(|(i, cost)| match cost {
                    PlanCost::Secrecy {} | PlanCost::Influence { .. } | PlanCost::SacrificeAsset {} | PlanCost::SacrificeCharacters { .. } | PlanCost::BottomGrave { .. } | PlanCost::BottomSeals { .. } | PlanCost::AssetsX {} | PlanCost::ScoreSource { .. } | PlanCost::DiscardSource {} | PlanCost::RevealSource {} | PlanCost::RemoveRevival {} | PlanCost::RemoveTime { source: false, .. } | PlanCost::DiscardHand { filter: Some(_) } | PlanCost::SealCards { .. } | PlanCost::ExhaustAttachment { .. } | PlanCost::ExhaustCharacter { .. } => Cost::Plan(reference(i, None)),
                    PlanCost::DiscardHand { filter: None } => Cost::DiscardSelectedHandCard,
                    PlanCost::RemoveTime { source: true, .. } => Cost::RemoveOneTimeFromSource,
                    PlanCost::Assets { count } => Cost::Assets(*count),
                    PlanCost::Honor { count } => Cost::Honor(*count),
                    PlanCost::ExhaustSource {} => Cost::ExhaustSource,
                    PlanCost::SacrificeSource {} => Cost::SacrificeSource,
                })
                .collect();
            let ops = |printed: &[PlanOp], mode| printed.iter().enumerate().map(|(i, op)| match op {
                PlanOp::Shuffle { graveyard_and_self: true } => Op::ShuffleGraveyard { source: None },
                PlanOp::Discard { each_player: true, count, .. } => Op::ForEachLivingPlayer(vec![
                    Op::Discard { player: PlayerRef::Context, count: Some(*count), redraw: false, optional: false }]),
                PlanOp::Draw { each_player: true, count, .. } => Op::ForEachLivingPlayer(vec![
                    Op::Draw { player: PlayerRef::Context, count: count.unwrap_or(1), end: DeckEnd::Top }]),
                PlanOp::PlaceCharacter { from: PlaceFrom::EachHand, .. } => Op::ForEachLivingPlayerFromActor(vec![Op::Plan(reference(i, mode))]),
                PlanOp::AddSecrecy { each_player: true } | PlanOp::Search { spec: SearchSpec { each_player: true, .. } } | PlanOp::DiscardRedraw {} | PlanOp::Forecast { actor_only: false, .. } | PlanOp::EachPlayer { player: None, observed_player: false, .. } | PlanOp::Seal { each_player: true, .. } =>
                    Op::ForEachLivingPlayer(vec![Op::Plan(reference(i, mode))]),
                _ => Op::Plan(reference(i, mode)),
            }).collect();
            let event = match a.activation {
                Activation::RaidKill => Some(Event::RaidKill),
                Activation::HiddenAffected => Some(Event::HiddenAffected),
                Activation::HiddenThreat => Some(Event::HiddenThreat),
                Activation::ConditionMet => Some(Event::ConditionMet),
                Activation::GameStart => Some(Event::GameStart),
                Activation::EndStep => Some(Event::EndStep),
                Activation::EnterRegion => Some(Event::EnterRegion),
                Activation::Leave => Some(Event::Leave),
                Activation::PlanReached(_) => Some(Event::PlanReached),
                Activation::SecretAffected => Some(Event::SecretAffected),
                Activation::EnemyReady => Some(Event::PlanObserved),
                Activation::EnemyDraw => Some(Event::EnemyDraw),
                Activation::EnemyRumor => Some(Event::EnemyRumor),
                Activation::ShownAfter => Some(Event::ShownAfter),
                Activation::MysticEnd => Some(Event::MysticEnd),
                Activation::FirstMysticEnd => Some(Event::FirstMysticEnd),
                Activation::HostBlink => Some(Event::HostBlink),
                Activation::TimedDeath => Some(Event::TimedDeath),
                Activation::BeforeBattleDamage => Some(Event::BeforeBattleDamage),
                Activation::AfterBattle => Some(Event::AfterBattle),
                Activation::CombatWin => Some(Event::CombatWin),
                Activation::HostCombatWin => Some(Event::HostCombatWin),
                Activation::HostLeave => Some(Event::HostLeave),
                Activation::HostDeath => Some(Event::HostDeath),
                Activation::AnyMysticWin => Some(Event::PlayerMysticWin),
                Activation::GraveMysticWin | Activation::MysticWin => Some(Event::MysticContestWon),
                Activation::InvestigationWin | Activation::EnemyInvestigationWin | Activation::OwnInvestigationWin => Some(Event::InvestigationWin),
                Activation::RegionWon => Some(Event::RegionWon),
                Activation::HostSealed(_) => Some(Event::HostSealed),
                Activation::Sealed => Some(Event::Sealed),
                Activation::HostAction | Activation::RegionCharacterAction | Activation::PublicAction | Activation::GraveAction | Activation::Hand => None,
                Activation::Terror => Some(Event::BeforeCombat),
                Activation::Enter | Activation::CoreInZoneEnter => Some(Event::Enter),
                Activation::TaskWon => Some(Event::TaskWon),
                Activation::CoreInvoked | Activation::ScoredCoreInvoked => Some(Event::CoreInvoked),
                Activation::SelectedCore => Some(Event::SelectedCore),
                Activation::ScoredMysticWin => Some(Event::MysticContestWon),
                Activation::Observed(_) => Some(Event::PlanObserved),
                Activation::Death => Some(Event::Death),
                Activation::Reveal => Some(Event::Reveal),
                Activation::Prepare => Some(Event::Prepare),
                Activation::EnemyDiscardedSelf => Some(Event::EnemyDiscardedSelf),
                Activation::ReceiveDamage => Some(Event::ReceiveDamage),
                Activation::OwnDraw => Some(Event::OwnDraw),
                Activation::BeforeDraw => Some(Event::BeforeDraw),
                Activation::HostMarker => Some(Event::HostMarker),
                Activation::LocalRegionWon => Some(Event::LocalRegionWon),
                Activation::HostSpellTarget => Some(Event::HostSpellTarget),
                Activation::HostEnemyTargeted => Some(Event::HostEnemyTargeted),
                Activation::ArrivedInGrave => Some(Event::ArrivedInGrave),
                Activation::RivalEntered => Some(Event::RivalEntered),
                Activation::MarkedDeath => Some(Event::MarkedDeath),
                Activation::DiscardObserved => Some(Event::DiscardObserved),
                Activation::DiscardedToGrave => Some(Event::DiscardedToGrave),
                Activation::Play | Activation::Activate | Activation::Action => None,
            };
            let mut spec = rules::ability(&a.key, &a.label, a.timing, costs, targets(&a.targets, None), ops(&a.ops, None), event);
            spec.modes = a.modes.iter().enumerate().map(|(m, mode)| Mode {
                key: mode.key.clone(), label: mode.label.clone(), targets: targets(&mode.targets, Some(m)), ops: ops(&mode.ops, Some(m))
            }).collect();
            spec.response_policy = a.response_policy;
            spec.per_turn_limit = a.per_turn_limit;
            spec.play_only = matches!(a.activation, Activation::Play);
            spec.activation_only = matches!(a.activation, Activation::Activate | Activation::Hand | Activation::PublicAction | Activation::GraveAction | Activation::RegionCharacterAction | Activation::HostAction);
            d.abilities
                .insert(self.insert_at.unwrap_or(usize::from(self.attach_to.is_some() && !attach_on_entry)) + index, spec);
        }
    }
}

pub(crate) fn ability_plan(id: &str, key: &str) -> Option<&'static AbilityPlan> {
    plans().get(id)?.abilities.iter().find(|a| a.key == key)
}

pub(crate) fn grave_play_only(id: &str) -> bool {
    plans().get(id).is_some_and(|plan| plan.grave_play_only)
}

pub(crate) fn hand_ability(id: &str, key: &str) -> bool {
    ability_plan(id, key).is_some_and(|a| a.activation == Activation::Hand)
}

pub(crate) fn event_plan(id: &str, activation: Activation) -> Option<&'static AbilityPlan> {
    plans()
        .get(id)?
        .abilities
        .iter()
        .find(|a| a.activation == activation)
}

pub(crate) fn releases_at_death(c: &Card) -> bool {
    event_plan(&c.definition, Activation::Death).is_some_and(|a| a.ops.iter().any(|op| matches!(op, PlanOp::PlayOneSealed {})))
}

pub(crate) fn character_input(id: &str, action: &Action) -> RuleResult<()> {
    if let Some(CardPlan { character_input_error: Some(error), reveal_region, grants, .. }) = plans().get(id) {
        if *action
            != (Action {
                card_id: action.card_id.clone(),
                region: if action.kind == "reveal" && !*reveal_region { None } else { action.region },
                cost_selected: (matches!(action.kind.as_str(), "deploy" | "reveal")
                    && grants.iter().any(|g| matches!(g, Grant::RevealHandDiscount { .. } | Grant::SacrificePlayDiscount { .. })))
                    .then(|| action.cost_selected.clone()).flatten(),
                ..Action::new(&action.kind)
            })
        {
            return Err(error.clone());
        }
    }
    Ok(())
}

fn first_unmet_target(targets: &[PlanTarget], markers: u32) -> Option<usize> {
    targets.iter().position(|t| t.minimum_advancement.is_some_and(|n| markers < n))
}

pub(crate) fn active_targets<'a>(c: &Card, key: &str, slots: &'a [TargetSlotSpec]) -> &'a [TargetSlotSpec] {
    let end = ability_plan(&c.definition, key).and_then(|p| first_unmet_target(&p.targets, c.advancement_markers)).unwrap_or(slots.len());
    &slots[..end]
}

pub(crate) fn ability_input(c: &Card, action: &Action) -> RuleResult<()> {
    if let Some(card) = plans().get(&c.definition) {
        for a in &card.abilities {
            match (&a.input, &a.activation) {
                (Some(InputShape::Printed {}), on) if (action.kind == "play") == (*on == Activation::Play)
                    && action.ability_id.as_ref().is_none_or(|key| *key == a.key) => {
                    let selects = a.costs.iter().any(|c| matches!(c, PlanCost::Influence { .. } | PlanCost::SacrificeAsset {} | PlanCost::SacrificeCharacters { .. } | PlanCost::BottomGrave { .. } | PlanCost::BottomSeals { .. } | PlanCost::DiscardHand { .. } | PlanCost::RemoveTime { .. } | PlanCost::SealCards { .. } | PlanCost::ExhaustAttachment { .. } | PlanCost::ExhaustCharacter { .. }));
                    let mode = a.modes.iter().find(|m| Some(&m.key) == action.option.as_ref());
                    let slots = mode.map_or(&a.targets, |m| &m.targets);
                    let slots = &slots[..first_unmet_target(slots, c.advancement_markers).unwrap_or(slots.len())];
                    let multiple = slots.len() > 1;
                    if *action != (Action { card_id: action.card_id.clone(), ability_id: action.ability_id.clone(),
                        selected: (a.maximum_modes.is_some() || multiple || slots.iter().any(|t| t.range == Some(Range::ShooterRegion))).then(|| action.selected.clone()).flatten(),
                        target_id: (!multiple && slots.iter().any(|t| t.zone != Zone::Region)).then(|| action.target_id.clone()).flatten(),
                        region: (!multiple && slots.iter().any(|t| t.zone == Zone::Region)).then_some(action.region).flatten(),
                        amount: a.costs.iter().any(|c| matches!(c, PlanCost::AssetsX {} | PlanCost::ScoreSource { .. })).then_some(action.amount).flatten(),
                        option: mode.map(|m| m.key.clone()),
                        cost_selected: selects.then(|| action.cost_selected.clone()).flatten(), ..Action::new(&action.kind) }) {
                        return Err("该能力只接受印刷目标和费用".into());
                    }
                }
                (Some(InputShape::NoDeclaredTarget { error }), Activation::Play)
                    if action.kind == "play"
                        && (action.region.is_some() || action.target_id.is_some()) =>
                {
                    return Err(error.clone())
                }
                (Some(InputShape::SingleTarget { error }), Activation::Activate | Activation::Hand)
                    if action.kind == "activate"
                        && *action
                            != (Action {
                                card_id: action.card_id.clone(),
                                ability_id: action.ability_id.clone(),
                                target_id: action.target_id.clone(),
                                ..Action::new(&action.kind)
                            }) =>
                {
                    return Err(error.clone())
                }
                _ => {}
            }
        }
    }
    Ok(())
}

impl PlanFilter {
    fn scored_attachment(&self, subtypes: &[String]) -> bool {
        match self {
            Self::Kind { value } => *value == PrintedKind::Attachment,
            Self::Subtype { value, .. } => subtypes.contains(value),
            Self::Controlled {} => true,
            Self::All { items } => items.iter().all(|f| f.scored_attachment(subtypes)),
            Self::Any { items } => items.iter().any(|f| f.scored_attachment(subtypes)),
            Self::Not { item } => !item.scored_attachment(subtypes),
            _ => false,
        }
    }

    pub(crate) fn matches(&self, game: &Game, source: &Card, subject: &Card, actor_asset: bool) -> bool {
        let d = card(&subject.definition);
        let hidden = subject.face_down;
        let test = |f: &PlanFilter| f.matches(game, source, subject, actor_asset);
        match self {
            Self::All { items } => items.iter().all(test),
            Self::Any { items } => items.iter().any(test),
            Self::Not { item } => !test(item),
            Self::Kind { value } => {
                !hidden
                    && match value {
                        PrintedKind::Character => subject.is_character(),
                        PrintedKind::Task => crate::catalog::has_kind(d, "task"),
                        PrintedKind::Spell => d.kind == "spell",
                        PrintedKind::Attachment => crate::catalog::has_kind(d, "attachment"),
                    }
            }
            Self::Subtype { value, current } => !hidden && if *current {
                game.current_subtypes(subject).contains(value)
            } else {
                d.subtypes.contains(value)
            },
            Self::Subtitle { value } => !hidden && d.subtitle.as_ref() == Some(value),
            Self::Society { value } => !hidden && d.society == *value,
            Self::Name { value } => !hidden && subject.name() == value,
            Self::Id { value } => !hidden && d.id == *value,
            Self::Domain { value, current } => {
                let name = match value { Domain::Holy => "神圣", Domain::Stars => "星辰", Domain::Death => "死亡" };
                !hidden && (!current || !game.domains_suppressed(subject))
                    && (d.magic.contains(name) || *current && game.granted_domain(subject) == Some(name))
            }
            Self::Color { value } => !hidden && d.color == *value,
            Self::DefenseAtLeast { value } => !hidden && game.board(&subject.id).is_some_and(|(r,c)| game.defense(c,r) >= *value),
            Self::CostAtLeast { value } => !hidden && d.cost >= *value,
            Self::CostWithinSecrecy { extra } => !hidden && d.cost <= game.players[source.controller].society_zone.secrecy + extra,
            Self::CostAtMost { value } => !hidden && d.cost <= *value,
            Self::CostEquals { value } => !hidden && d.cost == *value,
            Self::Unique {} => !hidden && d.unique,
            Self::SecretPlan {} => crate::batch4_plans::secret(subject),
            Self::Hidden {} => hidden,
            Self::Owned {} => source.controller == subject.owner,
            Self::Enemy {} => game.is_enemy(source.controller, subject),
            Self::CostMoreThanControllerAssets {} => game.players.get(subject.controller)
                .is_some_and(|p| (card(&subject.definition).cost as usize) > p.assets.len()),
            Self::Exhausted {} => subject.exhausted,
            Self::Marked { markers } => markers.iter().any(|m| game.effective_marker_count(subject, *m) > 0),
            Self::Wounded {} => !hidden && game.effective_marker_count(subject, crate::batch4_markers::MarkerKind::Wound) > 0,
            Self::Controlled {} => source.controller == subject.controller,
            Self::This {} => source.id == subject.id,
            Self::OwnCore { in_task } => !hidden && !subject.face_down && subject.controller == source.controller
                && subject.owner == source.controller && game.selected_core_card(subject) && (!in_task
                    || game.board(&subject.id).is_some_and(|(r, _)| crate::catalog::has_kind(card(&game.regions[r].card.definition), "task"))),
            Self::Other {} => source.id != subject.id,
            Self::Spirit {} => game.current_spirit(subject),
            Self::FitsSourceHost {} => game.attachment_fits(subject, &source.id),
            Self::NoMagic {} => !hidden && game.current_magic_count(subject) == 0,
            Self::IconsAtMost { value } => game.board(&subject.id).is_some_and(|(r, c)| {
                let icons = game.current_icons(c, r);
                icons.investigation + icons.combat + icons.influence <= *value
            }),
            Self::CombatAtMostSource {} => game.board(&source.id).is_some_and(|(r, live)| {
                d.permanent_icons.combat + d.temporary_icons.combat <= game.colored_combat(live, r, true)
            }),
            Self::FewerPermanentCombat {} => !hidden && game.board(&source.id).is_some_and(|(r, live)| {
                game.current_permanent_combat(subject, r) < game.current_permanent_combat(live, r)
            }),
            Self::Renown {} => game.has_renown(subject),
            Self::Glory {} => game.has_combat_glory(subject),
            Self::CombatIcon { black_or_white } => !hidden && game.board(&subject.id).is_some_and(|(r,c)| {
                let (black, white, ordinary) = game.character_icon_parts(c, r);
                black.combat > 0 || white.combat > 0 || !black_or_white && ordinary.combat > 0
            }),
            Self::InvestigationIcon {} => !hidden && game.board(&subject.id).is_some_and(|(r, c)| game.has_investigation_icon(c, r)),
            Self::ActorAsset {} => actor_asset && !hidden,
        }
    }
}

impl ResolutionFrame {
    pub(crate) fn paid_assets(&self) -> u32 {
        let assets = self.already_paid.iter().find_map(|p| match p {
            crate::model::PaidCost::Assets(ids) => Some(ids.len()), _ => None,
        }).unwrap();
        (assets + self.resource_payments.iter().map(|p| p.credits.len()).sum::<usize>()) as u32
    }
}

impl Entity {
    pub(crate) fn id(self, f: &ResolutionFrame) -> &str {
        match self {
            Self::Host {} => f.source.attachment_host_instance.as_deref().unwrap(),
            Self::Observed {} => f.source.observed_instance.as_deref().unwrap(),
            Self::Source {} => &f.source.card.id,
            Self::Target { slot } => &f.targets[slot].id,
        }
    }
}
impl Game {
    pub(crate) fn plan_cost_cards<'a>(
        &'a self,
        cost: &PlanCost,
        actor: usize,
        source: &SourceSnapshot,
    ) -> Vec<&'a Card> {
        match cost {
            PlanCost::SacrificeCharacters { filter, .. } => self.in_play_cards().into_iter().map(|(_, c)| c)
                .filter(|c| c.controller == actor && !c.face_down && c.is_character() && !self.text_rules(c).traits.eternal && filter.matches(self, &source.card, c, false)).collect(),
            PlanCost::SacrificeAsset {} => self.players[actor].assets.iter().filter(|c| c.id != source.card.id).collect(),
            PlanCost::DiscardHand { filter: Some(filter) } => self.players[actor].hand.iter().filter(|c| filter.matches(self, &source.card, c, false)).collect(),
            PlanCost::BottomGrave { filter } => self.bq095_reference_cards(&source.card).iter()
                .filter(|c| filter.matches(self, &source.card, c, false)).collect(),
            PlanCost::BottomSeals { shuffle_named, .. } => self.sealed_cards.iter()
                .filter(|s| s.host_id == format!("society:p{actor}") && shuffle_named.as_ref()
                    .is_none_or(|name| !s.card.face_down && card(&s.card.definition).name == *name)).map(|s| &s.card).collect(),
            PlanCost::SealCards {
                from: CostZone::Hand, subtype, ..
            } => self.players[actor].hand.iter().filter(|c| subtype.as_ref().is_none_or(|s| card(&c.definition).subtypes.contains(s))).collect(),
            PlanCost::SealCards {
                from: CostZone::Graveyard,
                ..
            } => self.bq095_reference_cards(&source.card).iter().collect(),
            PlanCost::ExhaustAttachment { name } => self.attachments.iter().map(|a| &a.card)
                .filter(|c| c.controller == actor && !c.exhausted && name.as_ref().is_none_or(|name| !c.face_down && c.name() == name)).collect(),
            PlanCost::ExhaustCharacter {
                seats: CostSeats::Actor,
                local,
                name, subtype, renown, ..
            } => self
                .in_play_cards()
                .into_iter()
                .filter(|(r, c)| {
                    !c.face_down
                        && !c.exhausted
                        && c.is_character()
                        && name.as_ref().is_none_or(|name| c.name() == name)
                        && (!renown || self.has_renown(c))
                        && (!local || *r == source.region)
                        && c.controller == actor
                        && subtype
                            .as_ref()
                            .is_none_or(|s| self.current_subtypes(c).contains(s))
                })
                .map(|(_, c)| c)
                .collect(),
            _ => vec![],
        }
    }

    pub(crate) fn time_cost_options(&self, actor: usize, include_hidden: bool) -> Vec<crate::model::ChoiceOption> {
        self.in_play_cards()
            .into_iter()
            .filter(|(_, c)| c.controller == actor && (include_hidden || !c.face_down))
            .flat_map(|(_, c)| {
                (0..c.time_markers).map(move |i| crate::model::ChoiceOption {
                    id: format!("{}:{i}", c.id),
                    label: format!("{} · 时间 {}", if c.face_down { "暗藏牌" } else { c.name().as_str() }, i + 1),
                    card: None,
                })
            })
            .collect()
    }

    pub(crate) fn pay_plan_cost(
        &mut self,
        actor: usize,
        source: &SourceSnapshot,
        cost: &PlanCost,
        a: &Action,
    ) -> RuleResult<crate::model::PaidCost> {
        use crate::model::PaidCost;
        if let PlanCost::ScoreSource { remove, minimum } = cost {
            let amount = a.amount.ok_or("请选择移除的标志数量")?;
            let id = &source.card.id;
            let c = self.board_mut(id).unwrap();
            if !(*minimum..=remove.count(c)).contains(&amount) { return Err("移除的标志数量超出可支付范围".into()); }
            *remove.field(c) -= amount;
            let (_, c) = self.leave_in_play(id).unwrap();
            let c = self.reset_zone_card(c);
            self.score_plan_card(actor, c);
            return Ok(PaidCost::ScoredSource { instance: id.clone(), removed: amount });
        }
        if matches!(cost, PlanCost::AssetsX {}) {
            return self.capture_money(actor, a.amount.ok_or("请选择支付的X")?, PaidCost::Assets);
        }
        if matches!(cost, PlanCost::RemoveRevival {}) {
            let n = &mut self.players[actor].society_zone.revival;
            if *n == 0 { return Err("需要一个复苏标志".into()); }
            *n -= 1;
            return Ok(PaidCost::RemovedRevival);
        }
        if matches!(cost, PlanCost::Secrecy {}) {
            let n = &mut self.players[actor].society_zone.secrecy;
            *n = n.checked_sub(1).ok_or("需要一个隐秘标志")?;
            return Ok(PaidCost::RemovedSecrecy);
        }
        if matches!(cost, PlanCost::RevealSource {}) {
            self.note(format!("{} 展示手牌 {}", crate::model::player_id(actor), card(&source.card.definition).name));
            return Ok(PaidCost::RevealedSource);
        }
        if matches!(cost, PlanCost::DiscardSource {}) {
            return self.discard_hand_card(actor, &source.card.id);
        }
        let selected = a.cost_selected.as_deref().ok_or("请选择支付对象")?;
        if selected.iter().collect::<std::collections::BTreeSet<_>>().len() != selected.len() {
            return Err("不能重复选择同一费用".into());
        }
        if let PlanCost::Influence { count } = cost {
            let options = self.influence_options(actor, *count);
            if selected.len() != *count || selected.iter().any(|id| !options.iter().any(|o| &o.id == id)) {
                return Err("须选足本队势力".into());
            }
            self.spend_influence(actor, selected);
            return Ok(PaidCost::RemovedInfluence(selected.to_vec()));
        }
        if let PlanCost::RemoveTime { count, .. } = cost {
            let options = self.time_cost_options(actor, count.is_some());
            if count.is_some_and(|n| selected.len() != n) || !selected.iter().all(|id| options.iter().any(|o| &o.id == id)) {
                return Err("请选择规定数量的本方时间标志".into());
            }
            for token in selected {
                let (id, _) = token.rsplit_once(':').unwrap();
                let c = self.board_mut(id).unwrap();
                let before = c.time_markers;
                c.time_markers -= 1;
                self.record_board_marker_write(id, crate::batch4_markers::MarkerKind::Time, before);
            }
            return Ok(PaidCost::RemovedTimeCount(selected.len() as u32));
        }
        let count = if let PlanCost::SealCards { count, .. } | PlanCost::BottomSeals { count, .. } | PlanCost::SacrificeCharacters { count: Some(count), .. } | PlanCost::ExhaustCharacter { count: Some(count), .. } = cost {
            *count
        } else {
            1
        };
        let candidates = self.plan_cost_cards(cost, actor, source);
        let discount = matches!(cost, PlanCost::ExhaustCharacter { discount_each: true, .. });
        let optional = matches!(cost, PlanCost::ExhaustCharacter { optional: true, .. });
        if (!discount && !matches!(cost, PlanCost::SacrificeCharacters { count: None, .. }) && (selected.len() > count || (!optional && selected.len() < count))) || !selected.iter().all(|id| candidates.iter().any(|c| &c.id == id)) {
            return Err("所选对象不满足本能力的支付条件".into());
        }
        if let PlanCost::SacrificeCharacters { capture_region, .. } = cost {
            let receipt = if *capture_region {
                let r = self.board(&selected[0]).unwrap().0;
                PaidCost::SacrificedAt { region: r, instance: self.regions[r].card.id.clone() }
            } else { PaidCost::SacrificedCharacters(selected.to_vec()) };
            let deaths = selected.iter().map(|id| {
                let (region, c) = self.in_play(id).unwrap();
                (id.clone(), crate::model::RemovalCause::Sacrifice, self.source_snapshot(c, region))
            }).collect();
            self.destroy_wave_as(actor, deaths);
            Ok(receipt)
        } else if matches!(cost, PlanCost::SacrificeAsset {}) {
            let c = self.take_play_asset(actor, &selected[0]);
            let paid = PaidCost::SacrificedAsset { instance: c.id.clone(), printed_cost: card(&c.definition).cost };
            let c = self.reset_zone_card(c);
            self.commit_owner_grave(c, None);
            Ok(paid)
        } else if matches!(cost, PlanCost::DiscardHand { .. }) {
            self.discard_hand_card(actor, &selected[0])
        } else if matches!(cost, PlanCost::BottomGrave { .. }) {
            let c = self.bq095_take_reference(&source.card, &selected[0])?;
            let mut c = self.reset_zone_card(c);
            c.controller = actor;
            self.players[actor].deck.push(c);
            Ok(PaidCost::BottomGrave(selected[0].clone()))
        } else if let PlanCost::BottomSeals { shuffle_named, .. } = cost {
            for id in selected {
                let c = self.take_sealed(id);
                let mut c = self.reset_zone_card(c);
                if shuffle_named.is_some() {
                    let owner = c.owner;
                    self.players[owner].deck.push(c);
                    self.shuffle_player(owner);
                } else {
                    c.controller = actor;
                    self.players[actor].deck.push(c);
                }
            }
            Ok(PaidCost::BottomSeals(selected.to_vec()))
        } else if let PlanCost::SealCards { from, on_source, .. } = cost {
            let host = if *on_source { source.card.id.clone() } else { format!("society:p{actor}") };
            for id in selected {
                let c = match from {
                    CostZone::Hand => self.remove_hand(actor, id)?,
                    CostZone::Graveyard => self.bq095_take_reference(&source.card, id)?,
                };
                self.seal_card_on_valid_host(c, actor, &host);
            }
            Ok(PaidCost::SealedCards(selected.to_vec()))
        } else if discount || optional || count > 1 {
            for id in selected { self.set_exhausted(id, true); }
            Ok(PaidCost::ExhaustedCharacters(selected.to_vec()))
        } else {
            self.set_exhausted(&selected[0], true);
            Ok(PaidCost::Exhausted(selected[0].clone()))
        }
    }

    pub(crate) fn plan_observers(&self, event: ObservedEvent, subject: &Card, host_id: Option<&str>, native: bool) -> Vec<Declaration> {
        let mut declarations = Vec::new();
        let host = host_id.and_then(|id| self.in_play(id).map(|(_, c)| c));
        let on_board = self.in_play_cards().into_iter().map(|(r,c)| (r,c,false));
        // An explicit self-sealed trigger reads the card's last face and controller.
        let departing = (event == ObservedEvent::Sealed && !subject.face_down).then_some((None, subject, true));
        let societies = self.players.iter().filter(|p| !p.eliminated).filter_map(|p| p.society_zone.card.as_ref()).map(|c| (None, c, false));
        for (region, observer, departed) in on_board.chain(societies).chain(departing) {
            if observer.controller == crate::encounter::INDEPENDENT { continue; }
            let Some(plan) = plans().get(&observer.definition) else { continue };
            for ability in &self.text_rules(observer).abilities {
                if ability.event != Some(Event::PlanObserved) { continue; }
                let printed = ability_plan(&plan.id, &ability.key);
                let on = if native {
                    plan.fragment.as_ref().filter(|p| p.key == ability.key).and_then(|p| p.activation.as_ref())
                } else { printed.map(|a| &a.activation) };
                let Some(Activation::Observed(events)) = on else { continue };
                if !events.iter().any(|e| e.event == event && e.while_hidden == observer.face_down
                    && (!e.while_hidden || self.may_reveal_hidden(observer))
                    && (!departed || matches!(e.subject, PlanFilter::This {}))
                    && (!e.local || self.board(&subject.id).is_some_and(|(r, _)| Some(r) == region))
                    && e.subject.matches(self, observer, subject, false)
                    && (!e.own_society_host || host_id.and_then(|id| self.society_host_seat(id)) == Some(observer.controller))
                    && e.host.as_ref().is_none_or(|f| host.is_some_and(|h| f.matches(self, observer, h, false)))) { continue; }
                let region = if event == ObservedEvent::EnterRegion && plan.capture_region { self.board(&subject.id).map(|(r, _)| r) } else { region };
                let mut source = self.source_snapshot(observer, region);
                if self.turn_limit_reached(&source, ability, &ability.key) { continue; }
                if event == ObservedEvent::Sealed && printed.is_some_and(|p| p.ops.iter().any(|op| matches!(op, PlanOp::Apply { effects, .. } if effects.iter().any(|e| matches!(e, Effect::Exhaust { entity: Entity::Host {}, .. }))))) {
                    source.attachment_host_instance = host.map(|c| c.id.clone());
                }
                if matches!(event, ObservedEvent::Death | ObservedEvent::PlayFromHand | ObservedEvent::Move | ObservedEvent::Enter) || printed.is_some_and(|p| p.ops.iter().any(|op|
                    matches!(op, PlanOp::Apply { effects, .. } if effects.iter().any(|e|
                        matches!(e, Effect::UntilTurnEnd {entity: TurnRecipients::One(Entity::Observed {}), ..}))))) {
                    source.observed_instance = Some(subject.id.clone());
                }
                if printed.and_then(|p| p.condition.as_ref()).is_some_and(|c| !self.plan_condition(c, observer.controller, &source, None)) { continue; }
                let mut ability = ability.clone();
                if !native { ability.observed_subject = Some(subject.id.clone()); }
                declarations.push(Declaration { actor: observer.controller, source, ability });
            }
        }
        declarations
    }

    pub(crate) fn emit_plan_step(
        &mut self,
        activation: Activation,
        event: Event,
        amount: Option<u32>,
        included: impl Fn(usize) -> bool,
    ) {
        let mut sources = self
            .in_play_cards()
            .into_iter()
            .filter(|(_, c)| {
                !c.face_down
                    && included(c.controller)
                    && plans()
                        .get(&c.definition)
                        .is_some_and(|p| p.abilities.iter().any(|a| a.activation == activation))
            })
            .map(|(region, c)| self.source_snapshot(c, region))
            .collect::<Vec<_>>();
        let scored = match activation {
            Activation::MysticWin => Some(Activation::ScoredMysticWin),
            Activation::CoreInvoked => Some(Activation::ScoredCoreInvoked),
            _ => None,
        };
        if let Some(scored) = scored {
            for player in self.players.iter().filter(|p| included(p.seat)) {
                sources.extend(player.score_cards.iter().filter(|c| plans().get(&c.definition)
                    .is_some_and(|p| p.abilities.iter().any(|a| a.activation == scored))).map(|c| self.source_snapshot(c, None)));
            }
        }
        if activation == Activation::MysticWin {
            for seat in (0..self.players.len()).filter(|s| included(*s)) {
                sources.extend(
                    self.bq095_self_grave_sources(seat)
                        .into_iter()
                        .filter(|c| event_plan(&c.definition, Activation::GraveMysticWin).is_some())
                        .map(|c| self.source_snapshot(c, None)),
                );
            }
        }
        for mut source in sources {
            if let Some(amount) = amount {
                let plan = event_plan(&source.card.definition, Activation::OwnDraw).unwrap();
                if plan.ops.iter().any(|op| matches!(op, PlanOp::Apply { effects, .. } if effects.iter().any(|e| matches!(e, Effect::PlaceInfluence { amount: PlanQuantity::EventAmount {}, .. })))) {
                    source.event_amount = Some(amount);
                }
            }
            self.emit_event(source.card.controller, source, event);
        }
    }

    pub(crate) fn queue_observed_plan(&mut self, mut source: SourceSnapshot, event: Event, subject: &str) {
        source.observed_instance = Some(subject.into());
        for ability in self.text_rules(&source.card).abilities.iter().filter(|a| a.event == Some(event)) {
            let mut ability = ability.clone();
            ability.observed_subject = Some(subject.into());
            self.effects.push_back(crate::model::Effect::Declare { declaration: Declaration { actor: source.card.controller, source: source.clone(), ability } });
        }
    }

    pub(crate) fn set_exhausted(&mut self, id: &str, exhausted: bool) -> bool {
        let Some(c) = self.ability_source_mut(id) else { return false };
        if c.exhausted == exhausted { return false; }
        c.exhausted = exhausted;
        if exhausted && !c.face_down && c.is_character() {
            let subject = c.clone();
            self.observe_plan_event(ObservedEvent::Exhaust, &subject);
        }
        true
    }

    pub(crate) fn orient_card(&mut self, actor: usize, id: &str, exhaust: bool) -> bool {
        use crate::model::Effect as Queued;
        if exhaust { return self.set_exhausted(id, true); }
        let Some((_, subject)) = self.in_play(id) else { return self.set_exhausted(id, false) };
        if !subject.exhausted { return false; }
        let observers: Vec<_> = self.attachments.iter().filter(|a| !subject.face_down && subject.is_character()
            && !a.card.face_down && self.is_enemy(actor, &a.card) && !self.text_blanked(&a.card))
            .filter_map(|a| event_plan(&a.card.definition, Activation::EnemyReady).map(|plan| {
                let ability = rules::definition(&a.card.definition).abilities.iter().find(|p| p.key == plan.key).unwrap().clone();
                (self.source_snapshot(&a.card, self.attachment_region(a)), ability)
            })).collect();
        if observers.is_empty() { return self.set_exhausted(id, false); }
        let attempt = self.id();
        self.effects.push_front(Queued::FinishReady { attempt: attempt.clone(), actor, target: id.into(), allowed: true });
        for (mut source, ability) in observers.into_iter().rev() {
            source.observed_instance = Some(attempt.clone());
            self.effects.push_front(Queued::Declare { declaration: Declaration { actor: source.card.controller, source, ability } });
        }
        true
    }

    pub(crate) fn cancel_ready(&mut self, id: &str) {
        for e in &mut self.effects {
            if let crate::model::Effect::FinishReady { attempt, allowed, .. } = e {
                if attempt == id { *allowed = false; }
            }
        }
    }

    pub(crate) fn observe_plan_event(&mut self, event: ObservedEvent, subject: &Card) {
        let declarations = self.plan_observers(event, subject, None, false);
        self.effects.extend(declarations.into_iter().map(|declaration| crate::model::Effect::Declare { declaration }));
    }

    pub(crate) fn paid_reveal_restriction(&self, hidden: &Card) -> Option<&'static str> {
        if rules::definition(&hidden.definition).modifiers.iter().any(|m| matches!(m,
            StaticModifier::Prohibit(Prohibition::PaidReveal { affected: Affected::Source, unless: None }))) {
            return Some("此暗藏者不能付费现身");
        }
        self.regions.iter().flat_map(|r| &r.cards).filter(|c| !c.face_down).any(|source| {
            self.text_rules(source).modifiers.iter().any(|modifier| match modifier {
                StaticModifier::Prohibit(Prohibition::PaidReveal {
                    affected: Affected::EnemyHidden, unless: Some(Exception::EnemyActionStep),
                }) => self.is_enemy(source.controller, hidden)
                    && self.window != Some(crate::model::Window::Action(self.team(hidden.controller))),
                _ => false,
            })
        }).then_some("此暗藏者只能在本队的行动步骤付费翻面")
    }

    pub(crate) fn region_turn_rule(&self, region: usize, rule: RegionContestRule) -> bool {
        self.turn_attribute_modifiers.iter().any(|m| m.expires_turn == self.turn
            && m.target_instance == self.regions[region].card.id && m.region_rule == Some(rule))
    }

    pub(crate) fn skips_contest(&self, region: usize, contest: usize) -> bool {
        let district = &self.regions[region];
        match contest {
            0 => district.cards.iter().chain(self.attachments.iter()
                .filter(|a| a.host_id == district.card.id).map(|a| &a.card))
                .any(|c| !c.face_down && self.text_rules(c).modifiers.iter().any(|m| matches!(m,
                    StaticModifier::Prohibit(Prohibition::Investigation { source_ready }) if !source_ready || !c.exhausted))) || self.sealed_cards.iter().any(|s| s.host_id == district.card.id && !s.card.face_down && rules::definition(&s.card.definition).modifiers.iter().any(|m| matches!(m, StaticModifier::Prohibit(Prohibition::SealedInvestigation {})))),
            1 => self.region_turn_rule(region, RegionContestRule::SkipCombat) || self.players.iter().filter(|p| !p.eliminated)
                .filter_map(|p| p.society_zone.card.as_ref()).any(|s| self.text_rules(s).modifiers.iter().any(|m|
                    matches!(m, StaticModifier::Prohibit(Prohibition::Combat { subtype, condition })
                        if self.current_subtypes(&district.card).contains(subtype) && self.plan_condition(condition, s.controller, &self.source_snapshot(s, None), None)))),

            _ => false,
        }
    }

    pub(crate) fn bury_stack_card(&mut self, index: usize) {
        let item = self.stack.remove(index);
        if let Some(frame) = &item.frame { self.cancel_pregrave_frame(frame); }
        let Some(c) = item.card else { return; };
        if !self.players[c.owner].eliminated {
            let c = self.fresh(c);
            self.commit_owner_grave(c, None);
        }
    }

    pub(crate) fn granted_actions<'a>(&'a self, c: &'a Card, region: usize) -> impl Iterator<Item = (&'a Card, &'static AbilityPlan)> {
        let district = &self.regions[region].card;
        event_plan(&district.definition, Activation::RegionCharacterAction).map(|a| (district, a)).into_iter()
            .chain(self.attachments.iter().filter(move |a| a.host_id == c.id && !a.card.face_down)
                .filter_map(|a| event_plan(&a.card.definition, Activation::HostAction)
                    .filter(|_| !self.text_blanked(&a.card)).map(|p| (&a.card, p))))
            .filter(move |_| !c.face_down && c.is_character())
    }

    fn source_region_now(&self, source: &SourceSnapshot) -> Option<usize> {
        self.board(&source.card.id)
            .filter(|(_, c)| !c.face_down && c.definition == source.card.definition)
            .map(|(r, _)| r)
    }
    fn effect_region(&self, region: EffectRegion, frame: &ResolutionFrame) -> Option<usize> {
        match region {
            EffectRegion::Context(r) => self.plan_region(r, &frame.source, frame.chosen_region),
            EffectRegion::Target { target } => frame.targets[target].public.region,
        }
    }
    pub(crate) fn plan_region(
        &self,
        region: Region,
        source: &SourceSnapshot,
        chosen: Option<usize>,
    ) -> Option<usize> {
        match region {
            Region::CurrentSource => self.source_region_now(source),
            Region::Chosen => chosen,
            Region::Original => self.original_region(source),
        }
    }
    pub(crate) fn plan_condition(
        &self,
        cond: &PlanCondition,
        actor: usize,
        source: &SourceSnapshot,
        chosen: Option<usize>,
    ) -> bool {
        match cond {
            PlanCondition::Any { conditions } => conditions.iter().any(|c| self.plan_condition(c, actor, source, chosen)),
            PlanCondition::PrepareStep {} => self.window == Some(crate::model::Window::Prepare),
            PlanCondition::SecrecyAtLeast { count } => self.players[actor].society_zone.secrecy >= *count,
            PlanCondition::MoreHandThanEnemies {} => self.players.iter().filter(|p| !p.eliminated && self.team(p.seat) != self.team(actor))
                .all(|p| self.players[actor].hand.len() > p.hand.len()),
            PlanCondition::NamedSeal { name, on_society } => if *on_society {
                self.has_named_seal(&format!("society:p{actor}"), name)
            } else { self.has_named_seal(&source.card.id, name) },
            PlanCondition::ControlsIndustry {} => self.attachments.iter().any(|a| !a.card.face_down
                && a.card.controller == actor && crate::attachment::scarab_industry(&a.card)
                && self.attachment_host_valid(a)),
            PlanCondition::HandAtLeast { count } => self.players[actor].hand.len() >= *count,
            PlanCondition::OwnSociety { id, unless } => self.players[actor].society_zone.card.as_ref().is_some_and(|c| c.definition == *id) != *unless,
            PlanCondition::GraveAtLeast { count } => self.bq095_reference_cards(&source.card).len() >= *count,
            PlanCondition::WonMysticThisTurn {} => self.mystic_history.iter().any(|o| o.turn == self.turn
                && o.winner_team == Some(self.team(actor)) && o.participants.contains(&actor)),
            PlanCondition::OwnSocietyHost {} => source.attachment_host_instance.as_deref().and_then(|id| self.society_host_seat(id)) == Some(actor),
            PlanCondition::LossControl {} => self.players[actor].society_zone.loss_control > 0,
            PlanCondition::CharacterLeftOwnGrave {} => self.character_left_grave[actor],
            PlanCondition::LocalControlled { filter } => self.source_region_now(source).is_some_and(|r|
                self.in_play_cards().into_iter().any(|(region, c)| region == Some(r) && c.controller == actor
                    && !c.face_down && filter.matches(self, &source.card, c, false))),
            PlanCondition::LocalEnemy { filter } => source.region.is_some_and(|r| self.in_play_cards().iter().any(|(region, c)|
                *region == Some(r) && self.is_enemy(actor,c) && !crate::batch4_plans::is_plan(c) && (c.face_down || c.is_character()) && filter.matches(self,&source.card,c,false))),
            PlanCondition::RegionDestroyed {} => source.region.is_some_and(|r| self.regions[r].destroyed),
            PlanCondition::RegionSubtype { value } => source.region.is_some_and(|r| self.current_subtypes(&self.regions[r].card).contains(value)),
            PlanCondition::RegionAttachment { subtype } => source.region.is_some_and(|r| self.attachments.iter()
                .any(|a| !a.card.face_down && a.host_id == self.regions[r].card.id && self.current_subtypes(&a.card).contains(subtype))),
            PlanCondition::LocalSubtype { value } => source.region.is_some_and(|r| self.current_subtypes(&self.regions[r].card).contains(value)
                || self.in_play_cards().iter().any(|(region, c)| *region == Some(r) && !c.face_down && self.current_subtypes(c).contains(value))),
            PlanCondition::SourceSeals { minimum } => self.sealed_cards.iter().filter(|s| s.host_id == source.card.id).count() >= *minimum,
            PlanCondition::HigherSecrecy {} => {
                let level = |p: &crate::model::Player| i64::from(p.society_zone.secrecy) - i64::from(p.society_zone.exposure);
                self.players.iter().filter(|p| !p.eliminated && self.team(p.seat) != self.team(actor))
                    .all(|p| level(&self.players[actor]) > level(p))
            }
            PlanCondition::All { conditions } => conditions.iter().all(|c| self.plan_condition(c, actor, source, chosen)),
            PlanCondition::Initiative {} => self.team(actor) == self.first_team,
            PlanCondition::Exposure {} => self.players.get(actor).is_some_and(|p| p.society_zone.exposure > 0),
            PlanCondition::NoCharacters {} => !self.in_play_cards().iter().any(|(_, c)| !c.face_down && c.is_character()),
            PlanCondition::BehindInScore {} => {
                let scores = self.team_scores();
                scores[self.team(actor)] < scores[1-self.team(actor)]
            }
            PlanCondition::MoreCombatIcons {} => {
                let mut own = 0;
                let mut enemy = 0;
                for (r, c) in self.in_play_cards() {
                    if let Some(region) = r.filter(|_| !c.face_down && c.is_character()) {
                        if c.controller == actor { own += self.colored_combat(c, region, true); }
                        else if self.is_enemy(actor, c) { enemy += self.colored_combat(c, region, true); }
                    }
                }
                own > enemy
            }
            PlanCondition::NoExposure {} => self.players[actor].society_zone.exposure == 0,
            PlanCondition::Secrecy {} => self.players.get(actor).is_some_and(|p| p.society_zone.secrecy > 0),
            PlanCondition::SocietySealedThisTurn {} => self.society_sealed_this_turn.as_ref().is_some_and(|s| s.contains(&actor)),
            PlanCondition::CharacterHost {} => source.attachment_host_instance.as_deref()
                .and_then(|id| self.board(id)).is_some_and(|(_, c)| !c.face_down && c.is_character()),
            PlanCondition::AssetColor { value, minimum } => self.players[actor].assets.iter().filter(|c| card(&c.definition).color == *value).count() >= minimum.unwrap_or(1),
            PlanCondition::AssetDomain { value, minimum } => self.actor_has_asset_domain(actor, value, *minimum),
            PlanCondition::AttachedSubtype { value } => self.attachments.iter().any(|a| a.host_id == source.card.id && !a.card.face_down && value.as_ref().is_none_or(|s| self.current_subtypes(&a.card).contains(s))),
            PlanCondition::ResourcesAtLeast { count } => self.resources(actor) >= *count,
            PlanCondition::SourceReady {} => self
                .ability_source(&source.card.id)
                .is_some_and(|(_, c)| c.controller == actor && !c.face_down && !c.exhausted),
            PlanCondition::RegionHasInfluence { region, minimum } => self
                .plan_region(*region, source, chosen)
                .is_some_and(|r| self.region_influence(&self.regions[r])[self.team(actor)] >= *minimum),
            PlanCondition::EnemiesOutnumberActor {} => {
                let (own, enemy) = (0..self.regions.len()).flat_map(|r| self.region_characters(r)).filter(|c| !c.face_down)
                    .fold((0, 0), |(own, enemy), c| (own + usize::from(c.controller == actor),
                        enemy + usize::from(self.is_enemy(actor, c))));
                enemy > own
            }
            PlanCondition::EnemyHandAtMost { count } => self.players.iter().any(|p| {
                !p.eliminated && self.team(p.seat) != self.team(actor) && p.hand.len() <= *count
            }),
            PlanCondition::ControlAtLeast { count, filter } => self.controlled_count(&source.card, actor, filter, false) >= *count,
            PlanCondition::SourceAlive {} => self.source_region_now(source).is_some(),
            PlanCondition::SourceInPlay {} => self.in_play(&source.card.id).is_some(),
            PlanCondition::SourceSubtype { value } => self.board(&source.card.id)
                .is_some_and(|(_, c)| self.current_subtypes(c).contains(value)),
        }
    }
    pub(crate) fn controlled_count(&self, source: &Card, actor: usize, filter: &PlanFilter, other: bool) -> usize {
        self.in_play_cards().into_iter().map(|(_, c)| c).filter(|c| c.controller == actor
            && (!other || c.id != source.id) && filter.matches(self, source, c, false)).count()
            + self.players[actor].score_cards.iter().filter(|c| crate::plan_continuous::grants(c).iter().any(|g|
                matches!(g, Grant::ScoredAttachment { subtypes } if filter.scored_attachment(subtypes)))).count()
    }

    pub(crate) fn defense_and_shown_bonus(&self, c: &Card) -> u32 {
        crate::plan_continuous::grants(c).iter().find_map(|g| match g {
            Grant::DefenseAndShownPerOther { filter } if !c.face_down && !self.text_blanked(c) =>
                Some(self.controlled_count(c, c.controller, filter, true) as u32),
            _ => None,
        }).unwrap_or(0)
    }

    pub(crate) fn society_face_changed(&mut self, actor: usize, previous: &str) {
        let sources = self.regions.iter().enumerate().flat_map(|(r, region)| region.cards.iter().map(move |c| (r, c)))
            .filter(|(_, c)| c.controller == actor && !c.face_down && event_plan(&c.definition, Activation::ConditionMet)
                .is_some_and(|a| matches!(&a.condition, Some(PlanCondition::OwnSociety { id, unless: true }) if id == previous)))
            .map(|(r,c)| self.source_snapshot(c, Some(r))).collect::<Vec<_>>();
        for source in sources { self.emit_event(actor, source, Event::ConditionMet); }
    }

    pub(crate) fn observe_draw(&mut self, seat: usize, count: usize) {
        let mut observers = Vec::new();
        for (region, c) in self.in_play_cards().into_iter().filter(|(_, c)| !c.face_down && self.is_enemy(seat, c)) {
            for a in self.text_rules(c).abilities.iter().filter(|a| a.event == Some(Event::EnemyDraw)) {
                let source = self.source_snapshot(c, region);
                if ability_plan(&c.definition, &a.key).unwrap().condition.as_ref().is_some_and(|cond|
                    !self.plan_condition(cond, c.controller, &source, None)) { continue; }
                let mut ability = a.clone();
                for op in &mut ability.ops {
                    if matches!(op, Op::Plan(p) if matches!(p.op(), PlanOp::Draw { observed_count: true, .. })) {
                        *op = Op::Draw { player: PlayerRef::Actor, count, end: DeckEnd::Top };
                    }
                }
                observers.push(Declaration { actor: c.controller, source, ability });
            }
        }
        self.effects.extend(observers.into_iter().map(|declaration| crate::model::Effect::Declare { declaration }));
    }

    fn score_plan_card(&mut self, actor: usize, mut c: Card) {
        c.controller = actor;
        self.players[actor].score_cards.push(c);
        self.check_win();
    }

    pub(crate) fn plan_effects(&mut self, f: &ResolutionFrame, effects: &[Effect]) -> RuleResult<()> {
        for effect in effects {
            match effect {
                Effect::Move { entity: MoveEntities::Group(MoveGroup::TurnDeaths { filter }), .. } => {
                    let dead: Vec<_> = self.region_deaths.iter().flatten().map(|(_, d)| (d.owner, d.instance.clone())).collect();
                    for (owner, instance) in dead {
                        if let Some(i) = self.players.get(owner).and_then(|p| p.graveyard.iter().position(|c|
                            c.id == instance && filter.matches(self, &f.source.card, c, false))) {
                            let c = self.take_grave_observed(owner, i);
                            let c = self.reset_zone_card(c);
                            self.players[owner].hand.push(c);
                        }
                    }
                }
                Effect::Move { entity: MoveEntities::Group(MoveGroup::Graveyard { filter }), .. } => {
                    let ids: Vec<_> = self.bq095_reference_cards(&f.source.card).iter()
                        .filter(|c| filter.matches(self, &f.source.card, c, false)).map(|c| c.id.clone()).collect();
                    for id in ids {
                        let c = self.bq095_take_reference(&f.source.card, &id)?;
                        let mut c = self.reset_zone_card(c);
                        c.controller = f.actor;
                        self.players[f.actor].hand.push(c);
                    }
                }
                Effect::Move { entity: MoveEntities::Group(MoveGroup::OtherRegionCharacters), .. } => {
                    let ids = (0..self.regions.len()).filter(|r| Some(*r) != f.source.region)
                        .flat_map(|r| self.region_attachment_cards(r).chain(&self.regions[r].cards))
                        .filter(|c| !c.face_down && c.is_character())
                        .map(|c| c.id.clone()).collect::<Vec<_>>();
                    for id in ids { self.return_hand(&id); }
                }
                Effect::Move { entity: MoveEntities::Group(MoveGroup::ChosenRegionOccupants), .. } => {
                    let r = f.chosen_region.unwrap();
                    let ids: Vec<_> = self.region_attachment_cards(r).chain(&self.regions[r].cards)
                        .filter(|c| !crate::batch4_plans::is_plan(c) && (c.face_down || c.is_character()))
                        .map(|c| c.id.clone()).collect();
                    for id in ids { self.return_hand(&id); }
                }
                Effect::RemoveWound { entity } => {
                    if let Some(c) = self.board_mut(entity.id(f)) { c.wounds = c.wounds.saturating_sub(1); }
                }
                Effect::ClearInfluence { target } => {
                    let region = f.targets[*target].public.region.unwrap();
                    for team in 0..2 { self.remove_region_influence(region, team, u32::MAX, None); }
                }
                Effect::ClearRegionMarkers {} => {
                    let region = &mut self.regions[f.chosen_region.unwrap()];
                    region.destroyed = false;
                    for marker in crate::batch4_markers::MarkerKind::ALL {
                        *marker.field(&mut region.card) = 0;
                    }
                }
                Effect::Terminate { slot, targets_controlled_character, within_discarded_cost } => {
                    let id = &f.targets[*slot].id;
                    let max_cost = within_discarded_cost.then(|| f.already_paid.iter().find_map(|cost| {
                        match cost {
                            crate::model::PaidCost::Discarded { printed_cost, .. } => Some(*printed_cost),
                            _ => None,
                        }
                    }).unwrap());
                    if let Some(i) = self.stack.iter().position(|s| s.id == *id && self.can_terminate(s)
                        && max_cost.is_none_or(|max| s.card.as_ref().is_some_and(|c| card(&c.definition).cost <= max))
                        && (!targets_controlled_character || s.frame.as_ref().is_some_and(|original| original.targets.iter().any(|t|
                            self.valid_bound_target(original.actor, &original.source, t) && self.in_play(&t.id)
                                .is_some_and(|(_,c)| !c.face_down && c.controller == f.actor && c.is_character()))))) {
                        self.bury_stack_card(i);
                    }
                }
                Effect::RegionUntilTurnEnd { rule } => {
                    if let Some(r) = self.original_region(&f.source) {
                        self.turn_attribute_modifiers.push(crate::model::TurnAttributeModifier {
                            target_instance: self.regions[r].card.id.clone(), expires_turn: self.turn,
                            region_rule: Some(*rule), ..Default::default()
                        });
                    }
                }
                Effect::Sacrifice { entity } => self.remove_dead(entity.id(f), RemovalCause::Sacrifice),
                Effect::Hide { entity } => { self.hide_in_place(entity.id(f)); }
                Effect::ControlLockedHost {} => {
                    let host = f.source.attachment_host_instance.as_ref().unwrap();
                    if self.attachments.iter().any(|a| a.card.id == f.source.card.id && a.host_id == *host)
                        && self.board(host).is_some_and(|(_, c)| self.effective_marker_count(c, crate::batch4_markers::MarkerKind::Lock) > 0) {
                        self.add_control(host, f.actor, crate::model::ControlLifetime::AttachmentLeaves {
                            source_instance: f.source.card.id.clone(),
                        }, crate::model::SubtypeChange::None);
                    }
                }
                Effect::MarkEnemiesInRegions { subtype, marker } => {
                    let ids: Vec<_> = self.regions.iter().enumerate()
                        .filter(|(_, r)| !r.vacant && self.current_subtypes(&r.card).contains(subtype))
                        .flat_map(|(r, _)| self.region_occupants(r))
                        .filter(|c| self.is_enemy(f.actor, c) && (c.face_down || c.is_character()))
                        .map(|c| c.id.clone()).collect();
                    for id in ids { self.place_markers_as(f.actor, &id, *marker, 1); }
                }
                Effect::AddMarker { entity, marker, count, paid_x } => {
                    let count = if *paid_x {
                        f.paid_assets()
                    } else { count.unwrap_or(1) };
                    let id = entity.id(f);
                    if let Some((event, _)) = self.place_markers_as(f.actor, id, *marker, count) {
                        if *marker == crate::batch4_markers::MarkerKind::Advancement {
                            self.observe_plan_advancement(id, event.before);
                        }
                    }
                }
                Effect::RemoveLossControl {} => self.players[f.actor].society_zone.loss_control -= 1,
                Effect::MarkSurvivingTarget { slot, marker, count } => {
                    let target = &f.targets[*slot];
                    if self.valid_bound_target(f.actor, &f.source, target) && !self.shield_stops(f.actor, &target.id) {
                        self.place_board_markers(&target.id, *marker, *count);
                    }
                }
                Effect::AddDivination {} => self.players[f.actor].society_zone.divination += 1,
                Effect::AddRevival {} => {
                    let marks = &mut self.players[f.actor].society_zone.revival;
                    *marks = (*marks + 1).min(8);
                }
                Effect::RevealUntilEnd { entity } => {
                    let id = entity.id(f);
                    let (_, c) = self.board(id).unwrap();
                    if !self.hidden_reveal_barred && !self.locked_prohibition(c, |p| matches!(p, Prohibition::FlipLocked {})) {
                        let (region, mut c) = self.remove_board(id).unwrap();
                        c.hide_at_end = true;
                        let label = format!("{} 免费现身，回合结束时潜伏", c.name());
                        self.reveal_from_effect(f.actor, region, c, label);
                    }
                }
                Effect::RevealSelf {} => {
                    let id = &f.source.card.id;
                    if self.board(id).is_some_and(|(_, c)| c.face_down && self.may_reveal_hidden(c)) {
                        let (region, c) = self.remove_board(id).unwrap();
                        let label = format!("{} 免费现身", c.name());
                        self.reveal_from_effect(f.actor, region, c, label);
                    }
                }
                Effect::CopyCharacter { target } => {
                    let face = self.in_play(&f.targets[*target].id).unwrap().1.definition.clone();
                    if let Some(c) = self.board_mut(&f.source.card.id).filter(|c| !c.face_down) {
                        if c.definition != face {
                            c.copy_original.get_or_insert_with(|| c.definition.clone());
                            c.definition = face;
                        }
                        self.settle_deaths();
                    }
                }
                Effect::Transform { face, society } => {
                    if *society {
                        let c = self.players[f.actor].society_zone.card.as_mut().unwrap();
                        let previous = std::mem::replace(&mut c.definition, face.clone());
                        self.society_face_changed(f.actor, &previous);
                    } else if let Some(c) = self.board_mut(&f.source.card.id).filter(|c| !c.face_down && c.definition == f.source.card.definition) {
                        c.definition.clone_from(face);
                        self.settle_attachments();
                        self.settle_deaths();
                    }
                }
                Effect::AttachSource { target } => self.attach_character(f, &f.targets[*target].id),
                Effect::Wound { entity, seals_on_local_attachments, event_amount, on_kill } => {
                    let count = seals_on_local_attachments.as_ref().map_or_else(|| if *event_amount { f.source.event_amount.unwrap() } else { 1 }, |name| {
                        self.original_region(&f.source).into_iter().flat_map(|r| self.region_attachment_cards(r))
                            .filter(|c| c.controller == f.actor && !c.face_down && c.name() == name)
                            .map(|c| self.sealed_cards.iter().filter(|s| s.host_id == c.id).count() as u32).sum()
                    });
                    let target = entity.id(f);
                    let wounded = self.place_wounds([(target.to_owned(), count)].into())?;
                    if *on_kill && wounded {
                        let deaths = self.settle_deaths_with_receipts(&Default::default());
                        if deaths.iter().any(|d| d.old_instance == target) && self.board(target).is_none() {
                            self.emit_event(f.actor, f.source.clone(), Event::RaidKill);
                        }
                    }
                }
                Effect::AddExposure { target } => {
                    if let Some(seat) = target.map_or(Some(f.actor), |i| self.society_host_seat(&f.targets[i].id)) {
                        self.add_society_markers(seat, 1, 0);
                    }
                }
                Effect::TransferInfluenceIcons { entity } => self.transfer_influence_icons(entity.id(f), &f.source.card.id),
                Effect::WoundMatching { filter, all_regions, amount } => {
                    let region = self.original_region(&f.source);
                    let allocations = (0..self.regions.len()).filter(|r| *all_regions || Some(*r) == region)
                        .flat_map(|r| self.region_characters(r).map(move |c| (r, c)))
                        .filter(|(_, c)| !c.face_down && filter.matches(self, &f.source.card, c, false))
                        .map(|(r, c)| (c.id.clone(), match amount {
                            Some(WoundAmount::InvestigationPlusOne) => self.investigation_icons(c, r) + 1,
                            None => 1,
                        })).collect();
                    self.place_wounds(allocations)?;
                }
                Effect::Draw { count } => self.draw(f.actor, *count)?,
                Effect::GiveControl { player } => {
                    let id = &f.source.card.id;
                    if self.board(id).is_some() {
                        let seat = player.map_or(f.actor, |i| f.targets[i].id[1..].parse().unwrap());
                        self.add_control(id, seat, crate::model::ControlLifetime::SourceLeaves { source_instance: id.clone() }, crate::model::SubtypeChange::None);
                    }
                }
                Effect::ClearSocietyMarks {} => {
                    for p in self.players.iter_mut().filter(|p| !p.eliminated) {
                        p.society_zone.exposure = 0;
                        p.society_zone.secrecy = 0;
                    }
                }
                Effect::Damage { entity, amount, unpreventable } => self.start_damage([(entity.id(f).into(), *amount)].into(), false, *unpreventable, None, None)?,
                Effect::HideUntilPrepare { entity } => {
                    if let Some(c) = self.hide_in_place_successor(entity.id(f)) { self.board_mut(&c.id).unwrap().reveal_at_prepare = true; }
                }
                Effect::Blink { entity } => {
                    if let Some(hidden) = self.hide_in_place_successor_in_batch(entity.id(f), None, true) {
                        self.board_mut(&hidden.id).unwrap().controller = hidden.owner;
                        self.world_reveal(hidden.owner, &hidden.id, false)?;
                    }
                }
                Effect::Destroy { entity } => self.destroy_from_frame(f, entity.id(f)),
                Effect::Exhaust { entity, ready, destroy_seals } => {
                    let id = entity.id(f);
                    if let Some((s, i)) = self.asset_location(id) {
                        self.players[s].assets[i].exhausted = !ready;
                    } else if self.orient_card(f.actor, id, !ready) && *destroy_seals {
                        let seals: Vec<_> = self.sealed_cards.extract_if(.., |s| s.host_id == id).collect();
                        for seal in seals {
                            let c = self.reset_zone_card(seal.card);
                            self.commit_owner_grave(c, None);
                        }
                    }
                }
                Effect::RegionCharacters { region, minimum_time, current_source, exhausted, filter, effect } => {
                    let district = match region {
                        Some(slot) => f.targets[*slot].public.region,
                        None if *current_source => self.source_region_now(&f.source),
                        None => self.original_region(&f.source),
                    };
                    let Some(r) = district else { continue };
                    if minimum_time.is_some_and(|n| self.regions[r].card.time_markers < n) { continue; }
                    let ids: Vec<_> = self.region_characters(r).filter(|c| !c.face_down
                        && exhausted.is_none_or(|e| c.exhausted == e)
                        && filter.as_ref().is_none_or(|q| q.matches(self, &f.source.card, c, false)))
                        .map(|c| c.id.clone()).collect();
                    match effect {
                        RegionCharacterEffect::ShuffleIntoOwnerDeck => {
                            let mut owners = std::collections::BTreeSet::new();
                            let mut cores = Vec::new();
                            // Take selected attachments before a departing host would send them to its leave destination.
                            let mut ids = ids;
                            ids.sort_by_cached_key(|id| std::cmp::Reverse(std::iter::successors(
                                self.attachments.iter().find(|a| a.card.id == *id),
                                |child| self.attachments.iter().find(|a| a.card.id == child.host_id),
                            ).count()));
                            for id in ids {
                                let core = self.in_play(&id).filter(|(_, c)| self.selected_core_card(c))
                                    .map(|(r, c)| self.source_snapshot(c, r));
                                if let Some((_, c)) = self.leave_in_play(&id) {
                                    if self.generated_disappears(&c) { continue; }
                                    let c = self.reset_zone_card(c);
                                    if let Some(source) = core {
                                        cores.push((source, c));
                                    } else {
                                        owners.insert(c.owner);
                                        self.players[c.owner].deck.push(c);
                                    }
                                }
                            }
                            for (source, c) in cores {
                                let destination = if owners.remove(&c.owner) { crate::core_zone::Destination::ShuffleWithOthers }
                                    else { crate::core_zone::Destination::Shuffle };
                                self.defer_core_departure(source, c, destination);
                            }
                            for owner in owners { self.shuffle_player(owner); }
                        }
                        RegionCharacterEffect::SuppressBarrier => for id in ids {
                            self.turn_attribute_modifiers.push(crate::model::TurnAttributeModifier {
                                target_instance: id, expires_turn: self.turn, loses_barrier: true, ..Default::default()
                            });
                        },
                        RegionCharacterEffect::Destroy => {
                            let deaths = ids.into_iter().map(|id| {
                                let source = self.source_snapshot(self.in_play(&id).unwrap().1, Some(r));
                                (id, RemovalCause::Destroy, source)
                            }).collect();
                            self.destroy_wave_as(f.actor, deaths);
                        }
                        RegionCharacterEffect::Damage(n) => self.damage(ids.into_iter().map(|id| (id, *n)).collect())?,
                        RegionCharacterEffect::Exhaust => for id in ids { self.set_exhausted(&id, true); },
                    }
                }
                Effect::MoveMarkers { from, to, marker } => self.transfer_printed_markers(f, *from, to.id(f), *marker),
                Effect::DestroyRegion { region } => {
                    if let Some(r) = self.plan_region(*region, &f.source, f.chosen_region) { self.regions[r].destroyed = true; }
                }
                Effect::SealDying { host } => self.seal_pregrave(f.source.observed_instance.as_deref().unwrap(), f.actor, host.id(f)),
                Effect::UntilTurnEnd { entity, black_combat, white_combat, white_investigation, black_investigation, death, protect_if_attached, prevent_destruction, blank_text, lose_icons, spirit, mobility, influence_to_combat, barrier, prevent_damage, renown, defense, icons } => {
                    let ids = match entity {
                        TurnRecipients::One(e) => self.in_play(e.id(f)).filter(|(_, c)| !c.face_down)
                            .map(|(_, c)| c.id.clone()).into_iter().collect::<Vec<_>>(),
                        TurnRecipients::Controlled { controlled } => self.in_play_cards().into_iter()
                            .filter(|(_, c)| c.controller == f.actor && !c.face_down && c.is_character()
                                && controlled.matches(self, &f.source.card, c, false)).map(|(_, c)| c.id.clone()).collect(),
                    };
                    for id in ids {
                        let prevents_destruction = *prevent_destruction || *protect_if_attached && self.attachments.iter().any(|a| a.host_id == id);
                        let grants_barrier = *barrier && !self.loses_keyword(self.in_play(&id).unwrap().1, GrantedKeyword::Barrier);
                        self.turn_attribute_modifiers.push(crate::model::TurnAttributeModifier {
                            prevents_destruction, black_combat: *black_combat, white_combat: *white_combat, white_investigation: *white_investigation, black_investigation: *black_investigation, death_benefit: *death,
                            target_instance: id, expires_turn: self.turn, grants_spirit: *spirit, grants_mobility: *mobility,
                            blank_text: *blank_text, lose_icons: *lose_icons, influence_to_combat: *influence_to_combat, grants_barrier, prevents_damage: *prevent_damage, grants_renown: *renown,
                            defense_bonus: *defense, ordinary_icons: icons.unwrap_or_default().into(), ..Default::default()
                        });
                    }
                }
                Effect::HostDefenseUntilTurnEnd { amount } => {
                    let id = f.source.attachment_host_instance.clone().unwrap();
                    self.turn_attribute_modifiers.push(crate::model::TurnAttributeModifier {
                        target_instance: id.clone(), defense_bonus: *amount, expires_turn: self.turn, ..Default::default()
                    });
                    if self.board(&id).is_some_and(|(r, c)| self.defense(c, r) == 0) {
                        self.destroy_as(f.actor, &id);
                    }
                }
                Effect::Generate { token, region, unless_own_character } => {
                    let destination = self.effect_region(*region, f);
                    if let Some(r) = destination {
                        if *unless_own_character && self.region_characters(r).any(|c| !c.face_down && c.controller == f.actor) { continue; }
                        self.generate_in_region(*token, f.actor, r);
                    }
                }
                Effect::BottomToHand { count } => self.move_bottom_to_hand(f.actor, count.unwrap_or(1)),
                Effect::If { condition, then } => {
                    if self.plan_condition(condition, f.actor, &f.source, f.chosen_region) {
                        self.plan_effects(f, then)?;
                    }
                }
                Effect::PlaceInfluence { region, amount, on_source, if_empty } => {
                    if let Some(r) = self.effect_region(*region, f) {
                        if *if_empty && self.region_influence(&self.regions[r])[self.team(f.actor)] > 0 { continue; }
                        let count = match amount {
                            PlanQuantity::OwnCharacters { subtype } => self.region_characters(r).filter(|c| !c.face_down
                                && c.controller == f.actor && self.current_subtypes(c).contains(subtype)).count() as u32,
                            PlanQuantity::EventAmount {} => f.source.event_amount.unwrap(),
                            PlanQuantity::Const { value } => *value,
                            PlanQuantity::RemovedEnemyInfluence {} => {
                                let enemy = 1 - self.team(f.actor);
                                let amount = self.region_influence(&self.regions[r])[enemy];
                                self.remove_influence_recorded(r, enemy, amount, None);
                                amount
                            }
                            PlanQuantity::RegionInfluence { region } => self
                                .plan_region(*region, &f.source, f.chosen_region)
                                .map_or(0, |r| self.region_influence(&self.regions[r])[self.team(f.actor)]),
                        };
                        if *on_source {
                            if let Some(i) = self.attachments.iter().position(|a| a.card.id == f.source.card.id && a.host_id == self.regions[r].card.id) {
                                self.put_influence(f.actor, r, count, Some(i));
                            }
                        } else { self.place_influence(f.actor, r, count); }
                    }
                }
                Effect::DestroyMatching { attachments: Some(group), .. } => {
                    let paid_cost = f.already_paid.iter().find_map(|p| match p {
                        crate::model::PaidCost::SacrificedAsset { printed_cost, .. } => Some(*printed_cost), _ => None,
                    }).unwrap_or(0);
                    let deaths = self.in_play_cards().into_iter().filter(|(_, c)| {
                        if !crate::catalog::has_kind(card(&c.definition), "attachment") || (c.face_down && !crate::batch4_plans::secret(c)) { return false; }
                        match group {
                            AttachmentGroup::All => true,
                            AttachmentGroup::EnemyOnTarget(slot) => self.is_enemy(f.actor, c) && self.attachments.iter()
                                .any(|a| a.card.id == c.id && a.host_id == f.targets[*slot].id),
                            AttachmentGroup::WithinPaidCost => card(&c.definition).cost <= paid_cost,
                            _ => self.attachments.iter().find(|a| a.card.id == c.id).is_some_and(|a| match group {
                                AttachmentGroup::Societies => self.society_host_seat(&a.host_id).is_some(),
                                _ => self.regions.iter().any(|r| !r.vacant && r.destroyed && r.card.id == a.host_id),
                            }),
                        }
                    }).map(|(r, c)| (c.id.clone(), RemovalCause::Destroy, self.source_snapshot(c, r))).collect();
                    self.destroy_wave_as(f.actor, deaths);
                }
                Effect::DestroyMatching { filter, region, region_characters, .. } => {
                    let mut deaths = Vec::new();
                    for r in 0..self.regions.len() {
                        if region.is_some_and(|ref_| {
                            self.plan_region(ref_, &f.source, f.chosen_region) != Some(r)
                        }) {
                            continue;
                        }
                        let collect = |c: &Card| {
                            if filter.as_ref().unwrap().matches(self, &f.source.card, c, false) {
                                deaths.push((c.id.clone(), RemovalCause::Destroy, self.source_snapshot(c, Some(r))));
                            }
                        };
                        if *region_characters {
                            self.region_characters(r).for_each(collect);
                        } else {
                            self.region_occupants(r).for_each(collect);
                        }
                    }
                    self.destroy_wave_as(f.actor, deaths);
                }
                Effect::Move {
                    entity: MoveEntities::One(entity), to, region, journal, after_move,
                } => {
                    let id = entity.id(f);
                    if let Some(slot) = region {
                        let destination = f.targets[*slot].public.region.unwrap();
                        let moved = self.move_on_board_instance(id, destination);
                        if let Some(after) = after_move.as_ref().filter(|_| moved) {
                            if after.filter.matches(self, &f.source.card, self.board(id).unwrap().1, false) {
                                self.plan_effects(f, &after.effects)?;
                            }
                        }
                        continue;
                    }
                    let core = if matches!(to, Some(MoveDestination::OwnerDeck { .. })) {
                        self.board(id).filter(|(_, c)| self.selected_core_card(c)).map(|(r, c)| self.source_snapshot(c, Some(r)))
                    } else { None };
                    if matches!(to, Some(MoveDestination::FirstRegion {})) && (!self.region_live(0) || self.graveyard_locked()) { continue; }
                    if matches!(to, Some(MoveDestination::Attached { .. })) && self.graveyard_locked()
                        && self.players.iter().any(|p| p.graveyard.iter().any(|c| c.id == id)) { continue; }
                    if event_plan(&f.source.card.definition, Activation::LocalRegionWon).is_some() && self.original_region(&f.source)
                        .is_none_or(|r| !self.board(id).is_some_and(|(site,c)| site == r && c.controller == f.actor)) { continue; }
                    if matches!(entity, Entity::Source {}) && matches!(to, Some(MoveDestination::OwnerHand {})) {
                        self.awaiting_collection.remove(id);
                    }
                    let moved = if ability_plan(&f.source.card.definition, &f.ability_key).is_some_and(|a| a.activation == Activation::TimedDeath) {
                        let departure = self.death_replacements.iter_mut().find(|d| d.source.card.id == id).unwrap();
                        departure.card.take().inspect(|_| departure.destination = Some(crate::death_continuation::DeathDestination::DeckTop))
                    } else if matches!(to, Some(MoveDestination::FirstRegion {})) {
                        self.players[f.source.card.owner].graveyard.iter().position(|c| c.id == id)
                            .map(|i| self.take_grave_observed(f.source.card.owner, i))
                    } else if matches!(entity, Entity::Source {}) && ability_plan(&f.source.card.definition, &f.ability_key)
                        .is_some_and(|a| a.activation == Activation::GraveMysticWin) {
                        self.bq095_take_reference(&f.source.card, id).ok()
                    } else if let Some((seat, i)) = self.asset_location(id) {
                        Some(self.players[seat].assets.remove(i))
                    } else {
                        self.take_entity(id, f).filter(|c| !self.generated_disappears(c))
                    };
                    if let Some(c) = moved {
                        let mut c = self.reset_zone_card(c);
                        match to.as_ref().unwrap() {
                            MoveDestination::Attached { host } => {
                                c.controller = f.actor;
                                self.attach_card(c, host.id(f));
                            }
                            MoveDestination::FirstRegion {} if c.is_character() => {
                                self.enter_placed_character(c, f.actor, 0, false, false);
                            }
                            MoveDestination::FirstRegion {} => {
                                c.controller = f.actor;
                                self.attach_card(c, &self.regions[0].card.id.clone());
                            }
                            MoveDestination::ActorScore {} => self.score_plan_card(f.actor, c),
                            MoveDestination::OwnerDeck { end, shuffle } => {
                                let owner = c.owner;
                                if let Some(source) = core {
                                    self.defer_core_departure(source, c, if *shuffle { crate::core_zone::Destination::Shuffle } else { match end { DeckEnd::Top => crate::core_zone::Destination::Top, DeckEnd::Bottom => crate::core_zone::Destination::Bottom } });
                                } else {
                                    let deck = &mut self.players[c.owner].deck;
                                    match end { DeckEnd::Top => deck.insert(0, c), DeckEnd::Bottom => deck.push(c) }
                                    if *shuffle { self.shuffle_player(owner); }
                                }
                            }
                            MoveDestination::OwnerHand {} => self.players[c.owner].hand.push(c),
                            MoveDestination::ActorHand {} => {
                                c.controller = f.actor;
                                self.players[f.actor].hand.push(c);
                            }
                            MoveDestination::ActorDeckTop {} => { c.controller = f.actor; self.players[f.actor].deck.insert(0, c); }
                            MoveDestination::ActorAsset { exhausted } => {
                                c.controller = f.actor;
                                c.exhausted = *exhausted;
                                self.players[f.actor].assets.push(c);
                            }
                        }
                        if let Some(journal) = journal { self.note(journal.clone()); }
                    }
                }
            }
        }
        Ok(())
    }
}
