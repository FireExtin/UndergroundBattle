//! Complete, finite JZ44/JZ45/XQ24/JC061 programs. Integration stays in the shared engine.
use crate::{
    engine::RuleResult,
    model::*,
    rules::{ability, target, with_abilities, *},
};

pub(crate) fn definition(id: &str) -> Option<Definition> {
    match id {
        "JC061" => {
            let entry = ability(
                "enter-region-paid-hidden-destroy",
                "进入地区触发：可支付1，消灭本地区目标暗藏者",
                Timing::Fast,
                vec![],
                vec![target(Zone::Board, EntityKind::Hidden, Relation::Any, Range::SourceRegion)],
                vec![Op::PayToContinue { assets: 1, loss_control_discount: false }, Op::Destroy(EntityRef::Target(0))],
                Some(Event::EnterRegion),
            );
            let mut mobility = ability(
                "mobility", "机动", Timing::Fast, vec![],
                vec![target(Zone::Region, EntityKind::Any, Relation::Any, Range::Mobility)],
                vec![Op::MoveOnBoard { entity: EntityRef::Source, region: RegionRef::Target(0) }],
                Some(Event::ConfrontationStart),
            );
            mobility.requires_ready_source = true;
            Some(with_abilities(vec![entry, mobility]))
        }
        "XQ24" => {
            let mut d = with_abilities(vec![ability(
                "entry-hide-cheap-characters",
                "进场触发：同地区费用不超过3的角色翻面为暗藏者",
                Timing::Fast,
                vec![],
                vec![],
                vec![Op::XQ24HideCheapCharactersInSourceRegion],
                Some(Event::Enter),
            )]);
            d.traits.public = true;
            Some(d)
        }
        "JZ44" => {
            let mut criminal = target(
                Zone::Board,
                EntityKind::Character,
                Relation::Any,
                Range::SourceRegion,
            );
            criminal.subtype = Some("罪犯".into());
            let mut d = with_abilities(vec![ability(
                "entry-hide-criminal-draw",
                "进场触发：潜伏罪犯，然后抓一张牌",
                Timing::Fast,
                vec![],
                vec![criminal],
                vec![
                    Op::Hide(EntityRef::Target(0)),
                    Op::Draw {
                        player: PlayerRef::Actor,
                        count: 1,
                        end: DeckEnd::Top,
                    },
                ],
                Some(Event::Enter),
            )]);
            d.traits.public = true;
            d.traits.guard = 1;
            d.traits.city_play_only = true;
            Some(d)
        }
        "JZ45" => {
            let local = target(
                Zone::Board,
                EntityKind::CharacterOrHidden,
                Relation::Any,
                Range::SourceRegion,
            );
            let mut locked = local.clone();
            locked.predicate = Some(TargetPredicate::JZ45LockedLocalTarget);
            let mut entry = ability(
                "entry-lock-or-destroy",
                "进场触发：选择锁定或消灭",
                Timing::Fast,
                vec![],
                vec![],
                vec![],
                Some(Event::Enter),
            );
            entry.modes = vec![
                Mode {
                    key: "lock".into(),
                    label: "放置一个锁定标志".into(),
                    targets: vec![local],
                    ops: vec![Op::JZ45LockLocalTarget],
                },
                Mode {
                    key: "destroy-locked".into(),
                    label: "消灭有锁定标志的目标".into(),
                    targets: vec![locked],
                    ops: vec![Op::Destroy(EntityRef::Target(0))],
                },
            ];
            // The existing JC014 mobility program: only a ready source, adjacent
            // regions in teams mode, optional ConfrontationStart declaration.
            let mut mobility = ability(
                "mobility",
                "机动",
                Timing::Fast,
                vec![],
                vec![target(
                    Zone::Region,
                    EntityKind::Any,
                    Relation::Any,
                    Range::Mobility,
                )],
                vec![Op::MoveOnBoard {
                    entity: EntityRef::Source,
                    region: RegionRef::Target(0),
                }],
                Some(Event::ConfrontationStart),
            );
            mobility.requires_ready_source = true;
            let mut d = with_abilities(vec![entry, mobility]);
            d.traits.public = true;
            d.traits.city_play_only = true;
            Some(d)
        }
        _ => None,
    }
}

impl Game {
    pub(crate) fn xq24_hide_cheap_characters(&mut self, frame: &ResolutionFrame) {
        // User ruling: bind the real region at triggering. Source departure or
        // movement does not retarget this untargeted effect to another region.
        let Some(region) = frame.source.region.filter(|r| {
            self.regions.get(*r).is_some_and(|reg| {
                !reg.vacant && frame.source.source_region_instance.as_ref() == Some(&reg.card.id)
            })
        }) else { return; };
        // Only visible characters qualify. Hidden identities are not consulted;
        // printed cost, not a player's cost modifiers, supplies the threshold.
        let ids = self.region_characters(region).filter(|c| {
            !c.face_down && {
                let d = crate::catalog::card(&c.definition);
                d.kind == "character" && d.cost <= 3
            }
        }).map(|c| c.id.clone()).collect::<Vec<_>>();
        let mut ids=ids; ids.sort_by_key(|id| !self.attached_character(id));
        for id in ids {
            if let Some(hidden) = self.hide_in_place_successor(&id) {
                if hidden.is_generated() { self.remove_dead(&hidden.id, RemovalCause::Lethal); }
            }
        }
    }
    pub(crate) fn jz45_lock_local_target(&mut self, frame: &ResolutionFrame) -> RuleResult<()> {
        let target = frame.targets.first().ok_or("JZ45缺少锁定目标")?;
        if let Some(c) = self.board_mut(&target.id) {
            let placement_before = c.lock_markers; let placement_id = c.id.clone(); c.lock_markers = c.lock_markers.saturating_add(1); self.record_board_marker_write(&placement_id, crate::batch4_markers::MarkerKind::Lock, placement_before);
        }
        Ok(())
    }
}
