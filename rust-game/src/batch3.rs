//! Third twenty-card batch under development. Entries remain disabled for deck
//! construction until the complete batch is ready for its publication checks.
use crate::{
    catalog,
    engine::RuleResult,
    model::*,
    rules::{self, *},
};

pub(crate) const IMPLEMENTING: &[&str] = &["WM030", "BQ042", "WM033", "XG26", "WM035", "JZ25", "XG28", "BQ089", "JC062", "XQ22", "JC064", "BQ087", "BQ079", "WM041", "XQ26", "BQ037", "BQ029", "BQ026", "JZ26", "CQ07"];

use crate::rules::same;

pub(crate) fn definition(id: &str) -> Option<Definition> {
    match id {
        "CQ07" => Some(crate::batch3_phoebe::definition()),
        "JZ26" => Some(crate::batch3_trap::definition()),
        "BQ026" => Some(crate::batch3_bats::definition()),
        "BQ029" => Some(crate::batch3_blood::bq029_definition()),
        "BQ037" => Some(crate::batch3_blood::bq037_definition()),
        "XQ26" => Some(crate::batch3_warrant::definition()),
        "WM041" => Some(crate::batch3_alpha::definition()),
        "BQ079" => Some(crate::batch3_ghoul::definition()),
        "JC062" => Some(crate::batch3_inspect::definition()),
        "XQ22" => Some(crate::batch3_politician::definition()),
        "JC064" => Some(crate::batch3_law::definition()),
        "BQ087" => {
            let mut t=rules::target(Zone::Graveyard,EntityKind::Character,Relation::OwnedByActor,Range::Anywhere);
            t.predicate=Some(TargetPredicate::Batch3OwnGraveCharacter);
            Some(rules::with_abilities(vec![rules::ability("batch3-bq087-prepare", "准备强制触发：本方墓地目标角色进入随机地区", Timing::Fast,vec![],vec![t],vec![Op::Batch3Prepare{event_id:None}],Some(Event::Prepare))]))
        },
        "JZ25" => Some(rules::with_abilities(vec![rules::ability(
            "batch3-jz25-seal", "进场：目标玩家随机封印一张手牌在本牌上", Timing::Fast,
            vec![], vec![rules::target(Zone::Player, EntityKind::Any, Relation::Any, Range::Anywhere)],
            vec![Op::JZ25SealRandomHand], Some(Event::Enter),
        )])),
        "XG28" => {
            let mut d = rules::attachment_definition(rules::target(Zone::Region, EntityKind::Any, Relation::Any, Range::Anywhere));
            d.abilities[0].key = "batch3-xg28-attach".into();
            d.abilities.push(rules::ability("batch3-xg28-prepare", "准备步骤：牌库顶一张置于墓地", Timing::Fast,
                vec![], vec![], vec![Op::Batch3Prepare { event_id: None }], Some(Event::Prepare)));
            let mut t = rules::target(Zone::Graveyard, EntityKind::Character, Relation::OwnedByActor, Range::Anywhere);
            t.predicate = Some(TargetPredicate::Batch3OwnGraveCharacter);
            let mut a = rules::ability("batch3-xg28-return", "行动2、横置：墓地角色回手；本方隐秘则重置本牌", Timing::Standard,
                vec![Cost::Assets(2), Cost::ExhaustSource], vec![t], vec![Op::XG28GraveReturn], None);
            a.activation_only = true;
            d.abilities.push(a);
            Some(d)
        }
        "BQ089" => {
            let mut t = rules::target(Zone::Graveyard, EntityKind::Character, Relation::OwnedByActor, Range::Anywhere);
            t.predicate = Some(TargetPredicate::Batch3OwnGraveCharacter);
            let mut a = rules::ability("batch3-bq089-reanimate", "行动：墓地中印刷费用至多3的角色进入目标地区；隐秘时至多5", Timing::Standard,
                vec![], vec![t, rules::target(Zone::Region, EntityKind::Any, Relation::Any, Range::Anywhere)],
                vec![Op::BQ089GraveEntry], None);
            a.play_only = true;
            Some(rules::with_abilities(vec![a]))
        }
        "WM035" => {
            let mut d = rules::with_abilities(vec![rules::ability(
                "batch3-wm035-host-death",
                "本方宿主角色死亡：抓一张牌",
                Timing::Fast,
                vec![],
                vec![],
                vec![Op::WM035HostDeathDraw { observation: None }],
                Some(Event::WM035HostDeath),
            )]);
            d.modifiers.push(StaticModifier::WM035HumansGainHost);
            Some(d)
        }
        "XG26" => {
            let mut a = rules::ability(
                "batch3-xg26-barrier",
                "快速行动1、横置：目标本方附属获得屏障直到回合结束",
                Timing::Fast,
                vec![Cost::Assets(1), Cost::ExhaustSource],
                vec![rules::target(
                    Zone::Board,
                    EntityKind::Attachment,
                    Relation::ControlledByActor,
                    Range::Anywhere,
                )],
                vec![Op::XG26AttachmentBarrier],
                None,
            );
            a.activation_only = true;
            let mut d = rules::with_abilities(vec![a]);
            d.modifiers
                .push(StaticModifier::XG26InfluenceAndConditionalGuard);
            Some(d)
        }
        "WM033" => {
            let mut action = rules::ability(
                "batch3-wm033-return",
                "行动：移除自身1个时间标志，将本方墓地一张法术或灾难牌移回手中，每回合一次",
                Timing::Standard,
                vec![Cost::Batch3RemoveTime],
                vec![],
                vec![Op::WM033ReturnSpellOrDisaster],
                None,
            );
            action.activation_only = true;
            action.per_turn_limit = Some(1);
            Some(rules::with_abilities(vec![action]))
        }
        "BQ042" => {
            let mut target = rules::target(
                Zone::Board,
                EntityKind::Attachment,
                Relation::Any,
                Range::Anywhere,
            );
            target.predicate = Some(TargetPredicate::BQ042SocietyOrOriginalRegion);
            let mut action = rules::ability(
                "batch3-bq042-destroy",
                "行动：移除自身1个时间标志，消灭结附于本地区或秘社的目标附属，每回合一次",
                Timing::Standard,
                vec![Cost::Batch3RemoveTime],
                vec![target],
                vec![Op::BQ042DestroyAttachment],
                None,
            );
            action.activation_only = true;
            action.per_turn_limit = Some(1);
            Some(rules::with_abilities(vec![action]))
        }
        "WM030" => Some(Definition {
            modifiers: vec![StaticModifier::WM030CultistIcons],
            ..Definition::default()
        }),
        _ => None,
    }
}


