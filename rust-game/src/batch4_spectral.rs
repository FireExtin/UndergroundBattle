use crate::{engine::RuleResult, model::*, rules::*};
pub(crate) const KEY: &str = "batch4-xg11-reveal-raid";
pub(crate) fn definition() -> Definition {
    with_abilities(vec![ability(KEY, "现身：按本方隐秘门槛及实际授予合并袭击", Timing::Fast, vec![], vec![target(Zone::Board, EntityKind::Character, Relation::Any, Range::SourceRegion)], vec![Op::XG11RevealRaid { grants: 0, tiers: 0 }], Some(Event::Reveal))])
}
pub(crate) fn validate_action(a: &Action) -> RuleResult<()> {
    let expected = match a.kind.as_str() {
        "deploy" | "conceal" => Action { card_id: a.card_id.clone(), region: a.region, ..Action::new(&a.kind) },
        "reveal" => Action { card_id: a.card_id.clone(), ..Action::new("reveal") },
        _ => return Err("阴魂术士只有正常派遣、秘密派遣及现身操作".into()),
    };
    if *a != expected { return Err("阴魂术士不能预选袭击目标或添加额外载荷".into()); } Ok(())
}
