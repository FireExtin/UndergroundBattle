//! Closed MSJC12: printed construction, live Human grant and paid three-character actions.
use crate::{catalog,engine::RuleResult,model::*,rules::*,society::{SocietyDefinition,SocietyDeckConstraint}};
use serde::{Serialize,Deserialize};
use std::collections::BTreeSet;
pub(crate) const ID:&str="MSJC12";
pub(crate) const DRAW:&str="msjc12-slave-draw";
pub(crate) const DISCARD:&str="msjc12-vampire-discard";
#[derive(Clone,Debug,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExhaustedCharacter { pub card:Card, pub subtypes:Vec<String> }
use crate::rules::same;
fn required(key:&str)->Option<&'static str> {match key {DRAW=>Some("奴仆"),DISCARD=>Some("吸血鬼"),_=>None}}
pub(crate) fn definition()->Definition {
 let mut draw=ability(DRAW,"横置三个本方奴仆：抓一张牌",Timing::Standard,vec![Cost::Assets(1),Cost::ExhaustSource,Cost::MSJC12ExhaustTrio],vec![],vec![Op::Draw{player:PlayerRef::Actor,count:1,end:DeckEnd::Top}],None);
 let mut discard=ability(DISCARD,"横置三个本方吸血鬼：目标敌方玩家弃一张牌",Timing::Standard,vec![Cost::Assets(2),Cost::ExhaustSource,Cost::MSJC12ExhaustTrio],vec![target(Zone::Player,EntityKind::Any,Relation::EnemyTeam,Range::Anywhere)],vec![Op::Discard{player:PlayerRef::Target(0),count:Some(1),redraw:false,optional:false}],None);
 draw.activation_only=true;discard.activation_only=true;with_abilities(vec![draw,discard])
}
pub(crate) fn society()->SocietyDefinition {
 let mut card:catalog::CardDefinition=serde_json::from_value(serde_json::json!({"id":ID,"name":"爱弗罗德家族","kind":"society","type":"秘社/家族/吸血鬼","subtypes":["家族","吸血鬼"],"color":"蓝","society":"爱弗罗德家族","unique":true,"supported":false,"text":"构筑仅蓝、中立及其他派系吸血鬼或奴仆角色。所有印刷费用小于或等于2的本方人类角色额外具有奴仆类别。行动1，横置秘社及三个本方奴仆：抓一张牌。行动2，横置秘社及三个本方吸血鬼：目标敌方玩家弃一张牌。"})).unwrap();
 card.abilities=definition().abilities.iter().map(|a|catalog::AbilitySummary{key:a.key.clone(),label:a.label.clone(),timing:"standard".into(),costs:a.costs.clone(),triggered:false}).collect();
 SocietyDefinition{card,subtitle:"黑色家族".into(),printed_cost:None,starting_hand:6,deck_constraints:vec![SocietyDeckConstraint::BlueNeutralOrPrintedVampireSlave],unresolved_abilities:Default::default()}
}
pub(crate) fn validate_ability(id:&str,a:&AbilitySpec)->RuleResult<()> {if id!=ID||!definition().abilities.iter().any(|b|same(a,b)){return Err("爱弗罗德原费用、时点、目标和程序不可改写".into());}Ok(())}
impl Game {
 pub(crate) fn msjc12_grants_slave(&self,c:&Card)->bool {
  !c.face_down&&catalog::card(&c.definition).kind=="character"&&catalog::card(&c.definition).cost<=2
   &&self.regions.iter().any(|r|!r.vacant&&r.cards.iter().any(|live|live.id==c.id))
   &&self.players.get(c.controller).is_some_and(|p|!p.eliminated&&p.society_zone.card.as_ref().is_some_and(|s|s.definition==ID&&!s.face_down))
 }
 fn msjc12_candidates(&self,actor:usize,key:&str)->Vec<&Card> {
  let Some(subtype)=required(key)else{return vec![];};
  self.regions.iter().filter(|r|!r.vacant).flat_map(|r|&r.cards).filter(|c|!c.face_down&&!c.exhausted&&c.controller==actor&&catalog::card(&c.definition).kind=="character"&&self.current_subtypes(c).iter().any(|s|s==subtype)).collect()
 }
 pub(crate) fn msjc12_trios(&self,actor:usize,key:&str)->Vec<Vec<String>> {
  let cards=self.msjc12_candidates(actor,key);let mut out=vec![];
  for i in 0..cards.len(){for j in i+1..cards.len(){for k in j+1..cards.len(){out.push(vec![cards[i].id.clone(),cards[j].id.clone(),cards[k].id.clone()]);}}}out
 }
 pub(crate) fn msjc12_pay_trio(&mut self,actor:usize,s:&SourceSnapshot,spec:&AbilitySpec,a:&Action)->RuleResult<PaidCost> {
  validate_ability(&s.card.definition,spec)?;
  if self.players.get(actor).and_then(|p|p.society_zone.card.as_ref()).is_none_or(|c|c.id!=s.card.id){return Err("爱弗罗德费用须来自本方真实秘社".into());}
  let ids=a.cost_selected.as_ref().filter(|ids|ids.len()==3&&ids.iter().collect::<BTreeSet<_>>().len()==3).ok_or("须横置三个不同的本方角色")?;
  let candidates=self.msjc12_candidates(actor,&spec.key);
  let mut receipt=vec![];for id in ids {let c=candidates.iter().find(|c|c.id==*id).ok_or("三角色费用须均未横置且符合本方类别")?;receipt.push(ExhaustedCharacter{card:(*c).clone(),subtypes:self.current_subtypes(c)});}
  for id in ids {self.board_mut(id).ok_or("费用角色已离场")?.exhausted=true;}
  Ok(PaidCost::MSJC12Trio(receipt))
 }
}
