//! JC066: seal one local character/hidden entity and copy sealed printed icons.
use crate::{catalog, engine::RuleResult, model::*, rules::*};

pub(crate) const KEY: &str = "jc066-entry-local-seal";
use crate::rules::same;
fn uses(ops: &[Op]) -> bool {
    ops.iter().any(|op| match op {
        Op::JC066SealLocalTargetOnSource => true,
        Op::ForEachLivingPlayer(body) | Op::ForEachLivingPlayerFromActor(body) => uses(body),
        Op::IfTargetExhausted { exhausted, ready, .. } => uses(std::slice::from_ref(exhausted)) || uses(std::slice::from_ref(ready)),
        _ => false,
    })
}
fn own(a: &AbilitySpec) -> bool {
    a.key == KEY || uses(&a.ops) || a.modes.iter().any(|m| uses(&m.ops))
}
pub(crate) fn definition() -> Definition {
    Definition {
        abilities: vec![ability(KEY, "进场触发：封印本地区的目标角色或暗藏者", Timing::Fast,
            vec![], vec![target(Zone::Board, EntityKind::CharacterOrHidden, Relation::Any, Range::SourceRegion)],
            vec![Op::JC066SealLocalTargetOnSource], Some(Event::Enter))],
        modifiers: vec![StaticModifier::JC066SealedPrintedIcons],
        ..Default::default()
    }
}
pub(crate) fn validate_ability(id: &str, a: &AbilitySpec) -> RuleResult<()> {
    if own(a) && (id != "JC066" || !same(a, &definition().abilities[0])) {
        return Err("JC066只准入完整的可选本地区封印程序".into());
    }
    Ok(())
}
pub(crate) fn validate_character_action(id: &str, a: &Action) -> RuleResult<()> {
    if id == "JC066" && (a.target_id.is_some() || a.ability_id.is_some() || a.option.is_some()
        || a.choice_id.is_some() || a.selected.is_some() || a.top.is_some() || a.bottom.is_some()
        || a.allocations.is_some() || a.cost_selected.is_some() || a.deck_draft.is_some()
        || a.kind == "reveal" && a.region.is_some()) {
        return Err("JC066派遣或付费现身不接受额外目标、模式或费用载荷".into());
    }
    Ok(())
}

impl Game {
    pub(crate) fn jc066_sealed_printed_icons(&self, c: &Card, region: usize) -> (Icons, Icons) {
        if c.definition != "JC066" || c.face_down
            || self.board(&c.id).is_none_or(|(r, live)| r != region || live.definition != "JC066" || live.face_down)
            || !crate::rules::definition("JC066").modifiers.iter().any(|m| matches!(m, StaticModifier::JC066SealedPrintedIcons)) {
            return (Icons::default(), Icons::default());
        }
        self.sealed_cards.iter().filter(|s| s.host_id == c.id)
            .filter_map(|s| catalog::catalog().cards.iter().find(|d| d.id == s.card.definition && d.kind == "character"))
            .fold((Icons::default(), Icons::default()), |(p,t), d| (p.add(d.permanent_icons), t.add(d.temporary_icons)))
    }
    pub(crate) fn jc066_seal_local_target(&mut self, f: &ResolutionFrame) -> RuleResult<()> {
        if f.ability_key != KEY || f.cursor != 1 || !matches!(f.guard, GuardState::Accepted) {
            return Err("JC066封印必须经过已接受的响应堆栈".into());
        }
        if !self.seal_host_valid(&f.source.card.id) { return Ok(()); }
        let t = &f.targets[0];
        if !self.valid_bound_target(f.actor, &f.source, t) { return Ok(()); }
        let Some((_, original)) = self.board(&t.id) else { return Ok(()); };
        let sealing_actor = original.controller;
        let Some((_, c)) = self.leave_board(&t.id) else { return Ok(()); };
        if !self.seal_host_valid(&f.source.card.id) {
            // P15: the sealed card is outside play, so its departing self-host
            // releases it immediately. No invalid self-host checkpoint is saved.
            let mut source = self.source_snapshot(&c, None); source.card.controller = sealing_actor;
            let card = self.reset_zone_card(c);
            self.sealed_cards.push(SealedCard { card, host_id: f.source.card.id.clone() });
            self.emit_event(sealing_actor, source, Event::Sealed);
            self.return_sealed_cards(&f.source.card.id);
        } else {
            self.seal_card_on_valid_host(c, sealing_actor, &f.source.card.id);
        }
        Ok(())
    }
}
