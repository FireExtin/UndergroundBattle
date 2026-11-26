//! BQ053 removes a distinct personal Society marker. This does not implement or
//! admit the absent Shoggoth Society, its core, commands, or marker generation.
use crate::{engine::RuleResult, model::*, rules::*};
pub(crate) const ENTER: &str = "batch4-bq053-enter";
pub(crate) const LEAVE: &str = "batch4-bq053-leave";
pub(crate) fn definition() -> Definition {
    let mut d = with_abilities(vec![
        ability(ENTER, "进场：移除本方秘社失控1", Timing::Fast, vec![], vec![], vec![Op::BQ053RemoveLossControl], Some(Event::Enter)),
        ability(LEAVE, "离场：移除本方秘社失控1", Timing::Fast, vec![], vec![], vec![Op::BQ053RemoveLossControl], Some(Event::Leave)),
    ]);
    d.traits.public = true;
    d.traits.guard = 1;
    d
}
pub(crate) fn validate_action(a: &Action) -> RuleResult<()> {
    let expected = match a.kind.as_str() {
        "deploy" => Action { card_id: a.card_id.clone(), region: a.region, ..Action::new("deploy") },
        "reveal" => Action { card_id: a.card_id.clone(), ..Action::new("reveal") },
        _ => return Err("公开老看守只能正面派遣或在翻暗后现身".into()),
    };
    if *a != expected {
        return Err("老看守不能附加触发选择或额外载荷".into());
    }
    Ok(())
}
pub(crate) fn validate_choice_action(p: &Pending, a: &Action) -> RuleResult<()> {
    if matches!(&p.resolution, ChoiceResolution::Declare { declaration: d, .. } if d.source.card.definition == "BQ053")
        && *a != (Action { choice_id: a.choice_id.clone(), selected: a.selected.clone(), ..Action::new("choose") }) {
        return Err("老看守触发只接受原发动或放弃选择".into());
    }
    Ok(())
}
