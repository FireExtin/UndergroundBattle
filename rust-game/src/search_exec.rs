//! Actor-private whole-deck choices. Read the candidates in deck order at the
//! prompt and again at commitment, before moving any card or consuming RNG.
use crate::{
    catalog::card,
    effect_plan::{Entity, MissingHost, MissingRegion, PlanRef, SearchDestination, SearchSpec},
    engine::RuleResult,
    model::*,
};
use std::collections::BTreeSet;

impl SearchSpec {
    fn candidates<'a>(&self, deck: &'a [Card]) -> Vec<&'a Card> {
        deck.iter()
            .filter(|c| self.filter.matches(card(&c.definition), false, false))
            .collect()
    }
    fn bounds(&self, hits: usize) -> (usize, usize) {
        (
            self.min.min(hits),
            if self.fixed_max {
                self.max
            } else {
                self.max.min(hits)
            },
        )
    }
}

impl Game {
    fn search_host(&self, host: Entity, frame: &ResolutionFrame) -> bool {
        let id = host.id(frame);
        self.seal_host_valid(id)
            && match host {
                Entity::Target { .. } => true,
                Entity::Source {} => self
                    .board(id)
                    .is_some_and(|(_, c)| c.definition == frame.source.card.definition),
            }
    }

    pub(crate) fn start_search(
        &mut self,
        frame: ResolutionFrame,
        reference: PlanRef,
        spec: &SearchSpec,
    ) -> RuleResult<()> {
        let actor = frame.actor;
        if self.players[actor].eliminated {
            return self.resolve_frame(frame);
        }
        let skip = match &spec.destination {
            SearchDestination::OriginalRegion {
                missing: MissingRegion::SkipAndShuffle { journal },
                ..
            } if self.blue_original_region(&frame).is_none() => Some(journal),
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
        let hits = spec.candidates(&self.players[actor].deck);
        let (min, max) = spec.bounds(hits.len());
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
                choice: FrameChoice::PlanSearch(reference),
            },
        );
        self.pending.as_mut().unwrap().choice.allow_decline = Some(false);
        Ok(())
    }

    pub(crate) fn finish_search(
        &mut self,
        frame: &ResolutionFrame,
        spec: &SearchSpec,
        selected: &[String],
    ) -> RuleResult<()> {
        let actor = frame.actor;
        if self.players[actor].eliminated {
            return Err("检索行动者已退出".into());
        }
        let hits = spec.candidates(&self.players[actor].deck);
        let (min, max) = spec.bounds(hits.len());
        if !(min..=max).contains(&selected.len())
            || selected.iter().collect::<BTreeSet<_>>().len() != selected.len()
        {
            return Err(spec.selection_error.clone());
        }
        if !selected.iter().all(|id| hits.iter().any(|c| c.id == *id)) {
            return Err(spec
                .stale_error
                .as_ref()
                .unwrap_or(&spec.selection_error)
                .clone());
        }
        let mut entered = Vec::new();
        for id in selected {
            let i = self.players[actor]
                .deck
                .iter()
                .position(|c| c.id == *id)
                .unwrap();
            match &spec.destination {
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
                SearchDestination::OriginalRegion { hidden, reveal, .. } => {
                    if *reveal {
                        self.note(format!(
                            "{} 展示检索的 {}",
                            self.players[actor].name,
                            card(&self.players[actor].deck[i].definition).name
                        ));
                    }
                    if let Some(r) = self.blue_original_region(frame) {
                        let c = self.players[actor].deck.remove(i);
                        let mut c = self.reset_zone_card(c);
                        c.controller = actor;
                        c.face_down = *hidden;
                        if *hidden {
                            self.apply_hidden_entry_slow(&mut c);
                        } else {
                            entered.push((c.definition.clone(), c.id.clone()));
                        }
                        self.regions[r].cards.push(c);
                    }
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
        self.shuffle_player(actor);
        self.note(format!(
            "{} 完成{}检索并洗牌",
            self.players[actor].name,
            card(&frame.source.card.definition).name
        ));
        Ok(())
    }
}
