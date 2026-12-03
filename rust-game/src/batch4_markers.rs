//! XQ21 copies one existing marker category, never damage or a printed trait.
//! Marker inheritance follows manual P11; physical carriers stay distinct.
use crate::{catalog, engine::RuleResult, model::*, rules::*};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

const KEY: &str = "batch4-xq21-copy-marker";
const KIND: &str = "xq21-marker";
const TITLE: &str = "选择要增加一枚的已有指示物标志类别";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum MarkerKind { PhilosopherStone, PermanentInfluence, Advancement, PermanentInvestigation, PermanentCombat, PermanentDefense, Time, Wound, Shield, Lock, Charge, Meditation }
impl MarkerKind {
    pub(crate) const ALL: [Self; 12] = [Self::Advancement, Self::PermanentInvestigation, Self::PermanentCombat, Self::PermanentDefense, Self::Time, Self::Wound, Self::Shield, Self::Lock, Self::PermanentInfluence, Self::PhilosopherStone, Self::Charge, Self::Meditation];
    pub(crate) fn count(self, c: &Card) -> u32 { match self {
        Self::PermanentInfluence => c.permanent_influence_markers, Self::PhilosopherStone => c.philosopher_stones, Self::Advancement => c.advancement_markers, Self::PermanentInvestigation => c.permanent_investigation_markers, Self::PermanentCombat => c.permanent_combat_markers,
        Self::PermanentDefense => c.permanent_defense_markers, Self::Time => c.time_markers,
        Self::Wound => c.wounds, Self::Shield => c.shield, Self::Lock => c.lock_markers, Self::Charge => c.charge_markers, Self::Meditation => c.meditation_markers,
    } }
    pub(crate) fn field(self, c: &mut Card) -> &mut u32 { match self {
        Self::PermanentInfluence => &mut c.permanent_influence_markers, Self::PhilosopherStone => &mut c.philosopher_stones, Self::Advancement => &mut c.advancement_markers, Self::PermanentInvestigation => &mut c.permanent_investigation_markers, Self::PermanentCombat => &mut c.permanent_combat_markers,
        Self::PermanentDefense => &mut c.permanent_defense_markers, Self::Time => &mut c.time_markers,
        Self::Wound => &mut c.wounds, Self::Shield => &mut c.shield, Self::Lock => &mut c.lock_markers, Self::Charge => &mut c.charge_markers, Self::Meditation => &mut c.meditation_markers,
    } }
    fn id(self) -> &'static str { match self {
        Self::PermanentInfluence => "permanent-influence-markers", Self::PhilosopherStone => "philosopher-stones", Self::Advancement => "advancement", Self::PermanentInvestigation => "permanent-investigation", Self::PermanentCombat => "permanent-combat", Self::PermanentDefense => "permanent-defense",
        Self::Time => "time", Self::Wound => "wound", Self::Shield => "shield", Self::Lock => "lock", Self::Charge => "charge", Self::Meditation => "meditation",
    } }
    fn label(self) -> &'static str { match self {
        Self::PermanentInfluence => "永久势力1标志", Self::PhilosopherStone => "哲人石标志", Self::Advancement => "推进标志", Self::PermanentInvestigation => "永久调查1标志", Self::PermanentCombat => "永久战斗1标志", Self::PermanentDefense => "防御+1标志",
        Self::Time => "时间标志", Self::Wound => "伤口标志", Self::Shield => "护盾标志", Self::Lock => "锁定标志", Self::Charge => "充能标志", Self::Meditation => "冥想标志",
    } }
}
fn options(kinds: &[MarkerKind]) -> Vec<ChoiceOption> {
    kinds.iter().map(|k| ChoiceOption { id: k.id().into(), label: k.label().into(), card: None }).collect()
}
pub(crate) fn definition() -> Definition {
    let mut t = target(Zone::Board, EntityKind::Any, Relation::Any, Range::Anywhere);
    t.predicate = Some(TargetPredicate::XQ21MarkedCarrier);
    let mut a = ability(KEY, "快速行动：牺牲一个角色，增加目标已有的一类标志", Timing::Fast,
        vec![Cost::SacrificeSelectedControlledCharacter], vec![t], vec![Op::XQ21CopyMarker], None);
    a.play_only = true;
    with_abilities(vec![a])
}
pub(crate) fn validate_action(a: &Action) -> RuleResult<()> {
    if a.kind != "play" || a.ability_id.as_deref().is_some_and(|id| id != KEY)
        || *a != (Action { card_id: a.card_id.clone(), ability_id: a.ability_id.clone(), target_id: a.target_id.clone(), cost_selected: a.cost_selected.clone(), ..Action::new("play") }) {
        return Err("臣服于命运只接受原目标及一次额外牺牲费用".into());
    }
    Ok(())
}
impl Game {
    // Deduplicate physical carriers even when the chosen target is a dual-type
    // attached character. This reads markers; it never relocates attachments.
    fn xq21_marker_kinds(&self, id: &str) -> Vec<MarkerKind> {
        let Some((_, first)) = self.in_play(id) else { return vec![]; };
        let mut cards = vec![first];
        let mut seen = BTreeSet::from([first.id.as_str()]);
        let mut cursor = 0;
        while cursor < cards.len() {
            let parent = cards[cursor].id.clone(); cursor += 1;
            for a in &self.attachments {
                if a.host_id == parent && self.attachment_host_valid(a) && seen.insert(a.card.id.as_str()) { cards.push(&a.card); }
            }
        }
        MarkerKind::ALL.into_iter().filter(|kind| cards.iter().any(|c| kind.count(c) > 0)).collect()
    }
    pub(crate) fn xq21_target(&self, source: &SourceSnapshot, c: &Card) -> bool {
        source.card.definition == "XQ21"
            && ((!crate::batch4_plans::is_plan(c) && (c.face_down || catalog::card(&c.definition).kind == "character"))
                || self.attachments.iter().any(|a| a.card.id == c.id && self.attachment_host_valid(a)
                    && (!c.face_down || crate::batch4_plans::secret(c))))
            && !self.xq21_marker_kinds(&c.id).is_empty()
    }
    pub(crate) fn xq21_marker_start(&mut self, f: ResolutionFrame) -> RuleResult<()> {
        let kinds = self.xq21_marker_kinds(&f.targets[0].id);
        if kinds.is_empty() { return Err("已接纳的标志复制目标没有可选类别".into()); }
        self.choice(f.actor, KIND, TITLE.into(), options(&kinds), 1, 1, None,
            ChoiceResolution::Frame { frame: Box::new(f), choice: FrameChoice::XQ21Marker { kinds } });
        self.pending.as_mut().unwrap().choice.allow_decline = Some(false);
        Ok(())
    }
    pub(crate) fn xq21_marker_finish(&mut self, f: &ResolutionFrame, kinds: &[MarkerKind], selected: &[String]) -> RuleResult<()> {
        if selected.len() != 1 {
            return Err("标志复制只能继续原待选程序一次".into());
        }
        let kind = kinds.iter().copied().find(|k| k.id() == selected[0]).ok_or("请选择原目标当前已有的标志类别")?;
        let id = &f.targets[0].id;
        if kind == MarkerKind::Advancement && self.in_play(id).is_some_and(|(_, c)| crate::batch4_plans::is_plan(c)) {
            let controller = self.in_play(id).ok_or("原计划已离场")?.1.controller;
            // Reuse normal threshold disclosure and the owner's forced trigger.
            self.advance_plan_instance(controller, id);
        } else {
            let c = self.in_play(id).ok_or("原标志目标已离场")?.1;
            kind.count(c).checked_add(1).ok_or("指示物数量超过当前表示范围")?;
            self.place_board_markers(id, kind, 1);
        }
        Ok(())
    }
}
