//! BQ009 printed dependency only; no new hand/deck-to-society producer.
//! Source: pinned original BQ009 image, SHA256 2f572697eeaec6b66322d5f5b4c15ddb97b89c778c4c8190ca1e2782e198f586.
use crate::{engine::RuleResult, model::*, rules::*};
pub(crate) const ID: &str = "BQ009";
pub(crate) const PLAY: &str = "next20-anchor-no-effect";
pub(crate) const SEALED: &str = "next20-anchor-sealed";
pub(crate) fn definition() -> Definition {
    let mut play = ability(
        PLAY,
        "结算此牌没有效果",
        Timing::Standard,
        vec![],
        vec![],
        vec![],
        None,
    );
    play.play_only = true;
    let mut sealed = ability(
        SEALED,
        "被封印在本方秘社：可遏制1或预测1",
        Timing::Fast,
        vec![],
        vec![],
        vec![],
        Some(Event::Sealed),
    );
    // Manual p3: repression chooses a target player, who removes their own
    // influence. It does not restrict the target to an opposing team.
    sealed.modes = vec![
        Mode {
            key: "repress".into(),
            label: "遏制1".into(),
            targets: vec![target(
                Zone::Player,
                EntityKind::Any,
                Relation::Any,
                Range::Anywhere,
            )],
            ops: vec![Op::RepressOpponentOne { slot: 0 }],
        },
        Mode {
            key: "forecast".into(),
            label: "预测1".into(),
            targets: vec![],
            ops: vec![Op::Forecast {
                player: PlayerRef::Actor,
                count: 1,
            }],
        },
    ];
    with_abilities(vec![play, sealed])
}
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
