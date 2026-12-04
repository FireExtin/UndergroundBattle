//! Complete JC095: printed Leader/Renown and optional original-region conversion.
//! The frozen region/actor convention is this project's JC095 interpretation,
//! not a claim of a JC095-specific official FAQ.
use crate::{
    engine::RuleResult,
    model::*,
    rules::{self, *},
};
const KEY: &str = "jc095-convert-enemy-original-region-influence";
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
        let amount = self.region_influence(&self.regions[region])[enemy];
        if amount == 0 {
            return;
        }
        self.remove_influence_recorded(region,enemy,amount,None);
        self.place_influence(f.actor, region, amount);
        // Existing WinContext owns any already-decided victory. The ordinary
        // Award guard prevents a second award for that region incarnation.
        self.note(format!(
            "唐·格鲁尼将地区{}的{}个敌方势力转为本方势力",
            region + 1,
            amount
        ));
    }
}
