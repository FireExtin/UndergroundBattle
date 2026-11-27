//! WM031: actual first marker placement, forced respondable choice, then wounds.
use crate::{catalog,engine::RuleResult,model::*,rules::*,marker_placement::MarkerPlacement};
use serde::{Serialize,Deserialize};
use std::collections::{BTreeMap,BTreeSet};
pub(crate) const ID:&str="WM031";
pub(crate) const KEY:&str="wm031-first-marker";
const KIND:&str="wm031-character";
const TITLE:&str="选择一个本方角色承受凌虐恶魔的1点创伤";
#[derive(Clone,Debug,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Observation{pub placement:MarkerPlacement,pub source:SourceSnapshot,pub chain:Vec<Attachment>}
#[derive(Clone,Debug,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Victims{pub seat:usize,pub selected:Vec<(usize,String)>}
fn ability_for(event:Option<Box<Observation>>)->AbilitySpec{ability(KEY,"首次放置标志：每位玩家选择角色，各造成创伤1",Timing::Fast,vec![],vec![],vec![Op::WM031Wound{event}],Some(Event::MarkerPlaced))}
pub(crate) fn definition()->Definition{let mut d=with_abilities(vec![ability_for(None)]);d.traits.wound=1;d}
pub(crate) fn related(a:&AbilitySpec)->bool{a.key==KEY||a.event==Some(Event::MarkerPlaced)||a.ops.iter().any(|o|matches!(o,Op::WM031Wound{..}))}
impl Game{
 pub(crate) fn wm031_observe(&mut self,event:&MarkerPlacement,_physical_first:bool){
  let mut id=event.carrier.id.clone();let mut chain=vec![];let mut visited=BTreeSet::new();
  while visited.insert(id.clone()) {
   let Some((region,c))=self.in_play(&id)else{break};
   if c.definition==ID&&!self.wm031_observations.iter().any(|o|o.source.card.id==id){
    let source=self.source_snapshot(c,region);let actor=c.controller;
    let o=Observation{placement:event.clone(),source:source.clone(),chain:chain.clone()};
    self.wm031_observations.push(o.clone());
    if !source.card.face_down&&!self.players[actor].eliminated{self.effects.push_back(Effect::Declare{declaration:Declaration{actor,source,ability:ability_for(Some(Box::new(o)))}});}
   }
   let Some(a)=self.attachments.iter().find(|a|a.card.id==id&&self.attachment_host_valid(a)).cloned()else{break};
   id=a.host_id.clone();chain.push(a);
  }
 }
 pub(crate) fn wm031_forced(&mut self,d:&Declaration)->RuleResult<bool>{if !related(&d.ability){return Ok(false)}if !self.players[d.actor].eliminated{let f=self.make_frame(d.actor,d.source.clone(),&d.ability,vec![],vec![],None);self.dispatch_frame(f,d.ability.label.clone(),None,ResponsePolicy::Respondable);}Ok(true)}
 fn wm031_options(&self,seat:usize)->Vec<ChoiceOption>{self.in_play_cards().into_iter().filter(|(_,c)|!c.face_down&&c.controller==seat&&catalog::card(&c.definition).kind=="character").map(|(r,c)|ChoiceOption{id:c.id.clone(),label:catalog::card(&c.definition).name.clone(),card:Some(self.card_view(c,seat,r,None))}).collect()}
 pub(crate) fn wm031_continue(&mut self,f:ResolutionFrame,mut v:Victims)->RuleResult<()>{while v.seat<self.players.len(){let seat=v.seat;let options=self.wm031_options(seat);if !self.players[seat].eliminated&&!options.is_empty(){self.choice(seat,KIND,TITLE.into(),options,1,1,None,ChoiceResolution::Frame{frame:Box::new(f),choice:FrameChoice::WM031Victims(v)});self.pending.as_mut().unwrap().choice.allow_decline=Some(false);return Ok(())}v.seat+=1;}
  self.place_wounds(v.selected.into_iter().map(|(_,id)|(id,1)).collect::<BTreeMap<_,_>>())?;self.settle_deaths();Ok(())
 }
 pub(crate) fn wm031_choose(&mut self,f:ResolutionFrame,mut v:Victims,seat:usize,a:&Action,ids:&[String])->RuleResult<()>{if seat!=v.seat||ids.len()!=1||*a!=(Action{choice_id:a.choice_id.clone(),selected:Some(ids.to_vec()),..Action::new("choose")})||!self.wm031_options(seat).iter().any(|o|o.id==ids[0]){return Err("凌虐恶魔须由本玩家选择一个实际操控角色".into());}v.selected.push((seat,ids[0].clone()));v.seat+=1;self.wm031_continue(f,v)}
}
