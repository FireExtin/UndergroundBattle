//! Closed BQ060: original three fast modes, with current generated TK010 semantics.
use crate::{engine::RuleResult,model::*,rules::*};
use serde::Serialize;
use std::collections::BTreeSet;
pub(crate) const ID:&str="BQ060";
pub(crate) const KEY:&str="bq060-fission";
use crate::rules::same;
fn region_slot()->TargetSlotSpec{target(Zone::Region,EntityKind::Any,Relation::Any,Range::Anywhere)}
pub(crate) fn definition()->Definition{let mut a=ability(KEY,"裂变：选择一项",Timing::Fast,vec![],vec![],vec![],None);a.play_only=true;a.modes=vec![Mode{key:"shield".into(),label:"本方场上核心放置一个护盾".into(),targets:vec![],ops:vec![Op::BQ060Shield]},Mode{key:"contest".into(),label:"进行一次隐秘对抗".into(),targets:vec![],ops:vec![Op::MysticContest{actor_bonus:0}]},Mode{key:"generate".into(),label:"目标地区生成一个触手".into(),targets:vec![region_slot()],ops:vec![Op::BQ060Generate]}];with_abilities(vec![a])}
fn selected()->Vec<AbilitySpec>{let a=definition().abilities.remove(0);let mut all=vec![a.clone()];for m in &a.modes{let mut s=a.clone();s.targets=m.targets.clone();s.ops=m.ops.clone();s.modes.clear();all.push(s);}all}
fn op_related(o:&Op)->bool{matches!(o,Op::BQ060Shield|Op::BQ060Generate)}
pub(crate) fn frame_related(f:&ResolutionFrame)->bool{f.source.card.definition==ID||f.ability_key.starts_with("bq060-")||f.steps.iter().any(|s|op_related(&s.op))}
pub(crate) fn validate_action(c:&Card,a:&Action)->RuleResult<()>{if c.definition!=ID{return Ok(());}if *a==(Action{card_id:a.card_id.clone(),..Action::new("asset")}){return Ok(());}let generate=a.option.as_deref()==Some("generate");if !matches!(a.option.as_deref(),Some("shield"|"contest"|"generate"))||a.ability_id.as_deref().is_some_and(|k|k!=KEY)||*a!=(Action{card_id:a.card_id.clone(),ability_id:a.ability_id.clone(),option:a.option.clone(),region:if generate{a.region}else{None},..Action::new("play")}){return Err("裂变只接受原模式及其地区目标".into());}Ok(())}
impl Game{

 pub(crate) fn bq060_action(&self,actor:usize,c:&Card,a:&Action)->RuleResult<()>{validate_action(c,a)?;if c.definition==ID&&a.kind!="asset"&&!self.has_shoggoth(actor){return Err("裂变仅限修格斯秘社".into());}Ok(())}
 pub(crate) fn bq060_step(&mut self,f:&ResolutionFrame)->RuleResult<()>{if f.cursor!=1{return Err("裂变须经原结算步骤".into());}if self.players[f.actor].eliminated{return Ok(());}match f.steps[0].op{
 Op::BQ060Shield=>{let ids=self.regions.iter().flat_map(|r|&r.cards).filter(|c|!c.face_down&&c.owner==f.actor&&c.controller==f.actor&&self.selected_core_card(c)).map(|c|c.id.clone()).collect::<Vec<_>>();for id in ids{let c=self.board_mut(&id).unwrap();let placement_before = c.shield; let placement_id = c.id.clone(); c.shield=c.shield.checked_add(1).ok_or("护盾溢出")?; self.record_board_marker_write(&placement_id, crate::batch4_markers::MarkerKind::Shield, placement_before);}},
 Op::BQ060Generate=>{let t=&f.targets[0];if !self.valid_bound_target(f.actor,&f.source,t){return Ok(());}let r=t.id.strip_prefix("region:").and_then(|v|v.parse::<usize>().ok()).ok_or("裂变地区目标无效")?;let c=self.make_generated(crate::generated::GeneratedKind::Tentacle,f.actor)?;let id=c.id.clone();self.regions[r].cards.push(c);self.enter_triggers(f.actor,crate::tentacle::ID,&id,false);},_=>return Err("未知裂变步骤".into())}Ok(())}
}
