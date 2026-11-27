//! BQ047 original entry trigger. Closed candidate; clock conversion is separate.
use crate::{catalog,engine::RuleResult,model::*,rules::*};
use std::collections::BTreeSet;
pub(crate) const ID:&str="BQ047";
pub(crate) const KEY:&str="bq047-destroy-and-sacrifice";
pub(crate) fn definition()->Definition{let mut d=with_abilities(vec![ability(KEY,"进场强制：毁灭本地区；本方末日钟时各牺牲四资产",Timing::Fast,vec![],vec![],vec![Op::BQ047Entry],Some(Event::Enter))]);d.traits.kill=1;d}
fn has_op(ops:&[Op])->bool{ops.iter().any(|o|match o{Op::BQ047Entry=>true,Op::ForEachLivingPlayer(v)|Op::ForEachLivingPlayerFromActor(v)=>has_op(v),Op::IfTargetExhausted{exhausted,ready,..}=>has_op(std::slice::from_ref(exhausted))||has_op(std::slice::from_ref(ready)),_=>false})}
pub(crate) fn related(a:&AbilitySpec)->bool{a.key.starts_with("bq047-")||has_op(&a.ops)||a.modes.iter().any(|m|has_op(&m.ops))}
impl Game{
 pub(crate) fn bq047_forced(&mut self,d:&Declaration) -> bool {if d.source.card.definition!=ID&&!related(&d.ability){return false}if !self.players[d.actor].eliminated{let f=self.make_frame(d.actor,d.source.clone(),&d.ability,vec![],vec![],None);self.dispatch_frame(f,d.ability.label.clone(),None,ResponsePolicy::Respondable);}true}
 fn bq047_clock(&self,actor:usize)->bool{self.players[actor].society_zone.card.as_ref().is_some_and(|c|c.definition=="MSJZ03"&&!c.face_down&&c.controller==actor)}
 pub(crate) fn bq047_resolve(&mut self,f:ResolutionFrame)->RuleResult<()>{if let Some(r)=self.original_region(&f.source){self.regions[r].destroyed=true;}if self.bq047_clock(f.actor){self.bq047_offer(f,vec![]);}Ok(())}
 fn bq047_options(&self,seat:usize)->Vec<ChoiceOption>{self.players[seat].assets.iter().map(|c|ChoiceOption{id:c.id.clone(),label:format!("{} {}",catalog::card(&c.definition).name,c.id),card:Some(self.card_view(c,seat,None,Some("asset")))}).collect()}
 fn bq047_offer(&mut self,f:ResolutionFrame,mut chosen:Vec<Vec<String>>) {while chosen.len()<self.players.len(){let s=chosen.len();let opts=self.bq047_options(s);if self.players[s].eliminated||opts.is_empty(){chosen.push(vec![]);continue}let n=opts.len().min(4);self.choice(s,"bq047-assets","灭世魔：选择牺牲的资产".into(),opts,n,n,None,ChoiceResolution::Frame{frame:Box::new(f),choice:FrameChoice::BQ047Assets{chosen}});return}for(s,ids)in chosen.into_iter().enumerate(){for id in ids{let i=self.players[s].assets.iter().position(|c|c.id==id).unwrap();let c=self.players[s].assets.remove(i);self.note(format!("{}牺牲资产{}",player_id(s),catalog::card(&c.definition).name));let c=self.reset_zone_card(c);self.commit_owner_grave(c,None);}}}
 pub(crate) fn bq047_choose(&mut self,f:ResolutionFrame,mut chosen:Vec<Vec<String>>,seat:usize,a:&Action,ids:&[String])->RuleResult<()>{if seat!=chosen.len()||!self.bq047_clock(f.actor)||*a!=(Action{choice_id:a.choice_id.clone(),selected:a.selected.clone(),..Action::new("choose")}){return Err("灭世魔资产选择身份无效".into())}chosen.push(ids.to_vec());Ok(self.bq047_offer(f,chosen))}
}
