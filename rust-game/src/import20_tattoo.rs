//! WM064 uses the existing attachment, subtype-sacrifice and direct-reveal
//! mechanisms. Continuous grants query the original live human host.
use crate::{catalog, engine::RuleResult, model::*, rules::*};
pub(crate) const ID: &str = "WM064";
pub(crate) const FAST: &str = "import20-wm064-reveal-criminal";
pub(crate) fn definition() -> Definition {
    let mut host = target(Zone::Board, EntityKind::Character, Relation::ControlledByActor, Range::Anywhere);
    host.subtype = Some("人类".into());
    let mut play = ability("attach", "结附目标本方人类角色", Timing::Standard, vec![], vec![host.clone()], vec![], None); play.play_only = true;
    let mut fast = ability(FAST, "快速行动1，横置并牺牲罪犯：若原本方暗藏者正面是罪犯则现身", Timing::Fast,
        vec![Cost::Assets(1), Cost::ExhaustSource, Cost::SacrificeControlledSubtype(vec!["罪犯".into()])],
        vec![target(Zone::Board, EntityKind::Hidden, Relation::ControlledByActor, Range::Anywhere)], vec![Op::WM064RevealCriminal], None);
    fast.activation_only = true;
    Definition { abilities: vec![play, fast], modifiers: vec![StaticModifier::WM064HostLeaderRenownCriminal],
        attachment: Some(AttachmentSpec { controls_host: false, host_subtype_change: SubtypeChange::None, host,
            host_icons: Icons { investigation: 1, combat: 2, influence: 1 }, host_temporary_icons: None,
            host_barrier: false, host_defense_bonus: 2, host_leaves: HostLeaveDestination::OwnerGraveyard }), ..Definition::default() }
}
pub(crate) fn validate_action(a: &Action) -> RuleResult<()> {
    let expected = match a.kind.as_str() {
        "play" if a.ability_id.as_deref().is_none_or(|k| k == "attach") => Action { card_id: a.card_id.clone(), target_id: a.target_id.clone(), ability_id: a.ability_id.clone(), ..Action::new("play") },
        "activate" if a.ability_id.as_deref() == Some(FAST) => Action { card_id: a.card_id.clone(), target_id: a.target_id.clone(), ability_id: a.ability_id.clone(), cost_selected: a.cost_selected.clone(), ..Action::new("activate") },
        _ => return Err("巨蟒纹身没有该行动程序".into()),
    };
    if *a != expected { return Err("巨蟒纹身不可夹带额外目标、地区、模式或选择".into()); } Ok(())
}
impl Game {
    // Called inside current_subtypes, so do not recursively call host validity
    // or current_subtypes. The caller supplies the current Human condition.
    pub(crate) fn wm064_live_tattoo(&self, c: &Card) -> bool {
        !c.face_down && catalog::has_kind(catalog::card(&c.definition), "character")
            && self.board(&c.id).is_some_and(|(_, live)| live == c)
            && self.attachments.iter().any(|a| self.printed_as(&a.card, ID) && !a.card.face_down
                && a.host_id == c.id && a.card.controller == c.controller && !self.players[c.controller].eliminated)
    }
    pub(crate) fn wm064_status_grant(&self, c: &Card) -> bool {
        self.wm064_live_tattoo(c) && self.current_subtypes(c).iter().any(|s| s == "人类")
    }
    pub(crate) fn wm064_reveal_criminal(&mut self, f: &ResolutionFrame) -> RuleResult<()> {
        let id = &f.targets.first().ok_or("巨蟒纹身缺少原暗藏者目标")?.id;
        if self.board(id).is_some_and(|(_, c)| c.face_down && c.controller == f.actor
            && catalog::card(&c.definition).subtypes.iter().any(|s| s == "罪犯")) {
            self.world_reveal(f.actor, id, false)?;
        } Ok(())
    }
}
