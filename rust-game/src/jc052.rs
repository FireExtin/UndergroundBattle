//! Complete JC052: printed Leader and one non-targeted original-region entry wave.
use crate::{
    catalog,
    engine::RuleResult,
    model::*,
    rules::{self, *},
};
use std::collections::BTreeSet;
const KEY: &str = "jc052-destroy-other-original-region-characters";
const LEADER_TITLE: &str = "领袖：选择本方领袖角色中的一张牺牲";
use crate::rules::same;
fn uses(ops: &[Op]) -> bool {
    ops.iter().any(|op| match op {
        Op::JC052DestroyOtherOriginalRegionCharacters => true,
        Op::ForEachLivingPlayer(body) | Op::ForEachLivingPlayerFromActor(body) => uses(body),
        Op::IfTargetExhausted {
            exhausted, ready, ..
        } => uses(std::slice::from_ref(exhausted)) || uses(std::slice::from_ref(ready)),
        _ => false,
    })
}
fn related(f: &ResolutionFrame) -> bool {
    f.source.card.definition == "JC052"
        || f.ability_key == KEY
        || f.steps.iter().any(|s| uses(std::slice::from_ref(&s.op)))
}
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
    fn validate_jc052_source(&self, s: &SourceSnapshot, actor: usize) -> RuleResult<()> {
        if s.card.definition != "JC052"
            || s.card.id.is_empty()
            || actor >= self.players.len()
            || s.card.owner >= self.players.len()
            || s.card.controller != actor
            || s.region.is_none_or(|r| r >= self.regions.len())
            || s.source_region_instance
                .as_ref()
                .is_none_or(|id| id.is_empty())
            || s.attachment_host_instance.is_some()
            || s.observed_death.is_some()
        {
            return Err("JC052冻结来源、操控者或原地区身份无效".into());
        }
        // A departed source need not exist now. If its UID still names an entity,
        // printed definition and owner are immutable; current control may change.
        let owner_cards = self.players.iter().flat_map(|p| {
            p.hand.iter().chain(&p.deck).chain(&p.assets).chain(&p.graveyard).chain(self.bq095_headquarters.iter().filter(|z|z.seat==p.seat).flat_map(|z|&z.cards))
                .chain(&p.score_cards).chain(p.society_zone.card.iter())
        });
        let contradicts_source = self.regions.iter()
            .flat_map(|r| std::iter::once(&r.card).chain(&r.cards))
            .chain(owner_cards)
            .chain(&self.world)
            .chain(self.attachments.iter().map(|a| &a.card))
            .chain(self.stack.iter().filter_map(|item| item.card.as_ref()))
            .chain(self.sealed_cards.iter().map(|sealed| &sealed.card))
            .chain(self.effects.iter().filter_map(|effect| {
                if let Effect::Bury { card } = effect { Some(card) } else { None }
            }))
            .any(|card| card.id == s.card.id
                && (card.definition != s.card.definition || card.owner != s.card.owner));
        if contradicts_source {
            return Err("JC052冻结来源UID与已存在实体的印刷定义或拥有者矛盾".into());
        }
        Ok(())
    }
    fn jc052_trigger(&self, key: &str, source: &SourceSnapshot) -> RuleResult<AbilitySpec> {
        let region = source
            .source_region_instance
            .as_deref()
            .ok_or("JC052缺少原地区身份")?;
        match key {
            KEY => Ok(definition().abilities[0].clone()),
            "renown" => Ok(crate::renown::renown_ability(region)),
            "jc089-combat-glory" => Ok(rules::jc089_combat_glory_ability(region)),
            _ => Err("JC052未知触发程序".into()),
        }
    }
}
