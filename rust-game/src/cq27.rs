//! CQ27: original preparation, paid grave return and intrinsic movement prohibition.
use crate::{catalog,engine::RuleResult,model::*,rules::*};
use std::collections::BTreeSet;
pub(crate) const ID:&str="CQ27";
pub(crate) const PREPARE:&str="cq27-prepare-bottom-walker";
pub(crate) const GRAVE:&str="cq27-grave-return";
const TITLE:&str="骨根灵主：将自己墓地一张角色牌置于牌库底";
use crate::rules::same;
pub(crate) fn definition()->Definition{
 let mut grave=ability(GRAVE,"墓地行动：牺牲三个自己操控的角色，混乱回场",Timing::Standard,vec![Cost::CQ27SacrificeThree],vec![],vec![Op::CQ27GraveReturn],None);grave.activation_only=true;
 let mut d=with_abilities(vec![ability(PREPARE,TITLE,Timing::Fast,vec![],vec![],vec![Op::CQ27Prepare{event_id:None}],Some(Event::Prepare)),grave]);d.traits.chaos=true;d
}
pub(crate) fn validate_action(id:&str,a:&Action)->RuleResult<()>{if id!=ID{return Ok(());}let expected=match a.kind.as_str(){"asset"|"reveal"|"deploy"=>Action{card_id:a.card_id.clone(),..Action::new(&a.kind)},"conceal"=>Action{card_id:a.card_id.clone(),region:a.region,..Action::new("conceal")},_=>return Err("骨根灵主额外行动载荷无效".into())};if *a!=expected{return Err("骨根灵主混乱进场不得预指定地区或夹带载荷".into());}Ok(())}
impl Game{
 fn cq27_victims(&self,actor:usize)->Vec<SourceSnapshot>{self.in_play_cards().into_iter().filter_map(|(r,c)|{let r=r?;if c.controller!=actor||c.face_down||!c.is_character()||!self.region_live(r){return None;}let mut s=self.source_snapshot(c,Some(r));s.source_region_instance=Some(self.regions[r].card.id.clone());Some(s)}).collect()}
 pub(crate) fn cq27_actions(&self, actor: usize) -> Vec<(Action, String)> {
     self.bq095_self_grave_sources(actor).into_iter().filter(|c| c.definition == ID).map(|c| (
         Action { card_id: Some(c.id.clone()), ability_id: Some(GRAVE.into()), ..Action::new("activate") },
         "骨根灵主：牺牲三个角色，混乱回场".into()
     )).collect()
 }
 pub(crate) fn cq27_begin(&mut self,actor:usize,a:&Action)->RuleResult<()>{if *a!=(Action{card_id:a.card_id.clone(),ability_id:Some(GRAVE.into()),cost_selected:a.cost_selected.clone(),..Action::new("activate")}){return Err("骨根灵主只接受原墓地来源与三角色费用".into());}let c=self.bq095_self_grave_sources(actor).into_iter().find(|c|Some(&c.id)==a.card_id.as_ref()&&c.definition==ID).ok_or("骨根灵主必须在本人墓地")?;let source=self.source_snapshot(c,None);let spec=definition().abilities.remove(1);self.check_timing(actor,&spec)?;
     if a.cost_selected.is_none() {
         let options: Vec<_> = self.cq27_victims(actor).into_iter().map(|s| self.option(&s.card, actor, s.region, None)).collect();
         if options.len() < 3 { return Err("需要三个本方明置角色".into()); }
         self.choice(actor, "actionDeclaration", "骨根灵主：选择要牺牲的三个角色".into(), options, 3, 3, None,
             ChoiceResolution::PlanCostSelection { action: a.clone() });
         return Ok(());
     }
     let paid=self.pay_ability_costs(actor,&source,&spec,a)?;let f=self.make_frame(actor,source,&spec,vec![],paid,None);self.dispatch_frame(f,spec.label,None,spec.response_policy);Ok(())}
 pub(crate) fn cq27_pay(&mut self,actor:usize,s:&SourceSnapshot,a:&Action)->RuleResult<PaidCost>{if s.card.definition!=ID||s.card.owner!=actor||s.card.controller!=actor||!self.bq095_reference_cards(&s.card).iter().any(|c|same(c,&s.card)){return Err("骨根灵主原墓地身份失效".into());}let ids=a.cost_selected.as_ref().filter(|ids|ids.len()==3&&ids.iter().collect::<BTreeSet<_>>().len()==3).ok_or("须牺牲三个不同角色")?;let eligible=self.cq27_victims(actor);let mut victims=vec![];for id in ids{victims.push(eligible.iter().find(|s|&s.card.id==id).ok_or("牺牲对象不是自己操控的明置角色")?.clone());}let wave=victims.iter().map(|s|(s.card.id.clone(),RemovalCause::Sacrifice,s.clone())).collect();self.destroy_wave_as(actor,wave);Ok(PaidCost::CQ27Sacrificed(victims))}
 pub(crate) fn cq27_return(&mut self,f:&ResolutionFrame)->RuleResult<()>{let Some(c)=self.bq095_reference_cards(&f.source.card).iter().find(|c|same(*c,&f.source.card)).cloned()else{return Ok(());};if self.locked_grave_reference(&c){return Ok(());}let Some(r)=self.chaos_region()else{return Ok(());};let c=self.bq095_take_reference(&f.source.card,&f.source.card.id)?;let c=self.reset_zone_card(c);let id=c.id.clone();self.regions[r].cards.push(c);self.enter_triggers_with_extra(f.actor,ID,&id,false,None,None,true);Ok(())}
 fn cq27_options(&self,f:&ResolutionFrame)->Vec<ChoiceOption>{self.bq095_reference_cards(&f.source.card).iter().filter(|c|catalog::card(&c.definition).kind=="character").map(|c|self.option(c,f.actor,None,None)).collect()}
 pub(crate) fn cq27_prepare(&mut self,f:&ResolutionFrame) -> bool {let options=self.cq27_options(f);if options.is_empty(){return false;}self.choice(f.actor,"cq27-bottom",TITLE.into(),options,1,1,None,ChoiceResolution::Frame{frame:Box::new(f.clone()),choice:FrameChoice::CQ27Bottom});true}
 pub(crate) fn cq27_bottom(&mut self,f:&ResolutionFrame,seat:usize,a:&Action,ids:&[String])->RuleResult<()>{if seat!=f.actor||ids.len()!=1||*a!=(Action{choice_id:a.choice_id.clone(),selected:a.selected.clone(),..Action::new("choose")})||!self.cq27_options(f).iter().any(|o|o.id==ids[0]){return Err("骨根准备须选择自己墓地一张角色".into());}let c=self.bq095_take_reference(&f.source.card,&ids[0])?;let c=self.reset_zone_card(c);self.players[seat].deck.push(c);Ok(())}
}
