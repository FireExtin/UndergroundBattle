//! CQ11 / TK008: original entry, atomic three-Cultist cost, official token cost zero.
use crate::{engine::RuleResult,model::*,rules::*,catalog};
use serde::{Serialize,Deserialize};
use std::collections::BTreeSet;
pub(crate) const ID:&str="CQ11";
pub(crate) const TOKEN:&str="TK008";
pub(crate) const ENTRY:&str="cq11-generate-cultist";
pub(crate) const DESTROY:&str="tk008-sacrifice-three-destroy";
#[derive(Clone,Debug,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Victim {pub source:SourceSnapshot,pub subtypes:Vec<String>}
use crate::rules::same;
fn slot()->TargetSlotSpec{target(Zone::Region,EntityKind::Any,Relation::Any,Range::Anywhere)}
pub(crate) fn definition(id:&str)->Definition{if id==ID{with_abilities(vec![ability(ENTRY,"进场：本地区生成一个邪教徒",Timing::Fast,vec![],vec![],vec![Op::CQ11Generate],Some(Event::Enter))])}else{let mut a=ability(DESTROY,"牺牲三个本方邪教徒角色：毁灭目标地区",Timing::Standard,vec![Cost::TK008SacrificeThree],vec![slot()],vec![Op::TK008Destroy],None);a.activation_only=true;with_abilities(vec![a])}}
pub(crate) fn validate_ability(id:&str,a:&AbilitySpec)->RuleResult<()>{if !matches!(id,ID|TOKEN)||!same(a,&definition(id).abilities[0]){return Err("CQ11/TK008须保留原完整能力".into());}Ok(())}
pub(crate) fn validate_action(id:&str,a:&Action)->RuleResult<()>{if !matches!(id,ID|TOKEN){return Ok(());}let expected=match a.kind.as_str(){"deploy"|"conceal" if id==ID=>Action{card_id:a.card_id.clone(),region:a.region,..Action::new(&a.kind)},"reveal"=>Action{card_id:a.card_id.clone(),..Action::new("reveal")},_=>return Err("生成物不能从手牌打出或建立资产".into())};if *a!=expected{return Err("CQ11/TK008角色动作存在多余载荷".into());}Ok(())}
impl Game {
 fn cq11_source(&self,actor:usize,s:&SourceSnapshot,id:&str)->RuleResult<()>{let c=&s.card;if c.definition!=id||actor>=self.players.len()||c.owner>=self.players.len()||c.controller!=actor||c.face_down||!self.mystic_instance_valid(&c.id)||s.region.is_none_or(|r|r>=self.regions.len())||s.source_region_instance.as_deref().is_none_or(|id|!self.mystic_instance_valid(id))||s.play_source.is_some()||s.attachment_host_instance.is_some()||s.death_echo.is_some()||s.observed_death.is_some()||s.observed_exposure.is_some()||s.observed_mobility_grant.is_some(){return Err("CQ11/TK008来源或原地区无效".into());}self.validate_generated_identity(c)?;self.mobility_immutable_identity(c)}
 pub(crate) fn cq11_trios(&self,actor:usize)->Vec<Vec<String>>{let ids=self.regions.iter().filter(|r|!r.vacant).flat_map(|r|&r.cards).filter(|c|c.controller==actor&&!c.face_down&&catalog::card(&c.definition).kind=="character"&&self.current_subtypes(c).iter().any(|s|s=="邪教徒")).map(|c|c.id.clone()).collect::<Vec<_>>();let mut out=vec![];for i in 0..ids.len(){for j in i+1..ids.len(){for k in j+1..ids.len(){out.push(vec![ids[i].clone(),ids[j].clone(),ids[k].clone()]);}}}out}
 pub(crate) fn cq11_pay(&mut self,actor:usize,s:&SourceSnapshot,a:&AbilitySpec,action:&Action)->RuleResult<PaidCost>{validate_ability(&s.card.definition,a)?;self.cq11_source(actor,s,TOKEN)?;if *action!=(Action{card_id:action.card_id.clone(),ability_id:Some(DESTROY.into()),region:action.region,cost_selected:action.cost_selected.clone(),..Action::new("activate")}){return Err("邪教徒仅接受原地区目标与三个牺牲费用".into());}let ids=action.cost_selected.as_ref().ok_or("缺少三邪教徒费用")?;if ids.len()!=3||ids.iter().collect::<BTreeSet<_>>().len()!=3{return Err("必须牺牲三个不同本方邪教徒角色".into());}let mut victims=vec![];for id in ids{let(r,c)=self.board(id).filter(|(_,c)|c.controller==actor&&!c.face_down&&catalog::card(&c.definition).kind=="character"&&self.current_subtypes(c).iter().any(|s|s=="邪教徒")).ok_or("牺牲对象不是本方明置邪教徒角色")?;let mut source=self.source_snapshot(c,Some(r));source.source_region_instance=Some(self.regions[r].card.id.clone());victims.push(Victim{source,subtypes:self.current_subtypes(c)});}
 let wave=victims.iter().map(|v|(v.source.card.id.clone(),RemovalCause::Sacrifice,v.source.clone())).collect();self.destroy_wave_as(actor,wave);Ok(PaidCost::TK008Sacrificed(victims))}
 pub(crate) fn cq11_step(&mut self,f:&ResolutionFrame)->RuleResult<()>{if f.cursor!=1{return Err("CQ11/TK008须经原结算守卫".into());}if self.players[f.actor].eliminated{return Ok(());}if f.ability_key==ENTRY{if let Some(r)=self.original_region(&f.source){let c=self.make_generated(crate::generated::GeneratedKind::Cultist,f.actor)?;let id=c.id.clone();self.regions[r].cards.push(c);self.enter_triggers(f.actor,TOKEN,&id,false);}}else if self.valid_bound_target(f.actor,&f.source,&f.targets[0]){let r=f.chosen_region.unwrap();self.regions[r].destroyed=true;}Ok(())}
}

