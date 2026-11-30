//! Closed original BQ049: three original modes; generated TK010 retains its own ruling.
use crate::{catalog,engine::RuleResult,model::*,rules::*};
use serde::{Serialize,Deserialize};
pub(crate) const ID:&str="BQ049";
pub(crate) const KEY:&str="bq049-spread";
const TITLE:&str="吞噬蔓延：牺牲一个本方角色，获得4名誉";
fn region_slot()->TargetSlotSpec{target(Zone::Region,EntityKind::Any,Relation::Any,Range::Anywhere)}
pub(crate) fn definition()->Definition{let mut a=ability(KEY,"吞噬蔓延：选择一项",Timing::Fast,vec![],vec![],vec![],None);a.play_only=true;a.modes=vec![Mode{key:"sacrifice".into(),label:TITLE.into(),targets:vec![],ops:vec![Op::BQ049Sacrifice]},Mode{key:"mobility".into(),label:"本方核心和触手获得本回合机动，获得1名誉".into(),targets:vec![],ops:vec![Op::BQ049Grant]},Mode{key:"generate".into(),label:"目标地区生成触手；本方任务地区放置1势力".into(),targets:vec![region_slot()],ops:vec![Op::BQ049Generate]}];with_abilities(vec![a])}
pub(crate) fn validate_action(c:&Card,a:&Action)->RuleResult<()>{if c.definition!=ID{return Ok(());}if *a==(Action{card_id:a.card_id.clone(),..Action::new("asset")}){return Ok(());}let generate=a.option.as_deref()==Some("generate");if !matches!(a.option.as_deref(),Some("sacrifice"|"mobility"|"generate"))||a.ability_id.as_deref().is_some_and(|k|k!=KEY)||*a!=(Action{card_id:a.card_id.clone(),ability_id:a.ability_id.clone(),option:a.option.clone(),region:if generate{a.region}else{None},..Action::new("play")}){return Err("吞噬蔓延只接受原模式及其地区目标".into());}Ok(())}
#[derive(Clone,Debug,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Grant{pub frame:Box<ResolutionFrame>,pub recipient:Card,pub turn:u32}
pub(crate) fn mobility_ability(p:Grant)->AbilitySpec{let mut a=crate::mobility::ability();a.ops=vec![Op::BQ049Move{proof:Box::new(p)}];a}
impl Game{
 fn bq049_options(&self,actor:usize)->Vec<ChoiceOption>{self.regions.iter().enumerate().filter(|(_,r)|!r.vacant).flat_map(|(r,x)|x.cards.iter().map(move|c|(r,c))).filter(|(_,c)|!c.face_down&&c.controller==actor&&catalog::has_kind(catalog::card(&c.definition),"character")).map(|(r,c)|self.option(c,actor,Some(r),None)).collect()}
 pub(crate) fn bq049_sacrifice(&mut self,f:ResolutionFrame) {if self.players[f.actor].eliminated{return;}let options=self.bq049_options(f.actor);if !options.is_empty(){self.choice(f.actor,"target",TITLE.into(),options,1,1,None,ChoiceResolution::Frame{frame:Box::new(f),choice:FrameChoice::BQ049Sacrifice});}}
 pub(crate) fn bq049_finish(&mut self,f:&ResolutionFrame,seat:usize,a:&Action,ids:&[String])->RuleResult<()>{if seat!=f.actor||ids.len()!=1||*a!=(Action{choice_id:a.choice_id.clone(),selected:Some(ids.to_vec()),..Action::new("choose")})||!self.bq049_options(seat).iter().any(|o|o.id==ids[0]){return Err("吞噬蔓延须牺牲当前本人操控的一个明置角色".into());}self.remove_dead(&ids[0],RemovalCause::Sacrifice);self.players[seat].honor=self.players[seat].honor.checked_add(4).ok_or("名誉溢出")?;Ok(())}
 fn bq049_recipient(&self,c:&Card,actor:usize)->bool{!c.face_down&&c.controller==actor&&self.board(&c.id).is_some()&&(crate::tentacle::character(c)||c.owner==actor&&self.selected_core_card(c))}
 pub(crate) fn bq049_grant(&mut self,f:&ResolutionFrame)->RuleResult<()>{if self.players[f.actor].eliminated{return Ok(());}let cards=self.regions.iter().flat_map(|r|&r.cards).filter(|c|self.bq049_recipient(c,f.actor)).cloned().collect::<Vec<_>>();for c in cards{self.bq049_grants.push(Grant{frame:Box::new(f.clone()),recipient:c,turn:self.turn});}self.players[f.actor].honor=self.players[f.actor].honor.checked_add(1).ok_or("名誉溢出")?;Ok(())}
 pub(crate) fn bq049_generate(&mut self, f: &ResolutionFrame) {
     if self.players[f.actor].eliminated { return; }
     let region: usize = f.targets[0].id["region:".len()..].parse().unwrap();
     let token = self.make_generated(crate::generated::GeneratedKind::Tentacle, f.actor);
     let id = token.id.clone();
     self.regions[region].cards.push(token);
     self.enter_triggers(f.actor, crate::tentacle::ID, &id, false);
     let district = &self.regions[region].card;
     if district.owner == f.actor && catalog::has_kind(catalog::card(&district.definition), "task") {
         self.place_influence(f.actor, region, 1);
     }
 }
 pub(crate) fn bq049_mobility(&self,c:&Card)->Option<Grant>{if c.face_down||self.board(&c.id).is_none(){return None;}self.bq049_grants.iter().find(|g|g.turn==self.turn&&g.recipient.id==c.id).cloned()}
}
