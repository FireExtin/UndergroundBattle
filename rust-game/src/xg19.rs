//! XG19 / TK003. Targets and modes are declared before payment.
use crate::{engine::RuleResult,model::*,rules::*};
use std::collections::BTreeSet;
pub(crate) const ID:&str="XG19";
pub(crate) const TOKEN:&str="TK003";
pub(crate) const KEY:&str="xg19-negotiation";
fn region()->TargetSlotSpec{target(Zone::Region,EntityKind::Any,Relation::Any,Range::Anywhere)}
fn hidden() -> TargetSlotSpec {
    let mut slot = target(Zone::Board, EntityKind::Hidden, Relation::Any, Range::Anywhere);
    slot.min = 0;
    slot.max = 2;
    slot
}
pub(crate) fn definition()->Definition{let mut a=ability(KEY,"枪火谈判：声明地区、模式及暗藏者目标",Timing::Standard,vec![],vec![],vec![],None);a.play_only=true;a.modes=[("destroy","消灭至多两个目标暗藏者",0),("generate","生成两个警察",1),("both","消灭暗藏者并生成两个警察",2)].into_iter().map(|(key,label,mode)|Mode{key:key.into(),label:label.into(),targets:if mode==1{vec![region()]}else{vec![region(),hidden()]},ops:vec![Op::XG19Resolve{mode,exposure:None}]}).collect();with_abilities(vec![a])}
impl Game {
 fn xg19_both(&self,actor:usize,exposure:&[u32])->bool{exposure.iter().enumerate().any(|(s,n)|self.team(s)!=self.team(actor)&&*n>=2)}
 pub(crate) fn xg19_action(&self,actor:usize,c:&Card,a:&Action)->RuleResult<()>{if c.definition!=ID{return Ok(());}let mode=a.option.as_deref().ok_or("须先选择枪火谈判模式")?;let both=self.xg19_both(actor,&self.players.iter().map(|p|p.society_zone.exposure).collect::<Vec<_>>());if !matches!(mode,"destroy"|"generate"|"both")||both!=(mode=="both")||a.ability_id.as_deref().is_some_and(|k|k!=KEY)||*a!=(Action{card_id:a.card_id.clone(),ability_id:a.ability_id.clone(),option:a.option.clone(),region:a.region,selected:if mode!="generate"{a.selected.clone()}else{None},..Action::new("play")}){return Err("枪火谈判须按声明时公开标志选择原模式和完整目标".into());}Ok(())}
 pub(crate) fn xg19_bind(&self,actor:usize,source:&SourceSnapshot,a:&Action)->RuleResult<Vec<BoundTarget>>{self.xg19_action(actor,&source.card,a)?;let r=a.region.filter(|r|*r<self.regions.len()).ok_or("枪火谈判缺少地区")?;let rid=format!("region:{r}");if !self.valid_binding(actor,source,&region(),&rid){return Err("枪火谈判地区无效".into());}let mut out=vec![BoundTarget{id:rid.clone(),spec:region(),region_instance:Some(self.regions[r].card.id.clone()),public:self.public_target(actor,source,&region(),&rid)}];if a.option.as_deref()!=Some("generate"){let ids=a.selected.as_ref().filter(|ids|ids.len()<=2&&ids.iter().collect::<BTreeSet<_>>().len()==ids.len()).ok_or("须声明零至两个不同暗藏者")?;for id in ids{if !self.board(id).is_some_and(|(at,_)|at==r)||!self.valid_binding(actor,source,&hidden(),id){return Err("暗藏者须在原目标地区".into());}out.push(BoundTarget{id:id.clone(),spec:hidden(),region_instance:None,public:self.public_target(actor,source,&hidden(),id)});}}Ok(out)}
 pub(crate) fn xg19_targets_current(&self,f:&ResolutionFrame)->bool{f.source.card.definition!=ID||f.targets.iter().skip(1).all(|t|self.board(&t.id).is_some_and(|(r,c)|Some(r)==f.chosen_region&&c.face_down))}
 pub(crate) fn xg19_step(&mut self,f:&ResolutionFrame,mode:u8) {if self.players[f.actor].eliminated{return;}if mode!=1{let wave=f.targets.iter().skip(1).filter_map(|t|self.board(&t.id).map(|(r,c)|(c.id.clone(),RemovalCause::Destroy,self.source_snapshot(c,Some(r))))).collect();self.destroy_wave_as(f.actor,wave);}if mode!=0{let r=f.chosen_region.unwrap();if self.region_live(r)&&f.targets[0].region_instance.as_ref()==Some(&self.regions[r].card.id){for _ in 0..2{let c=self.make_generated(crate::generated::GeneratedKind::Police,f.actor);let id=c.id.clone();self.regions[r].cards.push(c);self.enter_triggers(f.actor,TOKEN,&id,false);}}}}
}
