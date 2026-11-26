//! Complete JC041: its paid hidden action stays in play until resolution;
//! its compulsory Reveal then uses the existing resumable private discards.
use crate::{catalog, engine::RuleResult, model::*, rules::{self, *}};

pub(crate) const HIDDEN: &str = "jc041-water-hidden-reveal";
pub(crate) const REVEAL: &str = "jc041-reveal-each-discard";
pub(crate) const DISCARD_TITLE: &str = "禁婆：弃 1 张手牌";
fn uses(ops: &[Op]) -> bool {
    ops.iter().any(|op| match op {
        Op::JC041RevealOriginalHidden => true,
        Op::ForEachLivingPlayer(body) | Op::ForEachLivingPlayerFromActor(body) => uses(body),
        Op::IfTargetExhausted { exhausted, ready, .. } =>
            uses(std::slice::from_ref(exhausted)) || uses(std::slice::from_ref(ready)),
        _ => false,
    })
}
fn related(f: &ResolutionFrame) -> bool {
    f.source.card.definition == "JC041" || matches!(f.ability_key.as_str(), HIDDEN | REVEAL)
        || f.steps.iter().any(|s| uses(std::slice::from_ref(&s.op)))
}
pub(crate) fn definition() -> Definition {
    let mut action = rules::ability(HIDDEN, "快速暗藏者行动2：水域现身", Timing::Fast,
        vec![Cost::Assets(2)], vec![], vec![Op::JC041RevealOriginalHidden], None);
    action.activation_only = true;
    rules::with_abilities(vec![action, rules::ability(REVEAL, "现身强制触发：每位玩家各弃一张手牌",
        Timing::Fast, vec![], vec![], vec![Op::ForEachLivingPlayer(vec![Op::Discard {
            player: PlayerRef::Context, count: Some(1), redraw: false, optional: false,
        }])], Some(Event::Reveal))])
}
pub(crate) fn validate_character_action(id: &str, a: &Action) -> RuleResult<()> {
    if id == "JC041" && *a != (Action {
        card_id: a.card_id.clone(), region: if a.kind == "reveal" { None } else { a.region },
        ..Action::new(&a.kind)
    }) { return Err("JC041派遣或普通现身不附带能力、目标或额外选择".into()); }
    Ok(())
}
pub(crate) fn hidden_action(c: &Card, a: &Action) -> bool {
    c.definition == "JC041" && c.face_down && a.kind == "activate" && a.ability_id.as_deref() == Some(HIDDEN)
}
impl Game {
    pub(crate) fn jc041_check_activation(&self, actor: usize, region: Option<usize>, c: &Card, a: &Action) -> RuleResult<()> {
        if c.definition != "JC041" { return Ok(()); }
        if !hidden_action(c, a) || c.controller != actor || a.card_id.as_deref() != Some(c.id.as_str())
            || *a != (Action { card_id: Some(c.id.clone()), ability_id: Some(HIDDEN.into()), ..Action::new("activate") })
            || !region.is_some_and(|r| self.region_live(r) && catalog::card(&self.regions[r].card.definition).subtypes.iter().any(|s| s == "水域")) {
            return Err("JC041快速暗藏者行动只能由操控者在水域地区发动".into());
        }
        Ok(())
    }
    pub(crate) fn jc041_declare(&mut self, d: Declaration) -> RuleResult<bool> {
        if d.ability.key != REVEAL { return Ok(false); }
        if self.players[d.actor].eliminated { return Ok(true); }
        let label = format!("{}：{}", catalog::card("JC041").name, d.ability.label);
        let f = self.make_frame(d.actor, d.source, &d.ability, vec![], vec![], None);
        self.dispatch_frame(f, label, None, ResponsePolicy::Respondable);
        Ok(true)
    }
    pub(crate) fn jc041_reject_optional(&self, d: &Declaration) -> RuleResult<()> {
        if d.ability.key == REVEAL { return Err("JC041现身强制触发不能可选或放弃".into()); }
        Ok(())
    }
    pub(crate) fn jc041_reveal_hidden(&mut self, f: &ResolutionFrame) -> RuleResult<()> {
        if f.ability_key != HIDDEN || f.cursor != 1 || !matches!(f.guard, GuardState::Accepted) {
            return Err("JC041暗藏者现身必须经过已支付的响应堆栈".into());
        }
        let id = &f.source.card.id;
        if !self.board(id).is_some_and(|(r,c)| self.region_live(r) && c.face_down && c.definition == "JC041") { return Ok(()); }
        // Water is an activation condition, not a resolution target predicate.
        // Reset the original UID even if it moved; a replacement is never used.
        let controller = self.controller_after_reset(id).ok_or("JC041原暗藏者已失效")?;
        let (r, c) = self.leave_board(id).ok_or("JC041原暗藏者已失效")?;
        let mut c = self.fresh(c); c.face_down = false; c.controller = controller;
        c.damage = 0; c.wounds = 0; c.shield = 0;
        let next = c.id.clone(); self.regions[r].cards.push(c);
        self.note("禁婆通过水域暗藏者行动现身".into());
        self.enter_triggers(controller, "JC041", &next, true);
        Ok(())
    }
    fn jc041_continuation(&self, f: &ResolutionFrame, choice: &FrameChoice, seat: usize) -> RuleResult<()> {
        if f.ability_key != REVEAL || f.cursor == 0 || f.cursor > f.steps.len() || !matches!(f.guard, GuardState::Accepted)
            || !matches!(choice, FrameChoice::Discard { seat: s, redraw: false } if *s == seat && *s == f.steps[f.cursor-1].context) {
            return Err("JC041弃牌续体的选择者、游标或程序不符".into());
        }
        Ok(())
    }
    pub(crate) fn validate_jc041_choice(&self, f: &ResolutionFrame, choice: &FrameChoice, seat: usize, a: &Action, selected: &[String]) -> RuleResult<()> {
        if !related(f) { return Ok(()); }
        self.jc041_continuation(f, choice, seat)?;
        if *a != (Action { choice_id: a.choice_id.clone(), selected: Some(selected.to_vec()), ..Action::new("choose") })
            || selected.len() != 1 || !self.players[seat].hand.iter().any(|c| c.id == selected[0]) {
            return Err("JC041必须选择自己的一张当前手牌弃掉".into());
        }
        Ok(())
    }
}
