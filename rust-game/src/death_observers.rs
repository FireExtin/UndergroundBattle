//! Printed death observers, including bounded black graveyard recovery.
//! Eligibility is frozen for each removal wave;
//! the existing event queue and stack retain all declaration/resolution timing.
use crate::{model::*, rules::Event};

/// Actual character departure receipt, or explicit pending destination. Only a waited
/// original caller persists it; no grave identity is inferred from a printed name.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CharacterDeathReceipt {
    pub old_instance: String,
    // Empty while a replacement is pending, or when it ultimately seals.
    // A concrete grave identity is issued only for an actual grave commit.
    pub grave_instance: String,
    pub deferred_death: Option<String>,
    pub owner: usize,
    pub was_renown: bool,
}

impl Game {
    fn granted_death_benefits(&self, host: &Card) -> Vec<crate::effect_plan::DeathBenefit> {
        if host.face_down || self.host_abilities_suppressed(&host.id) { return vec![]; }
        self.turn_attribute_modifiers.iter().filter(|m| m.target_instance == host.id && m.expires_turn == self.turn)
            .filter_map(|m| m.death_benefit)
            .chain(self.attachments.iter().filter(|a| a.host_id == host.id && !a.card.face_down)
                .flat_map(|a| crate::plan_continuous::grants(&a.card).iter().filter_map(move |g| match g {
                    crate::effect_plan::Grant::HostDeath { benefit } if !self.text_blanked(&a.card) && self.attachment_host_valid(a) => Some(*benefit),
                    _ => None,
                }))).collect()
    }

