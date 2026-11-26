//! MSBQ02 dynamic Chaos: retain the paid stack item while selecting a late region.
//! Project timing choice: selection occurs during resolution, without a new response window.
use crate::{engine::RuleResult,model::*};
use crate::rules::same;
impl Game {
 pub(crate) fn core_entry_needs_region(&self,item:&StackItem)->bool {
  !item.reveal&&item.deploy_region.is_none()&&item.card.as_ref().is_some_and(|c|crate::core_zone::is_core(&c.definition)&&self.msbq02_core(item.controller,c)&&!self.msbq02_chaos(c))
 }
 fn core_entry_regions(&self,item:&StackItem)->Vec<(usize,String)> {
  let Some(c)=&item.card else{return vec![]};(0..self.regions.len()).filter(|r|self.region_live(*r)&&!self.jc064_blocks_character(c,*r)).map(|r|(r,self.regions[r].card.id.clone())).collect()
 }
 fn core_entry_options(&self,regions:&[(usize,String)])->Vec<ChoiceOption>{regions.iter().map(|(r,_)|ChoiceOption{id:format!("region:{r}"),label:format!("进入地区{}",r+1),card:None}).collect()}
 pub(crate) fn begin_core_entry_region(&mut self,item:StackItem)->RuleResult<()> {
  self.validate_core_play(&item)?;
  if !self.core_entry_needs_region(&item)||self.pending.is_some(){return Err("核心补选不能替换原派遣或覆盖待选".into());}
  let regions=self.core_entry_regions(&item);
  if regions.is_empty(){self.effects.push_front(Effect::Bury{card:item.card.ok_or("核心补选缺实体")?});return Ok(());}
  let frame_id=item.id.clone();let seat=item.controller;self.stack.push(item);
  self.choice(seat,"core-entry-region","混乱已失效：选择核心进场地区".into(),self.core_entry_options(&regions),1,1,None,ChoiceResolution::CoreEntryRegion{frame_id,regions});Ok(())
 }
 pub(crate) fn finish_core_entry_region(&mut self,frame_id:&str,regions:&[(usize,String)],a:&Action,selected:&[String])->RuleResult<()> {
  if *a!=(Action{choice_id:a.choice_id.clone(),selected:a.selected.clone(),..Action::new("choose")})||selected.len()!=1{return Err("核心补选必须且只能选择一个地区".into());}
  let item=self.stack.last().filter(|i|i.id==frame_id).ok_or("核心补选原事务已取消")?;
  if !self.core_entry_needs_region(item)||regions!=self.core_entry_regions(item){return Err("核心补选地区资格已变化".into());}
  let r=regions.iter().find(|(r,_)|selected[0]==format!("region:{r}")).map(|(r,_)|*r).ok_or("核心补选地区无效")?;
  let item=self.stack.pop().unwrap();self.resolve_stack_with_core_region(item,Some(r))
 }
}
