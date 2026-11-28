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
        for k in &self.traits {
            match k {
                Keyword::Immobile => d.modifiers.push(StaticModifier::CannotMove),
                Keyword::NonAsset => d.traits.non_asset = true,
                Keyword::Spirit => d.traits.spirit = true,
                Keyword::SecrecyBarrier => d.traits.secrecy_barrier = true,
                Keyword::MysticBonus(n) => d.traits.mystic_bonus = *n,
                Keyword::Public => d.traits.public = true,
                Keyword::Renown => d.traits.renown = true,
                Keyword::Retreat => d.traits.retreat = true,
            }
        }
        d.modifiers.extend(self.continuous.iter().copied().map(StaticModifier::Prohibit));
        if let Some(part) = &self.fragment {
            let a = d.abilities.iter_mut().find(|a| a.key == part.key).unwrap();
            if part.activation.is_some() {
                a.event = Some(Event::PlanObserved);
            } else {
                a.ops.insert(part.at, Op::Plan(PlanRef { card: self.id.clone(), ability: None, slot: 0 }));
            }
        }
        for (index, a) in self.abilities.iter().enumerate() {
            let reference = |slot| PlanRef {
                card: self.id.clone(),
                ability: Some(index),
                slot,
            };
            let targets = a
                .targets
                .iter()
                .enumerate()
                .map(|(i, t)| {
                    let mut s = rules::target(t.zone, t.kind, t.relation, Range::Anywhere);
                    s.exclude_source = t.exclude_source;
                    s.requires_magic = t.requires_magic;
                    s.subtype.clone_from(&t.subtype);
                    s.predicate = t
                        .filter
                        .as_ref()
                        .map(|_| TargetPredicate::Plan(reference(i)));
                    s
                })
                .collect();
            let costs = a
                .costs
                .iter()
                .map(|cost| match cost {
                    PlanCost::Assets { count } => Cost::Assets(*count),
                    PlanCost::ExhaustSource {} => Cost::ExhaustSource,
                    PlanCost::SacrificeSource {} => Cost::SacrificeSource,
                })
                .collect();
            let ops = (0..a.ops.len()).map(|i| Op::Plan(reference(i))).collect();
            let event = match a.activation {
                Activation::Enter => Some(Event::Enter),
                Activation::Observed(_) => Some(Event::PlanObserved),
                Activation::Death => Some(Event::Death),
                Activation::Reveal => Some(Event::Reveal),
                Activation::Prepare => Some(Event::Prepare),
                Activation::DiscardObserved => Some(Event::DiscardObserved),
                Activation::Play | Activation::Activate | Activation::Action => None,
            };
            let mut spec = rules::ability(&a.key, &a.label, a.timing, costs, targets, ops, event);
            spec.per_turn_limit = a.per_turn_limit;
            spec.play_only = matches!(a.activation, Activation::Play);
            spec.activation_only = matches!(a.activation, Activation::Activate);
            d.abilities
                .insert(self.insert_at.unwrap_or(0) + index, spec);
        }
    }
}

pub(crate) fn ability_plan(id: &str, key: &str) -> Option<&'static AbilityPlan> {
    plans().get(id)?.abilities.iter().find(|a| a.key == key)
}

pub(crate) fn event_plan(id: &str, activation: Activation) -> Option<&'static AbilityPlan> {
    plans()
        .get(id)?
        .abilities
        .iter()
        .find(|a| a.activation == activation)
}

pub(crate) fn character_input(id: &str, action: &Action) -> RuleResult<()> {
    if let Some(CardPlan { character_input_error: Some(error), reveal_region, .. }) = plans().get(id) {
        if *action
            != (Action {
                card_id: action.card_id.clone(),
                region: if action.kind == "reveal" && !*reveal_region { None } else { action.region },
                ..Action::new(&action.kind)
            })
        {
            return Err(error.clone());
        }
    }
    Ok(())
}

