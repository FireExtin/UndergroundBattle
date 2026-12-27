//! Project lifecycle ruling: provenance, not printed name, determines disappearance.
use crate::{model::*};
use serde::{Deserialize,Serialize};
#[derive(Clone,Copy,Debug,PartialEq,Eq,Serialize,Deserialize)]
pub enum GeneratedKind {
    #[serde(rename = "TK004")]
    Golem,
    #[serde(rename = "TK006")]
    FairyFighter,
    Tentacle, Police, Cultist, Walker, PendulumPriest,
    #[serde(rename = "TK005")]
    Nightmare,
    #[serde(rename = "TK002")]
    Twilight,
    #[serde(rename = "TK012")]
    Website,
    #[serde(rename = "TK013")]
    Wolf,
}
impl GeneratedKind {
    pub(crate) fn definition(self) -> &'static str {
        match self {
            Self::FairyFighter => "TK006",
            Self::Golem => "TK004",
            Self::Tentacle => "TK010",
            Self::Police => "TK003",
            Self::Cultist => "TK008",
            Self::Walker => "TK001",
            Self::PendulumPriest => "TK009",
            Self::Twilight => "TK002",
            Self::Nightmare => "TK005",
            Self::Website => "TK012",
            Self::Wolf => "TK013",
        }
    }
}
#[derive(Clone,Debug,PartialEq,Eq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GeneratedOrigin {pub kind:GeneratedKind,pub birth_instance:String,pub owner:usize}
impl Game {
    pub(crate) fn make_generated(&mut self, kind: GeneratedKind, owner: usize) -> Card {
        let mut c = self.make_card(kind.definition(), owner);
        c.generated = Some(GeneratedOrigin { kind, birth_instance: c.id.clone(), owner });
        c
    }
    pub(crate) fn generate_in_region(&mut self, kind: GeneratedKind, actor: usize, region: usize) {
        let c = self.make_generated(kind, actor);
        if crate::rules::definition(kind.definition()).attachment.is_some() {
            let host = self.regions[region].card.id.clone();
            self.attach_card(c, &host);
        } else {
            let id = c.id.clone();
            self.regions[region].cards.push(c);
            self.enter_triggers(actor, kind.definition(), &id, false);
        }
    }
    /// Called after ordinary departure cleanup, before any physical-zone arrival.
    pub(crate) fn generated_disappears(&mut self,c:&Card)->bool{
        if c.owner == crate::encounter::INDEPENDENT { self.recycle_encounter(c); return true; }
        if !c.is_generated(){return false;}
        self.note(if c.spell_copy { "法术复制离场消失" } else if crate::catalog::card(&c.definition).kind == "attachment" {
            "生成附属离场消失，不进入实体牌区"
        } else { "生成角色离场消失，不进入实体牌区" }.into());
        true
    }
}
