//! Complete XQ25: only a live, face-up, untapped region attachment adds one.
use crate::{
    engine::RuleResult,
    model::*,
    rules::{self, *},
};
use std::collections::BTreeSet;
const KEY: &str = "xq25-attach-region";
pub(crate) fn validate_play_action(id: &str, a: &Action) -> RuleResult<()> {
    if id == "XQ25"
        && (a.region.is_none()
            || a.target_id.is_some()
            || a.ability_id.as_deref().is_some_and(|key| key != KEY)
            || a.option.is_some()
            || a.choice_id.is_some()
            || a.selected.is_some()
            || a.top.is_some()
            || a.bottom.is_some()
            || a.allocations.is_some()
            || a.cost_selected.is_some()
            || a.deck_draft.is_some())
    {
        return Err("XQ25只接受地区结附行动，不能携带额外选择或支付程序".into());
    }
    Ok(())
}
use crate::rules::same;
pub(crate) fn definition() -> Definition {
    let host = rules::target(
        Zone::Region,
        EntityKind::Any,
        Relation::Any,
        Range::Anywhere,
    );
    let mut play = rules::ability(
        KEY,
        "标准行动：结附于目标地区",
        Timing::Standard,
        vec![],
        vec![host.clone()],
        vec![],
        None,
    );
    play.play_only = true;
    Definition {
        abilities: vec![play],
        modifiers: vec![StaticModifier::XQ25UntappedRegionConcealSurcharge],
        attachment: Some(AttachmentSpec {
            controls_host: false,
            host_subtype_change: SubtypeChange::None,
            host,
            host_icons: Icons::default(),
            host_temporary_icons: None,
            host_barrier: false,
            host_defense_bonus: 0,
            host_leaves: HostLeaveDestination::OwnerGraveyard,
        }),
        ..Definition::default()
    }
}
fn related(f: &ResolutionFrame) -> bool {
    f.source.card.definition == "XQ25" || f.ability_key == KEY
}
impl Game {
    pub(crate) fn secret_deploy_cost(&self, region: usize) -> u32 {
        let Some(r) = self.regions.get(region).filter(|r| !r.vacant) else {
            return 1;
        };
        self.attachments
            .iter()
            .filter(|a| {
                a.card.definition == "XQ25"
                    && !a.card.face_down
                    && !a.card.exhausted
                    && a.host_id == r.card.id
                    && self.attachment_host_valid(a)
            })
            .fold(1u32, |cost, _| cost.saturating_add(1))
    }
}