impl Game {
 pub(crate) fn validate_cq11_play(&self,item:&StackItem)->RuleResult<()>{
  if !item.card.as_ref().is_some_and(|c|matches!(c.definition.as_str(),ID|TOKEN))&&!item.frame.as_ref().is_some_and(|f|matches!(f.source.card.definition.as_str(),ID|TOKEN)&&matches!(f.ability_key.as_str(),"deploy"|"reveal")){return Ok(());}
  let f=item.frame.as_ref().ok_or("CQ11/TK008角色事务缺少原帧")?;let c=&f.source.card;
  if !matches!(c.definition.as_str(),ID|TOKEN)||f.actor>=self.players.len()||c.owner>=self.players.len()||c.controller!=f.actor||!self.mystic_instance_valid(&c.id)||!self.mystic_instance_valid(&f.frame_id)
   ||f.source.region.is_none_or(|r|r>=self.regions.len())||f.source.source_region_instance.as_deref().is_none_or(|id|!self.mystic_instance_valid(id))
   ||f.source.attachment_host_instance.is_some()||f.source.death_echo.is_some()||f.source.observed_death.is_some()||f.source.observed_exposure.is_some()||f.source.observed_mobility_grant.is_some()
   ||f.cursor!=0||!matches!(f.guard,GuardState::Unchecked)||!f.steps.is_empty()||!f.targets.is_empty()||f.chosen_region!=f.source.region
   ||!matches!(f.ability_key.as_str(),"deploy"|"reveal")||f.ability_key=="deploy"&&(c.face_down||!f.source.valid_character_play())||f.ability_key=="reveal"&&(!c.face_down||f.source.play_source.is_some())
   ||!matches!(f.already_paid.as_slice(),[PaidCost::Assets(ids)] if f.money_units(0)<=8&&ids.iter().all(|id|self.mystic_instance_valid(id)&&*id!=c.id)&&ids.iter().collect::<BTreeSet<_>>().len()==ids.len())
   ||item.id!=f.frame_id||item.controller!=f.actor||item.target.is_some()||item.reveal!=(f.ability_key=="reveal")||item.deploy_region!=f.source.region
   ||item.card.as_ref().is_none_or(|c|!self.pack_a_transaction_matches(f,c)){return Err("CQ11/TK008角色事务、原帧或实际牌面不符".into());}if c.definition==TOKEN && (f.ability_key!="reveal" || f.money_units(0)!=0 || !f.resource_payments.is_empty() || !matches!(f.already_paid.as_slice(),[PaidCost::Assets(ids)] if ids.is_empty())) {return Err("邪教徒只接受真实零费现身事务".into());} self.validate_generated_identity(c)?;self.mobility_immutable_identity(c)
 }
}
