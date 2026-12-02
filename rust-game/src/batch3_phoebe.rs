//! CQ07 is the reviewed blue replacement for deferred CQ11. Target observations
//! freeze the actual paid enemy spell and each distinct face-up character.
use crate::{catalog, model::*, rules::*};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

pub(crate) const ENTER: &str = "batch3-cq07-enter";
pub(crate) const TARGETED: &str = "batch3-cq07-targeted";

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SpellTargetObservation {
    pub event_id: String,
    pub turn: u32,
    pub spell: SourceSnapshot,
    pub spell_ability: String,
    pub target: SourceSnapshot,
    pub subtypes: Vec<String>,
}

pub(crate) fn definition() -> Definition {
    with_abilities(vec![
        ability(ENTER, "进场：本方秘社没有隐秘标志时放置隐秘1", Timing::Fast,
            vec![], vec![], vec![Op::CQ07EnterMoon], Some(Event::Enter)),
        ability(TARGETED, "本方吸血鬼或法师成为敌方事务目标：抓1", Timing::Fast,
            vec![], vec![], vec![Op::CQ07SpellTargeted { observation: None }], Some(Event::CQ07SpellTargeted)),
    ])
}

impl Game {
    pub(crate) fn cq07_observe_spell_targets(&mut self, frame: &ResolutionFrame) {
        let books = self.attachments.iter().filter(|a| !a.card.face_down
            && crate::plan_exec::event_plan(&a.card.definition, crate::effect_plan::Activation::HostSpellTarget).is_some()
            && frame.targets.iter().any(|t| t.id == a.host_id) && self.board(&a.host_id).is_some())
            .map(|a| self.source_snapshot(&a.card, self.attachment_region(a))).collect::<Vec<_>>();
        for source in books { self.emit_event(source.card.controller, source, crate::rules::Event::HostSpellTarget); }
        if frame.targets.is_empty() { return; }
        let mut sources = self.regions.iter().enumerate().filter(|(_, r)| !r.vacant)
            .flat_map(|(r, region)| region.cards.iter().map(move |c| (r, c)))
            .filter(|(_, c)| self.printed_as(c, "CQ07") && !c.face_down && !self.players[c.controller].eliminated)
            .map(|(r, c)| self.source_snapshot(c, Some(r))).collect::<Vec<_>>();
        if sources.is_empty() { return; }
        sources.sort_by_key(|s| (self.team(s.card.controller) != self.first_team, s.card.controller));
        let mut seen = BTreeSet::new();
        let targets = frame.targets.iter().filter(|t| seen.insert(t.id.clone()))
            .filter_map(|t| self.board(&t.id))
            .filter(|(_, c)| !c.face_down && catalog::card(&c.definition).kind == "character")
            .filter_map(|(r, c)| {
                let types = self.current_subtypes(c);
                types.iter().any(|t| t == "吸血鬼" || t == "法师")
                    .then(|| (self.source_snapshot(c, Some(r)), types))
            }).collect::<Vec<_>>();
        for source in sources {
            for (target, subtypes) in &targets {
                if target.card.controller != source.card.controller || !self.is_enemy(frame.actor, &target.card) { continue; }
                let observation = SpellTargetObservation {
                    event_id: frame.frame_id.clone(), turn: self.turn, spell: frame.source.clone(),
                    spell_ability: frame.ability_key.clone(), target: target.clone(), subtypes: subtypes.clone(),
                };
                let mut a = definition().abilities.remove(1);
                a.ops = vec![Op::CQ07SpellTargeted { observation: Some(observation) }];
                self.effects.push_back(Effect::Declare { declaration: Declaration {
                    actor: source.card.controller, source: source.clone(), ability: a,
                }});
            }
        }
    }
}
