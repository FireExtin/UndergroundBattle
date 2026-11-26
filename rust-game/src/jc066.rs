//! JC066: seal one local character/hidden entity and copy sealed printed icons.
use crate::{catalog, engine::RuleResult, model::*, rules::*};
use std::collections::BTreeSet;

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
fn related(f: &ResolutionFrame) -> bool {
    f.source.card.definition == "JC066" || f.ability_key == KEY || f.steps.iter().any(|s| uses(std::slice::from_ref(&s.op)))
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
    fn jc066_source(&self, actor: usize, s: &SourceSnapshot) -> RuleResult<()> {
        if actor >= self.players.len() || s.card.controller != actor || s.card.owner >= self.players.len()
            || s.card.definition != "JC066" || s.card.id.is_empty()
            || s.region.is_none_or(|r| r >= self.regions.len())
            || s.source_region_instance.as_ref().is_none_or(|id| id.is_empty() || id == &s.card.id)
            || s.attachment_host_instance.is_some() || s.observed_death.is_some() || s.observed_mobility_grant.is_some() {
            return Err("JC066冻结角色来源、行动者或原地区无效".into());
        }
        let cards = self.players.iter().flat_map(|p| p.hand.iter().chain(&p.deck).chain(&p.assets)
            .chain(&p.graveyard).chain(self.bq095_headquarters.iter().filter(|z|z.seat==p.seat).flat_map(|z|&z.cards)).chain(&p.score_cards).chain(p.society_zone.card.iter()));
        if self.regions.iter().flat_map(|r| std::iter::once(&r.card).chain(&r.cards))
            .chain(cards).chain(&self.world).chain(self.attachments.iter().map(|a| &a.card))
            .chain(self.sealed_cards.iter().map(|s| &s.card))
            .any(|c| c.id == s.card.id && (c.definition != s.card.definition || c.owner != s.card.owner)) {
            return Err("JC066冻结来源与现有UID的印刷身份或拥有者矛盾".into());
        }
        Ok(())
    }
    fn jc066_trigger(&self, key: &str, s: &SourceSnapshot) -> RuleResult<AbilitySpec> {
        match key {
            KEY => Ok(definition().abilities[0].clone()),
            "renown" | "jc089-combat-glory" => {
                let id = s.source_region_instance.as_deref().ok_or("JC066奖励缺少原地区")?;
                Ok(if key == "renown" { crate::renown::renown_ability(id) } else { crate::rules::jc089_combat_glory_ability(id) })
            },
            _ => Err("JC066未知触发程序".into()),
        }
    }
    fn jc066_target(&self, f: &ResolutionFrame) -> RuleResult<()> {
        let [t] = f.targets.as_slice() else { return Err("JC066须恰好冻结一个目标".into()); };
        let seat = |id: &Option<String>| id.as_ref().and_then(|id| id.strip_prefix('p')
            .and_then(|n| n.parse::<usize>().ok()).filter(|n| *n < self.players.len() && *id == player_id(*n)));
        let owner = seat(&t.public.owner).ok_or("JC066目标拥有者无效")?;
        let controller = seat(&t.public.controller).ok_or("JC066目标操控者无效")?;
        let label = match t.public.kind.as_str() {
            "hidden" => t.public.label == format!("暗藏者·{}", self.players[controller].name),
            "character" => catalog::catalog().cards.iter().any(|d| d.kind == "character" && d.name == t.public.label),
            _ => false,
        };
        if t.id.is_empty() || t.id == f.frame_id || t.region_instance.is_some()
            || !same(&t.spec, &definition().abilities[0].targets[0]) || t.public.instance_id != t.id
            || t.public.region != f.source.region || !label || !t.public.valid
            || t.public.status != "valid" || t.public.invalid_reason.is_some()
            || self.board(&t.id).is_some_and(|(_,c)| c.owner != owner
                || c.face_down != (t.public.kind == "hidden")
                || t.public.kind == "character" && catalog::card(&c.definition).name != t.public.label) {
            return Err("JC066冻结目标的种类、原地区或公开快照无效".into());
        }
        Ok(())
    }
    pub(crate) fn validate_jc066_frame(&self, f: &ResolutionFrame) -> RuleResult<()> {
        if self.validated_cross_card_frame(f)? { return Ok(()); }
        if !related(f) { return Ok(()); }
        self.jc066_source(f.actor, &f.source)?;
        if f.frame_id.is_empty() { return Err("JC066缺少帧身份".into()); }
        if matches!(f.ability_key.as_str(), "deploy" | "reveal") {
            if !f.steps.is_empty() || !f.targets.is_empty() || f.cursor != 0 || !matches!(f.guard, GuardState::Unchecked)
                || f.chosen_region != f.source.region
                || (if f.ability_key == "deploy" { f.source.card.face_down || !f.source.valid_character_play() }
                    else { !f.source.card.face_down || f.source.play_source.is_some() })
                || !matches!(f.already_paid.as_slice(), [PaidCost::Assets(ids)] if ids.iter().all(|id| !id.is_empty()) && ids.iter().collect::<BTreeSet<_>>().len() == ids.len()) {
                return Err("JC066派遣或付费现身空程序无效".into());
            }
            return Ok(());
        }
        let a = self.jc066_trigger(&f.ability_key, &f.source)?;
        let steps: Vec<_> = a.ops.iter().map(|op| Step { context: f.actor, op: op.clone() }).collect();
        if f.source.card.face_down || f.source.play_source.is_some() || f.chosen_region.is_some()
            || !same(&f.steps, &steps) || f.cursor > steps.len() || !f.already_paid.is_empty() {
            return Err("JC066冻结程序、步骤、游标或费用被改写".into());
        }
        if f.ability_key == KEY { self.jc066_target(f)?; }
        else if !f.targets.is_empty() { return Err("JC066获授奖励不能夹带目标".into()); }
        Ok(())
    }
    pub(crate) fn jc066_seal_local_target(&mut self, f: &ResolutionFrame) -> RuleResult<()> {
        self.validate_jc066_frame(f)?;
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
