//! Printed Plan rules: personal Society host, conditional secret play, standard
//! unlimited paid advancement, and forced threshold reveal/sacrifice/effect.
use crate::{engine::RuleResult, model::*, rules::*};
use serde::{Deserialize, Serialize};

pub(crate) const CARDS: &[&str] = &["WM045", "WM046", "WM047", "XG21", "BQ065"];
pub(crate) const ADVANCE: &str = "batch4-plan-advance";
pub(crate) const COMPLETE: &str = "batch4-plan-complete";
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SecretPlay { pub turn: u32, pub controller: usize, pub concealment: u32 }
pub(crate) fn is_plan(c: &Card) -> bool { crate::rules::definition(&c.definition).traits.secret_plan }
pub(crate) fn secret(c: &Card) -> bool { c.face_down && is_plan(c) }
pub(crate) fn threshold(id: &str) -> Option<u32> { match id { "WM045" => Some(3), "WM046" => Some(2), "WM047" => Some(5), _ => crate::effect_plan::plans().get(id)?.abilities.iter().find_map(|p| match p.activation { crate::effect_plan::Activation::PlanReached(n) => Some(n), _ => None }) } }
pub(crate) fn label(c: &Card) -> &str { if secret(c) { "秘密计划" } else { c.name() } }
pub(crate) fn add_advancement(d: &mut Definition, response: ResponsePolicy) {
    d.traits.secret_plan = true;
    d.abilities[0].ops = vec![Op::PlanPlayed { secrecy: None }];
    let mut advance = ability(ADVANCE, "推进1", Timing::Standard, vec![Cost::Assets(1)], vec![], vec![Op::PlanAdvance], None);
    advance.activation_only = true;
    advance.response_policy = response;
    d.abilities.push(advance);
}
pub(crate) fn definition(id: &str) -> Option<Definition> {
    if !CARDS.contains(&id) { return None; }
    let mut d = crate::rules::attachment_definition(target(Zone::Society, EntityKind::Any, Relation::ControlledByActor, Range::Anywhere));
    add_advancement(&mut d, ResponsePolicy::Respondable);
    if id == "XG21" {
        let mut search = ability(crate::batch4_phantom::KEY, "牺牲本计划：检索费用小于推进数的声望角色置于地区一并洗牌", Timing::Standard,
            vec![Cost::SacrificeSource], vec![], vec![Op::XG21RenownSearch], None);
        search.activation_only = true;
        d.abilities.push(search);
    } else {
        d.abilities.push(ability(COMPLETE, "达成推进：展示并牺牲计划，发动效果", Timing::Fast, vec![], vec![], vec![Op::PlanComplete], Some(Event::PlanReached)));
        if id=="BQ065" {d.abilities.last_mut().unwrap().targets=vec![target(Zone::Region,EntityKind::Any,Relation::Any,Range::Anywhere)];}
    }
    Some(d)
}
pub(crate) fn validate_action(a: &Action) -> RuleResult<()> {
    let expected = match a.kind.as_str() {
        "play" => {
            if a.option.as_deref().is_some_and(|v| v != "secret-plan") { return Err("计划只有正面或秘密打出方式".into()); }
            if a.ability_id.as_deref().is_some_and(|v| v != "attach") { return Err("计划打出须使用完整结附程序".into()); }
            Action { card_id: a.card_id.clone(), target_id: a.target_id.clone(), option: a.option.clone(), ability_id: a.ability_id.clone(), ..Action::new("play") }
        },
        "activate" if matches!(a.ability_id.as_deref(), Some(ADVANCE | crate::batch4_phantom::KEY)) => Action { card_id: a.card_id.clone(), ability_id: a.ability_id.clone(), ..Action::new("activate") },
        _ => return Err("计划只有结附和可推进标准能力".into()),
    };
    if *a != expected { return Err("计划操作不能带额外目标、支付或私有载荷".into()); } Ok(())
}
impl Game {
    pub(crate) fn plan_play_spec(&self, actor: usize, c: &mut Card, a: &Action, spec: &mut AbilitySpec) -> RuleResult<()> {
        if !is_plan(c) { return Ok(()); }
        if a.option.as_deref() == Some("secret-plan") {
            let concealment = self.players[actor].society_zone.secrecy;
            if concealment == 0 && !crate::effect_plan::plans().get(&c.definition).is_some_and(|p| p.secret_without_secrecy) {
                return Err("秘密计划需要本人秘社上的隐秘标志".into());
            }
            c.face_down = true;
            spec.ops = vec![Op::PlanPlayed { secrecy: Some(SecretPlay { turn: self.turn, controller: actor, concealment }) }];
        }
        Ok(())
    }
    pub(crate) fn plan_forced_declare(&mut self, d: &Declaration) -> RuleResult<bool> {
        if d.ability.event != Some(Event::PlanReached) { return Ok(false); }
        if d.source.card.definition=="BQ065" {return self.bq065_declare(d).map(|_|true);}
        if !d.ability.targets.is_empty() { return Ok(false); }
        if !self.players[d.actor].eliminated {
            let f = self.make_frame(d.actor, d.source.clone(), &d.ability, vec![], vec![], None);
            self.dispatch_frame(f, format!("{}：达成推进", label(&d.source.card)), None, ResponsePolicy::Respondable);
        } Ok(true)
    }
    pub(crate) fn plan_advance(&mut self, f: &ResolutionFrame) {
        if self.attachments.iter().any(|a| a.card.id == f.source.card.id && a.card.controller == f.actor && Some(&a.host_id) == f.source.attachment_host_instance.as_ref()) { self.advance_plan_instance(f.actor, &f.source.card.id); }
    }
    pub(crate) fn advance_plan_instance(&mut self, actor: usize, id: &str) {
        let Some(index) = self.attachments.iter().position(|a| a.card.id == id && a.card.controller == actor && a.host_id == format!("society:p{actor}") && is_plan(&a.card)) else { return; };
        let before = self.attachments[index].card.advancement_markers;
        self.attachments[index].card.advancement_markers = before.saturating_add(1);
        self.observe_plan_advancement(id, before);
    }
    /// Project ruling 2026-10-22: one atomic 1 -> 3 move crosses Tianyan's
    /// threshold once. Retain its actual counter value in the event snapshot.
    pub(crate) fn observe_plan_advancement(&mut self, id: &str, before: u32) {
        let Some(index) = self.attachments.iter().position(|a| a.card.id == id && is_plan(&a.card)
            && a.host_id == format!("society:p{}", a.card.controller)) else { return; };
        let Some(limit) = self.plan_threshold(&self.attachments[index].card) else { return; };
        let queued = self.stack.iter().any(|i| i.frame.as_ref().is_some_and(|f| f.source.card.id == id && f.ability_key == COMPLETE))
            || self.effects.iter().any(|e| matches!(e, Effect::Declare { declaration: d } if d.source.card.id == id && d.ability.key == COMPLETE));
        if before < limit && self.attachments[index].card.advancement_markers >= limit && !queued {
            self.bq065_cancelled.retain(|f|f.source.card.id!=id);
            self.attachments[index].card.face_down = false;
            let source = self.source_snapshot(&self.attachments[index].card, None);
            self.note(format!("{} 达成推进{}，展示计划", label(&source.card), limit));
            self.emit_event(source.card.controller, source, Event::PlanReached);
        }
    }
    pub(crate) fn plan_complete(&mut self, f: &ResolutionFrame) -> RuleResult<()> {
        if f.source.card.definition=="BQ065" {return self.bq065_complete(f);}
        self.remove_dead(&f.source.card.id, RemovalCause::Sacrifice);
        match f.source.card.definition.as_str() {
            "WM045" => self.world_hide(None, true),
            "WM046" => {
                let n = self.in_play_cards().into_iter().filter(|(_, c)| !is_plan(c) && self.effective_marker_count(c, crate::batch4_markers::MarkerKind::Lock) > 0 && (c.face_down || c.is_character())).count();
                self.draw(f.actor, n)?;
            },
            _ => {
                let deaths = self.in_play_cards().into_iter().filter(|(_, c)| !c.face_down && c.is_character() && self.current_magic_count(c) > 0)
                    .map(|(r, c)| (c.id.clone(), RemovalCause::Destroy, self.source_snapshot(c, r))).collect();
                self.destroy_wave_as(f.actor, deaths);
            },
        } Ok(())
    }
}
