//! Finite pre-grave departure continuation. Death observation is unchanged;
//! only an XG25's destination awaits its ordinary optional trigger/responses.
use crate::{engine::RuleResult, model::*};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum DeathDestination {
    Grave { instance: String },
    Sealed { instance: String, host: String },
    DeckTop,
    Removed,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PendingDeath {
    #[serde(default, skip_serializing_if="std::ops::Not::not")]
    pub observed_seal: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub declared_frame: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub blood: Option<crate::msbq01::BloodDeparture>,
    pub turn: u32,
    pub source: SourceSnapshot,
    pub transition_instance: String,
    pub card: Option<Card>,
    pub baseline_stack: Vec<String>,
    pub declaration_choice: Option<String>,
    pub destination: Option<DeathDestination>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DeathWait {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub blood: Option<crate::msbq01::BloodDeparture>,
    pub source: SourceSnapshot,
    pub destination: Option<DeathDestination>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum DeathCallerKind {
    BQ044Core {state:crate::bq044_core::State<crate::bq044_core::AfterSacrifice>},
    Frame,
    CQ15Search {
        search: crate::import20_swords::SwordSearch,
    },
    JZ24 {
        remaining_players: Vec<usize>,
    },
    JZ35 {
        returns: Vec<crate::jz35::HostReturn>,
    },
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DeathCaller {
    pub frame: Box<ResolutionFrame>,
    pub waits: Vec<DeathWait>,
    pub kind: DeathCallerKind,
}
impl Game {
    pub(crate) fn death_instances(&self) -> BTreeSet<String> {
        self.death_replacements
            .iter()
            .map(|d| d.source.card.id.clone())
            .collect()
    }
    pub(crate) fn hold_pregrave_death(&mut self, source: &SourceSnapshot, card: Card, observed_seal: bool) {
        self.death_replacements.push(PendingDeath {
            observed_seal,
            blood: None,
            declared_frame: None,
            turn: self.turn,
            source: source.clone(),
            transition_instance: card.id.clone(),
            card: Some(card),
            baseline_stack: self.stack.iter().map(|s| s.id.clone()).collect(),
            declaration_choice: None,
            destination: None,
        });
    }
    pub(crate) fn death_boundary_waits(&self, id: &str) -> bool {
        self.death_replacements
            .iter()
            .find(|d| d.source.card.id == id)
            .is_some_and(|d| {
                (d.observed_seal || d.destination.is_none())
                    && self.stack.iter().any(|s| !d.baseline_stack.contains(&s.id))
            })
    }
    /// Freeze the actual lower stack when this optional trigger is offered,
    /// after payment has created its original caller and any earlier sibling
    /// declarations. No card-specific receipt exception or second stack is used.
    pub(crate) fn record_pregrave_choice(&mut self) {
        self.record_msbq01_choice();
        let Some((source, choice)) = self.pending.as_ref().and_then(|p| match &p.resolution {
            ChoiceResolution::Declare { declaration, .. }
                if declaration.ability.key == crate::next20_black_wraiths::SEAL =>
            {
                Some((declaration.source.card.id.clone(), p.choice.id.clone()))
            }
            _ => None,
        }) else {
            return;
        };
        let baseline = self.stack.iter().map(|s| s.id.clone()).collect();
        let d = self
            .death_replacements
            .iter_mut()
            .find(|d| d.source.card.id == source)
            .unwrap();
        d.baseline_stack = baseline;
        d.declaration_choice = Some(choice);
    }
    pub(crate) fn decline_pregrave_declaration(&mut self, d: &Declaration) {
        if matches!(d.ability.event, Some(crate::rules::Event::HostBlink | crate::rules::Event::HostLeave | crate::rules::Event::HostDeath))
            && self.awaiting_collection.remove(&d.source.card.id) {
            self.settle_attachments();
        }
        if d.ability.event == Some(crate::rules::Event::Death) && crate::plan_exec::releases_at_death(&d.source.card) {
            self.return_sealed_cards(&d.source.card.id);
        }
        if let Some(id)=crate::msbq01::declaration_id(d){return self.commit_pregrave_fallback(id);}
        if d.ability.key == crate::next20_black_wraiths::SEAL {
            self.decline_ghost_seal(&d.source.card.id);
        }
    }
    pub(crate) fn cancel_pregrave_frame(&mut self, f: &ResolutionFrame) {
        if (crate::plan_exec::ability_plan(&f.source.card.definition, &f.ability_key).is_some_and(|a| a.activation == crate::effect_plan::Activation::HostLeave)
            || f.steps.iter().any(|s| matches!(&s.op, crate::rules::Op::Plan(r) if matches!(r.op(),
            crate::effect_plan::PlanOp::CollectOnSociety {} | crate::effect_plan::PlanOp::PlaceCharacter { from: crate::effect_plan::PlaceFrom::DeadHost | crate::effect_plan::PlaceFrom::FirstDeckCharacter, .. }))))
            && self.awaiting_collection.remove(&f.source.card.id) {
            self.settle_attachments();
        }
        if let Some(id)=crate::msbq01::frame_id(f){return self.commit_pregrave_fallback(id);}
        if f.ability_key == crate::next20_black_wraiths::SEAL {
            self.decline_ghost_seal(&f.source.card.id);
        }
    }
    /// Preserve the exact old caller cursor, payment and frozen source. The
    /// destination barriers already precede its old queue tail (including Bury).
    pub(crate) fn defer_death_caller(
        &mut self,
        frame: ResolutionFrame,
        kind: DeathCallerKind,
        before: &BTreeSet<String>,
    ) -> bool {
        let waits = self
            .death_replacements
            .iter()
            .filter(|d| !before.contains(&d.source.card.id))
            .map(|d| DeathWait {
                blood: d.blood.clone(),
                source: d.source.clone(),
                destination: d.destination.clone(),
            })
            .collect::<Vec<_>>();
        if waits.is_empty() {
            return false;
        }
        let at=self.effects.iter().rposition(|e|matches!(e,Effect::DeathFinish{death_instance} if waits.iter().any(|w|w.source.card.id==*death_instance))).unwrap()+1;
        self.effects.insert(
            at,
            Effect::DeathCaller {
                caller: Box::new(DeathCaller {
                    frame: Box::new(frame),
                    waits,
                    kind,
                }),
            },
        );
        true
    }
    pub(crate) fn resolve_xg25_death(&mut self, f: &ResolutionFrame) {
        let host = &f.targets[0].id;
        // Card-text inference accepted as test premise: the condition is in the
        // effect body, so response-time loss of the moon falls back to grave.
        if self.xg25_replaces_death(&f.source)
            && self.seal_host_valid(host)
            && self.valid_bound_target(f.actor, &f.source, &f.targets[0])
        {
            self.seal_pregrave(&f.source.card.id, f.actor, host);
        } else {
            self.decline_ghost_seal(&f.source.card.id);
        }
    }
    fn decline_ghost_seal(&mut self, id: &str) {
        if !self.death_replacements.iter().find(|d| d.source.card.id == id).unwrap().observed_seal {
            self.commit_pregrave_fallback(id);
        }
    }

    pub(crate) fn seal_pregrave(&mut self, dead: &str, actor: usize, host: &str) {
        let i = self
            .death_replacements
            .iter()
            .position(|d| d.source.card.id == dead)
            .unwrap();
        if let Some(c) = self.death_replacements[i].card.take() {
            self.seal_card_on_valid_host(c, actor, host);
            let instance = self.sealed_cards.last().unwrap().card.id.clone();
            self.death_replacements[i].destination = Some(DeathDestination::Sealed {
                instance,
                host: host.into(),
            });
        }
    }

    pub(crate) fn commit_pregrave_fallback(&mut self, id: &str) {
        let index = self
            .death_replacements
            .iter()
            .position(|d| d.source.card.id == id)
            .unwrap();
        if let Some(c) = self.death_replacements[index].card.take() {
            let owner = c.owner;
            let instance = c.id.clone();
            // Independent encounter cards belong to no seat; they shuffle back into the world deck.
            let destination = if owner == crate::encounter::INDEPENDENT {
                self.recycle_encounter(&c);
                DeathDestination::Removed
            } else if self.players[owner].eliminated {
                DeathDestination::Removed
            } else {
                self.commit_grave_destination(c, None);
                DeathDestination::Grave { instance }
            };
            self.death_replacements[index].destination = Some(destination);
        }
    }
    pub(crate) fn finish_pregrave_death(&mut self, id: &str) {
        if let Some(c) = self.death_replacements.iter().find(|d| d.source.card.id == id).unwrap().card.as_ref() {
            if let Some(subtype) = self.grave_seal_subtype(c) {
                let options = self.grave_seal_regions(c, subtype);
                if !options.is_empty() {
                    self.choice(c.owner, "graveSealRegion", "可改为封印在目标水域地区".into(), options, 0, 1, None,
                        ChoiceResolution::DeathGraveSeal { dead: id.into() });
                    return;
                }
            }
        }
        self.finish_grave_destination(id);
    }

    pub(crate) fn finish_grave_destination(&mut self, id: &str) {
        self.commit_pregrave_fallback(id);
        let index = self
            .death_replacements
            .iter()
            .position(|d| d.source.card.id == id)
            .unwrap();
        let completed = self.death_replacements.remove(index);
        let result = completed.destination.unwrap();
        if let DeathDestination::Grave { instance } = &result {
            self.grave_returns(&completed.source, instance);
        }
        for e in &mut self.effects {
            if let Effect::DeathCaller { caller } = e {
                for w in &mut caller.waits {
                    if w.source.card.id == id {
                        w.destination = Some(result.clone());
                    }
                }
                if let DeathCallerKind::JZ35 { returns } = &mut caller.kind {
                    for r in returns {
                        if r.death.deferred_death.as_deref() == Some(id) {
                            r.death.deferred_death = None;
                            r.death.grave_instance = match &result {
                                DeathDestination::Grave { instance } => instance.clone(),
                                _ => String::new(),
                            };
                        }
                    }
                }
            }
        }
    }
    pub(crate) fn resume_death_caller(&mut self, c: DeathCaller) -> RuleResult<()> {
        if self.players[c.frame.actor].eliminated {
            return Ok(());
        }
        match c.kind {
            DeathCallerKind::BQ044Core{state}=>self.bq044_core_after(*c.frame,state),
            DeathCallerKind::Frame => self.resolve_frame(*c.frame),
            DeathCallerKind::CQ15Search { search } => { self.cq15_search_after_death(*c.frame, search); Ok(()) },
            DeathCallerKind::JZ24 { remaining_players } => {
                self.jz24_next(*c.frame, remaining_players); Ok(())
            }
            DeathCallerKind::JZ35 { returns } => self.jz35_return_hosts(&returns),
        }
    }
    pub(crate) fn cancel_pregrave_owner(&mut self, owner: usize) {
        self.cancel_msbq01_owner(owner);
        for d in &mut self.death_replacements {
            if d.source.card.owner == owner {
                d.card = None;
                d.destination = Some(DeathDestination::Removed);
            }
        }
        self.stack.retain(|s| {
            s.frame.as_ref().is_none_or(|f| {
                f.ability_key != crate::next20_black_wraiths::SEAL || f.source.card.owner != owner
            })
        });
        self.effects.retain(|e|!matches!(e,Effect::Declare{declaration:d} if d.ability.key==crate::next20_black_wraiths::SEAL&&d.source.card.owner==owner));
        if self.pending.as_ref().is_some_and(|p|matches!(&p.resolution,ChoiceResolution::Declare{declaration:d,..} if d.ability.key==crate::next20_black_wraiths::SEAL&&d.source.card.owner==owner)){self.pending=None;}
    }
}
