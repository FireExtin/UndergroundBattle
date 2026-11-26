//! Complete JC057: a private Reveal inspection and a live, non-targeted read permission.
use crate::{catalog, engine::RuleResult, model::*, rules::*};
use std::collections::BTreeSet;

pub(crate) const KEY: &str = "jc057-reveal-inspect-hand";
const CHOICE: &str = "jc057-hand-inspect";
const TITLE: &str = "监控员：检视目标玩家手牌";
const DESCRIPTION: &str = "仅你可见。确认后结束检视，不弃牌、不公开展示。";
use crate::rules::same;
fn uses(ops: &[Op]) -> bool {
    ops.iter().any(|op| match op {
        Op::JC057InspectTargetHand => true,
        Op::ForEachLivingPlayer(body) | Op::ForEachLivingPlayerFromActor(body) => uses(body),
        Op::IfTargetExhausted { exhausted, ready, .. } =>
            uses(std::slice::from_ref(exhausted)) || uses(std::slice::from_ref(ready)),
        _ => false,
    })
}
fn related(f: &ResolutionFrame) -> bool {
    f.source.card.definition == "JC057" || f.ability_key == KEY
        || f.steps.iter().any(|s| uses(std::slice::from_ref(&s.op)))
}
pub(crate) fn definition() -> Definition {
    Definition {
        abilities: vec![ability(KEY, "现身触发：检视目标玩家的手牌", Timing::Fast,
            vec![], vec![target(Zone::Player, EntityKind::Any, Relation::Any, Range::Anywhere)],
            vec![Op::JC057InspectTargetHand], Some(Event::Reveal))],
        modifiers: vec![StaticModifier::JC057PrivateLocalHiddenInspection],
        ..Default::default()
    }
}

