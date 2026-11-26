//! Closed BQ048: three printed modes; the named-core ready mode has a scoped project ruling.
//! This is a paid command spell producer, never a free core player action.
use crate::{engine::RuleResult,model::*,rules::*};
pub(crate) const ID:&str="BQ048";
pub(crate) const KEY:&str="bq048-command";
use crate::rules::same;
fn damage_target()->TargetSlotSpec {let mut t=target(Zone::Board,EntityKind::Character,Relation::Any,Range::Anywhere);t.predicate=Some(TargetPredicate::BQ048CoreOrTentacleRegion);t}
pub(crate) fn definition()->Definition {
 let mut a=ability(KEY,"位格压迫：选择模式",Timing::Fast,vec![],vec![],vec![],None);
 a.play_only=true;a.modes=vec![Mode{key:"core".into(),label:"发动一次核心能力".into(),targets:vec![],ops:vec![Op::BQ048InvokeCore]},Mode{key:"damage".into(),label:"对本方核心或触手角色所在地的目标角色造成1点伤害".into(),targets:vec![damage_target()],ops:vec![Op::DamageTarget{slot:0,amount:1}]},Mode{key:"ready".into(),label:"重置本方核心并放置一个战斗能力图标标志".into(),targets:vec![],ops:vec![Op::BQ048ReadyCore]}];with_abilities(vec![a])
}
pub(crate) fn validate_action(id:&str,a:&Action)->RuleResult<()>{if id!=ID{return Ok(());}
 if a.kind=="asset"&&*a==(Action{card_id:a.card_id.clone(),..Action::new("asset")}){return Ok(());}
 let mode=a.option.as_deref().ok_or("BQ048须明确选择模式")?;
 if !matches!(mode,"core"|"damage"|"ready")||*a!=(Action{card_id:a.card_id.clone(),ability_id:a.ability_id.clone(),option:a.option.clone(),target_id:if mode=="damage"{a.target_id.clone()}else{None},..Action::new("play")})||a.ability_id.as_deref().is_some_and(|k|k!=KEY)||mode=="damage"&&a.target_id.is_none(){return Err("BQ048模式或目标载荷无效".into());}Ok(())
}
fn frame_related(f:&ResolutionFrame)->bool{f.source.card.definition==ID||f.targets.iter().any(|t|t.spec.predicate==Some(TargetPredicate::BQ048CoreOrTentacleRegion))||f.ability_key.starts_with("bq048-")||f.steps.iter().any(|s|matches!(s.op,Op::BQ048InvokeCore|Op::BQ048ReadyCore))}
impl Game {
 pub(crate) fn bq048_region_target(&self,actor:usize,source:&SourceSnapshot,target_id:&str)->bool {
  if source.card.definition!=ID{return false;}
  let Some((Some(region),_))=self.in_play(target_id) else{return false;};
  self.region_characters(region).any(|c| !c.face_down&&c.controller==actor&&(crate::tentacle::character(c)||self.core_zones.iter().any(|z|z.owner==actor&&z.card.is_none()&&z.definition==c.definition&&c.owner==actor)))
 }
 pub(crate) fn validate_bq048_play(&self,item:&StackItem)->RuleResult<()> {
  if !item.card.as_ref().is_some_and(|c|c.definition==ID)&&!item.frame.as_ref().is_some_and(frame_related){return Ok(());}
  let f=item.frame.as_ref().ok_or("BQ048真实事务缺帧")?;
  if f.source.card.definition!=ID||f.cursor!=0||item.id!=f.frame_id||item.controller!=f.actor||item.reveal||item.target.as_deref()!=f.targets.first().map(|t|t.id.as_str())||item.deploy_region.is_some()||item.card.as_ref().is_none_or(|c|!self.pack_a_transaction_matches(f,c)){return Err("BQ048实际事务与来源帧不符".into());}Ok(())
 }
 pub(crate) fn bq048_ready(&mut self,f:&ResolutionFrame)->RuleResult<()> {
  if f.cursor!=1||!matches!(f.steps.as_slice(),[Step{op:Op::BQ048ReadyCore,..}]){return Err("核心重置须由原已付命令程序结算".into());}
  let Ok(source)=self.selected_core_source(f.actor) else{return Ok(());};
  if source.region.is_some(){
   let c=self.board_mut(&source.card.id).ok_or("本方核心已离场")?;c.exhausted=false;
   self.place_board_markers(&source.card.id,crate::batch4_markers::MarkerKind::PermanentCombat,1);
  }else{
   // Explicit BQ048-only off-board exception; fresh()/zone departures still clear markers.
   let c=self.core_zones.iter_mut().find(|z|z.owner==f.actor).and_then(|z|z.card.as_mut()).ok_or("核心区对象已离开")?;
   c.exhausted=false;c.permanent_combat_markers=c.permanent_combat_markers.saturating_add(1);
  }
  Ok(())
 }
 pub(crate) fn bq048_invoke(&mut self,f:&ResolutionFrame)->RuleResult<()> {
  if self.selected_core_source(f.actor).is_ok(){self.resolve_selected_bq046_core(f.actor)?;}
  Ok(())
 }
}
