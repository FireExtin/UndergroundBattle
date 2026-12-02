//! Project lifecycle ruling: provenance, not printed name, determines disappearance.
use crate::{model::*};
use serde::{Deserialize,Serialize};
#[derive(Clone,Copy,Debug,PartialEq,Eq,Serialize,Deserialize)]
pub enum GeneratedKind {
    #[serde(rename = "TK004")]
    Golem,
    Tentacle, Police, Cultist, Walker, PendulumPriest,
    #[serde(rename = "TK005")]
    Nightmare,
    #[serde(rename = "TK002")]
    Twilight,
}
impl GeneratedKind {
    pub(crate) fn definition(self) -> &'static str {
        match self {
            Self::Golem => "TK004",
            Self::Tentacle => "TK010",
            Self::Police => "TK003",
            Self::Cultist => "TK008",
            Self::Walker => "TK001",
            Self::PendulumPriest => "TK009",
            Self::Twilight => "TK002",
            Self::Nightmare => "TK005",
        }
    }
}
#[derive(Clone,Debug,PartialEq,Eq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GeneratedOrigin {pub kind:GeneratedKind,pub birth_instance:String,pub owner:usize}
pub(crate) fn is_generated(c:&Card)->bool{c.generated.is_some()}
impl Game {
    pub(crate) fn make_generated(&mut self, kind: GeneratedKind, owner: usize) -> Card {
        let mut c = self.make_card(kind.definition(), owner);
        c.generated = Some(GeneratedOrigin { kind, birth_instance: c.id.clone(), owner });
        c
    }
    /// Called after ordinary departure cleanup, before any physical-zone arrival.
    pub(crate) fn generated_disappears(&mut self,c:&Card)->bool{
        if !is_generated(c){return false;}
        self.note(if crate::catalog::card(&c.definition).kind == "attachment" {
            "生成附属离场消失，不进入实体牌区"
        } else { "生成角色离场消失，不进入实体牌区" }.into());
        true
    }
}
