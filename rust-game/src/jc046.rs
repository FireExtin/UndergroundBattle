//! Isolated complete JC046 candidate. A mandatory Reveal uses the existing
//! responsive stack and the seat-zero ForEachLivingPlayer sacrifice program.
use crate::{
    catalog,
    engine::RuleResult,
    model::*,
    rules::{self, *},
};

pub(crate) const KEY: &str = "jc046-reveal-each-sacrifice";
const TITLE: &str = "选择一个自己操控的角色牺牲";
fn uses(ops: &[Op]) -> bool {
    ops.iter().any(|op| match op {
        Op::SacrificeChosen(PlayerRef::Context) => true,
        Op::ForEachLivingPlayer(body) | Op::ForEachLivingPlayerFromActor(body) => uses(body),
        Op::IfTargetExhausted {
            exhausted, ready, ..
        } => uses(std::slice::from_ref(exhausted)) || uses(std::slice::from_ref(ready)),
        _ => false,
    })
}
fn own_ability(a: &AbilitySpec) -> bool {
    a.key == KEY || uses(&a.ops) || a.modes.iter().any(|m| uses(&m.ops))
}
fn related(f: &ResolutionFrame) -> bool {
    if crate::wm036::related(f) { return false; }
    f.source.card.definition == "JC046"
        || f.ability_key == KEY
        || f.steps.iter().any(|s| uses(std::slice::from_ref(&s.op)))
}
pub(crate) fn definition() -> Definition {
    let mut d = rules::with_abilities(vec![rules::ability(
        KEY,
        "现身强制触发：每位玩家各牺牲一个角色",
        Timing::Fast,
        vec![],
        vec![],
        vec![Op::ForEachLivingPlayer(vec![Op::SacrificeChosen(
            PlayerRef::Context,
        )])],
        Some(Event::Reveal),
    )]);
    d.traits.kill = 2;
    d
}
pub(crate) fn validate_character_action(id: &str, a: &Action) -> RuleResult<()> {
    if id == "JC046"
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
        return Err("JC046派遣、秘密派遣和现身没有额外目标或程序".into());
    }
    Ok(())
}
impl Game {
    /// Mandatory means no Accept prompt, not an unrespondable resolution.
    pub(crate) fn jc046_declare(&mut self, d: Declaration) -> RuleResult<bool> {
        if !own_ability(&d.ability) {
            return Ok(false);
        }
        if self.players[d.actor].eliminated {
            return Ok(true);
        }
        let label = format!("{}：{}", catalog::card("JC046").name, d.ability.label);
        let frame = self.make_frame(d.actor, d.source, &d.ability, vec![], vec![], None);
        self.dispatch_frame(frame, label, None, ResponsePolicy::Respondable);
        Ok(true)
    }
    pub(crate) fn jc046_reject_optional_declaration(&self, d: &Declaration) -> RuleResult<()> {
        if own_ability(&d.ability) {
            return Err("JC046强制现身没有可选发动待选".into());
        }
        Ok(())
    }
    fn jc046_options(&self, seat: usize) -> Vec<ChoiceOption> {
        self.regions
            .iter()
            .enumerate()
            .flat_map(|(r, _)| self.region_characters(r).map(move |c| (r, c)))
            .filter(|(_, c)| {
                c.controller == seat
                    && !c.face_down
                    && catalog::card(&c.definition).kind == "character"
            })
            .map(|(r, c)| self.option(c, seat, Some(r), None))
            .collect()
    }
    fn validate_jc046_continuation(
        &self,
        f: &ResolutionFrame,
        choice: &FrameChoice,
        chooser: usize,
    ) -> RuleResult<()> {
        if !related(f) {
            return Ok(());
        }
        if f.ability_key != KEY
            || !matches!(f.guard, GuardState::Accepted)
            || f.cursor == 0
            || f.cursor > f.steps.len()
            || !matches!(choice, FrameChoice::Sacrifice { seat } if *seat == chooser && *seat == f.steps[f.cursor - 1].context)
        {
            return Err("JC046牺牲续体、选择者或游标不符".into());
        }
        Ok(())
    }
    pub(crate) fn validate_jc046_choice(
        &self,
        f: &ResolutionFrame,
        choice: &FrameChoice,
        chooser: usize,
        a: &Action,
        selected: &[String],
    ) -> RuleResult<()> {
        if !related(f) {
            return Ok(());
        }
        self.validate_jc046_continuation(f, choice, chooser)?;
        if a.kind != "choose"
            || a.card_id.is_some()
            || a.target_id.is_some()
            || a.region.is_some()
            || a.ability_id.is_some()
            || a.option.is_some()
            || a.top.is_some()
            || a.bottom.is_some()
            || a.allocations.is_some()
            || a.cost_selected.is_some()
            || a.deck_draft.is_some()
            || selected.len() != 1
            || !self
                .jc046_options(chooser)
                .iter()
                .any(|o| o.id == selected[0])
        {
            return Err("JC046必须且只能选择自己当前操控的一个明置角色牺牲".into());
        }
        Ok(())
    }
}
