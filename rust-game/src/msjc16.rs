//! Closed printed MSJC16. Seven grave cards are paid before the response window.
use crate::{catalog,engine::RuleResult,model::*,rules::*,society::{SocietyDefinition,SocietyDeckConstraint}};
use serde::{Serialize,Deserialize};
use std::collections::BTreeSet;
pub(crate) const ID:&str="MSJC16";
pub(crate) const INITIAL:&str="msjc16-first-preparation";
pub(crate) const MILL:&str="msjc16-mill";
pub(crate) const REVIVE:&str="msjc16-revive";
use crate::rules::same;
fn targets()->Vec<TargetSlotSpec>{let mut grave=target(Zone::Graveyard,EntityKind::Character,Relation::Any,Range::Anywhere);grave.predicate=Some(TargetPredicate::MSJC16Death);vec![grave,target(Zone::Region,EntityKind::Any,Relation::Any,Range::Anywhere)]}
pub(crate) fn definition()->Definition{
 let initial=ability(INITIAL,"首回合准备：将牌库顶三张牌置墓",Timing::Fast,vec![],vec![],vec![Op::MSJC16Prepare{event_id:None}],Some(Event::Prepare));
 let mut mill=ability(MILL,"支付3并横置：牌库顶一张置墓",Timing::Standard,vec![Cost::Assets(3),Cost::ExhaustSource],vec![],vec![Op::MSJC16Mill],None);mill.activation_only=true;
 let mut revive=ability(REVIVE,"支付6、横置并封印墓地七张牌：死亡角色进入目标地区",Timing::Standard,vec![Cost::Assets(6),Cost::ExhaustSource,Cost::MSJC16SealSeven],targets(),vec![Op::MSJC16Revive],None);revive.activation_only=true;with_abilities(vec![initial,mill,revive])
}
pub(crate) fn society()->SocietyDefinition{let mut card:catalog::CardDefinition=serde_json::from_value(serde_json::json!({"id":ID,"name":"颂亡者","kind":"society","type":"秘社/法师结社/分支","subtypes":["法师结社","分支"],"color":"黑","society":"方碑序列","unique":true,"supported":false,"text":"构筑仅黑、中立或死亡领域牌。第一个回合准备开始触发：牌库顶三张置墓。行动3、横置：牌库顶一张置墓。行动6、横置、将自己墓地七张牌封印在颂亡者上：墓地目标死亡领域角色正面进入目标地区。"})).unwrap();card.abilities=definition().abilities.iter().map(|a|catalog::AbilitySummary{key:a.key.clone(),label:a.label.clone(),timing:if a.event.is_some(){"fast"}else{"standard"}.into(),costs:a.costs.clone(),triggered:a.event.is_some()}).collect();SocietyDefinition{card,subtitle:"葬仪主祭".into(),printed_cost:None,starting_hand:5,deck_constraints:vec![SocietyDeckConstraint::BlackNeutralOrDeath],unresolved_abilities:Default::default()}}
#[derive(Clone,Debug,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PaymentDraft{pub actor:usize,pub turn:u32,pub source:SourceSnapshot,pub action:Action,pub targets:Vec<BoundTarget>}
impl Game{
 pub(crate) fn msjc16_action(&self,actor:usize,a:&Action)->RuleResult<()>{if a.kind!="activate"||!self.players[actor].society_zone.card.as_ref().is_some_and(|c|c.definition==ID&&a.card_id.as_deref()==Some(&c.id)){return Ok(());}let key=a.ability_id.as_deref().ok_or("须指定颂亡者行动")?;if !matches!(key,MILL|REVIVE)||*a!=(Action{card_id:a.card_id.clone(),ability_id:a.ability_id.clone(),target_id:if key==REVIVE{a.target_id.clone()}else{None},region:if key==REVIVE{a.region}else{None},cost_selected:if key==REVIVE{a.cost_selected.clone()}else{None},..Action::new("activate")}){return Err("颂亡者只声明原能力、原双目标及七封费用".into());}Ok(())}
 fn msjc16_options(&self,actor:usize,source:&Card)->Vec<ChoiceOption>{self.bq095_reference_cards(source).iter().map(|c|self.option(c,actor,None,None)).collect()}
 fn msjc16_draft(&self,d:&PaymentDraft)->RuleResult<()>{if self.players[d.actor].society_zone.card.as_ref()!=Some(&d.source.card)||self.bq095_reference_cards(&d.source.card).len()<7{return Err("七封未付款声明失去原来源或实际可选墓地".into());}let a=definition().abilities.remove(2);if self.status!="playing"||self.players[d.actor].eliminated||self.window!=Some(Window::Action(self.team(d.actor)))||self.priority_team!=self.team(d.actor)||!self.stack.is_empty(){return Err("七封须保留原标准行动权".into());}self.bind_action(d.actor,&d.source,&a,&d.action)?;let mut probe=self.clone();probe.pay(d.actor,6)?;Ok(())}
 pub(crate) fn msjc16_begin_payment(&mut self,actor:usize,source:SourceSnapshot,action:Action,targets:Vec<BoundTarget>)->RuleResult<()>{let draft=PaymentDraft{actor,turn:self.turn,source,action,targets};self.msjc16_draft(&draft)?;let options=self.msjc16_options(actor,&draft.source.card);self.choice(actor,"msjc16-seven","选择七张本人墓地牌作为封印费用".into(),options,7,7,None,ChoiceResolution::MSJC16Payment{draft:Box::new(draft)});Ok(())}
 pub(crate) fn msjc16_finish_payment(&mut self,d:PaymentDraft,a:&Action,ids:&[String])->RuleResult<()>{if *a!=(Action{choice_id:a.choice_id.clone(),selected:a.selected.clone(),..Action::new("choose")}){return Err("七封选择不能夹带新目标".into());}let mut action=d.action;action.cost_selected=Some(ids.to_vec());self.apply_inner(d.actor,action)}
 pub(crate) fn msjc16_pay(&mut self,actor:usize,s:&SourceSnapshot,a:&Action)->RuleResult<PaidCost>{let ids=a.cost_selected.as_ref().ok_or("须先选择七封费用")?;if ids.len()!=7||ids.iter().collect::<BTreeSet<_>>().len()!=7{return Err("须选择恰好七张不同墓地牌".into());}let mut paid=vec![];for id in ids{paid.push(self.bq095_reference_cards(&s.card).iter().find(|c|c.id==*id).cloned().ok_or("费用不在本人墓地")?);}for id in ids{let c=self.bq095_take_reference(&s.card,id)?;self.seal_card_on_valid_host(c,actor,&format!("society:p{actor}"));}Ok(PaidCost::MSJC16Sealed(paid))}
 pub(crate) fn msjc16_resolve(&mut self,f:&ResolutionFrame)->RuleResult<()>{if f.ability_key==MILL{return self.mill_cards_with_cause(f.actor,1,Some(f));}if f.ability_key!=REVIVE{return Err("未知颂亡者结算".into());}if !f.targets.iter().all(|t|self.valid_bound_target(f.actor,&f.source,t)){return Ok(());}self.own_graveyard_entry(&f.source.card,f.actor,f.chosen_region.unwrap(),&f.targets[0].id)?;Ok(())}
}
