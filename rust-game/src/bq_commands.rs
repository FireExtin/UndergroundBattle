//! BQ050/BQ051 command programs, pinned to the tracked original images.
use crate::{engine::RuleResult,model::*,rules::*};
pub(crate) const IDS:[&str;2]=["BQ050","BQ051"];
fn damage()->TargetSlotSpec{target(Zone::Board,EntityKind::Character,Relation::Any,Range::Anywhere)}
fn attachment()->TargetSlotSpec{let mut t=target(Zone::Board,EntityKind::Attachment,Relation::Any,Range::Anywhere);t.predicate=Some(TargetPredicate::BQ050EnemySocietyAttachment);t}
pub(crate) fn definition(id:&str)->Definition{
 let mut a=ability(if id=="BQ050"{"bq050-command"}else{"bq051-command"},if id=="BQ050"{"破坏欲：选择一项或两项"}else{"大暴走：核心及触手所在地清场"},Timing::Standard,vec![],vec![],vec![],None);a.play_only=true;
 if id=="BQ050"{a.modes=vec![Mode{key:"damage".into(),label:"对目标角色造成1伤害".into(),targets:vec![damage()],ops:vec![Op::DamageTarget{slot:0,amount:1}]},Mode{key:"attachment".into(),label:"消灭敌方秘社上的目标附属".into(),targets:vec![attachment()],ops:vec![Op::Destroy(EntityRef::Target(0))]},Mode{key:"both".into(),label:"伤害角色并消灭秘社附属".into(),targets:vec![damage(),attachment()],ops:vec![Op::DamageTarget{slot:0,amount:1},Op::Destroy(EntityRef::Target(1))]}];}else{a.ops=vec![Op::BQ051Sweep];}with_abilities(vec![a])
}
impl Game{
 pub(crate) fn has_shoggoth(&self,actor:usize)->bool{self.players.get(actor).and_then(|p|p.society_zone.card.as_ref()).is_some_and(|c|c.definition=="MSBQ02"&&!c.face_down&&c.controller==actor)}
 pub(crate) fn bq050_attachment(&self,actor:usize,source:&SourceSnapshot,id:&str)->bool{source.card.definition=="BQ050"&&self.attachments.iter().any(|a|a.card.id==id&&self.attachment_host_valid(a)&&self.society_host_seat(&a.host_id).is_some_and(|s|self.team(s)!=self.team(actor)))}
 pub(crate) fn bq050_reduction(&self,actor:usize,c:&Card)->u32{if c.definition=="BQ050"&&self.selected_core_source(actor).is_ok_and(|s|s.region.is_some()){3}else{0}}
 pub(crate) fn bq_command_action(&self,actor:usize,c:&Card,a:&Action)->RuleResult<()>{if !IDS.contains(&c.definition.as_str()){return Ok(());}if a.kind=="asset"&&c.definition=="BQ051"{return Ok(());}if !self.has_shoggoth(actor){return Err("该牌为修格斯秘社限定".into());}
 let expected=Action{card_id:a.card_id.clone(),ability_id:a.ability_id.clone(),option:if c.definition=="BQ050"{a.option.clone()}else{None},target_id:if c.definition=="BQ050"&&a.option.as_deref()!=Some("both"){a.target_id.clone()}else{None},selected:if c.definition=="BQ050"&&a.option.as_deref()==Some("both"){a.selected.clone()}else{None},..Action::new("play")};if *a!=expected{return Err("修格斯命令载荷与原模式不符".into());}Ok(())}
 pub(crate) fn bq050_bind(&self,actor:usize,source:&SourceSnapshot,spec:&AbilitySpec,a:&Action)->RuleResult<Vec<BoundTarget>>{let ids=a.selected.as_ref().filter(|v|v.len()==2).ok_or("两项模式须预先声明角色和附属两个目标")?;spec.targets.iter().zip(ids).map(|(slot,id)|{if !self.valid_binding(actor,source,slot,id){return Err("破坏欲目标不合法".into());}Ok(BoundTarget{region_instance:None,id:id.clone(),spec:slot.clone(),public:self.public_target(actor,source,slot,id)})}).collect()}
 pub(crate) fn bq050_candidates(&self,actor:usize,c:&Card)->Vec<(Action,String)>{let source=self.source_snapshot(c,None);let mut out=vec![];for m in definition("BQ050").abilities.remove(0).modes{let first=self.binding_options(actor,&source,&m.targets[0]);for a in first{let seconds=if m.targets.len()==2{self.binding_options(actor,&source,&m.targets[1]).into_iter().map(|b|Some(b.id)).collect()}else{vec![None]};for b in seconds{out.push((Action{card_id:Some(c.id.clone()),ability_id:Some("bq050-command".into()),option:Some(m.key.clone()),target_id:if b.is_none(){Some(a.id.clone())}else{None},selected:b.map(|b|vec![a.id.clone(),b]),..Action::new("play")},format!("破坏欲：{} → {}",m.label,a.label)));}}}out}
 pub(crate) fn bq051_region(&self, actor: usize, r: usize) -> bool {
     self.region_live(r) && self.region_characters(r).any(|c| !c.face_down && c.controller == actor
         && (self.current_subtypes(c).iter().any(|s| s == "触手") || self.core_zones.iter().any(|z|
             z.owner == actor && z.definition == c.definition && z.card.is_none() && c.owner == actor)))
 }
 pub(crate) fn bq051_sweep(&mut self,f:&ResolutionFrame) {
 let regions=(0..self.regions.len()).filter(|&r| self.bq051_region(f.actor, r)).collect::<Vec<_>>();
 let mut deaths=vec![];for r in regions{for (_,c) in self.in_play_cards().into_iter().filter(|(region,_)|*region==Some(r)){if (c.face_down&&!crate::batch4_plans::is_plan(c))||(!c.face_down&&!self.core_zones.iter().any(|z|z.owner==c.owner&&z.definition==c.definition&&z.card.is_none())&&c.is_character()){deaths.push((c.id.clone(),RemovalCause::Destroy,self.source_snapshot(c,Some(r))));}}}self.destroy_wave_as(f.actor,deaths);self.players[f.actor].society_zone.loss_control=3;}
}
