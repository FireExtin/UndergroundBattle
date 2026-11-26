//! Complete JC052: printed Leader and one non-targeted original-region entry wave.
use crate::{
    catalog,
    engine::RuleResult,
    model::*,
    rules::{self, *},
};
const KEY: &str = "jc052-destroy-other-original-region-characters";
const LEADER_TITLE: &str = "领袖：选择本方领袖角色中的一张牺牲";
pub(crate) fn definition() -> Definition {
    rules::with_abilities(vec![rules::ability(
        KEY,
        "进场触发：消灭原地区的所有其他角色和暗藏者",
        Timing::Fast,
        vec![],
        vec![],
        vec![Op::JC052DestroyOtherOriginalRegionCharacters],
        Some(Event::Enter),
    )])
}
pub(crate) fn validate_character_action(id: &str, a: &Action) -> RuleResult<()> {
    if id == "JC052"
        && (a.target_id.is_some()
            || a.ability_id.is_some()
            || a.option.is_some()
            || a.choice_id.is_some()
            || a.selected.is_some()
            || a.top.is_some()
            || a.bottom.is_some()
            || a.allocations.is_some()
            || a.cost_selected.is_some()
            || a.deck_draft.is_some()
            || (a.kind == "reveal" && a.region.is_some()))
    {
        return Err("JC052派遣、秘密派遣和现身没有额外目标或程序".into());
    }
    Ok(())
}
pub(crate) fn printed_leader(id: &str) -> bool {
    let c = catalog::card(id);
    c.kind == "character" && c.keywords.iter().any(|k| k.contains("领袖"))
}
/// A rules contract over current control and printed metadata, not card names/owners.
pub(crate) fn leader_instances<'a>(
    seat: usize,
    candidates: impl IntoIterator<Item = (&'a Card, bool)>,
) -> Vec<String> {
    candidates
        .into_iter()
        .filter(|(c, leader)| *leader && !c.face_down && c.controller == seat)
        .map(|(c, _)| c.id.clone())
        .collect()
}
impl Game {
    pub(crate) fn current_leader(&self, c: &Card) -> bool {
        !c.face_down && (self.wm064_status_grant(c) || printed_leader(&c.definition) && (!matches!(c.definition.as_str(), "BQ087" | "XG16" | "CQ10") || self.players.get(c.controller).is_some_and(|p|p.society_zone.exposure>0)))
    }
    pub(crate) fn leader_options(&self, seat: usize) -> Vec<ChoiceOption> {
        if seat >= self.players.len() {
            return vec![];
        }
        let in_play = self.in_play_cards();
        let ids = leader_instances(
            seat,
            in_play
                .iter()
                .map(|(_, c)| (*c, self.current_leader(c))),
        );
        in_play
            .into_iter()
            .filter(|(_, c)| ids.contains(&c.id))
            .map(|(r, c)| self.option(c, seat, r, None))
            .collect()
    }
    pub(crate) fn queue_leader_checks(&mut self) {
        for seat in 0..self.players.len() {
            if self.leader_options(seat).len() > 1
                && !self
                    .effects
                    .iter()
                    .any(|e| matches!(e, Effect::Unique {seat:s} if *s==seat))
            {
                self.effects.push_front(Effect::Unique { seat });
            }
        }
    }
    pub(crate) fn offer_leader_choice(&mut self, seat: usize) -> bool {
        let options = self.leader_options(seat);
        if options.len() <= 1 {
            return false;
        }
        // Recheck after each sacrifice before queued entry declarations.
        self.effects.push_front(Effect::Unique { seat });
        self.choice(
            seat,
            "target",
            LEADER_TITLE.into(),
            options,
            1,
            1,
            None,
            ChoiceResolution::Unique,
        );
        true
    }
    pub(crate) fn jc052_original_region_live(&self, source: &SourceSnapshot) -> bool {
        source
            .region
            .and_then(|r| self.regions.get(r))
            .is_some_and(|r| {
                !r.vacant && source.source_region_instance.as_ref() == Some(&r.card.id)
            })
    }
    pub(crate) fn jc052_destroy_others(&mut self, f: &ResolutionFrame) {
        if !self.jc052_original_region_live(&f.source) {
            return;
        }
        let region = f.source.region.unwrap();
        let deaths = self.region_characters(region)
            .filter(|c| {
                c.id != f.source.card.id
                    && (c.face_down || catalog::card(&c.definition).kind == "character")
            })
            .map(|c| {
                (
                    c.id.clone(),
                    RemovalCause::Destroy,
                    self.source_snapshot(c, Some(region)),
                )
            })
            .collect();
        self.destroy_wave_as(f.actor,deaths);
    }
}
