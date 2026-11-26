//! Closed original BQ052. Generation uses the existing preparation observation;
//! the three sacrifices are an atomic cost, never a post-response choice.
use crate::{engine::RuleResult, model::*, rules::*};
use std::collections::BTreeSet;
pub(crate) const ID: &str = "BQ052";
pub(crate) const PREPARE: &str = "bq052-prepare-tentacle";
pub(crate) const PLACE: &str = "bq052-sacrifice-three-place-core";
use crate::rules::same;
pub(crate) fn definition()->Definition {
    let host=target(Zone::Society,EntityKind::Any,Relation::ControlledByActor,Range::Anywhere);
    let mut attach=ability("attach","结附本方秘社",Timing::Standard,vec![],vec![host.clone()],vec![],None);attach.play_only=true;
    let prepare=ability(PREPARE,"准备：随机地区生成一个触手",Timing::Fast,vec![],vec![],vec![Op::BQ052Prepare{event_id:None}],Some(Event::Prepare));
    let mut place=ability(PLACE,"牺牲三个本方触手：核心区核心随机进场",Timing::Standard,vec![Cost::BQ052SacrificeThree],vec![],vec![Op::BQ052PlaceCore],None);place.activation_only=true;
    let mut d=with_abilities(vec![attach,prepare,place]);
    d.attachment=Some(AttachmentSpec{controls_host:false,host_subtype_change:SubtypeChange::None,host,host_icons:Icons::default(),host_temporary_icons:None,host_barrier:false,host_defense_bonus:0,host_leaves:HostLeaveDestination::OwnerGraveyard});
    d.modifiers.push(StaticModifier::BQ052TentacleInfluence);d
}
pub(crate) fn validate_ability(id:&str,a:&AbilitySpec)->RuleResult<()> {
    if id!=ID{return Err("BQ052能力不能移植".into());}
    if a.key==PREPARE{return crate::jc035::validate_ability(id,a);}
    if !definition().abilities.iter().any(|v|same(a,v)){return Err("BQ052须保留原费用、宿主和完整程序".into());}Ok(())
}
impl Game {
    pub(crate) fn bq052_influence(&self,c:&Card)->u32 {
        if !crate::tentacle::character(c)||!self.board(&c.id).is_some_and(|(_,live)|live==c){return 0;}
        let actor=c.controller;
        if self.players.get(actor).is_none_or(|p|p.eliminated){return 0;}
        let active=self.players[actor].society_zone.secrecy>0||self.regions.iter().filter(|r|!r.vacant).flat_map(|r|&r.cards).any(|core|!core.face_down&&core.owner==actor&&core.controller==actor&&self.selected_core_card(core));
        if !active{return 0;}
        self.attachments.iter().filter(|a|a.card.definition==ID&&!a.card.face_down&&a.card.controller==actor&&a.host_id==format!("society:p{actor}")&&self.attachment_host_valid(a)).count() as u32
    }
    pub(crate) fn bq052_generate(&mut self,actor:usize)->RuleResult<()> {
        if self.players.get(actor).is_none_or(|p|p.eliminated){return Ok(());}
        let regions=(0..self.regions.len()).filter(|r|self.region_live(*r)).collect::<Vec<_>>();
        if regions.is_empty(){return Ok(());}
        let region=regions[self.random_below(regions.len())];
        let c=self.make_generated(crate::generated::GeneratedKind::Tentacle,actor)?;let id=c.id.clone();
        self.regions[region].cards.push(c);
        self.enter_triggers(actor,crate::tentacle::ID,&id,false);Ok(())
    }
    pub(crate) fn bq052_trios(&self,actor:usize)->Vec<Vec<String>> {
        let ids=self.regions.iter().filter(|r|!r.vacant).flat_map(|r|&r.cards).filter(|c|c.controller==actor&&crate::tentacle::character(c)).map(|c|c.id.clone()).collect::<Vec<_>>();
        let mut out=vec![];for i in 0..ids.len(){for j in i+1..ids.len(){for k in j+1..ids.len(){out.push(vec![ids[i].clone(),ids[j].clone(),ids[k].clone()]);}}}out
    }
    pub(crate) fn bq052_pay(&mut self,actor:usize,source:&SourceSnapshot,spec:&AbilitySpec,a:&Action)->RuleResult<PaidCost> {
        validate_ability(&source.card.definition,spec)?;
        if spec.key!=PLACE||!self.attachments.iter().any(|v|v.card.id==source.card.id&&v.card.controller==actor&&v.host_id==format!("society:p{actor}")&&self.attachment_host_valid(v))
            ||*a!=(Action{card_id:a.card_id.clone(),ability_id:Some(PLACE.into()),cost_selected:a.cost_selected.clone(),..Action::new("activate")}){return Err("BQ052牺牲必须来自原本方秘社附属行动".into());}
        let ids=a.cost_selected.as_ref().filter(|ids|ids.len()==3&&ids.iter().collect::<BTreeSet<_>>().len()==3).ok_or("须牺牲三个不同的本方触手")?;
        let mut victims=vec![];
        for id in ids {let (r,c)=self.board(id).filter(|(_,c)|c.controller==actor&&crate::tentacle::character(c)).ok_or("费用须是三个实际本方明置触手")?;let mut proof=self.source_snapshot(c,Some(r));proof.source_region_instance=Some(self.regions[r].card.id.clone());victims.push(proof);}
        let wave=victims.iter().map(|s|(s.card.id.clone(),RemovalCause::Sacrifice,s.clone())).collect();
        self.destroy_wave_as(actor,wave);Ok(PaidCost::BQ052Sacrificed(victims))
    }
    pub(crate) fn bq052_place_core(&mut self,f:&ResolutionFrame)->RuleResult<()> {
if f.cursor!=1{return Err("BQ052须执行原单步结算".into());}
        if self.players[f.actor].eliminated{return Ok(());}
        let Some(index)=self.core_zones.iter().position(|z|z.owner==f.actor&&z.card.is_some())else{return Ok(());};
        let regions=(0..self.regions.len()).filter(|r|self.region_live(*r)).collect::<Vec<_>>();if regions.is_empty(){return Ok(());}
        let region=regions[self.random_below(regions.len())];let c=self.core_zones[index].card.take().unwrap();let c=self.reset_zone_card(c);let id=c.id.clone();let definition=c.definition.clone();
        self.regions[region].cards.push(c);
        // The printed effect already chose its random region; chaos must not reroll it.
        self.enter_triggers_with_extra(f.actor,&definition,&id,false,None,None,true);Ok(())
    }
}
