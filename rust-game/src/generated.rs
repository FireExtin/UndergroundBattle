//! Project lifecycle ruling: provenance, not printed name, determines disappearance.
use crate::{engine::RuleResult,model::*};
use serde::{Deserialize,Serialize};
#[derive(Clone,Copy,Debug,PartialEq,Eq,Serialize,Deserialize)]
pub enum GeneratedKind {
    Tentacle, Police, Cultist, Walker, PendulumPriest,
    #[serde(rename = "TK005")]
    Nightmare,
}
impl GeneratedKind {
    pub(crate) fn definition(self) -> &'static str {
        match self {
            Self::Tentacle => "TK010",
            Self::Police => "TK003",
            Self::Cultist => "TK008",
            Self::Walker => "TK001",
            Self::PendulumPriest => "TK009",
            Self::Nightmare => "TK005",
        }
    }
}
#[derive(Clone,Debug,PartialEq,Eq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GeneratedOrigin {pub kind:GeneratedKind,pub birth_instance:String,pub owner:usize}
pub(crate) fn is_generated(c:&Card)->bool{c.generated.is_some()}
impl Game {
    pub(crate) fn make_generated(&mut self, kind: GeneratedKind, owner: usize) -> RuleResult<Card> {
        let mut c = self.make_card(kind.definition(), owner);
        c.generated = Some(GeneratedOrigin { kind, birth_instance: c.id.clone(), owner });
        Ok(c)
    }
    pub(crate) fn validate_generated_identity(&self,c:&Card)->RuleResult<()>{
        if let Some(origin)=&c.generated {
            if c.definition!=origin.kind.definition() || c.owner!=origin.owner || origin.owner>=self.players.len()
                || !self.mystic_instance_number(&origin.birth_instance).zip(self.mystic_instance_number(&c.id)).is_some_and(|(birth,now)|birth<=now) {
                return Err("生成物来源身份、出生实例或拥有者损坏".into());
            }
        }else if matches!(c.definition.as_str(),"TK010"|"TK008"|"TK003"|"TK001"|"TK009") {return Err("触手指示物缺少实际生成身份；不猜测迁移旧快照".into());}
        Ok(())
    }
    /// Called after ordinary departure cleanup, before any physical-zone arrival.
    pub(crate) fn generated_disappears(&mut self,c:&Card)->bool{
        if !is_generated(c){return false;}
        self.note("生成角色离场消失，不进入实体牌区".into());true
    }
}
