//! Closed JZ53: actual grave departures, never inferred from end-of-command counts.
use crate::{catalog,engine::RuleResult,model::*,rules::*};
use serde::{Serialize,Deserialize};
use std::collections::BTreeSet;
pub(crate) const ID:&str="JZ53";
pub(crate) const ENTER:&str="jz53-entry-recover";
pub(crate) const LEAVE:&str="jz53-grave-departure";
#[derive(Clone,Debug,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Departure{#[serde(default,skip_serializing_if="Option::is_none")] pub headquarters:Option<String>,pub event_id:String,pub turn:u32,pub owner:usize,pub card:Card}
use crate::rules::same;
fn owns(o:&Op)->bool{match o{Op::JZ53Generate{..}=>true,Op::ForEachLivingPlayer(v)|Op::ForEachLivingPlayerFromActor(v)=>v.iter().any(owns),Op::IfTargetExhausted{exhausted,ready,..}=>owns(exhausted)||owns(ready),_=>false}}
pub(crate) fn related(a:&AbilitySpec)->bool{a.key.starts_with("jz53-")||a.event==Some(Event::JZ53GraveDeparture)||a.ops.iter().chain(a.modes.iter().flat_map(|m|&m.ops)).any(owns)||a.targets.iter().any(|t|t.predicate==Some(TargetPredicate::JZ53OwnDeathCharacter))}
fn frame_related(f:&ResolutionFrame)->bool{f.ability_key.starts_with("jz53-")||f.steps.iter().any(|s|owns(&s.op))}
pub(crate) fn definition()->Definition{let mut t=target(Zone::Graveyard,EntityKind::Character,Relation::OwnedByActor,Range::Anywhere);t.predicate=Some(TargetPredicate::JZ53OwnDeathCharacter);with_abilities(vec![ability(ENTER,"进场：本人墓地死亡领域角色回手",Timing::Fast,vec![],vec![t],vec![Op::Move(EntityRef::Target(0),Destination::ActorHand)],Some(Event::Enter)),ability(LEAVE,"角色离开本人墓地：在目标地区生成行尸",Timing::Fast,vec![],vec![target(Zone::Region,EntityKind::Any,Relation::Any,Range::Anywhere)],vec![Op::JZ53Generate{departure:None}],Some(Event::JZ53GraveDeparture))])}
pub(crate) fn validate_ability(id:&str,a:&AbilitySpec)->RuleResult<()>{let mut expected=definition().abilities.into_iter().find(|v|v.key==a.key).ok_or("尸舞没有该印刷能力")?;if let [Op::JZ53Generate{departure}]=a.ops.as_slice(){expected.ops=vec![Op::JZ53Generate{departure:departure.clone()}];}if id!=ID||!same(a,&expected){return Err("尸舞必须保留完整原定义".into());}Ok(())}
impl Game{
 pub(crate) fn take_grave_observed(&mut self,seat:usize,index:usize)->Card {
    let c=self.players[seat].graveyard.remove(index);self.jz53_observe_departure(&c,seat,None);c
 }
 pub(crate) fn jz53_observe_departure(&mut self,c:&Card,seat:usize,headquarters:Option<String>) {
    if catalog::card(&c.definition).kind!="character"||self.players[seat].eliminated{return;}
    let destination=headquarters.as_ref().map_or(crate::bq095::Destination::Graveyard(seat),|id|crate::bq095::Destination::Headquarters(id.clone()));
    let sources=self.in_play_cards().into_iter().filter(|(_,s)|s.definition==ID&&!s.face_down&&!self.players[s.controller].eliminated&&self.bq095_own_reference(s)==destination).map(|(r,s)|self.source_snapshot(s,r)).collect::<Vec<_>>();
    if sources.is_empty(){return;}
    let departure=Departure{headquarters,event_id:self.id(),turn:self.turn,owner:seat,card:c.clone()};
    for source in sources {let mut ability=definition().abilities.remove(1);ability.ops=vec![Op::JZ53Generate{departure:Some(departure.clone())}];self.effects.push_back(Effect::Declare{declaration:Declaration{actor:source.card.controller,source,ability}});}
 }