    pub(crate) fn remove_death_batch(&mut self, deaths: Vec<(String, RemovalCause, SourceSnapshot)>) {
        self.remove_death_batch_with_receipts(deaths);
    }
    pub(crate) fn remove_death_batch_with_receipts(&mut self, deaths: Vec<(String, RemovalCause, SourceSnapshot)>) -> Vec<CharacterDeathReceipt> {
        let before_deaths = self.death_instances();
        let deaths = deaths.into_iter().filter(|(id, cause, s)| !self.text_rules(&s.card).traits.eternal
            && !(matches!(cause, RemovalCause::Destroy | RemovalCause::EnemyDestroy) && self.prevents_destruction(id))).collect();
        let deaths = self.dual_character_death_wave(deaths);
        let previous_effects = self.effects.len();
        let red_observers = self.jz34_observers();
        let mut receipts = Vec::new();
        let mut observers = Vec::new();
        let tigers = self.cq25_capture_sources();
        let black_sources = self.capture_black_death_sources();
        let msjz04_sources = self.msjz04_sources();
        let bq044_sources = self.bq044_sources();
        let bq086_sources = self.bq086_sources();
        let host_sources = self.wm035_death_sources();
        let ghoul_sources = self.bq079_sources();
        for (r, region) in self.regions.iter().enumerate() {
            for c in &region.cards {
                if !self.text_blanked(c) && !c.face_down && matches!(c.definition.as_str(), "JC045" | "TK009" | "JC031") {
                    observers.push(self.source_snapshot(c, Some(r)));
                }
            }
        }
        for a in &self.attachments {
            if matches!(a.card.definition.as_str(), "JC090" | "BQ094") && !a.card.face_down && self.attachment_host_valid(a) {
                if let Some(r) = self.regions.iter().position(|r| !r.vacant && r.card.id == a.host_id) {
                    let mut source = self.source_snapshot(&a.card, Some(r));
                    source.source_region_instance = Some(a.host_id.clone());
                    observers.push(source);
                }
            }
        }
        // Capture actual subtypes before host departure can remove conversion.
        let deaths = deaths.into_iter().map(|(id, cause, mut source)| {
            if crate::plan_exec::event_plan(&source.card.definition, crate::effect_plan::Activation::TimedDeath).is_some() {
                source.card.time_markers = self.effective_marker_count(&source.card, crate::batch4_markers::MarkerKind::Time);
            }
            source.card.philosopher_stones = self.effective_marker_count(&source.card, crate::batch4_markers::MarkerKind::PhilosopherStone);
            if crate::plan_exec::event_plan(&source.card.definition, crate::effect_plan::Activation::Death)
                .is_some_and(|a| a.ops.iter().any(|p| matches!(p, crate::effect_plan::PlanOp::Draw { source_blades: true, .. }))) {
                source.combat_icons_at_death = source.region.map(|r| self.combat_icons(&source.card, r));
            }
            let statue_deaths = self.jz38_capture_death(&source);
            let vampire = self.board(&id).is_some_and(|(_, c)|
                self.current_subtypes(c).iter().any(|s| s == "吸血鬼"));
            let renown = self.board(&id).is_some_and(|(_, c)| self.has_renown(c));
            let black_death = self.capture_black_death(&id);
            let cq18=self.capture_cq18_departure(&id);
            let character = !source.card.face_down && source.card.is_character();
            let replacements = if character {
                self.plan_observers(crate::effect_plan::ObservedEvent::Death, &source.card, None, false)
            } else { vec![] };
            if replacements.iter().any(|d| crate::plan_exec::ability_plan(&d.source.card.definition, &d.ability.key)
                .is_some_and(|a| a.moves_departed_markers(crate::effect_plan::MarkerSource::Dead))) {
                let markers = self.carried_markers(self.in_play(&id).unwrap().1);
                self.departed_markers.insert(id.clone(), markers);
            }
            let hosts = self.attachments.iter().filter(|a| character && a.host_id == id && !a.card.face_down
                && crate::plan_exec::event_plan(&a.card.definition, crate::effect_plan::Activation::HostDeath).is_some())
                .map(|a| self.source_snapshot(&a.card, source.region)).collect::<Vec<_>>();
            let benefits = self.granted_death_benefits(&source.card);
            (id, cause, source, vampire, renown, black_death, statue_deaths, cq18, replacements, hosts, benefits)
        }).collect::<Vec<_>>();
        let group_instance = deaths.first().map(|(id,..)|id.clone());
        for (id, cause, source, vampire, renown, black_death, statue_deaths, cq18, replacements, hosts, benefits) in deaths {
            let dead = ObservedCharacterDeath { card: source.card.clone(), vampire };
            let mut tiger_death = source.clone();
            // The general source snapshot omits region UIDs for many victims;
            // freeze the actual death region before this member leaves.
            if tiger_death.source_region_instance.is_none() {
                tiger_death.source_region_instance = tiger_death.region.and_then(|r| self.regions.get(r)).map(|r|r.card.id.clone());
            }
            let holds_grave = replacements.iter().any(|d| d.ability.ops.iter().any(|o| matches!(o,
                crate::rules::Op::Plan(p) if matches!(p.op(), crate::effect_plan::PlanOp::ExchangeDyingSeal { .. })
                    || matches!(p.op(), crate::effect_plan::PlanOp::Apply { effects, .. }
                        if effects.iter().any(|e| matches!(e, crate::effect_plan::Effect::SealDying { .. }))))));
            let (crosses, hosts): (Vec<_>, Vec<_>) = hosts.into_iter().partition(|host|
                crate::plan_exec::event_plan(&host.card.definition, crate::effect_plan::Activation::HostDeath).unwrap().ops.iter()
                    .any(|op| matches!(op, crate::effect_plan::PlanOp::PlaceCharacter { from: crate::effect_plan::PlaceFrom::DeadHost, .. })
                        || !host.card.exhausted && matches!(op, crate::effect_plan::PlanOp::PlaceCharacter { from: crate::effect_plan::PlaceFrom::FirstDeckCharacter, .. })));
            if let Some(mut receipt) = self.remove_dead_with_snapshot(&id, cause, Some(source), Some(&ghoul_sources), Some(cq18), holds_grave, crosses, benefits) {
                self.effects.extend(replacements.into_iter().map(|declaration| Effect::Declare { declaration }));
                for host in hosts { self.emit_event(host.card.controller, host, Event::HostDeath); }
                // Freeze dynamic renown before simultaneous departures remove
                // a grant or its denial. Receipts remain internal, not saved.
                self.cq25_observe_death(&tigers, &tiger_death);
                receipt.was_renown = renown;
                receipts.push(receipt);
                self.jz38_emit_death(statue_deaths);
                if let Some(observation) = black_death {
                    let observation = self.emit_black_death(&black_sources, observation);
                    self.wm035_emit_host_death(&host_sources, &observation);
                    self.msjz04_observe(&msjz04_sources,&observation);
                    self.bq086_observe(&bq086_sources,&observation);
                    if matches!(cause,RemovalCause::Sacrifice) { self.bq044_observe(&bq044_sources,&observation); }
                }
                self.jz34_observe_death(&red_observers, &dead.card);
                for observer in &observers {
                    if !matches!(observer.card.definition.as_str(),"JC045"|"TK009")
                        && (dead.card.controller != observer.card.controller
                            || (observer.card.definition == "JC031" && dead.card.id == observer.card.id))
                    { continue; }
                    let mut source = observer.clone();
                    source.observed_death = Some(dead.clone());
                    self.emit_event(source.card.controller, source, Event::CharacterDeathObserved);
                }
            }
        }
        let mut simultaneous = self.effects.split_off(previous_effects).into_iter().collect::<Vec<_>>();
        simultaneous.sort_by_key(|e| match e {
            Effect::Declare { declaration } if matches!(declaration.ability.event,
                Some(Event::TimedDeath | Event::MarkedDeath | Event::HostDeath | Event::PlanObserved | Event::BQ044Sacrifice | Event::BQ086Death | Event::Next20WraithDeath | Event::JZ38HostDied | Event::Death | Event::CharacterDeathObserved | Event::BlackCharacterDeathObserved | Event::JZ34OtherDeath | Event::WM035HostDeath | Event::BQ079CorpseGrave)) =>
                (self.team(declaration.actor) != self.first_team, declaration.actor),
            _ => (true, usize::MAX),
        });
        self.effects.extend(simultaneous);
        if let Some(id)=group_instance {self.batch3_register_entry_order(&id,previous_effects);}
        let held = self.death_replacements.iter().filter(|d| !before_deaths.contains(&d.source.card.id))
            .map(|d| d.source.card.id.clone()).collect::<Vec<_>>();
        if !held.is_empty() {
            for death_instance in held { if !self.effects.iter().any(|e|matches!(e,Effect::DeathFinish{death_instance:id}if *id==death_instance)){self.effects.push_back(Effect::DeathFinish { death_instance });} }
            // Suspend the pre-existing tail (including the originating spell's
            // Bury) until the real death response and destination finish.
            let emitted = self.effects.split_off(previous_effects);
            let old_tail = std::mem::replace(&mut self.effects, emitted);
            self.effects.extend(old_tail);
        }
        receipts
    }
    pub(crate) fn death_observer_limit_reached(&self, d: &Declaration) -> bool {
        d.ability.event == Some(Event::CharacterDeathObserved) && d.source.card.definition == "JC031"
            && self.turn_ability_usage.iter().any(|u| u.source_instance == d.source.card.id
                && u.ability_key == d.ability.key && u.turn == self.turn && u.uses >= 1)
    }
}
