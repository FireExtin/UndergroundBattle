//! Complete WM023: paid exhaustion, one frozen region, actor-private hand entry.
use crate::{
    catalog,
    engine::RuleResult,
    model::*,
    rules::{self, *},
};
use std::collections::BTreeSet;
const KEY: &str = "wm023-unique-hand-entry";
const TITLE: &str = "选择从手牌进场的独有法师或吸血鬼";
pub(crate) fn eligible(d: &catalog::CardDefinition) -> bool {
    d.kind == "character" && d.unique && d.subtypes.iter().any(|s| s == "法师" || s == "吸血鬼")
}
use crate::rules::same;
pub(crate) fn definition() -> Definition {
    let mut a = rules::ability(
        KEY,
        "标准行动①，横置：将手中独有法师或吸血鬼放置至目标地区",
        Timing::Standard,
        vec![Cost::Assets(1), Cost::ExhaustSource],
        vec![rules::target(
            Zone::Region,
            EntityKind::Any,
            Relation::Any,
            Range::Anywhere,
        )],
        vec![Op::WM023PutUniqueMageOrVampireFromHand],
        None,
    );
    a.activation_only = true;
    let mut d = rules::with_abilities(vec![a]);
    d.traits.public = true;
    d.traits.slow = true;
    d
}
fn uses(ops: &[Op]) -> bool {
    ops.iter().any(|op| match op {
        Op::WM023PutUniqueMageOrVampireFromHand => true,
        Op::ForEachLivingPlayer(body) | Op::ForEachLivingPlayerFromActor(body) => uses(body),
        Op::IfTargetExhausted {
            exhausted, ready, ..
        } => uses(std::slice::from_ref(exhausted)) || uses(std::slice::from_ref(ready)),
        _ => false,
    })
}
fn relevant(a: &AbilitySpec) -> bool {
    a.key == KEY || uses(&a.ops) || a.modes.iter().any(|m| uses(&m.ops))
}
fn related(f: &ResolutionFrame) -> bool {
    f.source.card.definition == "WM023"
        || f.ability_key == KEY
        || f.steps.iter().any(|s| uses(std::slice::from_ref(&s.op)))
}
impl Game {
    fn wm023_options(&self, f: &ResolutionFrame) -> Vec<ChoiceOption> {
        self.players[f.actor]
            .hand
            .iter()
            .filter(|c| {
                let d = catalog::card(&c.definition);
                !c.face_down && eligible(d)
            })
            .map(|c| self.option(c, f.actor, None, None))
            .collect()
    }
    pub(crate) fn wm023_start(&mut self, f: ResolutionFrame) -> RuleResult<()> {
        if f.cursor != 1 || !matches!(f.guard, GuardState::Accepted) {
            return Err("WM023手牌选择续体尚未通过守卫".into());
        }
        if !self.valid_bound_target(f.actor, &f.source, &f.targets[0]) {
            return Ok(());
        }
        let options = self.wm023_options(&f);
        if options.is_empty() {
            return Ok(());
        }
        self.choice(
            f.actor,
            "wm023-hand-entry",
            TITLE.into(),
            options,
            1,
            1,
            Some(1),
            ChoiceResolution::Frame {
                frame: Box::new(f),
                choice: FrameChoice::WM023HandEntry,
            },
        );
        Ok(())
    }
    pub(crate) fn wm023_complete(
        &mut self,
        f: &ResolutionFrame,
        chooser: usize,
        selected: &[String],
    ) -> RuleResult<()> {
        if chooser != f.actor
            || selected.len() != 1
            || f.cursor != 1
            || !matches!(f.guard, GuardState::Accepted)
            || !self.valid_bound_target(f.actor, &f.source, &f.targets[0])
            || !self.wm023_options(f).iter().any(|o| o.id == selected[0])
        {
            return Err("WM023选择者、手牌或原目标地区无效".into());
        }
        let r = f.targets[0]
            .id
            .strip_prefix("region:")
            .unwrap()
            .parse::<usize>()
            .unwrap();
        let c = self.remove_hand(f.actor, &selected[0])?;
        let mut c = self.reset_zone_card(c);
        c.controller = f.actor;
        let id = c.id.clone();
        let name = catalog::card(&c.definition).name.clone();
        let def = c.definition.clone();
        self.regions[r].cards.push(c);
        self.enter_triggers(f.actor, &def, &id, false);
        self.note(format!(
            "{} 将手中的{}放置进场至地区{}",
            self.players[f.actor].name,
            name,
            r + 1
        ));
        Ok(())
    }
}
