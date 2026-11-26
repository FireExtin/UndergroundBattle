//! JZ56 remembers one public subtype per in-play instance. Its continuous
//! bonuses use the current controller, current subtype and current grave size.
use crate::{catalog, engine::RuleResult, model::*, rules::*};
use serde::{Deserialize, Serialize};

pub(crate) const KEY: &str = "batch4-jz56-choose-undead";
const TITLE: &str = "亡者之夜：选择食尸鬼、行尸或骷髅类别";
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum UndeadKind { Ghoul, Zombie, Skeleton }
impl UndeadKind {
    pub(crate) fn label(self) -> &'static str {
        match self { Self::Ghoul => "食尸鬼", Self::Zombie => "行尸", Self::Skeleton => "骷髅" }
    }
    fn id(self) -> &'static str {
        match self { Self::Ghoul => "ghoul", Self::Zombie => "zombie", Self::Skeleton => "skeleton" }
    }
}
const TYPES: [UndeadKind; 3] = [UndeadKind::Ghoul, UndeadKind::Zombie, UndeadKind::Skeleton];
fn options() -> Vec<ChoiceOption> {
    TYPES.into_iter().map(|kind| ChoiceOption { id: kind.id().into(), label: kind.label().into(), card: None }).collect()
}
pub(crate) fn definition() -> Definition {
    let mut d = attachment_definition(target(Zone::Society, EntityKind::Any, Relation::ControlledByActor, Range::Anywhere));
    d.abilities.push(ability(KEY, "进场：选择食尸鬼、行尸或骷髅类别", Timing::Fast,
        vec![], vec![], vec![Op::JZ56ChooseUndead], Some(Event::Enter)));
    d.modifiers.push(StaticModifier::JZ56ChosenUndeadAura);
    d
}
pub(crate) fn validate_action(a: &Action) -> RuleResult<()> {
    if a.kind != "play" || a.ability_id.as_deref().is_some_and(|key| key != "attach")
        || *a != (Action { card_id: a.card_id.clone(), ability_id: a.ability_id.clone(), target_id: a.target_id.clone(), ..Action::new("play") }) {
        return Err("亡者之夜只可结附于本方秘社".into());
    }
    Ok(())
}
impl Game {
    /// (temporary influence and defense, permanent combat and wound).
    pub(crate) fn jz56_aura(&self, c: &Card) -> (u32, u32) {
        if c.face_down || c.controller >= self.players.len()
            || !catalog::has_kind(catalog::card(&c.definition), "character")
            || !self.attachments.iter().any(|a| a.card.definition == "JZ56" && a.card.controller == c.controller && !a.card.face_down && a.card.chosen_subtype.is_some())
            || !self.in_play(&c.id).is_some_and(|(_, now)| now == c) { return (0, 0); }
        let subtypes = self.current_subtypes(c);
        let n = self.attachments.iter().filter(|a| a.card.definition == "JZ56" && !a.card.face_down
            && a.card.controller == c.controller && self.attachment_host_valid(a)
            && a.card.chosen_subtype.is_some_and(|kind| subtypes.iter().any(|s| s == kind.label()))).count() as u32;
        let empowered=self.attachments.iter().filter(|a| a.card.definition=="JZ56" && !a.card.face_down && a.card.controller==c.controller && self.attachment_host_valid(a) && a.card.chosen_subtype.is_some_and(|kind|subtypes.iter().any(|s|s==kind.label())) && self.bq095_reference_cards(&a.card).len()>=7).count() as u32;
        (n, empowered)
    }
    pub(crate) fn jz56_choose_start(&mut self, f: ResolutionFrame) -> RuleResult<()> {
        if !self.attachments.iter().any(|a| a.card.id == f.source.card.id && a.card.chosen_subtype.is_none() && self.attachment_host_valid(a)) { return Ok(()); }
        self.choice(f.actor, KEY, TITLE.into(), options(), 1, 1, None,
            ChoiceResolution::Frame { frame: Box::new(f), choice: FrameChoice::JZ56Undead });
        Ok(())
    }
    pub(crate) fn jz56_choose_finish(&mut self, f: &ResolutionFrame, chooser: usize, a: &Action, selected: &[String]) -> RuleResult<()> {
        if chooser != f.actor || f.ability_key != KEY || f.cursor != 1 || selected.len() != 1
            || *a != (Action { choice_id: a.choice_id.clone(), selected: a.selected.clone(), ..Action::new("choose") }) {
            return Err("亡者之夜只能选择一个原不死类别".into());
        }
        let kind = TYPES.into_iter().find(|kind| kind.id() == selected[0]).ok_or("不是亡者之夜的三种类别")?;
        if let Some(c) = self.attachments.iter_mut().find(|a| a.card.id == f.source.card.id).map(|a| &mut a.card) {
            if c.chosen_subtype.is_some() { return Err("亡者之夜类别只能选择一次".into()); }
            c.chosen_subtype = Some(kind);
            self.note(format!("亡者之夜：选择{}类别", kind.label()));
        }
        self.settle_deaths();
        Ok(())
    }
}
