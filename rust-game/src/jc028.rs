//! JC028's explicit transformation retains printed identity; it is not another blood card.
use crate::{catalog,engine::RuleResult,model::*,rules::*};
use serde::{Serialize,Deserialize};
use std::{collections::BTreeSet,sync::OnceLock};
pub(crate) const ID:&str="JC028";
pub(crate) const FORM:&str="JC028:blood-form";
pub(crate) const KEY:&str="jc028-sacrifice-blood";
#[derive(Clone,Debug,PartialEq,Eq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BloodOrigin{pub old_instance:String,pub grave_instance:String,pub owner:usize}
use crate::rules::same;
fn host()->TargetSlotSpec{let mut t=target(Zone::Board,EntityKind::Character,Relation::Any,Range::Anywhere);t.subtype=Some("吸血鬼".into());t}
pub(crate) fn definition()->Definition{let mut a=ability(KEY,"牺牲鲜血奴仆：原实体成为鲜血结附目标吸血鬼",Timing::Fast,vec![Cost::JC028Sacrifice],vec![host()],vec![Op::JC028Blood],None);a.activation_only=true;with_abilities(vec![a])}
pub(crate) fn form_definition()->Definition{let mut d=attachment_definition(host());d.abilities.clear();let a=d.attachment.as_mut().unwrap();a.host_icons.combat=1;a.host_defense_bonus=1;d}
pub(crate) fn form_card()->&'static catalog::CardDefinition{static C:OnceLock<catalog::CardDefinition>=OnceLock::new();C.get_or_init(||{let mut d=catalog::card(ID).clone();d.name="鲜血".into();d.kind="attachment".into();d.additional_kinds.clear();d.defense=None;d.permanent_icons=Icons::default();d.temporary_icons=Icons::default();d.abilities.clear();d.rule_traits=form_definition().traits;d.text="受此结附的角色获得+1防御和额外的永久战斗1。".into();d})}
impl Game{
 pub(crate) fn jc028_pay(&mut self,actor:usize,s:&SourceSnapshot,a:&Action)->RuleResult<PaidCost>{if *a!=(Action{card_id:Some(s.card.id.clone()),ability_id:Some(KEY.into()),target_id:a.target_id.clone(),..Action::new("activate")}){return Err("鲜血奴仆行动不能夹带额外载荷".into());}if s.card.definition!=ID||s.card.face_down||s.card.controller!=actor||!self.board(&s.card.id).is_some_and(|(_,c)|same(c,&s.card)){return Err("鲜血奴仆须牺牲实际本方明置来源".into());}let receipts=self.remove_death_batch_with_receipts(vec![(s.card.id.clone(),RemovalCause::Sacrifice,s.clone())]);let receipt=receipts.into_iter().find(|r|r.old_instance==s.card.id).ok_or("鲜血奴仆牺牲缺少实际离场回执")?;Ok(PaidCost::JC028Sacrificed(receipt))}
 pub(crate) fn jc028_blood(&mut self,f:&ResolutionFrame)->RuleResult<()>{if f.cursor!=1{return Err("鲜血奴仆变形未经过原目标守卫".into());}let PaidCost::JC028Sacrificed(p)=&f.already_paid[0]else{unreachable!()};if self.players[f.actor].eliminated||!self.valid_bound_target(f.actor,&f.source,&f.targets[0]){return Ok(());}if !self.bq095_destination_cards(p.owner).iter().any(|c|c.id==p.grave_instance&&c.definition==ID&&c.owner==p.owner){return Ok(());}let c=self.bq095_take_destination(p.owner,&p.grave_instance)?;let mut c=self.reset_zone_card(c);c.definition=FORM.into();c.controller=f.actor;c.blood_origin=Some(BloodOrigin{old_instance:p.old_instance.clone(),grave_instance:p.grave_instance.clone(),owner:p.owner});let id=c.id.clone();self.attachments.push(Attachment{card:c,host_id:f.targets[0].id.clone()});self.enter_triggers(f.actor,FORM,&id,false);Ok(())}
 pub(crate) fn validate_jc028_identity(&self,c:&Card)->RuleResult<()>{match(&c.blood_origin,c.definition.as_str()){(None,FORM)=>return Err("鲜血形态缺少实际牺牲身份".into()),(Some(o),FORM)=>{let number=|id:&str|self.mystic_instance_number(id);if c.face_down||o.owner!=c.owner||c.owner>=self.players.len()||c.generated.is_some()||!number(&o.old_instance).zip(number(&o.grave_instance)).is_some_and(|(a,b)|a<b)||!number(&o.grave_instance).zip(number(&c.id)).is_some_and(|(a,b)|a<b){return Err("鲜血形态原实体身份损坏".into());}},(Some(_),_)=>return Err("鲜血形态不能移植到其他牌面".into()),_=>()}Ok(())}
}
impl Game{
 pub(crate) fn validate_jc028_play(&self,item:&StackItem)->RuleResult<()>{
  if !item.card.as_ref().is_some_and(|c|c.definition==ID)&&!item.frame.as_ref().is_some_and(|f|f.source.card.definition==ID&&matches!(f.ability_key.as_str(),"deploy"|"reveal")){return Ok(());}
  let f=item.frame.as_ref().ok_or("JC028角色事务缺少原帧")?;let c=&f.source.card;
  if c.definition!=ID||f.actor>=self.players.len()||c.owner>=self.players.len()||c.controller!=f.actor||!self.mystic_instance_valid(&c.id)||!self.mystic_instance_valid(&f.frame_id)
   ||f.source.region.is_none_or(|r|r>=self.regions.len())||f.source.source_region_instance.as_deref().is_none_or(|id|!self.mystic_instance_valid(id))
   ||f.source.attachment_host_instance.is_some()||f.source.death_echo.is_some()||f.source.observed_death.is_some()||f.source.observed_exposure.is_some()||f.source.observed_mobility_grant.is_some()
   ||f.cursor!=0||!matches!(f.guard,GuardState::Unchecked)||!f.steps.is_empty()||!f.targets.is_empty()||f.chosen_region!=f.source.region
   ||!matches!(f.ability_key.as_str(),"deploy"|"reveal")||f.ability_key=="deploy"&&(c.face_down||!f.source.valid_character_play())||f.ability_key=="reveal"&&(!c.face_down||f.source.play_source.is_some())
   ||!matches!(f.already_paid.as_slice(),[PaidCost::Assets(ids)] if f.money_units(0)<=1&&ids.iter().all(|id|self.mystic_instance_valid(id)&&*id!=c.id)&&ids.iter().collect::<BTreeSet<_>>().len()==ids.len())
   ||item.id!=f.frame_id||item.controller!=f.actor||item.target.is_some()||item.reveal!=(f.ability_key=="reveal")||item.deploy_region!=f.source.region
   ||item.card.as_ref().is_none_or(|c|!self.pack_a_transaction_matches(f,c)){return Err("JC028角色事务、原帧或实际牌面不符".into());}self.mobility_immutable_identity(c)
 }

}
