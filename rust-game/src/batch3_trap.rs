//! JZ26 observes actual inspection/destruction, never a view read. Continuous
//! JC057 inspection is a free, anytime information command with the existing
//! permission; the ordinary command transaction and room receipts still apply.
use crate::{catalog, engine::RuleResult, model::*, rules::*};
use serde::{Deserialize, Serialize};
const KEY:&str="batch3-jz26-trap";
const LABEL:&str="被敌方检视或消灭：可随机消灭原地区最低印刷费用的敌方角色";
#[derive(Clone,Debug,Serialize,Deserialize)]
pub enum HiddenEvent { Inspection, Destruction }
#[derive(Clone,Debug,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HiddenObservation {pub event_id:String,pub turn:u32,pub by:usize,pub event:HiddenEvent,pub blue_assets:Vec<Card>}
#[derive(Clone,Debug,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InspectionReceipt {pub event_id:String,pub source:String,pub hidden:String,pub inspector:usize,pub region_instance:String}
pub(crate) fn source_label(s:&SourceSnapshot)->&str {
    if s.card.face_down && (s.card.definition == "JZ26" || crate::plan_exec::event_plan(&s.card.definition, crate::effect_plan::Activation::HiddenAffected).is_some() || crate::plan_exec::event_plan(&s.card.definition, crate::effect_plan::Activation::HiddenThreat).is_some()) {"暗藏者"}else{crate::batch4_plans::label(&s.card)}
}
pub(crate) fn definition()->Definition {
    let mut d=with_abilities(vec![ability(KEY,LABEL,Timing::Fast,vec![],vec![],vec![Op::JZ26Trap{observation:None}],Some(Event::JZ26HiddenObserved))]);
    d.traits.stealth=true;d.traits.cannot_be_equipped=true;d
}
impl Game {
    fn blue_assets(&self,actor:usize)->Vec<Card>{self.players[actor].assets.iter().filter(|c|catalog::card(&c.definition).color=="蓝").take(2).cloned().collect()}
    fn jz26_capture(&self,by:usize,id:&str,event:HiddenEvent)->Option<(SourceSnapshot,HiddenObservation)> {
        let(r,c)=self.board(id)?;let actor=c.controller;
        if c.definition!="JZ26" || !c.face_down || by>=self.players.len() || self.players[actor].eliminated || !self.is_enemy(by,c){return None;}
        let blue_assets=self.blue_assets(actor);if blue_assets.len()!=2{return None;}
        Some((self.source_snapshot(c,Some(r)),HiddenObservation{event_id:String::new(),turn:self.turn,by,event,blue_assets}))
    }
    fn jz26_emit(&mut self,source:SourceSnapshot,mut o:HiddenObservation){
        o.event_id=self.id();let mut a=definition().abilities.remove(0);a.ops=vec![Op::JZ26Trap{observation:Some(o)}];
        self.effects.push_back(Effect::Declare{declaration:Declaration{actor:source.card.controller,source,ability:a}});
    }
    fn secret_observed(&self, by: usize, c: &Card) -> bool {
        crate::batch4_plans::secret(c) && self.is_enemy(by, c)
    }
    fn hidden_affected(&self, by: usize, card: &Card) -> bool {
        card.face_down && self.is_enemy(by, card) && self.text_rules(card).abilities.iter().any(|a| a.event == Some(Event::HiddenAffected))
    }
    pub(crate) fn observe_hidden_inspection(&mut self,by:usize,id:&str){
        if let Some((r, c)) = self.board(id).filter(|(_, c)| self.hidden_affected(by, c)) {
            self.queue_observed_plan(self.source_snapshot(c, Some(r)), Event::HiddenAffected, &player_id(by));
        }
        if let Some((r, c)) = self.in_play(id).filter(|(_, c)| self.secret_observed(by, c)) {
            self.emit_event(c.controller, self.source_snapshot(c, r), Event::SecretAffected);
        }
        if let Some((s,o))=self.jz26_capture(by,id,HiddenEvent::Inspection){self.jz26_emit(s,o);}
    }
    pub(crate) fn destroy_from_frame(&mut self,f:&ResolutionFrame,id:&str){
        // An automatic world frame's placeholder actor is not a player source.
        if catalog::card(&f.source.card.definition).kind=="region" {self.remove_dead(id,RemovalCause::Destroy);return;}
        self.destroy_as(f.actor,id);
    }
    pub(crate) fn destroy_as(&mut self,by:usize,id:&str){
        if let Some((r,c)) = self.in_play(id) {
            self.destroy_wave_as(by, vec![(id.into(), RemovalCause::Destroy, self.source_snapshot(c,r))]);
        }
    }
    pub(crate) fn destroy_wave_as(&mut self,by:usize,deaths:Vec<(String,RemovalCause,SourceSnapshot)>){
        let observations=deaths.iter().filter(|(_,cause,_)|matches!(cause,RemovalCause::Destroy))
            .filter_map(|(id,_,_)|self.jz26_capture(by,id,HiddenEvent::Destruction)).collect::<Vec<_>>();
        let traps = deaths.iter().filter(|(_, cause, s)| matches!(cause, RemovalCause::Destroy) && self.hidden_affected(by, &s.card))
            .map(|(_, _, s)| s.clone()).collect::<Vec<_>>();
        let secrets = deaths.iter().filter(|(_, cause, s)| matches!(cause, RemovalCause::Destroy) && self.secret_observed(by, &s.card))
            .map(|(_, _, s)| s.clone()).collect::<Vec<_>>();
        let deaths = deaths.into_iter().map(|(id, cause, source)| {
            let cause = if matches!(cause, RemovalCause::Destroy) && self.is_enemy(by, &source.card) {
                RemovalCause::EnemyDestroy
            } else { cause };
            (id, cause, source)
        }).collect();
        self.remove_death_batch(deaths);
        for s in traps {
            if self.in_play(&s.card.id).is_none() { self.queue_observed_plan(s, Event::HiddenAffected, &player_id(by)); }
        }
        for s in secrets {
            if self.in_play(&s.card.id).is_none() { self.emit_event(s.card.controller, s, Event::SecretAffected); }
        }
        for(s,o)in observations{if self.in_play(&s.card.id).is_none(){self.jz26_emit(s,o);}}
    }
    pub(crate) fn jz26_resolve(&mut self,f:&ResolutionFrame)->RuleResult<()> {
if self.blue_assets(f.actor).len()!=2{return Ok(());}
        let Some(r)=self.original_region(&f.source)else{return Ok(());};
        let candidates=self.region_characters(r).filter(|c|!c.face_down && self.is_enemy(f.actor,c)).collect::<Vec<_>>();
        let Some(min)=candidates.iter().map(|c|catalog::card(&c.definition).cost).min()else{return Ok(());};
        let ids=candidates.into_iter().filter(|c|catalog::card(&c.definition).cost==min).map(|c|c.id.clone()).collect::<Vec<_>>();
        let id=ids[self.random_below(ids.len())].clone();self.destroy_as(f.actor,&id);Ok(())
    }
    pub(crate) fn hidden_inspection_interrupts(&self, actor: usize, c: &Card) -> bool {
        self.is_enemy(actor, c) && crate::plan_exec::event_plan(&c.definition, crate::effect_plan::Activation::HiddenThreat).is_some()
    }

