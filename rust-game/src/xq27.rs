//! XQ27 has one printed non-targeted standard transaction and no resolution choice.
use crate::{engine::RuleResult, model::*, rules::Op};
pub(crate) fn contains_xq27_op(ops: &[Op]) -> bool {
    ops.iter().any(|op| match op {
        Op::XQ27DestroyAllHidden => true,
        Op::ForEachLivingPlayer(body) | Op::ForEachLivingPlayerFromActor(body) => {
            contains_xq27_op(body)
        }
        Op::IfTargetExhausted {
            exhausted, ready, ..
        } => {
            contains_xq27_op(std::slice::from_ref(exhausted))
                || contains_xq27_op(std::slice::from_ref(ready))
        }
        _ => false,
    })
}
fn relevant(f: &ResolutionFrame) -> bool {
    f.source.card.definition == "XQ27"
        || f.ability_key == "hidden-sweep"
        || f.steps
            .iter()
            .any(|s| contains_xq27_op(std::slice::from_ref(&s.op)))
}
fn declaration(d: &Declaration) -> RuleResult<()> {
    if d.source.card.definition == "XQ27"
        || d.ability.key == "hidden-sweep"
        || contains_xq27_op(&d.ability.ops)
        || d.ability.modes.iter().any(|m| contains_xq27_op(&m.ops))
    {
        return Err("XQ27事务不能移植为触发声明".into());
    }
    Ok(())
}
impl Game {
}
