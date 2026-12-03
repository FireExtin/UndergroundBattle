//! One canonical mobility program, with a narrow BQ035 event-time grant receipt.
use crate::{
    catalog,
    model::*,
    rules::{self, *},
};

pub(crate) fn printed(id: &str) -> bool {
    matches!(id, "BQ026" | "JC014" | "JZ45" | "JC061" | "BQ035" | "WM039")
}
pub(crate) fn ability() -> AbilitySpec {
    let mut a = rules::ability(
        "mobility",
        "机动",
        Timing::Fast,
        vec![],
        vec![rules::target(
            Zone::Region,
            EntityKind::Any,
            Relation::Any,
            Range::Mobility,
        )],
        vec![Op::MoveOnBoard {
            entity: EntityRef::Source,
            region: RegionRef::Target(0),
        }],
        Some(Event::ConfrontationStart),
    );
    a.requires_ready_source = true;
    a
}
pub(crate) fn canonical_target(slot: &TargetSlotSpec) -> bool {
    slot.range == Range::Mobility
}
impl Game {
    pub(crate) fn has_mobility(&self, c: &Card) -> bool {
        self.board(&c.id).is_some_and(|(_, live)| {
            !live.face_down && !self.attached_character(&live.id)
                && catalog::card(&live.definition).kind == "character"
                && (self.gained_keyword(live, crate::effect_plan::GrantedKeyword::Mobility) || !self.text_blanked(live) && (printed(&live.definition) || matches!(live.definition.as_str(), "WM040" | "XG18") && self.society_exposure(live.controller) > 0) || self.bq035_mobility_witness(&live.id).is_some() || self.xg12_mobility_grant(live).is_some() || self.bq049_mobility(live).is_some() || self.bq058_mobility(live).is_some())
        })
    }
    pub(crate) fn mobility_source(&self, c: &Card, region: usize) -> SourceSnapshot {
        SourceSnapshot {
            dead_host: None, event_amount: None, combat_icons_at_death: None, observed_marker: None,
            observed_spell: None, observed_instance: None,
            search_event: None,
            death_echo: None,
            observed_exposure: (!self.text_blanked(c) && matches!(c.definition.as_str(), "WM040" | "XG18") && self.society_exposure(c.controller) > 0).then(|| self.society_exposure(c.controller)),
            observed_death: None,
            observed_mobility_grant: (self.text_blanked(c) || !(printed(&c.definition) || (matches!(c.definition.as_str(), "WM040" | "XG18") && self.society_exposure(c.controller) > 0)))
                .then(|| self.bq035_mobility_witness(&c.id))
                .flatten(),
            card: c.clone(),
            region: Some(region),
            source_region_instance: None,
            attachment_host_instance: None,
            play_source: None,
        }
    }
}
