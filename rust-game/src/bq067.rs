//! Closed original BQ067. Ordinary effects apply to the same live owned core
//! recipients as BQ049; reading rest counters does not target the core zone.
use crate::{engine::RuleResult,model::*,rules::*};
use serde::{Serialize,Deserialize};
pub(crate) const ID:&str="BQ067";
pub(crate) const KEY:&str="bq067-core-barrier";
use crate::rules::same;
pub(crate) fn definition()->Definition{let mut d=crate::rules::attachment_definition(target(Zone::Society,EntityKind::Any,Relation::ControlledByActor,Range::Anywhere));let mut a=ability(KEY,"支付1名誉并牺牲拟态：本方场上核心获得本回合屏障",Timing::Fast,vec![Cost::BQ067Honor,Cost::SacrificeSource],vec![],vec![Op::BQ067Barrier],None);a.activation_only=true;d.abilities.push(a);d.modifiers.push(StaticModifier::BQ067CoreDefense);d}
pub(crate) fn validate_ability(id:&str,a:&AbilitySpec)->RuleResult<()>{if id!=ID||!definition().abilities.iter().any(|s|same(s,a)){return Err("拟态须保留本方秘社、名誉1和牺牲费用".into());}Ok(())}
pub(crate) fn validate_action(c:&Card,a:&Action)->RuleResult<()>{if c.definition!=ID{return Ok(());}let expected=match a.kind.as_str(){"asset"=>Action{card_id:a.card_id.clone(),..Action::new("asset")},"play"=>{if a.ability_id.as_deref().is_some_and(|id|id!="attach"){return Err("拟态只能结附本人秘社".into());}Action{card_id:a.card_id.clone(),target_id:a.target_id.clone(),ability_id:a.ability_id.clone(),..Action::new("play")}},"activate"=>Action{card_id:a.card_id.clone(),ability_id:Some(KEY.into()),..Action::new("activate")},_=>return Err("拟态不支持该操作".into())};if *a!=expected{return Err("拟态操作不能夹带额外目标或费用载荷".into());}Ok(())}
#[derive(Clone,Debug,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Grant{pub frame:Box<ResolutionFrame>,pub recipient:Card,pub turn:u32}
impl Game {
 fn bq067_core(&self,c:&Card,actor:usize)->bool{!c.face_down&&c.controller==actor&&c.owner==actor&&self.board(&c.id).is_some_and(|(_,v)|v==c)&&self.selected_core_card(c)}
 pub(crate) fn bq067_defense(&self,c:&Card)->u32{let actor=c.controller;if actor>=self.players.len()||self.players[actor].eliminated||!self.bq067_core(c,actor){return 0;}let n=self.attachments.iter().filter(|a|a.card.definition==ID&&!a.card.face_down&&a.card.controller==actor&&a.host_id==format!("society:p{actor}")&&self.attachment_host_valid(a)).count()as u32;let rest=self.core_zones.iter().find(|z|z.owner==actor&&z.definition==c.definition).map_or(0,|z|z.rest);n.saturating_mul(1u32.saturating_add(rest))}
 pub(crate) fn bq067_pay(&mut self,actor:usize,s:&SourceSnapshot,a:&AbilitySpec)->RuleResult<PaidCost>{validate_ability(&s.card.definition,a)?;if a.key!=KEY||actor>=self.players.len()||s.card.face_down||s.card.controller!=actor||!self.attachments.iter().any(|v|v.card==s.card&&v.host_id==format!("society:p{actor}")&&self.attachment_host_valid(v)){return Err("拟态须由本人实际秘社附属支付".into());}let before=self.players[actor].honor;self.players[actor].honor=before.checked_sub(1).ok_or("名誉不足，资产不能替代")?;Ok(PaidCost::BQ067Honor{before})}
 pub(crate) fn bq067_grant(&mut self,f:&ResolutionFrame)->RuleResult<()>{if f.ability_key!=KEY||f.cursor!=1||!matches!(f.guard,GuardState::Accepted){return Err("拟态屏障必须来自原结算步骤".into());}if self.players[f.actor].eliminated{return Ok(());}let recipients=self.regions.iter().flat_map(|r|&r.cards).filter(|c|self.bq067_core(c,f.actor)).cloned().collect::<Vec<_>>();for c in recipients{self.bq067_grants.push(Grant{frame:Box::new(f.clone()),recipient:c,turn:self.turn});}Ok(())}
 pub(crate) fn bq067_barrier(&self,c:&Card)->bool{!c.face_down&&self.board(&c.id).is_some()&&self.bq067_grants.iter().any(|g|g.turn==self.turn&&g.recipient.id==c.id)}
}
