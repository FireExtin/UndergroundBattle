//! Closed JC097. Project ruling: freeze derived raid X at the reveal event.
use crate::{catalog,engine::RuleResult,model::*,rules::*};
use serde::{Serialize,Deserialize};
pub(crate) const ID:&str="JC097";
pub(crate) const KEY:&str="raid-jc097";
#[derive(Clone,Debug,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Observation{pub event_id:String,pub turn:u32,pub corpses:Vec<Card>}
use crate::rules::same;
fn owns(o:&Op)->bool{match o{Op::JC097Raid{..}=>true,Op::ForEachLivingPlayer(v)|Op::ForEachLivingPlayerFromActor(v)=>v.iter().any(owns),Op::IfTargetExhausted{exhausted,ready,..}=>owns(exhausted)||owns(ready),_=>false}}
pub(crate) fn related(a:&AbilitySpec)->bool{a.key==KEY||a.ops.iter().chain(a.modes.iter().flat_map(|m|&m.ops)).any(owns)}
pub(crate) fn frame_related(f:&ResolutionFrame)->bool{f.ability_key==KEY||f.steps.iter().any(|s|owns(&s.op))}
pub(crate) fn definition()->Definition{let mut d=with_abilities(vec![ability(KEY,"袭击X：现身时本人墓地角色数量",Timing::Fast,vec![],vec![target(Zone::Board,EntityKind::Character,Relation::Any,Range::SourceRegion)],vec![Op::JC097Raid{observation:None}],Some(Event::Reveal))]);d.traits.stealth=true;d}
pub(crate) fn validate_ability(id:&str,a:&AbilitySpec)->RuleResult<()>{let mut expected=definition().abilities.remove(0);if let [Op::JC097Raid{observation}]=a.ops.as_slice(){expected.ops=vec![Op::JC097Raid{observation:observation.clone()}];}if id!=ID||!same(a,&expected){return Err("阿斯旺必须保留完整原定义".into());}Ok(())}
impl Game{
 pub(crate) fn jc097_reveal_ability(&mut self,source:&Card)->AbilitySpec{let corpses=self.bq095_reference_cards(source).iter().filter(|c|catalog::card(&c.definition).kind=="character").cloned().collect();let observation=Observation{event_id:self.id(),turn:self.turn,corpses};let mut a=definition().abilities.remove(0);a.ops=vec![Op::JC097Raid{observation:Some(observation)}];a}
 pub(crate) fn jc097_raid(&mut self,f:&ResolutionFrame)->RuleResult<()>{if f.cursor!=1{return Err("阿斯旺袭击须经原目标守卫".into());}let Op::JC097Raid{observation:Some(o)}=&f.steps[0].op else{unreachable!()};if !self.players[f.actor].eliminated&&self.valid_bound_target(f.actor,&f.source,&f.targets[0]){self.damage([(f.targets[0].id.clone(),o.corpses.len()as u32)].into_iter().collect())?;}Ok(())}
}