impl Game {
    /// This projection grants information, never a target, action, new identity or stored permission.
    pub(crate) fn jc057_private_inspections(&self, viewer: usize) -> Vec<PrivateInspectionView> {
        if self.status != "playing" || self.players.get(viewer).is_none_or(|p| p.eliminated) {
            return vec![];
        }
        self.regions.iter().enumerate().filter(|(_, r)| !r.vacant).flat_map(|(region, r)| {
            r.cards.iter().filter(move |source| source.definition == "JC057"
                && source.controller == viewer && !source.face_down && !source.exhausted)
                .filter_map(move |source| {
                    let cards: Vec<_> = r.cards.iter().filter(|c| c.face_down && self.jc057_inspection_known(viewer,&source.id,&c.id,region)).map(|c| {
                        let mut front = c.clone(); front.face_down = false;
                        // Inspect printed information; a hidden entity does not gain face-up stats.
                        self.card_view(&front, viewer, None, None)
                    }).collect();
                    (!cards.is_empty()).then(|| PrivateInspectionView {
                        source_instance_id: source.id.clone(), region, cards,
                    })
                })
        }).collect()
    }
    fn jc057_source(&self, actor: usize, s: &SourceSnapshot) -> RuleResult<()> {
        if actor >= self.players.len() || s.card.controller != actor || s.card.owner >= self.players.len()
            || s.card.definition != "JC057" || s.card.id.is_empty()
            || s.region.is_none_or(|r| r >= self.regions.len())
            || s.source_region_instance.as_ref().is_none_or(|id| id.is_empty() || id == &s.card.id)
            || s.attachment_host_instance.is_some() || s.observed_death.is_some()
            || s.observed_mobility_grant.is_some() {
            return Err("JC057冻结来源、行动者或地区无效".into());
        }
        let owner_cards = self.players.iter().flat_map(|p| p.hand.iter().chain(&p.deck)
            .chain(&p.assets).chain(&p.graveyard).chain(self.bq095_headquarters.iter().filter(|z|z.seat==p.seat).flat_map(|z|&z.cards)).chain(&p.score_cards).chain(p.society_zone.card.iter()));
        if self.regions.iter().flat_map(|r| std::iter::once(&r.card).chain(&r.cards))
            .chain(owner_cards).chain(&self.world).chain(self.attachments.iter().map(|a| &a.card))
            .chain(self.sealed_cards.iter().map(|s| &s.card))
            .any(|c| c.id == s.card.id && (c.definition != s.card.definition || c.owner != s.card.owner)) {
            return Err("JC057冻结来源与现有UID的印刷身份或拥有者矛盾".into());
        }
        Ok(())
    }
    fn jc057_trigger(&self, key: &str, s: &SourceSnapshot) -> RuleResult<AbilitySpec> {
        match key {
            KEY => Ok(definition().abilities[0].clone()),
            "renown" | "jc089-combat-glory" => {
                let region = s.source_region_instance.as_deref().filter(|id| !id.is_empty()).ok_or("JC057奖励缺少冻结地区")?;
                Ok(if key == "renown" { crate::renown::renown_ability(region) }
                    else { crate::rules::jc089_combat_glory_ability(region) })
            },
            _ => Err("JC057未知触发程序".into()),
        }
    }
    fn jc057_player(&self, f: &ResolutionFrame) -> RuleResult<usize> {
        let t = f.targets.first().ok_or("JC057缺少目标玩家")?;
        let seat = t.id.strip_prefix('p').and_then(|s| s.parse::<usize>().ok())
            .filter(|s| *s < self.players.len() && t.id == player_id(*s)).ok_or("JC057玩家标识无效")?;
        if f.targets.len() != 1 || !same(&t.spec, &definition().abilities[0].targets[0])
            || t.region_instance.is_some() || t.public.instance_id != t.id || t.public.kind != "player"
            || t.public.owner.is_some() || t.public.controller.as_deref() != Some(t.id.as_str())
            || t.public.region.is_some() || t.public.label != self.players[seat].name
            || !t.public.valid || t.public.status != "valid" || t.public.invalid_reason.is_some() {
            return Err("JC057目标玩家绑定无效".into());
        }
        Ok(seat)
    }
    pub(crate) fn validate_jc057_frame(&self, f: &ResolutionFrame) -> RuleResult<()> {
        if self.validated_cross_card_frame(f)? { return Ok(()); }
        if !related(f) { return Ok(()); }
        self.jc057_source(f.actor, &f.source)?;
        if f.frame_id.is_empty() { return Err("JC057缺少帧身份".into()); }
        if matches!(f.ability_key.as_str(), "deploy" | "reveal") {
            let s = &f.source;
            if !f.steps.is_empty() || !f.targets.is_empty() || f.cursor != 0
                || !matches!(f.guard, GuardState::Unchecked) || f.chosen_region != s.region
                || (if f.ability_key == "deploy" { s.card.face_down || !s.valid_character_play() }
                    else { !s.card.face_down || s.play_source.is_some() })
                || !matches!(f.already_paid.as_slice(), [PaidCost::Assets(ids)] if ids.iter().all(|id| !id.is_empty()) && ids.iter().collect::<BTreeSet<_>>().len() == ids.len()) {
                return Err("JC057派遣或现身空程序无效".into());
            }
            return Ok(());
        }
        let a = self.jc057_trigger(&f.ability_key, &f.source)?;
        let steps: Vec<_> = a.ops.iter().map(|op| Step { context: f.actor, op: op.clone() }).collect();
        if f.source.card.face_down || f.source.play_source.is_some() || f.chosen_region.is_some()
            || !f.already_paid.is_empty() || !same(&f.steps, &steps) || f.cursor > steps.len() {
            return Err("JC057冻结触发程序或支付被改写".into());
        }
        if f.ability_key == KEY { self.jc057_player(f)?; }
        else if !f.targets.is_empty() { return Err("JC057获授奖励不指定目标".into()); }
        Ok(())
    }
    pub(crate) fn jc057_inspect_start(&mut self, f: ResolutionFrame) -> RuleResult<()> {
        self.validate_jc057_frame(&f)?;
        if f.ability_key != KEY || f.cursor != 1 || !matches!(f.guard, GuardState::Accepted) {
            return Err("JC057检视必须来自已通过守卫的现身帧".into());
        }
        let seat = self.jc057_player(&f)?;
        if self.players[seat].eliminated { return Ok(()); }
        let inspected = self.players[seat].hand.clone();
        self.jc057_inspected_hand(&inspected)?;
        self.choice(f.actor, CHOICE, TITLE.into(), vec![], 0, 0, None,
            ChoiceResolution::Frame { frame: Box::new(f), choice: FrameChoice::JC057InspectHand { seat, inspected } });
        let p = self.pending.as_mut().unwrap(); p.choice.description = DESCRIPTION.into(); p.choice.allow_decline = Some(false);
        Ok(())
    }
    pub(crate) fn jc057_inspect_complete(&self, f: &ResolutionFrame, seat: usize, inspected: &[Card], chooser: usize, a: &Action, selected: &[String]) -> RuleResult<()> {
        self.validate_jc057_frame(f)?;
        self.jc057_inspected_hand(inspected)?;
        if f.ability_key != KEY || f.cursor != 1 || !matches!(f.guard, GuardState::Accepted)
            || chooser != f.actor || self.jc057_player(f)? != seat
            || !same(&self.players[seat].hand, &inspected.to_vec()) || !selected.is_empty()
            || a.kind != "choose" || a.card_id.is_some() || a.region.is_some() || a.target_id.is_some()
            || a.ability_id.is_some() || a.option.is_some() || a.top.is_some() || a.bottom.is_some()
            || a.allocations.is_some() || a.cost_selected.is_some() || a.deck_draft.is_some() {
            return Err("JC057私密手牌确认或冻结手牌无效".into());
        }
        Ok(())
    }
    fn jc057_inspected_hand(&self, inspected: &[Card]) -> RuleResult<()> {
        let mut ids = BTreeSet::new();
        for c in inspected {
            if c.id.is_empty() || !ids.insert(&c.id) || c.face_down
                || c.owner >= self.players.len() || c.controller >= self.players.len()
                || !catalog::catalog().cards.iter().any(|d| d.id == c.definition && catalog::runtime_implemented(d) && d.kind != "region") {
                return Err("JC057检视手牌的实体或印刷定义无效".into());
            }
        }
        Ok(())
    }
    pub(crate) fn jc057_private_choice(&self, p: &Pending, viewer: usize) -> Choice {
        let mut choice = p.choice.clone();
        if let ChoiceResolution::Frame { frame, choice: FrameChoice::JC057InspectHand { inspected, .. } } = &p.resolution {
            if viewer == frame.actor { choice.preview_cards = inspected.iter().map(|c| self.card_view(c, viewer, None, None)).collect(); }
        }
        choice
    }
}
