//! Input shape for the original BQ009 action.
//! Source: pinned original BQ009 image, SHA256 2f572697eeaec6b66322d5f5b4c15ddb97b89c778c4c8190ca1e2782e198f586.
use crate::{engine::RuleResult, model::*, rules::*};
pub(crate) const ID: &str = "BQ009";
pub(crate) const PLAY: &str = "next20-anchor-no-effect";
pub(crate) fn related(id: &str, a: &AbilitySpec) -> bool {
    id == ID || a.key.starts_with("next20-anchor-")
}
pub(crate) fn validate_action(id: &str, a: &Action) -> RuleResult<()> {
    if id != ID {
        return Ok(());
    }
    if a.kind != "play"
        || a.ability_id.as_deref().is_some_and(|k| k != PLAY)
        || *a
            != (Action {
                card_id: a.card_id.clone(),
                ability_id: a.ability_id.clone(),
                ..Action::new("play")
            })
    {
        return Err("精神锚点只接受原无效果事务打出".into());
    }
    Ok(())
}
