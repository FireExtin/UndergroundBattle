//! Lower static programs to the same declaration, payment and target machinery
//! as handwritten rules. Source identity and event context come from the frame.
use crate::{
    catalog::{card, CardDefinition},
    effect_plan::*,
    engine::RuleResult,
    model::{Action, Game, RemovalCause, ResolutionFrame, SourceSnapshot},
    rules::{self, *},
};

impl CardPlan {
    pub(crate) fn add_to(&self, d: &mut Definition) {
        for k in &self.traits {
            match k {
                Keyword::Immobile => d.modifiers.push(StaticModifier::CannotMove),
                Keyword::Public => d.traits.public = true,
                Keyword::Renown => d.traits.renown = true,
                Keyword::Retreat => d.traits.retreat = true,
            }
        }
        for (index, a) in self.abilities.iter().enumerate() {
            let reference = |slot| PlanRef {
                card: self.id.clone(),
                ability: index,
                slot,
            };
            let targets = a
                .targets
                .iter()
                .enumerate()
                .map(|(i, t)| {
                    let mut s = rules::target(t.zone, t.kind, t.relation, Range::Anywhere);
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
            let ops = a
                .ops
                .iter()
                .enumerate()
                .map(
                    |(i, op)| match op.as_search().and_then(|s| s.wire.as_ref()) {
                        Some(wire) => {
                            let event = match a.activation {
                                Activation::Prepare => {
                                    Some(SearchEvent::Prepare { event_id: None })
                                }
                                Activation::DiscardObserved => {
                                    Some(SearchEvent::Discard { observation: None })
                                }
                                _ => None,
                            };
                            Op::PrintedSearch(SearchTag::new(wire.op, event))
                        }
                        None => Op::Plan(reference(i)),
                    },
                )
                .collect();
            let event = match a.activation {
                Activation::Enter => Some(Event::Enter),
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

pub(crate) fn observed_search(id: &str, event: Event, context: SearchEvent) -> AbilitySpec {
    let mut ability = rules::definition(id)
        .abilities
        .iter()
        .find(|a| a.event == Some(event))
        .unwrap()
        .clone();
    let op = &ability_plan(id, &ability.key).unwrap().ops[0];
    let wire = op.as_search().unwrap().wire.as_ref().unwrap();
    ability.ops = vec![Op::PrintedSearch(SearchTag::new(wire.op, Some(context)))];
    ability
}

pub(crate) fn character_input(id: &str, action: &Action) -> RuleResult<()> {
    if let Some(error) = plans()
        .get(id)
        .and_then(|c| c.character_input_error.as_ref())
    {
        if *action
            != (Action {
                card_id: action.card_id.clone(),
                region: action.region,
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
    pub(crate) fn matches(&self, d: &CardDefinition, hidden: bool, actor_asset: bool) -> bool {
        let test = |f: &PlanFilter| f.matches(d, hidden, actor_asset);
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
            Self::Subtype { value } => !hidden && d.subtypes.contains(value),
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
                            && filter.matches(card(&c.definition), c.face_down, false)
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
                Effect::DestroyMatching { filter, region } => {
                    let mut deaths = Vec::new();
                    for (r, district) in self.regions.iter().enumerate() {
                        if region.is_some_and(|ref_| {
                            self.plan_region(ref_, &f.source, f.chosen_region) != Some(r)
                        }) {
                            continue;
                        }
                        for c in district
                            .cards
                            .iter()
                            .filter(|c| filter.matches(card(&c.definition), c.face_down, false))
                        {
                            deaths.push((
                                c.id.clone(),
                                RemovalCause::Destroy,
                                self.source_snapshot(c, Some(r)),
                            ));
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
                        self.leave_board(id).map(|(_, c)| c)
                    };
                    if let Some(c) = moved {
                        let mut c = self.reset_zone_card(c);
                        match to {
                            MoveDestination::OwnerHand {} => self.players[c.owner].hand.push(c),
                            MoveDestination::ActorAsset { exhausted } => {
                                c.controller = f.actor;
                                c.exhausted = *exhausted;
                                self.players[f.actor].assets.push(c);
                            }
                        }
                        self.note(journal.clone());
                    }
                }
            }
        }
    }
}