    fn inspect_permission(&self, viewer: usize, source: &Card, hidden: &Card) -> bool {
        !source.face_down && hidden.face_down && (self.printed_as(source, "JC057") && source.controller == viewer && !source.exhausted
            || self.hidden_inspection_interrupts(viewer, hidden) && self.is_enemy(viewer, source) && !self.text_blanked(source)
                && crate::plan_continuous::grants(source).iter().any(|g| matches!(g, crate::effect_plan::Grant::EnemyInspection {})))
    }

    pub(crate) fn jc057_can_inspect(&self,actor:usize,source:&str,hidden:&str)->bool {
        if self.status!="playing" || self.players.get(actor).is_none_or(|p|p.eliminated){return false;}
        self.board(source).zip(self.board(hidden)).is_some_and(|((r,s),(to,c))|r==to && self.region_live(r)
            && self.inspect_permission(actor, s, c))
    }
    pub(crate) fn jc057_inspection_known(&self,actor:usize,source:&str,hidden:&str,r:usize)->bool {
        self.jc057_can_inspect(actor,source,hidden) && self.inspection_receipts.iter().any(|p|p.inspector==actor && p.source==source && p.hidden==hidden && p.region_instance==self.regions[r].card.id)
    }
    pub(crate) fn inspect_hidden_command(&mut self,actor:usize,a:&Action)->RuleResult<()> {
        let source=a.card_id.as_deref().ok_or("检视缺少监控员来源")?;let hidden=a.target_id.as_deref().ok_or("检视缺少原暗藏者")?;
        if *a!=(Action{card_id:a.card_id.clone(),target_id:a.target_id.clone(),..Action::new("inspect-hidden")}) || !self.jc057_can_inspect(actor,source,hidden){return Err("检视仅限未横置监控员当前地区的原暗藏者，不消耗行动权".into());}
        if let Some(offer) = self.hidden_offer(actor, hidden) {
            self.pause_hidden(vec![offer], HiddenResume::Monitor { actor, source: source.into(), hidden: hidden.into() });
        } else {
            self.finish_monitor(actor, source, hidden);
        }
        Ok(())
    }
    fn finish_monitor(&mut self, actor: usize, source: &str, hidden: &str) {
        let r=self.board(hidden).unwrap().0;
        let event_id=self.id();
        let receipt=InspectionReceipt{event_id,source:source.into(),hidden:hidden.into(),inspector:actor,region_instance:self.regions[r].card.id.clone()};
        if let Some(old)=self.inspection_receipts.iter_mut().find(|p|p.source==source && p.hidden==hidden && p.inspector==actor){*old=receipt;}else{self.inspection_receipts.push(receipt);}
        // A deliberate repeated inspection is another real inspection; reads of
        // the remembered view and command-id retries are not new inspections.
        self.observe_hidden_inspection(actor,hidden);
    }
    pub(crate) fn jc057_inspection_actions(&self,actor:usize)->Vec<(Action,String)> {
        if self.status!="playing" || self.players.get(actor).is_none_or(|p|p.eliminated){return vec![];}
        self.regions.iter().filter(|r| !r.vacant).flat_map(|r| r.cards.iter().filter(|s| !s.face_down &&
            (self.printed_as(s, "JC057") || crate::plan_continuous::grants(s).iter().any(|g| matches!(g, crate::effect_plan::Grant::EnemyInspection {}))))
            .flat_map(move |s| r.cards.iter().filter(move |c| self.inspect_permission(actor, s, c)).map(move |c| (
                Action { card_id: Some(s.id.clone()), target_id: Some(c.id.clone()), ..Action::new("inspect-hidden") },
                format!("{}：检视暗藏者 [{}]", s.name(), c.id))))).collect()
    }
    pub(crate) fn prune_inspection_receipts(&mut self){
        let retained=self.inspection_receipts.iter().filter(|p|self.board(&p.source).zip(self.board(&p.hidden)).is_some_and(|((r,s),(to,c))|r==to && self.regions[r].card.id==p.region_instance && (self.printed_as(s, "JC057") && !s.face_down && c.face_down && s.controller==p.inspector || self.inspect_permission(p.inspector,s,c)))).cloned().collect();self.inspection_receipts=retained;
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum HiddenResume {
    Frame(ResolutionFrame),
    Broker(ResolutionFrame),
    Monitor { actor: usize, source: String, hidden: String },
}

impl Game {
    pub(crate) fn may_reveal_hidden(&self, c: &Card) -> bool {
        !self.hidden_reveal_barred && !self.players[c.controller].eliminated && self.meets_loyalty(c.controller, &c.definition, true)
            && !self.locked_prohibition(c, |p| matches!(p, crate::effect_plan::Prohibition::FlipLocked {}))
    }

    pub(crate) fn hidden_offer(&self, by: usize, id: &str) -> Option<Declaration> {
        let (r, c) = self.board(id)?;
        if !c.face_down || !self.is_enemy(by, c) { return None; }
        let ability = self.text_rules(c).abilities.iter().find(|a| a.event == Some(Event::HiddenThreat))?;
        self.may_reveal_hidden(c).then(|| Declaration {
            actor: c.controller, source: self.source_snapshot(c, Some(r)), ability: ability.clone(),
        })
    }

    pub(crate) fn hidden_step_offers(&self, f: &ResolutionFrame, op: &Op) -> Vec<Declaration> {
        use crate::effect_plan::{Effect as PlanEffect, InspectZone, PlanOp};
        let targeted = || f.targets.iter().filter_map(|t| self.hidden_offer(f.actor, &t.id)).collect();
        let effects = match op {
            Op::JC062Inspect | Op::WM044Inspect { .. } | Op::JZ46InspectHiddenCriminal => return targeted(),
            Op::Destroy(EntityRef::Target(slot)) => return self.hidden_offer(f.actor, &f.targets[*slot].id).into_iter().collect(),
            Op::XG19Resolve { mode, .. } if *mode != 1 => return targeted(),
            Op::Plan(reference) => match reference.op() {
                PlanOp::Inspect { from: InspectZone::Hidden } => return targeted(),
                PlanOp::Apply { effects, .. } if effects.iter().any(|e| matches!(e, PlanEffect::Destroy { .. } | PlanEffect::DestroyMatching { filter: Some(_), .. })) => effects.as_slice(),
                _ => return vec![],
            },
            Op::JZ37DestroyWorld | Op::BQ051Sweep => &[],
            _ => return vec![],
        };
        self.regions.iter().enumerate().flat_map(|(r, region)| region.cards.iter().map(move |c| (r, c)))
            .filter(|(r, c)| matches!(op, Op::JZ37DestroyWorld)
                || matches!(op, Op::BQ051Sweep) && self.bq051_region(f.actor, *r)
                || effects.iter().any(|e| match e {
                    PlanEffect::Destroy { entity } => entity.id(f) == c.id,
                    PlanEffect::DestroyMatching { filter: Some(filter), region, .. } =>
                        region.is_none_or(|area| self.plan_region(area, &f.source, f.chosen_region) == Some(*r))
                            && filter.matches(self, &f.source.card, c, false),
                    _ => false,
                }))
            .filter_map(|(_, c)| self.hidden_offer(f.actor, &c.id)).collect()
    }

    pub(crate) fn pause_hidden(&mut self, mut offers: Vec<Declaration>, action: HiddenResume) {
        offers.sort_by_key(|d| (self.team(d.actor) != self.first_team, d.actor));
        let id = self.id();
        let lower_stack = self.stack.iter().map(|s| s.id.clone()).collect();
        let pending = self.pending.take().map(Box::new);
        self.effects.push_front(Effect::ResumeHidden { id, lower_stack, action: Box::new(action), pending });
        for declaration in offers.into_iter().rev() {
            self.effects.push_front(Effect::Declare { declaration });
        }
    }

    pub(crate) fn resume_hidden(&mut self, action: HiddenResume) -> RuleResult<()> {
        match action {
            HiddenResume::Frame(mut frame) => {
                frame.guard = GuardState::Unchecked;
                self.continue_frame(frame, true)
            }
            HiddenResume::Broker(frame) => self.finish_broker_inspection(frame),
            HiddenResume::Monitor { actor, source, hidden } => {
                if self.jc057_can_inspect(actor, &source, &hidden) { self.finish_monitor(actor, &source, &hidden); }
                Ok(())
            }
        }
    }
}
