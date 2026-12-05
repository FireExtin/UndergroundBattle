//! Complete JC057: a private Reveal inspection and a live, non-targeted read permission.
use crate::{engine::RuleResult, model::*, rules::*};

pub(crate) const KEY: &str = "jc057-reveal-inspect-hand";
const CHOICE: &str = "jc057-hand-inspect";
const TITLE: &str = "监控员：检视目标玩家手牌";
const DESCRIPTION: &str = "仅你可见。确认后结束检视，不弃牌、不公开展示。";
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
                let cards = area.cards.iter().filter(|c| c.face_down && !crate::batch4_plans::secret(c)
                    && (!self.hidden_inspection_interrupts(viewer, c) || self.jc057_inspection_known(viewer, &source.id, &c.id, region)))
                    .chain(self.in_play_cards().into_iter().map(|(_,c)|c).filter(|c| c.controller == source.controller && crate::batch4_plans::secret(c)))
                    .map(|c| self.card_view(&c.revealed_face(), viewer, None, None)).collect::<Vec<_>>();
                if !cards.is_empty() { inspections.push(PrivateInspectionView { source_instance_id: source.id.clone(), region, cards }); }
            }
        }
        inspections
    }
    pub(crate) fn jc057_inspect_start(&mut self, f: ResolutionFrame) -> RuleResult<()> {
        let seat: usize = f.targets[0].id[1..].parse().unwrap();
        if self.players[seat].eliminated { return Ok(()); }
        let inspected = self.players[seat].hand.clone();
        self.choice(f.actor, CHOICE, TITLE.into(), vec![], 0, 0, None,
            ChoiceResolution::Frame { frame: Box::new(f), choice: FrameChoice::JC057InspectHand { seat, inspected } });
        let p = self.pending.as_mut().unwrap(); p.choice.description = DESCRIPTION.into(); p.choice.allow_decline = Some(false);
        Ok(())
    }
    pub(crate) fn jc057_inspect_complete(&self, f: &ResolutionFrame, chooser: usize, a: &Action, selected: &[String]) -> RuleResult<()> {
        if chooser != f.actor || !selected.is_empty()
            || a.kind != "choose" || a.card_id.is_some() || a.region.is_some() || a.target_id.is_some()
            || a.ability_id.is_some() || a.option.is_some() || a.top.is_some() || a.bottom.is_some()
            || a.allocations.is_some() || a.cost_selected.is_some() || a.deck_draft.is_some() {
            return Err("JC057私密手牌确认或冻结手牌无效".into());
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
