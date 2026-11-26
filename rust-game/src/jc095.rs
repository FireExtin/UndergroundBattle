//! Complete JC095: printed Leader/Renown and optional original-region conversion.
//! The frozen region/actor convention is this project's JC095 interpretation,
//! not a claim of a JC095-specific official FAQ.
use crate::{
    catalog,
    engine::RuleResult,
    model::*,
    rules::{self, *},
};
use std::collections::BTreeSet;
const KEY: &str = "jc095-convert-enemy-original-region-influence";
use crate::rules::same;
fn uses(ops: &[Op]) -> bool {
    ops.iter().any(|op| match op {
        Op::JC095ConvertEnemyInfluenceInOriginalRegion => true,
        Op::ForEachLivingPlayer(body) | Op::ForEachLivingPlayerFromActor(body) => uses(body),
        Op::IfTargetExhausted {
            exhausted, ready, ..
        } => uses(std::slice::from_ref(exhausted)) || uses(std::slice::from_ref(ready)),
        _ => false,
    })
}
fn related(f: &ResolutionFrame) -> bool {
    f.source.card.definition == "JC095"
        || f.ability_key == KEY
        || f.steps.iter().any(|s| uses(std::slice::from_ref(&s.op)))
}
pub(crate) fn definition() -> Definition {
    let mut d = rules::with_abilities(vec![rules::ability(
        KEY,
        "进场触发：移除原地区所有敌方势力并放置等量本方势力",
        Timing::Fast,
        vec![],
        vec![],
        vec![Op::JC095ConvertEnemyInfluenceInOriginalRegion],
        Some(Event::Enter),
    )]);
    d.traits.renown = true;
    d
}
pub(crate) fn validate_character_action(id: &str, a: &Action) -> RuleResult<()> {
    if id == "JC095"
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
        return Err("JC095派遣、秘密派遣和现身没有额外目标或程序".into());
    }
    Ok(())
}
impl Game {
    pub(crate) fn jc095_original_region_live(&self, source: &SourceSnapshot) -> bool {
        source
            .region
            .and_then(|r| self.regions.get(r))
            .is_some_and(|r| {
                !r.vacant && source.source_region_instance.as_ref() == Some(&r.card.id)
            })
    }
    pub(crate) fn jc095_convert_enemy_influence(&mut self, f: &ResolutionFrame) {
        if !self.jc095_original_region_live(&f.source) {
            return;
        }
        let region = f.source.region.unwrap();
        let enemy = 1 - self.team(f.actor);
        // Read after all responses. Removing first is essential: merely placing
        // N friendly markers would cancel the enemy N and produce zero.
        let amount = self.regions[region].influence[enemy];
        if amount == 0 {
            return;
        }
        self.remove_influence_recorded(region,enemy,amount);
        self.place_influence(f.actor, region, amount);
        // Existing WinContext owns any already-decided victory. The ordinary
        // Award guard prevents a second award for that region incarnation.
        self.note(format!(
            "唐·格鲁尼将地区{}的{}个敌方势力转为本方势力",
            region + 1,
            amount
        ));
    }
    fn validate_jc095_source(&self, s: &SourceSnapshot, actor: usize) -> RuleResult<()> {
        if s.card.definition != "JC095"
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
            return Err("JC095冻结来源、操控者或原地区身份无效".into());
        }
        // A departed source need not exist now. If its UID still names an entity,
        // printed definition and owner are immutable; current control may change.
        let owner_cards = self.players.iter().flat_map(|p| {
            p.hand
                .iter()
                .chain(&p.deck)
                .chain(&p.assets)
                .chain(&p.graveyard).chain(self.bq095_headquarters.iter().filter(|z|z.seat==p.seat).flat_map(|z|&z.cards))
                .chain(&p.score_cards)
                .chain(p.society_zone.card.iter())
        });
        let contradicts_source = self
            .regions
            .iter()
            .flat_map(|r| std::iter::once(&r.card).chain(&r.cards))
            .chain(owner_cards)
            .chain(&self.world)
            .chain(self.attachments.iter().map(|a| &a.card))
            .chain(self.stack.iter().filter_map(|item| item.card.as_ref()))
            .chain(self.sealed_cards.iter().map(|sealed| &sealed.card))
            .chain(self.effects.iter().filter_map(|effect| {
                if let Effect::Bury { card } = effect {
                    Some(card)
                } else {
                    None
                }
            }))
            .any(|card| {
                card.id == s.card.id
                    && (card.definition != s.card.definition || card.owner != s.card.owner)
            });
        if contradicts_source {
            return Err("JC095冻结来源UID与已存在实体的印刷定义或拥有者矛盾".into());
        }
        Ok(())
    }
    fn jc095_trigger(&self, key: &str, source: &SourceSnapshot) -> RuleResult<AbilitySpec> {
        let region = source
            .source_region_instance
            .as_deref()
            .ok_or("JC095缺少原地区身份")?;
        match key {
            KEY => Ok(definition().abilities[0].clone()),
            "renown" => Ok(crate::renown::renown_ability(region)),
            "jc089-combat-glory" => Ok(rules::jc089_combat_glory_ability(region)),
            _ => Err("JC095未知触发程序".into()),
        }
    }
}
