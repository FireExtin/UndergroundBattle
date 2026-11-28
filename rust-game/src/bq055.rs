//! BQ055: own selected core discount and frozen reveal-time contest support.
use crate::{engine::RuleResult,model::*,rules::*,mystic_contest::MysticShown};
use serde::{Serialize,Deserialize};
pub(crate) const ID:&str="BQ055";
#[derive(Clone,Debug,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ShownWitness { pub core:SourceSnapshot,pub observers:Vec<SourceSnapshot> }
pub(crate) fn definition()->Definition {let mut d=with_abilities(vec![]);d.traits.public=true;d.modifiers.push(StaticModifier::BQ055CoreSupport);d}
impl Game {
 fn bq055_observers(&self,seat:usize)->Vec<SourceSnapshot>{self.regions.iter().enumerate().filter(|(_,r)|!r.vacant).flat_map(|(r,v)|v.cards.iter().map(move|c|(r,c))).filter(|(_,c)|self.printed_as(c, ID)&&c.controller==seat&&!c.face_down).map(|(r,c)|self.source_snapshot(c,Some(r))).collect()}
 pub(crate) fn bq055_reduction(&self,seat:usize,c:&Card)->u32 {
  if c.owner!=seat||!crate::core_zone::is_core(&c.definition)||!self.core_zones.iter().any(|z|z.owner==seat&&z.definition==c.definition){return 0;}
  self.bq055_observers(seat).len() as u32
 }
 pub(crate) fn bq055_shown_witness(&self,seat:usize)->Option<ShownWitness>{
  let core=self.selected_core_source(seat).ok()?;if core.region.is_none(){return None;}
  let observers=self.bq055_observers(seat);if observers.is_empty(){None}else{Some(ShownWitness{core,observers})}
 }
 pub(crate) fn bq055_shown_bonus(&self,shown:&MysticShown)->RuleResult<u32>{
  let Some(w)=&shown.core_support else{return Ok(0);};
  u32::try_from(w.observers.len()).ok().and_then(|n|n.checked_mul(3)).ok_or("BQ055加值溢出".into())
 }
}
