//! CQ10: one original player, sequential real draws/discards and a finite continuation.
use crate::{engine::RuleResult,model::*,rules::*};
use serde::{Serialize,Deserialize};
pub(crate) const ID:&str="CQ10";
pub(crate) const ENTRY:&str="cq10-entry-draw-discard";
pub(crate) const PREPARE:&str="cq10-prepare-most-hand";
const DISCARD:&str="cq10-discard";
const TITLE:&str="朱苏德拉：弃一张手牌";
#[derive(Clone,Debug,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Continuation {pub turn:u32,pub frame:ResolutionFrame,pub waiting:bool}
fn owns(ops:&[Op])->bool{ops.iter().any(|o|match o{Op::CQ10Entry{..}|Op::CQ10Repeat|Op::CQ10Prepare{..}=>true,Op::ForEachLivingPlayer(v)|Op::ForEachLivingPlayerFromActor(v)=>owns(v),Op::IfTargetExhausted{exhausted,ready,..}=>owns(std::slice::from_ref(exhausted))||owns(std::slice::from_ref(ready)),_=>false})}
pub(crate) fn related(a:&AbilitySpec)->bool{a.key.starts_with("cq10-")||owns(&a.ops)||a.modes.iter().any(|m|owns(&m.ops))}
pub(crate) fn entry(f:&ResolutionFrame)->bool{f.ability_key==ENTRY||f.steps.iter().any(|s|matches!(s.op,Op::CQ10Entry{..}|Op::CQ10Repeat))}
pub(crate) fn definition()->Definition{with_abilities(vec![
 ability(ENTRY,"进场：抓一张，目标玩家弃一张，按隐秘重复",Timing::Fast,vec![],vec![target(Zone::Player,EntityKind::Any,Relation::Any,Range::Anywhere)],vec![Op::CQ10Entry{secrecy:None,completed:0},Op::CQ10Repeat],Some(Event::Enter)),
 ability(PREPARE,"准备：若手牌严格最多，在目标地区放置本方势力",Timing::Fast,vec![],vec![target(Zone::Region,EntityKind::Any,Relation::Any,Range::Anywhere)],vec![Op::CQ10Prepare{event_id:None}],Some(Event::Prepare))])}
pub(crate) fn validate_action(id:&str,a:&Action)->RuleResult<()>{
 if id!=ID{return Ok(());}let expected=match a.kind.as_str(){"deploy"|"conceal"=>Action{card_id:a.card_id.clone(),region:a.region,..Action::new(&a.kind)},"reveal"=>Action{card_id:a.card_id.clone(),..Action::new("reveal")},_=>return Err("CQ10角色操作无此额外载荷".into())};
 if *a!=expected{return Err("CQ10角色操作不能夹带重复次数或目标".into());}Ok(())
}
impl Game {
 fn cq10_player(&self,f:&ResolutionFrame)->usize{f.targets[0].id.strip_prefix('p').unwrap().parse().unwrap()}
 pub(crate) fn cq10_run(&mut self,mut f:ResolutionFrame, mut after_draw:bool)->RuleResult<()>{
  let initial=matches!(f.steps.as_slice(),[Step{op:Op::CQ10Entry{secrecy:None,completed:0},..},Step{op:Op::CQ10Repeat,..}]);
  if initial{

   f.steps[0].op=Op::CQ10Entry{secrecy:Some(self.players[f.actor].society_zone.secrecy),completed:0};
   self.cq10_continuations.push(Continuation{turn:self.turn,frame:f.clone(),waiting:false});
  }
  let seat=self.cq10_player(&f);
  loop{
   if self.status!="playing"{return Ok(());}
   let index=self.cq10_continuations.iter().position(|r|r.frame.frame_id==f.frame_id).unwrap();
   let (m,completed)=f.steps.iter().find_map(|s| match s.op {
    Op::CQ10Entry{secrecy,completed} => Some((secrecy.unwrap(),completed)),
    _ => None,
   }).unwrap();
   if completed>=u64::from(m)+1||self.status!="playing"||self.players[f.actor].eliminated&&(self.players[seat].eliminated||self.players[seat].hand.is_empty()){
    self.cq10_continuations.remove(index);return Ok(());
   }
   if !std::mem::take(&mut after_draw) && self.draw_before(f.actor, 1, false, ||
       Some(Effect::CQ10AfterDraw { frame: Box::new(f.clone()) })) { return Ok(()); }
   if self.status!="playing"{return Ok(());}
   if !self.players[seat].eliminated&&!self.players[seat].hand.is_empty()&&self.allows_effect_discard(f.actor,seat){
    self.cq10_continuations[index].waiting=true;
    let options=self.players[seat].hand.iter().map(|c|self.option(c,seat,None,None)).collect();
    self.choice(seat,DISCARD,TITLE.into(),options,1,1,None,ChoiceResolution::Frame{frame:Box::new(f),choice:FrameChoice::CQ10Discard});return Ok(());
   }
   f.steps[0].op=Op::CQ10Entry{secrecy:Some(m),completed:completed+1};self.cq10_continuations[index].frame=f.clone();
  }
 }
 pub(crate) fn cq10_discard(&mut self,f:ResolutionFrame,seat:usize,selected:&[String])->RuleResult<()>{
  let i=self.cq10_continuations.iter().position(|r|r.frame.frame_id==f.frame_id).unwrap();
  if seat!=self.cq10_player(&f)||selected.len()!=1||!self.players[seat].hand.iter().any(|c|c.id==selected[0]){return Err("CQ10只能由原玩家弃一张实际手牌".into());}
  // Keep the original frame unchanged until real discard/replacement observers
  // finish. CQ10Repeat advances the count only when that original frame resumes.
  self.cq10_continuations[i].waiting=false;
  self.effects.push_front(Effect::Frame{frame:Box::new(f.clone())});
  self.discard_effect_cards(seat,selected,&f,false)
 }
 pub(crate) fn cq10_repeat(&mut self,mut f:ResolutionFrame)->RuleResult<()>{
  f.cursor=1;
  let i=self.cq10_continuations.iter().position(|r|r.frame.frame_id==f.frame_id).unwrap();
  let (m,completed)=f.steps.iter().find_map(|s| match s.op {
    Op::CQ10Entry{secrecy,completed} => Some((secrecy.unwrap(),completed)),
    _ => None,
   }).unwrap();
  if completed+1==u64::from(m)+1{self.cq10_continuations.remove(i);return Ok(());}
  f.steps[0].op=Op::CQ10Entry{secrecy:Some(m),completed:completed+1};self.cq10_continuations[i].frame=f.clone();self.cq10_run(f, false)
 }
 pub(crate) fn cq10_prepare(&mut self,f:&ResolutionFrame) {
  if !self.players[f.actor].eliminated&&self.players.iter().filter(|p|p.seat!=f.actor).all(|p|self.players[f.actor].hand.len()>p.hand.len()){
   let r=f.chosen_region.unwrap();if self.region_live(r)&&f.targets[0].region_instance.as_ref()==Some(&self.regions[r].card.id){self.place_influence(f.actor,r,1);}
  }
 }
}
