//! JZ39: a human host gains combat, kill and Demon; payment is frozen before
//! sacrificing its own host can remove the tattoo. The enemy chooses a victim.
use crate::{catalog, engine::RuleResult, model::*, rules::*};
use serde::{Deserialize, Serialize};

pub(crate) const KEY: &str = "batch4-jz39-demon-sacrifice";
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DemonPayment {
    pub card: Card,
    pub subtypes: Vec<String>,
    pub tattoos: Vec<Attachment>,
}
pub(crate) fn definition() -> Definition {
    let mut host = target(Zone::Board, EntityKind::Character, Relation::Any, Range::Anywhere);
    host.subtype = Some("人类".into());
    let mut d = crate::rules::attachment_definition(host);
    d.attachment.as_mut().unwrap().host_icons = Icons { combat: 1, ..Icons::default() };
    d.modifiers.push(StaticModifier::JZ39HostKillAndDemon);
    let mut a = ability(KEY, "行动1、横置、牺牲本方恶魔：目标敌方玩家牺牲一个角色", Timing::Standard,
        vec![Cost::Assets(1), Cost::ExhaustSource, Cost::JZ39SacrificeDemon],
        vec![target(Zone::Player, EntityKind::Any, Relation::EnemyTeam, Range::Anywhere)],
        vec![Op::JZ39EnemySacrifice], None);
    a.activation_only = true; d.abilities.push(a); d
}
pub(crate) fn validate_action(a: &Action) -> RuleResult<()> {
    let expected = match a.kind.as_str() {
        "play" => Action { card_id: a.card_id.clone(), ability_id: a.ability_id.clone(), target_id: a.target_id.clone(), ..Action::new("play") },
        "activate" => Action { card_id: a.card_id.clone(), ability_id: a.ability_id.clone(), target_id: a.target_id.clone(), cost_selected: a.cost_selected.clone(), ..Action::new("activate") },
        _ => return Err("恶魔刺青只可打出结附或发动固定行动".into()),
    };
    let key = if a.kind == "play" { "attach" } else { KEY };
    if *a != expected || a.ability_id.as_deref().is_some_and(|id| id != key) {
        return Err("恶魔刺青行动不能夹带其他载荷或程序".into());
    }
    Ok(())
}
impl Game {
    pub(crate) fn jz39_host_kill(&self, c: &Card) -> u32 {
        self.attachments.iter().filter(|a| a.card.definition == "JZ39" && !a.card.face_down
            && a.host_id == c.id && self.attachment_host_valid(a)).count() as u32
    }
    pub(crate) fn jz39_demons(&self, actor: usize) -> Vec<String> {
        self.regions.iter().flat_map(|r| &r.cards).filter(|c| !c.face_down && c.controller == actor
            && catalog::card(&c.definition).kind == "character" && self.current_subtypes(c).iter().any(|s| s == "恶魔"))
            .map(|c| c.id.clone()).collect()
    }
    pub(crate) fn pay_jz39_demon(&mut self, actor: usize, a: &Action) -> RuleResult<PaidCost> {
        let ids = a.cost_selected.as_ref().filter(|ids| ids.len() == 1).ok_or("请选择一个本方恶魔角色支付")?;
        if !self.jz39_demons(actor).contains(&ids[0]) { return Err("恶魔牺牲费用必须来自本方当前明置恶魔".into()); }
        let c = self.board(&ids[0]).unwrap().1;
        let payment = DemonPayment { card: c.clone(), subtypes: self.current_subtypes(c),
            tattoos: self.attachments.iter().filter(|t| t.card.definition == "JZ39" && !t.card.face_down
                && t.host_id == c.id && self.attachment_host_valid(t)).cloned().collect() };
        self.remove_dead(&ids[0], RemovalCause::Sacrifice);
        Ok(PaidCost::JZ39Demon(Box::new(payment)))
    }
    fn jz39_enemy(&self, f: &ResolutionFrame) -> RuleResult<usize> {
        if f.ability_key != KEY { return Err("恶魔刺青牺牲续体来源不符".into()); }
        f.targets[0].id.strip_prefix('p').and_then(|p| p.parse().ok()).ok_or("敌方玩家无效".into())
    }
    fn jz39_victims(&self, seat: usize) -> Vec<ChoiceOption> {
        self.in_play_cards().into_iter().filter(|(_,c)| !c.face_down && c.controller == seat && catalog::card(&c.definition).kind == "character")
            .map(|(r,c)| self.option(c,seat,r,None)).collect()
    }
    pub(crate) fn jz39_enemy_sacrifice(&mut self, f: ResolutionFrame) -> RuleResult<()> {
        let seat = self.jz39_enemy(&f)?; let options = self.jz39_victims(seat);
        if !options.is_empty() { self.choice(seat, "sacrifice", "恶魔刺青：牺牲一个角色".into(), options, 1, 1, None,
            ChoiceResolution::Frame { frame: Box::new(f), choice: FrameChoice::JZ39EnemySacrifice }); }
        Ok(())
    }
    pub(crate) fn jz39_finish_sacrifice(&mut self, f: &ResolutionFrame, chooser: usize, a: &Action, selected: &[String]) -> RuleResult<()> {
        let seat = self.jz39_enemy(f)?;
        let expected = Action { choice_id: a.choice_id.clone(), selected: a.selected.clone(), ..Action::new("choose") };
        if *a != expected || chooser != seat || f.cursor != 1 || !matches!(f.guard, GuardState::Accepted)
            || selected.len() != 1 || !self.jz39_victims(seat).iter().any(|o| o.id == selected[0]) {
            return Err("目标敌方玩家须自行牺牲一个当前角色".into());
        }
        self.remove_dead(&selected[0], RemovalCause::Sacrifice); Ok(())
    }
}
