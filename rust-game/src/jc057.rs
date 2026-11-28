//! Complete JC057: a private Reveal inspection and a live, non-targeted read permission.
use crate::{catalog, engine::RuleResult, model::*, rules::*};
use std::collections::BTreeSet;

pub(crate) const KEY: &str = "jc057-reveal-inspect-hand";
const CHOICE: &str = "jc057-hand-inspect";
const TITLE: &str = "监控员：检视目标玩家手牌";
const DESCRIPTION: &str = "仅你可见。确认后结束检视，不弃牌、不公开展示。";
use crate::rules::same;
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
        let mut inspections: Vec<_> = self.regions.iter().enumerate().filter(|(_, r)| !r.vacant).flat_map(|(region, r)| {
            r.cards.iter().filter(move |source| self.printed_as(source, "JC057")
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
        }).collect();
        for (region, area) in self.regions.iter().enumerate() {
            for source in area.cards.iter().filter(|c| !c.face_down && !self.text_blanked(c) && self.team(c.controller) != self.team(viewer)
                && crate::plan_continuous::grants(c).iter().any(|g| matches!(g, crate::effect_plan::Grant::EnemyInspection {}))) {
                let cards = area.cards.iter().filter(|c| c.face_down && !crate::batch4_plans::secret(c))
                    .chain(self.in_play_cards().into_iter().map(|(_,c)|c).filter(|c| c.controller == source.controller && crate::batch4_plans::secret(c)))
                    .map(|c| self.card_view(&c.revealed_face(), viewer, None, None)).collect::<Vec<_>>();
                if !cards.is_empty() { inspections.push(PrivateInspectionView { source_instance_id: source.id.clone(), region, cards }); }
            }
        }
        inspections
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
    pub(crate) fn jc057_inspect_start(&mut self, f: ResolutionFrame) -> RuleResult<()> {
        let seat = self.jc057_player(&f)?;
        if self.players[seat].eliminated { return Ok(()); }
        let inspected = self.players[seat].hand.clone();
        self.jc057_inspected_hand(&inspected)?;
        self.choice(f.actor, CHOICE, TITLE.into(), vec![], 0, 0, None,
            ChoiceResolution::Frame { frame: Box::new(f), choice: FrameChoice::JC057InspectHand { seat, inspected } });
        let p = self.pending.as_mut().unwrap(); p.choice.description = DESCRIPTION.into(); p.choice.allow_decline = Some(false);
        Ok(())
    }
    pub(crate) fn jc057_inspect_complete(&self, f: &ResolutionFrame, inspected: &[Card], chooser: usize, a: &Action, selected: &[String]) -> RuleResult<()> {
        self.jc057_inspected_hand(inspected)?;
        if chooser != f.actor || !selected.is_empty()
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
