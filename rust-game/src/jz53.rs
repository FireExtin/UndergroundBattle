//! JZ53: actual grave departures, never inferred from end-of-command counts.
use crate::{catalog,model::*,rules::*};
use serde::{Serialize,Deserialize};
pub(crate) const ID:&str="JZ53";
pub(crate) const LEAVE:&str="jz53-grave-departure";
#[derive(Clone,Debug,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Departure{#[serde(default,skip_serializing_if="Option::is_none")] pub headquarters:Option<String>,pub event_id:String,pub turn:u32,pub owner:usize,pub card:Card}
fn owns(o:&Op)->bool{match o{Op::JZ53Generate{..}=>true,Op::ForEachLivingPlayer(v)|Op::ForEachLivingPlayerFromActor(v)=>v.iter().any(owns),Op::IfTargetExhausted{exhausted,ready,..}=>owns(exhausted)||owns(ready),_=>false}}
pub(crate) fn related(a:&AbilitySpec)->bool{a.key.starts_with("jz53-")||a.event==Some(Event::JZ53GraveDeparture)||a.ops.iter().chain(a.modes.iter().flat_map(|m|&m.ops)).any(owns)}
pub(crate) fn frame_related(f:&ResolutionFrame)->bool{f.ability_key.starts_with("jz53-")||f.steps.iter().any(|s|owns(&s.op))}
pub(crate) fn definition()->Definition{with_abilities(vec![ability(LEAVE,"角色离开本人墓地：在目标地区生成行尸",Timing::Fast,vec![],vec![target(Zone::Region,EntityKind::Any,Relation::Any,Range::Anywhere)],vec![Op::JZ53Generate{departure:None}],Some(Event::JZ53GraveDeparture))])}
impl Game{
 pub(crate) fn take_grave_observed(&mut self,seat:usize,index:usize)->Card {
    let c=self.players[seat].graveyard.remove(index);self.jz53_observe_departure(&c,seat,None);c
 }
 pub(crate) fn jz53_observe_departure(&mut self,c:&Card,seat:usize,headquarters:Option<String>) {
    if catalog::card(&c.definition).kind!="character"||self.players[seat].eliminated{return;}
    self.character_left_grave[seat] = true;
    let destination=headquarters.as_ref().map_or(crate::bq095::Destination::Graveyard(seat),|id|crate::bq095::Destination::Headquarters(id.clone()));
    let sources=self.in_play_cards().into_iter().filter(|(_,s)|self.printed_as(s, ID)&&!s.face_down&&!self.players[s.controller].eliminated&&self.bq095_own_reference(s)==destination).map(|(r,s)|self.source_snapshot(s,r)).collect::<Vec<_>>();
    if sources.is_empty(){return;}
    let departure=Departure{headquarters,event_id:self.id(),turn:self.turn,owner:seat,card:c.clone()};
    for source in sources {let mut ability=definition().abilities.remove(0);ability.ops=vec![Op::JZ53Generate{departure:Some(departure.clone())}];self.effects.push_back(Effect::Declare{declaration:Declaration{actor:source.card.controller,source,ability}});}
 }

 pub(crate) fn jz53_generate(&mut self,f:&ResolutionFrame) {if !self.players[f.actor].eliminated&&self.valid_bound_target(f.actor,&f.source,&f.targets[0]){let r=f.targets[0].public.region.unwrap();let c=self.make_generated(crate::generated::GeneratedKind::Walker,f.actor);let id=c.id.clone();self.regions[r].cards.push(c);self.enter_triggers(f.actor,"TK001",&id,false);}}
}
