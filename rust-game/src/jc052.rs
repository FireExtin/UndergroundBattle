//! Complete JC052: printed Leader and one non-targeted original-region entry wave.
use crate::{
    catalog,
    engine::RuleResult,
    model::*,
};
const LEADER_TITLE: &str = "领袖：选择本方领袖角色中的一张牺牲";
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
        !c.face_down && !self.loses_keyword(c, crate::effect_plan::GrantedKeyword::Leader) && (self.wm064_status_grant(c)
            || self.gained_keyword(c, crate::effect_plan::GrantedKeyword::Leader)
            || !self.printed_text_blanked(c) && (catalog::card(&c.definition).keywords.iter().any(|k| k == "领袖")
                || matches!(c.definition.as_str(), "BQ087" | "XG16" | "CQ10")
                    && self.players[c.controller].society_zone.exposure > 0))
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
}