pub(crate) fn related_ability(a: &AbilitySpec) -> bool {
    matches!(a.event, Some(Event::CQ07SpellTargeted | Event::WM035HostDeath | Event::BQ079CorpseGrave | Event::WM041PublicCharacterPlayed | Event::XQ26NamedCharacterEntered | Event::BQ037OtherVampireEntered | Event::BQ029QualifiedEntry))
        || a.key.starts_with("batch3-")
        || uses(&a.ops)
        || a.modes.iter().any(|m| uses(&m.ops))
        || a.costs.iter().any(|c| matches!(c, Cost::Batch3RemoveTime))
        || a.targets
            .iter()
            .any(|t| matches!(t.predicate, Some(TargetPredicate::BQ042SocietyOrOriginalRegion | TargetPredicate::Batch3OwnGraveCharacter)))
}
fn uses(ops: &[Op]) -> bool {
    ops.iter().any(|op| match op {
        Op::CQ07EnterMoon | Op::CQ07SpellTargeted { .. } | Op::JZ26Trap { .. } | Op::BQ026Attach { .. } | Op::JC062Inspect | Op::XQ22Orientation | Op::JZ25SealRandomHand | Op::XG28GraveReturn | Op::BQ089GraveEntry | Op::Batch3Prepare { .. }
        | Op::BQ029SelfFeed { .. }
        | Op::BQ037FeedPair { .. } | Op::BQ037RevealVampire
        | Op::XQ26Name | Op::XQ26Wanted { .. }
        | Op::WM041PublicPlay { .. }
        | Op::BQ079CorpseIcons { .. }
        | Op::WM035HostDeathDraw { .. }
        | Op::BQ042DestroyAttachment
        | Op::WM033ReturnSpellOrDisaster
        | Op::XG26AttachmentBarrier => true,
        Op::ForEachLivingPlayer(body) | Op::ForEachLivingPlayerFromActor(body) => uses(body),
        Op::IfTargetExhausted {
            exhausted, ready, ..
        } => uses(std::slice::from_ref(exhausted)) || uses(std::slice::from_ref(ready)),
        _ => false,
    })
}
pub(crate) fn validate_ability(id: &str, a: &AbilitySpec) -> RuleResult<()> {
    if a.event == Some(Event::Prepare) && IMPLEMENTING.contains(&id) {
        return crate::jc035::validate_ability(id, a);
    }
    if (id=="BQ029" && a.key=="raid-1" || related_ability(a)) && canonical_ability(id, a).is_none_or(|expected| !same(&expected, a)) {
        return Err("第三批能力的来源、程序、费用或目标被修改".into());
    }
    Ok(())
}
fn canonical_ability(id: &str, a: &AbilitySpec) -> Option<AbilitySpec> {
    let mut expected = definition(id)?
        .abilities
        .into_iter()
        .find(|printed| printed.key == a.key)?;
    if a.key == crate::batch3_phoebe::TARGETED {
        if let [Op::CQ07SpellTargeted { observation }] = a.ops.as_slice() { expected.ops = vec![Op::CQ07SpellTargeted { observation: observation.clone() }]; }
    }
    if a.key == "batch3-jz26-trap" {
        if let [Op::JZ26Trap { observation }] = a.ops.as_slice() { expected.ops=vec![Op::JZ26Trap { observation:observation.clone() }]; }
    }
    if a.key == "batch3-bq026-attach" {
        if let [Op::BQ026Attach { observation }] = a.ops.as_slice() { expected.ops = vec![Op::BQ026Attach { observation: observation.clone() }]; }
    }
    if a.key == "batch3-bq029-feed" {
        if let [Op::BQ029SelfFeed { observation }] = a.ops.as_slice() { expected.ops = vec![Op::BQ029SelfFeed { observation: observation.clone() }]; }
    }
    if a.key == "batch3-bq037-feed" {
        if let [Op::BQ037FeedPair { observation }] = a.ops.as_slice() { expected.ops = vec![Op::BQ037FeedPair { observation: observation.clone() }]; }
    }
    if a.key == "batch3-wm041-public-play" {
        if let [Op::WM041PublicPlay { observation }] = a.ops.as_slice() { expected.ops = vec![Op::WM041PublicPlay { observation: observation.clone() }]; }
    }
    if a.key == "batch3-bq079-corpse" {
        if let [Op::BQ079CorpseIcons { observation }] = a.ops.as_slice() { expected.ops = vec![Op::BQ079CorpseIcons { observation: observation.clone() }]; }
    }
    if a.key == "batch3-wm035-host-death" {
        if let [Op::WM035HostDeathDraw { observation }] = a.ops.as_slice() {
            expected.ops = vec![Op::WM035HostDeathDraw {
                observation: observation.clone(),
            }];
        }
    }
    Some(expected)
}
pub(crate) fn validate_action(id: &str, a: &Action) -> RuleResult<()> {
    if !IMPLEMENTING.contains(&id) {
        return Ok(());
    }
    if matches!(id, "XQ26" | "XG28" | "BQ089" | "JC064") { return crate::batch3_grave::validate_action(id, a); }
    if id == "JC062" { return crate::batch3_inspect::validate_action(a); }
    if id == "XQ22" && a.kind == "activate" { return crate::batch3_politician::validate_action(a); }
    if id=="BQ029" && a.option.as_deref().is_some_and(|s|s!="pay-extra-1" || a.kind!="deploy") { return Err("赤鳞近卫只有正面打出可声明额外支付1".into()); }
    let expected = match a.kind.as_str() {
        "asset" if id=="BQ029" => Action{card_id:a.card_id.clone(),..Action::new("asset")},
        "deploy" | "conceal" if id=="BQ029" => Action{card_id:a.card_id.clone(),region:a.region,option:a.option.clone(),..Action::new(&a.kind)},
        "deploy" | "conceal" => Action {
            card_id: a.card_id.clone(),
            region: a.region,
            ..Action::new(&a.kind)
        },
        "reveal" => Action {
            card_id: a.card_id.clone(),
            ..Action::new("reveal")
        },
        "activate" if id=="BQ037" => Action {card_id:a.card_id.clone(),ability_id:a.ability_id.clone(),target_id:a.target_id.clone(),..Action::new("activate")},
        "activate" if matches!(id, "BQ042" | "WM033" | "XG26") => Action {
            card_id: a.card_id.clone(),
            ability_id: a.ability_id.clone(),
            target_id: if id != "WM033" {
                a.target_id.clone()
            } else {
                None
            },
            cost_selected: if id == "XG26" {
                None
            } else {
                a.cost_selected.clone()
            },
            ..Action::new("activate")
        },
        _ => return Err("第三批角色操作种类不符".into()),
    };
    if *a != expected {
        return Err("第三批声明包含非准入载荷".into());
    }
    Ok(())
}

