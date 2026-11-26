//! Five image-verified black cards. Observations use the existing effect queue;
//! every recovery retains the event's actual instance and original region UID.
use crate::{
    catalog,
    engine::RuleResult,
    model::*,
    rules::{self, *},
};
use serde::{Deserialize, Serialize};

pub(crate) const CARDS: &[&str] = &["BQ077", "BQ085", "CQ26", "XG27", "XQ39"];
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DeckGraveObservation {
    pub event_id: String,
    pub turn: u32,
    pub deck_seat: usize,
    pub cards: Vec<Card>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BlackDeathObservation {
    pub event_id: String,
    pub turn: u32,
    pub dead: Card,
    pub subtypes: Vec<String>,
    pub region: usize,
    pub region_instance: String,
}
use crate::rules::same;
fn owned(ops: &[Op]) -> bool {
    ops.iter().any(|op| match op {
        Op::BlackDeckToGraveyard { .. }
        | Op::BlackDeathRecovery { .. }
        | Op::BQ085Prepare { .. }
        | Op::XQ39GraveCharacterToDeckTop => true,
        Op::ForEachLivingPlayer(body) | Op::ForEachLivingPlayerFromActor(body) => owned(body),
        Op::IfTargetExhausted {
            exhausted, ready, ..
        } => owned(std::slice::from_ref(exhausted)) || owned(std::slice::from_ref(ready)),
        _ => false,
    })
}
fn related_ability(a: &AbilitySpec) -> bool {
    a.key.starts_with("black20-")
        || owned(&a.ops)
        || a.modes.iter().any(|m| owned(&m.ops))
        || matches!(
            a.event,
            Some(Event::DeckToGraveyardObserved | Event::BlackCharacterDeathObserved)
        )
        || a.targets
            .iter()
            .chain(a.modes.iter().flat_map(|m| &m.targets))
            .any(|t| t.predicate == Some(TargetPredicate::BQ077WaterRegion))
}
pub(crate) fn definition(id: &str) -> Option<Definition> {
    let mut d = match id {
        "BQ077" => {
            let mut water = rules::target(
                Zone::Region,
                EntityKind::Any,
                Relation::Any,
                Range::Anywhere,
            );
            water.predicate = Some(TargetPredicate::BQ077WaterRegion);
            let mut d = rules::with_abilities(vec![rules::ability(
                "black20-bq077-return",
                "墓地触发：放置进场于目标水域地区",
                Timing::Fast,
                vec![],
                vec![water],
                vec![Op::BlackDeckToGraveyard { observation: None }],
                Some(Event::DeckToGraveyardObserved),
            )]);
            d.traits.cannot_be_equipped = true;
            d.modifiers.push(StaticModifier::BQ077WaterCombat);
            d
        }
        "BQ085" => {
            let mut ghoul = rules::target(
                Zone::Graveyard,
                EntityKind::Character,
                Relation::OwnedByActor,
                Range::Anywhere,
            );
            ghoul.subtype = Some("食尸鬼".into());
            rules::with_abilities(vec![
                rules::ability(
                    "black20-bq085-prepare",
                    "准备步骤强制触发：将墓地两张牌依次置于牌库底，否则牺牲",
                    Timing::Fast,
                    vec![],
                    vec![],
                    vec![Op::BQ085Prepare { event_id: None }],
                    Some(Event::Prepare),
                ),
                rules::ability(
                    "black20-bq085-return",
                    "触发：横置放置目标本方食尸鬼进场于本地区",
                    Timing::Fast,
                    vec![],
                    vec![ghoul],
                    vec![Op::BlackDeathRecovery { observation: None }],
                    Some(Event::BlackCharacterDeathObserved),
                ),
            ])
        }
        "CQ26" => {
            let mut d = rules::with_abilities(vec![rules::ability(
                "black20-cq26-loot",
                "触发：可以弃一张牌，若如此做，抓一张牌",
                Timing::Fast,
                vec![],
                vec![],
                vec![
                    Op::BlackDeckToGraveyard { observation: None },
                    Op::Discard {
                        player: PlayerRef::Actor,
                        count: Some(1),
                        redraw: true,
                        optional: true,
                    },
                ],
                Some(Event::DeckToGraveyardObserved),
            )]);
            d.modifiers.push(StaticModifier::CQ26GraveIcons);
            d
        }
        "XG27" => {
            let mut d = rules::with_abilities(vec![rules::ability(
                "black20-xg27-return",
                "墓地触发：支付1，以暗藏者放置进场于死者原地区",
                Timing::Fast,
                vec![Cost::Assets(1)],
                vec![],
                vec![Op::BlackDeathRecovery { observation: None }],
                Some(Event::BlackCharacterDeathObserved),
            )]);
            d.traits.spirit = true;
            d.modifiers.push(StaticModifier::XG27CurseReduction);
            d
        }
        "XQ39" => {
            let host = rules::target(
                Zone::Society,
                EntityKind::Any,
                Relation::ControlledByActor,
                Range::Anywhere,
            );
            let mut d = rules::attachment_definition(host);
            let mut discount = rules::ability(
                "black20-xq39-discount",
                "快速行动：下一张方碑牌正面打出或付费翻面减费1",
                Timing::Fast,
                vec![Cost::ExhaustSource],
                vec![],
                vec![Op::CostReductionOnFaceUpOrPaidReveal {
                    filter: CardFilter::PrintedColor("黑".into()),
                    amount: 1,
                }],
                None,
            );
            discount.activation_only = true;
            let mut recover = rules::ability(
                "black20-xq39-recover",
                "快速行动2，横置：目标本人墓地角色置于本人牌库顶",
                Timing::Fast,
                vec![Cost::Assets(2), Cost::ExhaustSource],
                vec![rules::target(
                    Zone::Graveyard,
                    EntityKind::Character,
                    Relation::OwnedByActor,
                    Range::Anywhere,
                )],
                vec![Op::XQ39GraveCharacterToDeckTop],
                None,
            );
            recover.activation_only = true;
            d.abilities.extend([discount, recover]);
            d
        }
        _ => return None,
    };
    // Keep all fields explicit through the same finite registry as older cards.
    d.graveyard_face_up = false;
    Some(d)
}
fn normalized(a: &AbilitySpec) -> AbilitySpec {
    let mut a = a.clone();
    for op in &mut a.ops {
        match op {
            Op::BlackDeckToGraveyard { observation } => *observation = None,
            Op::BlackDeathRecovery { observation } => *observation = None,
            Op::BQ085Prepare { event_id } => *event_id = None,
            _ => {}
        }
    }
    a
}
pub(crate) fn validate_ability(id: &str, a: &AbilitySpec) -> RuleResult<()> {
    if !CARDS.contains(&id) && !related_ability(a) {
        return Ok(());
    }
    if crate::jz22::runtime_ability_is_admitted(a)
        && matches!(id, "BQ077" | "BQ085" | "CQ26" | "XG27")
    {
        return Ok(());
    }
    if definition(id).is_none_or(|d| {
        !d.abilities
            .iter()
            .any(|expected| same(expected, &normalized(a)))
    }) {
        return Err("黑色五张只准入原图完整能力，观察与减费不得移植".into());
    }
    Ok(())
}
impl Game {
    pub(crate) fn black_next20_icon_bonus(&self, c: &Card, region: usize) -> (Icons, Icons) {
        if c.face_down
            || !self
                .regions
                .get(region)
                .is_some_and(|r| !r.vacant && r.cards.iter().any(|live| live.id == c.id))
        {
            return (Icons::default(), Icons::default());
        }
        let water = c.definition == "BQ077"
            && catalog::card(&self.regions[region].card.definition)
                .subtypes
                .iter()
                .any(|s| s == "水域");
        let grave = c.definition == "CQ26" && self.bq095_reference_cards(c).len() >= 7;
        (
            Icons {
                combat: u32::from(water || grave),
                ..Default::default()
            },
            Icons {
                investigation: u32::from(grave),
                ..Default::default()
            },
        )
    }
    pub(crate) fn xg27_curse_reduction(&self, actor: usize, c: &Card) -> u32 {
        if !catalog::card(&c.definition)
            .subtypes
            .iter()
            .any(|s| s == "诅咒")
        {
            return 0;
        }
        self.regions
            .iter()
            .flat_map(|r| &r.cards)
            .filter(|c| c.controller == actor && !c.face_down && c.definition == "XG27")
            .count() as u32
    }
    /// One call per completed transfer batch, after replacements; cards are the
    /// fresh, actual graveyard instances, never the pre-replacement deck list.
    pub(crate) fn observe_black_deck_to_graveyard(&mut self, deck_seat: usize, cards: &[Card]) {
        if cards.is_empty() {
            return;
        }
        let observation = DeckGraveObservation {
            event_id: self.id(),
            turn: self.turn,
            deck_seat,
            cards: cards.to_vec(),
        };
        let mut sources = self
            .regions
            .iter()
            .enumerate()
            .flat_map(|(r, region)| {
                region
                    .cards
                    .iter()
                    .filter(move |c| {
                        c.definition == "CQ26" && !c.face_down && c.controller == deck_seat
                    })
                    .map(move |c| (r, c))
            })
            .filter(|_| {
                cards.iter().any(|g|catalog::card(&g.definition).kind=="character" && matches!(self.bq095_destination(g.owner),crate::bq095::Destination::Graveyard(_)))
            })
            .map(|(r, c)| self.source_snapshot(c, Some(r)))
            .collect::<Vec<_>>();
        for c in cards.iter().filter(|c| c.definition == "BQ077") {
            sources.push(self.source_snapshot(c, None));
        }
        sources.sort_by_key(|s| {
            (
                self.team(s.card.controller) != self.first_team,
                s.card.controller,
                s.card.id.clone(),
            )
        });
        for source in sources {
            let mut ability = definition(&source.card.definition).unwrap().abilities[0].clone();
            ability.ops[0] = Op::BlackDeckToGraveyard {
                observation: Some(observation.clone()),
            };
            self.effects.push_back(Effect::Declare {
                declaration: Declaration {
                    actor: source.card.controller,
                    source,
                    ability,
                },
            });
        }
    }
    pub(crate) fn capture_black_death_sources(&self) -> Vec<SourceSnapshot> {
        self.regions
            .iter()
            .enumerate()
            .flat_map(|(r, region)| {
                region
                    .cards
                    .iter()
                    .filter(|c| c.definition == "BQ085" && !c.face_down)
                    .map(move |c| (Some(r), c))
            })
            .chain(
                self.players.iter().enumerate().flat_map(|(seat,_)|self.bq095_self_grave_sources(seat))
                    .filter(|c| c.definition == "XG27")
                    .map(|c| (None, c)),
            )
            .filter(|(_, c)| !self.players[c.controller].eliminated)
            .map(|(r, c)| self.source_snapshot(c, r))
            .collect()
    }
    pub(crate) fn capture_black_death(&self, id: &str) -> Option<BlackDeathObservation> {
        let (region, dead) = self.board(id)?;
        if dead.face_down || catalog::card(&dead.definition).kind != "character" {
            return None;
        }
        Some(BlackDeathObservation {
            event_id: String::new(),
            turn: self.turn,
            dead: dead.clone(),
            subtypes: self.current_subtypes(dead),
            region,
            region_instance: self.regions[region].card.id.clone(),
        })
    }
    pub(crate) fn emit_black_death(
        &mut self,
        sources: &[SourceSnapshot],
        mut observation: BlackDeathObservation,
    ) -> BlackDeathObservation {
        observation.event_id = self.id();
        for source in sources {
            let actor = source.card.controller;
            let ghoul = source.card.definition == "BQ085";
            if (ghoul
                && (observation.dead.controller != actor
                    || observation.subtypes.iter().any(|s| s == "食尸鬼")))
                || (!ghoul && self.team(observation.dead.controller) == self.team(actor))
            {
                continue;
            }
            let mut ability = definition(&source.card.definition)
                .unwrap()
                .abilities
                .into_iter()
                .find(|a| a.event == Some(Event::BlackCharacterDeathObserved))
                .unwrap();
            ability.ops[0] = Op::BlackDeathRecovery {
                observation: Some(observation.clone()),
            };
            self.effects.push_back(Effect::Declare {
                declaration: Declaration {
                    actor,
                    source: source.clone(),
                    ability,
                },
            });
        }
        observation
    }
    pub(crate) fn black_next20_trigger_available(&self, d: &Declaration) -> bool {
        match (d.source.card.definition.as_str(), d.ability.event) {
            ("BQ077", Some(Event::DeckToGraveyardObserved)) => self.bq095_reference_cards(&d.source.card).iter()
                .any(|c| c.id == d.source.card.id),
            ("XG27", Some(Event::BlackCharacterDeathObserved)) => {
                self.resources(d.actor) >= 1
                    && self.bq095_reference_cards(&d.source.card).iter()
                        .any(|c| c.id == d.source.card.id)
            }
            _ => true,
        }
    }
    pub(crate) fn black_deck_recovery(&mut self, f: &ResolutionFrame) -> RuleResult<()> {
        if f.source.card.definition != "BQ077" {
            return Ok(());
        }
        let target = f.targets.first().ok_or("食人鱼缺少水域目标")?;
        let Some(r) = target
            .id
            .strip_prefix("region:")
            .and_then(|r| r.parse::<usize>().ok())
            .filter(|r| {
                self.regions.get(*r).is_some_and(|region| {
                    !region.vacant && target.region_instance.as_ref() == Some(&region.card.id)
                })
            })
        else {
            return Ok(());
        };
        self.black_grave_entry(&f.source.card,f.actor, &f.source.card.id, r, false, false)
    }
    pub(crate) fn black_death_recovery(
        &mut self,
        f: &ResolutionFrame,
        o: &BlackDeathObservation,
    ) -> RuleResult<()> {
        let (region, region_id, target, hidden) = if f.source.card.definition == "BQ085" {
            (
                f.source.region,
                f.source.source_region_instance.as_ref(),
                f.targets.first().map(|t| t.id.as_str()),
                false,
            )
        } else {
            (
                Some(o.region),
                Some(&o.region_instance),
                Some(f.source.card.id.as_str()),
                true,
            )
        };
        let Some(region) = region.filter(|r| {
            self.regions
                .get(*r)
                .is_some_and(|r| !r.vacant && region_id == Some(&r.card.id))
        }) else {
            return Ok(());
        };
        if let Some(id) = target {
            self.black_grave_entry(&f.source.card,f.actor, id, region, hidden, !hidden)?;
        }
        Ok(())
    }
    fn black_grave_entry(
        &mut self,
        source:&Card,
        actor: usize,
        id: &str,
        region: usize,
        hidden: bool,
        exhausted: bool,
    ) -> RuleResult<()> {
        if !self.bq095_reference_cards(source).iter().any(|c|c.id==id && catalog::card(&c.definition).kind=="character") {return Ok(());}
        let c=self.bq095_take_reference(source,id)?;
        let mut c=self.reset_zone_card(c);c.controller=actor;
        c.face_down = hidden;
        c.exhausted = exhausted;
        self.apply_hidden_entry_slow(&mut c);
        let id = c.id.clone();
        let definition = c.definition.clone();
        self.regions[region].cards.push(c);
        if !hidden {
            self.enter_triggers(actor, &definition, &id, false);
        }
        Ok(())
    }
    pub(crate) fn xq39_grave_to_top(&mut self, f: &ResolutionFrame) -> RuleResult<()> {
        let id = &f.targets.first().ok_or("方碑印记缺少墓地角色")?.id;
        if self.bq095_reference_cards(&f.source.card).iter().any(|c|c.id==*id && catalog::card(&c.definition).kind=="character") {
            let c=self.bq095_take_reference(&f.source.card,id)?;
            let c = self.reset_zone_card(c);
            self.players[f.actor].deck.insert(0, c);
        }
        Ok(())
    }
    pub(crate) fn bq085_upkeep_start(&mut self, f: ResolutionFrame) -> RuleResult<()> {
        if self.bq095_reference_cards(&f.source.card).len() < 2 {
            self.remove_dead(&f.source.card.id, RemovalCause::Sacrifice);
        } else {
            let options = self.bq095_reference_cards(&f.source.card).iter()
                .map(|c| self.option(c, f.actor, None, None))
                .collect();
            self.choice(
                f.actor,
                "bq085-bottom",
                "三号骸堆：选择两张墓地牌，第一张在新底牌段上方".into(),
                options,
                2,
                2,
                None,
                ChoiceResolution::Frame {
                    frame: Box::new(f),
                    choice: FrameChoice::BQ085Upkeep,
                },
            );
        }
        Ok(())
    }
    pub(crate) fn bq085_upkeep_complete(
        &mut self,
        f: &ResolutionFrame,
        selected: &[String],
    ) -> RuleResult<()> {
        if selected.len() != 2
            || selected[0] == selected[1]
            || selected
                .iter()
                .any(|id| !self.bq095_reference_cards(&f.source.card).iter().any(|c| c.id == *id))
        {
            return Err("骸堆准备必须选择两张不同的本人墓地牌".into());
        }
        for id in selected {
            let c=self.bq095_take_reference(&f.source.card,id)?;
            let c = self.reset_zone_card(c);
            self.players[f.actor].deck.push(c);
        }
        Ok(())
    }
}
