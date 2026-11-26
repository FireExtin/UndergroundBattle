//! ABI 114 persisted unit tags for the migration gates. The current kernel
//! resolves them to static program locations before executing the frame.
use crate::effect_plan::{plans, PlanOp, PlanRef};
use serde::{de::Error, Deserialize, Deserializer, Serializer};

#[derive(Clone, Copy)]
enum Field {
    Op,
    Target,
    Choice,
}
impl Field {
    fn name(self, r: &PlanRef) -> Option<&'static str> {
        match self {
            Self::Target => r.ability().targets.get(r.slot)?.wire.as_deref(),
            Self::Op | Self::Choice => match r.ability().ops.get(r.slot)? {
                PlanOp::Apply { wire, .. } if matches!(self, Self::Op) => wire.as_deref(),
                PlanOp::Search { wire, spec } => {
                    if matches!(self, Self::Choice) {
                        spec.choice_wire.as_deref()
                    } else {
                        wire.as_deref()
                    }
                }
                _ => None,
            },
        }
    }
    fn read<'de, D: Deserializer<'de>>(self, d: D) -> Result<PlanRef, D::Error> {
        let name = String::deserialize(d)?;
        for (id, c) in plans() {
            for (ability, a) in c.abilities.iter().enumerate() {
                let len = match self {
                    Self::Target => a.targets.len(),
                    Self::Op | Self::Choice => a.ops.len(),
                };
                for slot in 0..len {
                    let reference = PlanRef {
                        card: id.clone(),
                        ability,
                        slot,
                    };
                    if self.name(&reference) == Some(&name) {
                        return Ok(reference);
                    }
                }
            }
        }
        Err(D::Error::custom(format!("unknown plan tag {name}")))
    }
}
macro_rules! wire {
    ($module:ident, $field:ident) => {
        pub(crate) mod $module {
            use super::*;
            pub fn serialize<S: Serializer>(r: &PlanRef, s: S) -> Result<S::Ok, S::Error> {
                s.serialize_str(Field::$field.name(r).unwrap())
            }
            pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<PlanRef, D::Error> {
                Field::$field.read(d)
            }
        }
    };
}
wire!(op, Op);
wire!(target, Target);
wire!(choice, Choice);
