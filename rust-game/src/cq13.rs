//! Closed CQ13. Uses the original event queue, paid contest, and removal wave.
use crate::{engine::RuleResult,model::*,rules::*,mystic_contest::ContestOutcome};
pub(crate) const ID:&str="CQ13";
pub(crate) const ENTRY:&str="cq13-clock-entry";
pub(crate) const CONTEST:&str="cq13-contest-blink";
pub(crate) const LEAVE:&str="cq13-leave-destroy";
use crate::rules::same;
fn region(destroyed:bool)->TargetSlotSpec{let mut t=target(Zone::Region,EntityKind::Any,Relation::Any,Range::Anywhere);if destroyed{t.predicate=Some(TargetPredicate::CQ13DestroyedRegion);}t}
pub(crate) fn definition()->Definition{
 let mut e=ability(ENTRY,"进场：本方末日钟时毁灭地区或在已毁灭地区放势力",Timing::Fast,vec![],vec![],vec![],Some(Event::Enter));
 e.modes=vec![Mode{key:"destroy".into(),label:"毁灭目标地区".into(),targets:vec![region(false)],ops:vec![Op::CQ13Entry{influence:false}]},Mode{key:"influence".into(),label:"在已毁灭地区放本方势力".into(),targets:vec![region(true)],ops:vec![Op::CQ13Entry{influence:true}]}];
 let mut a=ability(CONTEST,"快速③：隐秘对抗，获胜则闪烁",Timing::Fast,vec![Cost::Assets(3)],vec![],vec![Op::MysticContest{actor_bonus:0}],None);a.activation_only=true;
 with_abilities(vec![e,a,ability(LEAVE,"离场强制：消灭本地区所有其他角色",Timing::Fast,vec![],vec![],vec![Op::CQ13Leave],Some(Event::Leave))])
}
fn owns(o:&Op)->bool{match o{Op::CQ13Entry{..}|Op::CQ13Leave=>true,Op::ForEachLivingPlayer(v)|Op::ForEachLivingPlayerFromActor(v)=>v.iter().any(owns),Op::IfTargetExhausted{exhausted,ready,..}=>owns(exhausted)||owns(ready),_=>false}}
pub(crate) fn related(a:&AbilitySpec)->bool{a.key.starts_with("cq13-")||a.ops.iter().chain(a.modes.iter().flat_map(|m|&m.ops)).any(owns)||a.targets.iter().chain(a.modes.iter().flat_map(|m|&m.targets)).any(|t|t.predicate==Some(TargetPredicate::CQ13DestroyedRegion))}
fn variants()->Vec<AbilitySpec>{let d=definition();let mut v=d.abilities.clone();for a in d.abilities{for m in &a.modes{let mut b=a.clone();b.label=format!("{}：{}",b.label,m.label);b.modes.clear();b.targets=m.targets.clone();b.ops=m.ops.clone();v.push(b);}}v}
pub(crate) fn validate_ability(id:&str,a:&AbilitySpec)->RuleResult<()>{if id!=ID||!variants().iter().any(|b|same(a,b)){return Err("薇儿丹迪原程序、费用或模式损坏".into())}Ok(())}
impl Game{
 fn cq13_source(&self,actor:usize,s:&SourceSnapshot)->RuleResult<()>{let c=&s.card;if c.definition!=ID||actor>=self.players.len()||c.controller!=actor||c.owner>=self.players.len()||c.face_down||!self.mystic_instance_valid(&c.id)||s.region.is_none_or(|r|r>=self.regions.len())||s.source_region_instance.as_deref().is_none_or(|s|!self.mystic_instance_valid(s))||s.play_source.is_some()||s.attachment_host_instance.is_some()||s.death_echo.is_some()||s.observed_death.is_some()||s.observed_exposure.is_some()||s.observed_mobility_grant.is_some(){return Err("薇儿丹迪原地区来源损坏".into())}self.mobility_immutable_identity(c)}
 pub(crate) fn cq13_declare(&mut self,d:&Declaration)->RuleResult<bool>{if !related(&d.ability){return Ok(false)}validate_ability(&d.source.card.definition,&d.ability)?;self.cq13_source(d.actor,&d.source)?;if d.ability.key==ENTRY{return Ok(!self.msjz03_active(d.actor))}if d.ability.key!=LEAVE{return Err("薇儿丹迪行动不能伪装触发".into())}if !self.players[d.actor].eliminated{let f=self.make_frame(d.actor,d.source.clone(),&d.ability,vec![],vec![],None);self.dispatch_frame(f,d.ability.label.clone(),None,ResponsePolicy::Respondable);}Ok(true)}
 pub(crate) fn cq13_step(&mut self,f:&ResolutionFrame,influence:Option<bool>)->RuleResult<()>{if f.cursor!=1{return Err("薇儿丹迪须消费原步骤".into())}if let Some(add)=influence{if !self.msjz03_active(f.actor){return Ok(())}let t=&f.targets[0];if self.valid_bound_target(f.actor,&f.source,t){let r=t.id.strip_prefix("region:").unwrap().parse::<usize>().unwrap();if add{self.place_influence(f.actor,r,1);}else{self.regions[r].destroyed=true;}}}else{self.jc052_destroy_others(f);}Ok(())}
 pub(crate) fn cq13_after(&mut self,f:&ResolutionFrame,o:&ContestOutcome)->RuleResult<()>{if f.ability_key!=CONTEST{return Ok(())}if o.frame_id!=f.frame_id||o.ability_key!=CONTEST||!same(&o.source,&f.source){return Err("薇儿丹迪须绑定原次隐秘对抗".into())}if o.winner_team==Some(self.team(f.actor))&&self.board(&f.source.card.id).is_some_and(|(_,c)|!c.face_down&&c.definition==ID){if let Some(c)=self.hide_in_place_successor(&f.source.card.id){self.world_reveal(c.controller,&c.id,false)?;}}Ok(())}
}