impl Game {
    pub(crate) fn current_spirit(&self, c: &Card) -> bool {
        if c.definition == "CQ25" { return self.cq25_spirit(c); }
        !c.face_down
            && (rules::definition(&c.definition).traits.spirit
                || (matches!(c.definition.as_str(), "BQ042" | "XG14" | "XG11")
                    && self
                        .players
                        .get(c.controller)
                        .is_some_and(|p| p.society_zone.secrecy > 0)))
    }
    pub(crate) fn batch3_entry_keywords(&mut self, definition: &str, id: &str) {
        if matches!(definition, "BQ042" | "WM033") {
            if let Some(c) = self.board_mut(id).filter(|c| !c.face_down) {
                let placement_before = c.time_markers; let placement_id = c.id.clone(); c.time_markers = c.time_markers.saturating_add(1); self.record_board_marker_write(&placement_id, crate::batch4_markers::MarkerKind::Time, placement_before);
            }
        }
    }
    pub(crate) fn batch3_pay_time(
        &mut self,
        source: &SourceSnapshot,
        action: &Action,
    ) -> RuleResult<PaidCost> {
        match self.wm034_pay_time(source, action)? {
            PaidCost::SourceRemovedTime(payment) => Ok(PaidCost::Batch3RemovedTime(payment)),
            _ => Err("时间支付未生成真实载体收据".into()),
        }
    }
    /// Both printed grants are permanent-category icons. Exhausting a source
    /// does not blank its continuous text. 本方 is the current controller seat.
    pub(crate) fn wm030_cultist_icons(&self, c: &Card, region: usize) -> Icons {
        if c.face_down || catalog::card(&c.definition).kind != "character" {
            return Icons::default();
        }
        let sources = self
            .regions
            .iter()
            .filter(|r| !r.vacant)
            .flat_map(|r| &r.cards)
            .filter(|source| {
                source.definition == "WM030"
                    && !source.face_down
                    && source.controller == c.controller
                    && rules::definition(&source.definition)
                        .modifiers
                        .iter()
                        .any(|m| matches!(m, StaticModifier::WM030CultistIcons))
            })
            .count() as u32;
        if sources == 0
            || !self
                .regions
                .get(region)
                .is_some_and(|r| !r.vacant && r.cards.iter().any(|live| live == c))
            || !self.current_subtypes(c).iter().any(|s| s == "邪教徒")
        {
            return Icons::default();
        }
        Icons {
            investigation: if self
                .players
                .get(c.controller)
                .is_some_and(|p| p.society_zone.secrecy >= 3)
            {
                sources
            } else {
                0
            },
            combat: 0,
            influence: if self.regions[region].destroyed {
                sources
            } else {
                0
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::unit_support::*;

    #[test]
    fn batch3_wm030_dynamic_personal_cultist_grants_are_permanent_icons() {
        let mut g = game();
        let source = field(&mut g, "WM030", 0);
        let own = field(&mut g, "JC042", 0);
        let ally = field(&mut g, "JC042", 1);
        let enemy = field(&mut g, "JC042", 2);
        g.first_team = 1; // Temporary icons are off for seat zero.
        let before = g.current_icons(g.board(&own).unwrap().1, 0);
        g.regions[0].destroyed = true;
        g.add_society_markers(0, 0, 2);
        assert_eq!(
            g.wm030_cultist_icons(g.board(&own).unwrap().1, 0),
            Icons {
                influence: 1,
                ..Icons::default()
            }
        );
        g.add_society_markers(0, 0, 1);
        let after = g.current_icons(g.board(&own).unwrap().1, 0);
        assert_eq!(after.investigation, before.investigation + 1);
        assert_eq!(after.influence, before.influence + 1);
        assert_eq!(
            g.wm030_cultist_icons(g.board(&ally).unwrap().1, 0),
            Icons::default()
        );
        assert_eq!(
            g.wm030_cultist_icons(g.board(&enemy).unwrap().1, 0),
            Icons::default()
        );
        g.board_mut(&source).unwrap().exhausted = true;
        assert_eq!(
            g.wm030_cultist_icons(g.board(&own).unwrap().1, 0)
                .investigation,
            1
        );
        g.add_society_markers(0, 1, 0); // Exposure cancels one secrecy immediately.
        assert_eq!(
            g.wm030_cultist_icons(g.board(&own).unwrap().1, 0)
                .investigation,
            0
        );
        restore(&mut g);
    }

    #[test]
    fn batch3_wm030_sources_stack_but_hidden_sources_and_targets_do_not_qualify() {
        let mut g = game();
        let a = field(&mut g, "WM030", 0);
        let b = field(&mut g, "WM030", 0);
        g.regions[0].destroyed = true;
        let c = g.board(&a).unwrap().1.clone();
        assert_eq!(g.wm030_cultist_icons(&c, 0).influence, 2);
        g.board_mut(&b).unwrap().face_down = true;
        assert_eq!(g.wm030_cultist_icons(&c, 0).influence, 1);
        let mut hidden = c.clone();
        hidden.face_down = true;
        assert_eq!(g.wm030_cultist_icons(&hidden, 0), Icons::default());
        g.board_mut(&a).unwrap().controller = 1;
        assert_eq!(g.wm030_cultist_icons(&c, 0), Icons::default()); // stale target snapshot
        let live = g.board(&a).unwrap().1.clone();
        assert_eq!(g.wm030_cultist_icons(&live, 0).influence, 1);
        let mut moved = live.clone();
        moved.id = "not-on-board".into();
        assert_eq!(g.wm030_cultist_icons(&moved, 0), Icons::default());
    }


    #[test]
    fn batch3_bq042_four_seat_view_tracks_conditional_spirit_without_revealing_hidden_print() {
        let mut g = game();
        let id = field(&mut g, "BQ042", 0);
        for moon in [false, true, false] {
            g.players[0].society_zone.secrecy = u32::from(moon);
            // An ally's moon cannot enable this personal keyword.
            g.players[1].society_zone.secrecy = 1;
            for seat in 0..4 {
                let view = g.view(seat);
                let c = view.regions[0].characters.iter().find(|c| c.instance_id == id).unwrap();
                assert_eq!(c.current_spirit_protection, moon.then_some(true));
            }
            restore(&mut g);
        }
        g.players[0].society_zone.secrecy = 1;
        g.board_mut(&id).unwrap().face_down = true;
        for seat in 0..4 {
            let view = g.view(seat);
            let c = view.regions[0].characters.iter().find(|c| c.instance_id == id).unwrap();
            assert_eq!(c.current_spirit_protection, None);
            if seat != 0 { assert_eq!(c.card_id, None); }
        }
        restore(&mut g);
    }

    #[test]
    fn batch3_bq042_entry_time_spirit_condition_and_exact_paid_action() {
        let mut g = game();
        fund(&mut g, 0, "JC047", 2);
        let source = held(&mut g, "BQ042", 0);
        act(
            &mut g,
            0,
            Action {
                card_id: Some(source.clone()),
                region: Some(0),
                ..Action::new("deploy")
            },
        );
        top(&mut g);
        let source = g.regions[0]
            .cards
            .iter()
            .find(|c| c.definition == "BQ042")
            .unwrap()
            .id
            .clone();
        assert_eq!(g.board(&source).unwrap().1.time_markers, 1);
        assert!(!g.current_spirit(g.board(&source).unwrap().1));
        g.add_society_markers(0, 0, 1);
        assert!(g.current_spirit(g.board(&source).unwrap().1));
        g.add_society_markers(0, 1, 0);
        assert!(!g.current_spirit(g.board(&source).unwrap().1));
        let attachment = g.make_card("JC048", 2);
        let target = attachment.id.clone();
        g.attachments.push(Attachment {
            card: attachment,
            host_id: g.regions[0].card.id.clone(),
        });
        let action = Action {
            card_id: Some(source.clone()),
            target_id: Some(target.clone()),
            cost_selected: Some(vec![source.clone()]),
            ..Action::new("activate")
        };
        act(&mut g, 0, action.clone());
        assert_eq!(g.board(&source).unwrap().1.time_markers, 0);
        let f = g.stack.last().unwrap().frame.as_ref().unwrap();
        assert!(
            matches!(f.already_paid.as_slice(), [PaidCost::Batch3RemovedTime(p)] if p.carrier.id == source && p.remaining == 0)
        );
        assert_eq!(f.targets[0].public.kind, "attachment");
        let mut forged = g.clone();
        if let PaidCost::Batch3RemovedTime(p) = &mut forged
            .stack
            .last_mut()
            .unwrap()
            .frame
            .as_mut()
            .unwrap()
            .already_paid[0]
        {
            p.remaining = 1;
        }
        top(&mut g);
        assert!(!g.attachments.iter().any(|a| a.card.id == target));
        g.board_mut(&source).unwrap().time_markers = 1;
        reject(&mut g, 0, action); // Source instance has already used this turn.
    }

    #[test]
    fn batch3_bq042_rejects_character_hosts_and_other_regions_without_spending_time() {
        let mut g = game();
        let source = field(&mut g, "BQ042", 0);
        g.batch3_entry_keywords("BQ042", &source);
        let host = field(&mut g, "JC125", 2);
        let attachment = g.make_card("BQ022", 2);
        let wrong_host = attachment.id.clone();
        g.attachments.push(Attachment {
            card: attachment,
            host_id: host,
        });
        let attachment = g.make_card("JC048", 2);
        let wrong_region = attachment.id.clone();
        g.attachments.push(Attachment {
            card: attachment,
            host_id: g.regions[1].card.id.clone(),
        });
        for target in [wrong_host, wrong_region] {
            reject(
                &mut g,
                0,
                Action {
                    card_id: Some(source.clone()),
                    target_id: Some(target),
                    cost_selected: Some(vec![source.clone()]),
                    ..Action::new("activate")
                },
            );
        }
        assert_eq!(g.board(&source).unwrap().1.time_markers, 1);
        assert!(
            rules::validate_ability("JC125", &definition("BQ042").unwrap().abilities[0]).is_err()
        );
    }

    #[test]
    fn batch3_bq042_attached_time_can_pay_to_destroy_an_enemy_society_attachment() {
        let mut g = game();
        let source = field(&mut g, "BQ042", 0);
        let mut time = g.make_card("JZ41", 0);
        time.time_markers = 1;
        let carrier = time.id.clone();
        g.attachments.push(Attachment {
            card: time,
            host_id: source.clone(),
        });
        g.players[2].society_zone.card = Some(g.make_card("MSJC04", 2));
        let attachment = g.make_card("JC068", 2);
        let target = attachment.id.clone();
        g.attachments.push(Attachment {
            card: attachment,
            host_id: "society:p2".into(),
        });
        act(
            &mut g,
            0,
            Action {
                card_id: Some(source.clone()),
                target_id: Some(target.clone()),
                cost_selected: Some(vec![carrier.clone()]),
                ..Action::new("activate")
            },
        );
        assert_eq!(g.board_mut(&carrier).unwrap().time_markers, 0);
        let mut forged = g.clone();
        if let PaidCost::Batch3RemovedTime(p) = &mut forged
            .stack
            .last_mut()
            .unwrap()
            .frame
            .as_mut()
            .unwrap()
            .already_paid[0]
        {
            p.carrier.definition = "UNREGISTERED".into();
        }
        let mut transplanted = g.clone();
        transplanted
            .stack
            .last_mut()
            .unwrap()
            .frame
            .as_mut()
            .unwrap()
            .source
            .card
            .definition = "JC125".into();
        top(&mut g);
        assert!(!g.attachments.iter().any(|a| a.card.id == target));
        assert!(g.attachments.iter().any(|a| a.card.id == carrier));
        restore(&mut g);
    }

    #[test]
    fn batch3_bq042_lost_target_cancels_without_refunding_time_or_limit() {
        let mut g = game();
        let source = field(&mut g, "BQ042", 0);
        g.batch3_entry_keywords("BQ042", &source);
        let attachment = g.make_card("JC048", 2);
        let target = attachment.id.clone();
        g.attachments.push(Attachment {
            card: attachment,
            host_id: g.regions[0].card.id.clone(),
        });
        act(
            &mut g,
            0,
            Action {
                card_id: Some(source.clone()),
                target_id: Some(target.clone()),
                cost_selected: Some(vec![source.clone()]),
                ..Action::new("activate")
            },
        );
        g.remove_dead(&target, RemovalCause::Sacrifice);
        g.drive().unwrap();
        top(&mut g);
        assert_eq!(g.board(&source).unwrap().1.time_markers, 0);
        assert!(g
            .turn_ability_usage
            .iter()
            .any(|u| u.source_instance == source && u.uses == 1));
        assert!(g
            .log
            .iter()
            .any(|entry| entry.text.contains("整个卡牌或能力效果取消")));
        restore(&mut g);
    }
}