pub(crate) fn ability_input(id: &str, action: &Action) -> RuleResult<()> {
    if let Some(card) = plans().get(id) {
        for a in &card.abilities {
            match (&a.input, &a.activation) {
                (Some(InputShape::NoDeclaredTarget { error }), Activation::Play)
                    if action.kind == "play"
                        && (action.region.is_some() || action.target_id.is_some()) =>
                {
                    return Err(error.clone())
                }
                (Some(InputShape::SingleTarget { error }), Activation::Activate)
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
                        PrintedKind::Character => d.kind == "character",
                        PrintedKind::Spell => d.kind == "spell",
                        PrintedKind::Attachment => crate::catalog::has_kind(d, "attachment"),
                    }
            }
            Self::Subtype { value, current } => !hidden && if *current {
                game.current_subtypes(subject).contains(value)
            } else {
                d.subtypes.contains(value)
            },
            Self::Name { value } => !hidden && d.name == *value,
            Self::Id { value } => !hidden && d.id == *value,
            Self::Domain { value } => {
                !hidden
                    && match value {
                        Domain::Death => d.magic_icon == MagicIcon::Death,
                    }
            }
            Self::Color { value } => !hidden && d.color == *value,
            Self::CostAtMost { value } => !hidden && d.cost <= *value,
            Self::CostEquals { value } => !hidden && d.cost == *value,
            Self::Unique {} => !hidden && d.unique,
            Self::Hidden {} => hidden,
            Self::Controlled {} => source.controller == subject.controller,
            Self::Other {} => source.id != subject.id,
            Self::Spirit {} => game.current_spirit(subject),
            Self::ActorAsset {} => actor_asset && !hidden,
        }
    }
}

impl Entity {
    pub(crate) fn id(self, f: &ResolutionFrame) -> &str {
        match self {
            Self::Source {} => &f.source.card.id,
            Self::Target { slot } => &f.targets[slot].id,
        }
    }
}
impl Game {
    pub(crate) fn plan_observers(&self, event: ObservedEvent, subject: &Card, native: bool) -> Vec<Declaration> {
        let mut declarations = Vec::new();
        for (region, district) in self.regions.iter().enumerate().filter(|(_, r)| !r.vacant) {
            for observer in district.cards.iter().filter(|c| !c.face_down) {
                let Some(plan) = plans().get(&observer.definition) else { continue };
                for ability in &rules::definition(&plan.id).abilities {
                    if ability.event != Some(Event::PlanObserved) { continue; }
                    let on = if native {
                        plan.fragment.as_ref().filter(|p| p.key == ability.key).and_then(|p| p.activation.as_ref())
                    } else {
                        ability_plan(&plan.id, &ability.key).map(|a| &a.activation)
                    };
                    let Some(Activation::Observed(events)) = on else { continue };
                    if events.iter().any(|e| e.event == event && e.subject.matches(self, observer, subject, false)) {
                        let mut ability = ability.clone();
                        if !native { ability.observed_subject = Some(subject.id.clone()); }
                        declarations.push(Declaration { actor: observer.controller, source: self.source_snapshot(observer, Some(region)), ability });
                    }
                }
            }
        }
        declarations
    }

    pub(crate) fn observe_plan_event(&mut self, event: ObservedEvent, subject: &Card) {
        let declarations = self.plan_observers(event, subject, false);
        self.effects.extend(declarations.into_iter().map(|declaration| crate::model::Effect::Declare { declaration }));
    }

    pub(crate) fn paid_reveal_prohibited(&self, hidden: &crate::model::Card) -> bool {
        self.regions.iter().flat_map(|r| &r.cards).filter(|c| !c.face_down).any(|source| {
            rules::definition(&source.definition).modifiers.iter().any(|modifier| match modifier {
                StaticModifier::Prohibit(Prohibition::PaidReveal {
                    affected: Affected::EnemyHidden, unless: Exception::EnemyActionStep,
                }) => self.is_enemy(source.controller, hidden)
                    && self.window != Some(crate::model::Window::Action(self.team(hidden.controller))),
                _ => false,
            })
        })
    }

    pub(crate) fn skips_investigation(&self, region: usize) -> bool {
        self.regions[region].cards.iter().any(|c| !c.face_down &&
            rules::definition(&c.definition).modifiers.iter().any(|m|
                matches!(m, StaticModifier::Prohibit(Prohibition::Investigation {}))))
    }