 pub(crate) fn jz53_grave_target(&self,actor:usize,source:&SourceSnapshot,c:&Card)->bool{source.card.definition==ID&&c.owner==self.bq095_reference_seat(&source.card)&&!c.face_down&&catalog::card(&c.definition).kind=="character"&&catalog::card(&c.definition).magic_icon==MagicIcon::Death&&self.bq095_reference_cards(&source.card).iter().any(|v|v==c)}
 pub(crate) fn jz53_generate(&mut self,f:&ResolutionFrame)->RuleResult<()>{if f.cursor!=1{return Err("尸舞生成须经原目标守卫".into());}if !self.players[f.actor].eliminated&&self.valid_bound_target(f.actor,&f.source,&f.targets[0]){let r=f.targets[0].public.region.unwrap();let c=self.make_generated(crate::generated::GeneratedKind::Walker,f.actor)?;let id=c.id.clone();self.regions[r].cards.push(c);self.enter_triggers(f.actor,"TK001",&id,false);}Ok(())}
}

impl Game{
 pub(crate) fn validate_jz53_play(&self,item:&StackItem)->RuleResult<()>{
  if !item.card.as_ref().is_some_and(|c|c.definition==ID)&&!item.frame.as_ref().is_some_and(|f|f.source.card.definition==ID&&matches!(f.ability_key.as_str(),"deploy"|"reveal")){return Ok(());}
  let f=item.frame.as_ref().ok_or("JZ53角色事务缺少原帧")?;let c=&f.source.card;
  if c.definition!=ID||f.actor>=self.players.len()||c.owner>=self.players.len()||c.controller!=f.actor||!self.mystic_instance_valid(&c.id)||!self.mystic_instance_valid(&f.frame_id)
   ||f.source.region.is_none_or(|r|r>=self.regions.len())||f.source.source_region_instance.as_deref().is_none_or(|id|!self.mystic_instance_valid(id))
   ||f.source.attachment_host_instance.is_some()||f.source.death_echo.is_some()||f.source.observed_death.is_some()||f.source.observed_exposure.is_some()||f.source.observed_mobility_grant.is_some()
   ||f.cursor!=0||!matches!(f.guard,GuardState::Unchecked)||!f.steps.is_empty()||!f.targets.is_empty()||f.chosen_region!=f.source.region
   ||!matches!(f.ability_key.as_str(),"deploy"|"reveal")||f.ability_key=="deploy"&&(c.face_down||!f.source.valid_character_play())||f.ability_key=="reveal"&&(!c.face_down||f.source.play_source.is_some())
   ||!matches!(f.already_paid.as_slice(),[PaidCost::Assets(ids)] if f.money_units(0)<=4&&ids.iter().all(|id|self.mystic_instance_valid(id)&&*id!=c.id)&&ids.iter().collect::<BTreeSet<_>>().len()==ids.len())
   ||item.id!=f.frame_id||item.controller!=f.actor||item.target.is_some()||item.reveal!=(f.ability_key=="reveal")||item.deploy_region!=f.source.region
   ||item.card.as_ref().is_none_or(|c|!self.pack_a_transaction_matches(f,c)){return Err("JZ53角色事务、原帧或实际牌面不符".into());}self.mobility_immutable_identity(c)
 }

}

pub(crate) fn validate_choice(p:&Pending,a:&Action)->RuleResult<()>{let ours=match &p.resolution{ChoiceResolution::Declare{declaration:d,..}=>related(&d.ability),ChoiceResolution::Frame{frame:f,..}=>frame_related(f),_=>false};if ours&&*a!=(Action{choice_id:a.choice_id.clone(),selected:a.selected.clone(),..Action::new("choose")}){return Err("尸舞选择不能夹带额外载荷".into());}Ok(())}
