//! Printed BQ040 reuse and the closed, actor-private BQ028 reveal program.
use crate::{
    catalog,
    engine::RuleResult,
    model::*,
    rules::{self, *},
};

use crate::rules::same;

pub(crate) fn definition(id: &str) -> Option<Definition> {
    match id {
        "BQ030" => Some(crate::bq030::definition()),
        "BQ040" => {
            // Construct the exact XQ14 definition without re-entering the rule
            // registry's OnceLock while that registry is being initialized.
            let mut host = rules::target(
                Zone::Board,
                EntityKind::Character,
                Relation::Any,
                Range::Anywhere,
            );
            host.subtype = Some("吸血鬼".into());
            let mut attach = rules::ability(
                "attach",
                "结附吸血鬼",
                Timing::Standard,
                vec![],
                vec![host.clone()],
                vec![],
                None,
            );
            attach.play_only = true;
            Some(Definition {
                abilities: vec![attach],
                attachment: Some(AttachmentSpec {
                    controls_host: false,
                    host_subtype_change: SubtypeChange::None,
                    host,
                    host_icons: Icons {
                        combat: 1,
                        ..Default::default()
                    },
                    host_temporary_icons: None,
                    host_barrier: false,
                    host_defense_bonus: 1,
                    host_leaves: HostLeaveDestination::OwnerGraveyard,
                }),
                ..Default::default()
            })
        }
        "BQ028" => {
            let mut d = rules::with_abilities(vec![rules::ability(
                "reveal-inspect-attachment",
                "现身触发：检视目标玩家手牌，可令其弃一张附属",
                Timing::Fast,
                vec![],
                vec![rules::target(
                    Zone::Player,
                    EntityKind::Any,
                    Relation::Any,
                    Range::Anywhere,
                )],
                vec![Op::BQ028InspectTargetHandAttachments],
                Some(Event::Reveal),
            )]);
            d.traits.cannot_be_equipped = true;
            Some(d)
        }
        _ => None,
    }
}

impl Game {

    fn bq028_frame_target(&self, f: &ResolutionFrame) -> RuleResult<usize> {
        let a = &definition("BQ028").unwrap().abilities[0];
        let t = f.targets.first().ok_or("密探缺少目标玩家")?;
        let seat =
            t.id.strip_prefix('p')
                .and_then(|s| s.parse::<usize>().ok())
                .filter(|s| *s < self.players.len() && t.id == format!("p{s}"))
                .ok_or("密探目标玩家标识无效")?;
        if f.targets.len() != 1
            || !same(&t.spec, &a.targets[0])
            || t.region_instance.is_some()
            || t.public.instance_id != t.id
            || t.public.kind != "player"
            || t.public.region.is_some()
            || t.public.owner.is_some()
            || t.public.controller.as_deref() != Some(t.id.as_str())
            || t.public.label != self.players[seat].name
            || !t.public.valid
            || t.public.status != "valid"
            || t.public.invalid_reason.is_some()
        {
            return Err("密探目标玩家绑定被修改".into());
        }
        Ok(seat)
    }


    pub(crate) fn bq028_inspect_start(&mut self, frame: ResolutionFrame) -> RuleResult<()> {
        if frame.cursor != 1 || !matches!(frame.guard, GuardState::Accepted) {
            return Err("密探检视必须从已通过守卫的完整程序开始".into());
        }
        let seat = self.bq028_frame_target(&frame)?;
        if self.players[seat].eliminated {
            return Ok(());
        }
        let inspected = self.players[seat].hand.clone();
        self.bq028_validate_inspected_hand(&inspected)?;
        let options: Vec<_> = inspected
            .iter()
            .filter(|c| catalog::has_kind(catalog::card(&c.definition), "attachment"))
            .map(|c| self.option(c, frame.actor, None, None))
            .collect();
        let max = usize::from(!options.is_empty());
        self.choice(
            frame.actor,
            "bq028-hand-inspect",
            "检视手牌：可选一张附属令该玩家弃牌".into(),
            options,
            0,
            max,
            None,
            ChoiceResolution::Frame {
                frame: Box::new(frame),
                choice: FrameChoice::BQ028InspectAttachments { seat, inspected },
            },
        );
        // Full inspection is derived only in the actor's private Choice view.
        // Public logs and revealed_hands do not reveal the target's other cards.
        self.pending.as_mut().unwrap().choice.description =
            "检视全部手牌。可以选择一张附属，或不弃牌并确认。".into();
        Ok(())
    }

    pub(crate) fn bq028_inspect_complete(
        &mut self,
        frame: &ResolutionFrame,
        seat: usize,
        inspected: Vec<Card>,
        selected: &[String],
    ) -> RuleResult<()> {
        self.bq028_validate_inspected_hand(&inspected)?;
        if frame.cursor != 1
            || !matches!(frame.guard, GuardState::Accepted)
            || self.bq028_frame_target(frame)? != seat
            || self.players[seat].eliminated
            || !same(&inspected, &self.players[seat].hand)
            || selected.len() > 1
        {
            return Err("密探检视续体或原手牌实例已失效".into());
        }
        if let Some(id) = selected.first() {
            if !inspected
                .iter()
                .any(|c| c.id == *id && catalog::has_kind(catalog::card(&c.definition), "attachment"))
            {
                return Err("密探只能选择所检视原手牌中的附属".into());
            }
            self.discard_hand_card(seat, id)?;
        }
        Ok(())
    }

    pub(crate) fn blue_expansion_private_choice(&self, p: &Pending, viewer: usize) -> Choice {
        let mut choice = p.choice.clone();
        if let ChoiceResolution::Frame {
            frame,
            choice: FrameChoice::BQ028InspectAttachments { inspected, .. },
        } = &p.resolution
        {
            if viewer == frame.actor {
                choice.preview_cards = inspected
                    .iter()
                    .map(|c| self.card_view(c, viewer, None, None))
                    .collect();
            }
        }
        choice
    }


    fn bq028_validate_inspected_hand(&self, inspected: &[Card]) -> RuleResult<()> {
        let mut ids = std::collections::BTreeSet::new();
        for c in inspected {
            if c.id.is_empty()
                || !ids.insert(c.id.as_str())
                || c.owner >= self.players.len()
                || c.controller >= self.players.len()
                || c.face_down
                || !catalog::catalog().cards.iter().any(|d| {
                    d.id == c.definition
                        && catalog::runtime_implemented(d)
                        && matches!(d.kind.as_str(), "character" | "spell" | "attachment")
                })
            {
                return Err("密探检视手牌包含未知牌面或非法实例".into());
            }
        }
        Ok(())
    }

}