    fn source_region_now(&self, source: &SourceSnapshot) -> Option<usize> {
        self.board(&source.card.id)
            .filter(|(_, c)| !c.face_down && c.definition == source.card.definition)
            .map(|(r, _)| r)
    }
    fn plan_region(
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
            PlanCondition::ResourcesAtLeast { count } => self.resources(actor) >= *count,
            PlanCondition::SourceReady {} => self
                .ability_source(&source.card.id)
                .is_some_and(|(_, c)| c.controller == actor && !c.face_down && !c.exhausted),
            PlanCondition::RegionHasInfluence { region, minimum } => self
                .plan_region(*region, source, chosen)
                .is_some_and(|r| self.regions[r].influence[self.team(actor)] >= *minimum),
            PlanCondition::EnemyHandAtMost { count } => self.players.iter().any(|p| {
                !p.eliminated && self.team(p.seat) != self.team(actor) && p.hand.len() <= *count
            }),
            PlanCondition::ControlAtLeast { count, filter } => {
                self.regions
                    .iter()
                    .flat_map(|r| &r.cards)
                    .filter(|c| {
                        c.controller == actor
                            && filter.matches(self, &source.card, c, false)
                    })
                    .take(*count)
                    .count()
                    == *count
            }
            PlanCondition::SourceAlive {} => self.source_region_now(source).is_some(),
        }
    }
    pub(crate) fn plan_effects(&mut self, f: &ResolutionFrame, effects: &[Effect]) {
        for effect in effects {
            match effect {
                Effect::Generate { token, region } => {
                    if let Some(r) = self.plan_region(*region, &f.source, f.chosen_region) {
                        let c = self.make_generated(*token, f.actor);
                        let id = c.id.clone();
                        self.regions[r].cards.push(c);
                        self.enter_triggers(f.actor, token.definition(), &id, false);
                    }
                }
                Effect::BottomToHand { count } => self.move_bottom_to_hand(f.actor, count.unwrap_or(1)),
                Effect::If { condition, then } => {
                    if self.plan_condition(condition, f.actor, &f.source, f.chosen_region) {
                        self.plan_effects(f, then);
                    }
                }
                Effect::PlaceInfluence { region, amount } => {
                    if let Some(r) = self.plan_region(*region, &f.source, f.chosen_region) {
                        let count = match amount {
                            PlanQuantity::Const { value } => *value,
                            PlanQuantity::RegionInfluence { region } => self
                                .plan_region(*region, &f.source, f.chosen_region)
                                .map_or(0, |r| self.regions[r].influence[self.team(f.actor)]),
                        };
                        self.place_influence(f.actor, r, count);
                    }
                }
                Effect::DestroyMatching { filter, region, region_characters } => {
                    let mut deaths = Vec::new();
                    for (r, district) in self.regions.iter().enumerate() {
                        if region.is_some_and(|ref_| {
                            self.plan_region(ref_, &f.source, f.chosen_region) != Some(r)
                        }) {
                            continue;
                        }
                        let collect = |c: &Card| {
                            if filter.matches(self, &f.source.card, c, false) {
                                deaths.push((c.id.clone(), RemovalCause::Destroy, self.source_snapshot(c, Some(r))));
                            }
                        };
                        if *region_characters {
                            self.region_characters(r).for_each(collect);
                        } else {
                            district.cards.iter().for_each(collect);
                        }
                    }
                    self.destroy_wave_as(f.actor, deaths);
                }
                Effect::Move {
                    entity,
                    to,
                    journal,
                } => {
                    let id = entity.id(f);
                    let moved = if let Some((seat, i)) = self.asset_location(id) {
                        Some(self.players[seat].assets.remove(i))
                    } else {
                        self.take_entity(id, f).filter(|c| !self.generated_disappears(c))
                    };
                    if let Some(c) = moved {
                        let mut c = self.reset_zone_card(c);
                        match to {
                            MoveDestination::OwnerHand {} => self.players[c.owner].hand.push(c),
                            MoveDestination::ActorHand {} => {
                                c.controller = f.actor;
                                self.players[f.actor].hand.push(c);
                            }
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
    }
}
