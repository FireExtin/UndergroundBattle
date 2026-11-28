//! TK008: atomic three-Cultist cost and destruction of the declared region.
use crate::{engine::RuleResult,model::*,rules::*,catalog};
use serde::{Serialize,Deserialize};
use std::collections::BTreeSet;
#[cfg(test)]
pub(crate) const ID:&str="CQ11";
pub(crate) const TOKEN:&str="TK008";
pub(crate) const DESTROY:&str="tk008-sacrifice-three-destroy";
#[derive(Clone,Debug,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Victim {pub source:SourceSnapshot,pub subtypes:Vec<String>}
fn slot()->TargetSlotSpec{target(Zone::Region,EntityKind::Any,Relation::Any,Range::Anywhere)}
pub(crate) fn token_definition()->Definition{let mut a=ability(DESTROY,"牺牲三个本方邪教徒角色：毁灭目标地区",Timing::Standard,vec![Cost::TK008SacrificeThree],vec![slot()],vec![Op::TK008Destroy],None);a.activation_only=true;with_abilities(vec![a])}
pub(crate) fn validate_action(id:&str,a:&Action)->RuleResult<()>{if id!=TOKEN{return Ok(());}let expected=match a.kind.as_str(){"reveal"=>Action{card_id:a.card_id.clone(),..Action::new("reveal")},_=>return Err("生成物不能从手牌打出或建立资产".into())};if *a!=expected{return Err("CQ11/TK008角色动作存在多余载荷".into());}Ok(())}
impl Game {
 pub(crate) fn cq11_trios(&self,actor:usize)->Vec<Vec<String>>{let ids=self.regions.iter().filter(|r|!r.vacant).flat_map(|r|&r.cards).filter(|c|c.controller==actor&&!c.face_down&&catalog::card(&c.definition).kind=="character"&&self.current_subtypes(c).iter().any(|s|s=="邪教徒")).map(|c|c.id.clone()).collect::<Vec<_>>();let mut out=vec![];for i in 0..ids.len(){for j in i+1..ids.len(){for k in j+1..ids.len(){out.push(vec![ids[i].clone(),ids[j].clone(),ids[k].clone()]);}}}out}
 pub(crate) fn cq11_pay(&mut self,actor:usize,action:&Action)->RuleResult<PaidCost>{if *action!=(Action{card_id:action.card_id.clone(),ability_id:Some(DESTROY.into()),region:action.region,cost_selected:action.cost_selected.clone(),..Action::new("activate")}){return Err("邪教徒仅接受原地区目标与三个牺牲费用".into());}let ids=action.cost_selected.as_ref().ok_or("缺少三邪教徒费用")?;if ids.len()!=3||ids.iter().collect::<BTreeSet<_>>().len()!=3{return Err("必须牺牲三个不同本方邪教徒角色".into());}let mut victims=vec![];for id in ids{let(r,c)=self.board(id).filter(|(_,c)|c.controller==actor&&!c.face_down&&catalog::card(&c.definition).kind=="character"&&self.current_subtypes(c).iter().any(|s|s=="邪教徒")).ok_or("牺牲对象不是本方明置邪教徒角色")?;let mut source=self.source_snapshot(c,Some(r));source.source_region_instance=Some(self.regions[r].card.id.clone());victims.push(Victim{source,subtypes:self.current_subtypes(c)});}
 let wave=victims.iter().map(|v|(v.source.card.id.clone(),RemovalCause::Sacrifice,v.source.clone())).collect();self.destroy_wave_as(actor,wave);Ok(PaidCost::TK008Sacrificed(victims))}
 pub(crate) fn cq11_step(&mut self,f:&ResolutionFrame) {if self.players[f.actor].eliminated{return;}if self.valid_bound_target(f.actor,&f.source,&f.targets[0]){let r=f.chosen_region.unwrap();self.regions[r].destroyed=true;}}
}
