//! Prepared layouts followed by real paid Room actions, strict restore and journal replay.
use crate::{catalog, model::*, room::*, rules::*, unit_support as u};

use crate::unit_support::room::RoomTrace as Trace;

fn prepared(actor: usize, definition: &str) -> (Game, String, String) {
    let mut g = crate::jc029_tests::game(actor);
    for r in &mut g.regions {
        r.influence = [0; 2];
    }
    u::fund(&mut g, actor, "WM062", 4);
    let held = u::held(&mut g, "WM062", actor);
    let mut c = g.make_card(definition, actor);
    c.exhausted = actor % 2 == 1;
    let target = c.id.clone();
    g.regions[2].cards.push(c);
    (g, held, target)
}
fn play(t: &mut Trace, actor: usize, source: &str, target: &str) {
    let a = t.legal(actor, "play", source, Some(target), None);
    t.action(actor, a);
}
fn select(t: &mut Trace, actor: usize, destination: Option<usize>) {
    let choice_id = t.room.game.pending.as_ref().unwrap().choice.id.clone();
    t.action(
        actor,
        Action {
            choice_id: Some(choice_id),
            selected: Some(
                destination
                    .map(|r| vec![format!("region:{r}")])
                    .unwrap_or_default(),
            ),
            ..Action::new("choose")
        },
    );
}
fn successor(t: &Trace) -> Card {
    match &t.room.game.pending.as_ref().unwrap().resolution {
        ChoiceResolution::Frame {
            choice: FrameChoice::WM062AdjacentMove { hidden, .. },
            ..
        } => hidden.clone(),
        _ => panic!("WM062 successor choice missing"),
    }
}
#[test]
fn wm062_whole_print_and_closed_fast_definition() {
    let c = catalog::card("WM062");
    assert_eq!(
        (c.kind.as_str(), c.cost, c.color.as_str()),
        ("spell", 2, "黑")
    );
    assert_eq!(c.loyalty, ["黑色"]);
    assert_eq!(c.subtypes, ["阴谋"]);
    assert!(!c.unique);
    assert!(c.magic.is_empty());
    assert_eq!(c.permanent_icons, Icons::default());
    assert_eq!(c.temporary_icons, Icons::default());
    let d = crate::wm062::definition();
    assert_eq!(d.abilities[0].timing, Timing::Fast);
    for variant in 0..13 {
        let mut bad = d.clone();
        let a = &mut bad.abilities[0];
        match variant {
            0 => a.timing = Timing::Standard,
            1 => a.targets[0].relation = Relation::FriendlyTeam,
            2 => a.targets[0].subtype = None,
            3 => a.targets[0].kind = EntityKind::CharacterOrHidden,
            4 => a.targets[0].range = Range::SourceRegion,
            5 => a.play_only = false,
            6 => a.response_policy = ResponsePolicy::Immediate,
            7 => a.costs.push(Cost::ExhaustSource),
            8 => a.ops.clear(),
            9 => a.ops.push(Op::Draw {
                player: PlayerRef::Actor,
                count: 1,
                end: DeckEnd::Top,
            }),
            10 => a.event = Some(Event::Reveal),
            11 => a.per_turn_limit = Some(1),
            _ => a.targets[0].max = 2,
        }
    }
}
#[test]
fn wm062_paid_move_preserves_actual_successor_and_does_not_trigger_hidden_front_all_seats() {
    for (actor, name) in [
        (0, "move-seat0"),
        (1, "move-seat1"),
        (2, "move-seat2"),
        (3, "move-seat3"),
    ] {
        let (mut g, held, target) = prepared(actor, "JC087");
        // A same-print decoy must never be substituted for the chosen identity.
        let decoy = g.make_card("JC087", actor);
        let decoy_id = decoy.id.clone();
        g.regions[2].cards.push(decoy);
        let mut t = Trace::new(name, g);
        let assets = t.room.game.players[actor]
            .assets
            .iter()
            .filter(|c| c.exhausted)
            .count();
        play(&mut t, actor, &held, &target);
        assert_eq!(
            t.room.game.players[actor]
                .assets
                .iter()
                .filter(|c| c.exhausted)
                .count(),
            assets + 2
        );
        assert!(t.room.game.board(&target).is_some());
        t.finish();
        let h = successor(&t);
        assert_ne!(h.id, target);
        assert!(h.face_down);
        assert_eq!(h.exhausted, actor % 2 == 1);
        for seat in 0..4 {
            let view = t.room.game.view(seat);
            assert_eq!(view.pending_choice.is_some(), seat == actor);
            let hidden = view.regions[2]
                .characters
                .iter()
                .find(|c| c.instance_id == h.id)
                .unwrap();
            assert_eq!(hidden.card_id.is_some(), seat == actor);
        }
        // Nonadjacent slot and a foreign seat are strict no-op rejections.
        let choice = t.room.game.pending.as_ref().unwrap().choice.id.clone();
        t.command(
            (actor + 2) % 4,
            SessionAction::Game {
                action: Action {
                    choice_id: Some(choice.clone()),
                    selected: Some(vec!["region:1".into()]),
                    ..Action::new("choose")
                },
            },
            true,
        );
        t.command(
            actor,
            SessionAction::Game {
                action: Action {
                    choice_id: Some(choice.clone()),
                    selected: Some(vec!["region:4".into()]),
                    ..Action::new("choose")
                },
            },
            true,
        );
        select(&mut t, actor, Some(1));
        assert!(t.room.game.pending.is_none());
        assert!(t.room.game.stack.is_empty());
        assert_eq!(t.room.game.board(&h.id).unwrap().0, 1);
        assert_eq!(t.room.game.board(&decoy_id).unwrap().0, 2);
        assert!(t.room.game.board(&target).is_none());
        assert_eq!(
            t.room.game.players[actor]
                .graveyard
                .iter()
                .filter(|c| c.definition == "WM062")
                .count(),
            1
        );
        t.command(
            actor,
            SessionAction::Game {
                action: Action {
                    choice_id: Some(choice),
                    selected: Some(vec!["region:1".into()]),
                    ..Action::new("choose")
                },
            },
            true,
        );
    }
}
#[test]
fn wm062_departed_successor_or_replaced_destination_skips_only_the_move() {
    for replace_destination in [false, true] {
        let (g, held, target) = prepared(0, "JC087");
        let mut trace = Trace::new("stale-move", g);
        play(&mut trace, 0, &held, &target);
        trace.finish();
        let hidden = successor(&trace).id.clone();
        let g = &mut trace.room.game;
        let option = g.pending.as_ref().unwrap().choice.options[0].id.clone();
        let destination = option.strip_prefix("region:").unwrap().parse::<usize>().unwrap();
        let paid = g.resources(0);
        if replace_destination {
            let new_region = g.world.pop().unwrap();
            let previous = std::mem::replace(&mut g.regions[destination].card, new_region);
            g.world.push(previous);
        } else {
            g.return_hand(&hidden);
        }
        crate::unit_support::choose(g, vec![option]);
        assert!(g.board(&hidden).is_none_or(|(r, _)| r != destination));
        assert_eq!(g.resources(0), paid);
        assert!(g.pending.is_none());
    }
}

#[test]
fn wm062_decline_keeps_conceal_and_cleans_attachments_seals_markers_without_repaying() {
    let (mut g, held, target) = prepared(0, "JC094");
    let c = g.board_mut(&target).unwrap();
    c.damage = 1;
    c.wounds = 1;
    c.shield = 1;
    c.time_markers = 2;
    c.lock_markers = 3;
    c.exhausted = true;
    let attached = g.make_card("XQ47", 0);
    g.attachments.push(Attachment {
        card: attached,
        host_id: target.clone(),
    });
    let mut t = Trace::new("decline-cleanup", g);
    play(&mut t, 0, &held, &target);
    t.finish();
    let h = successor(&t);
    assert!(h.exhausted);
    assert_eq!(
        (h.damage, h.wounds, h.shield, h.time_markers, h.lock_markers),
        (0, 0, 0, 0, 0)
    );
    assert!(t.room.game.attachments.is_empty());
    let exhausted = t.room.game.players[0]
        .assets
        .iter()
        .filter(|c| c.exhausted)
        .count();
    select(&mut t, 0, None);
    assert_eq!(t.room.game.board(&h.id).unwrap().0, 2);
    assert_eq!(
        t.room.game.players[0]
            .assets
            .iter()
            .filter(|c| c.exhausted)
            .count(),
        exhausted
    );
    assert!(t.room.game.players[0]
        .graveyard
        .iter()
        .any(|c| c.definition == "XQ47"));
}
#[test]
fn wm062_controlled_foreign_criminal_returns_controller_but_actor_keeps_optional_move() {
    let (mut g, held, original) = prepared(0, "JC087");
    g.board_mut(&original).unwrap().owner = 1;
    g.board_mut(&original).unwrap().controller = 1;
    let embrace = g.make_card("JC036", 0);
    let attached_id = embrace.id.clone();
    g.attachments.push(Attachment {
        card: embrace,
        host_id: original.clone(),
    });
    g.add_control(
        &original,
        0,
        ControlLifetime::Attached {
            source_instance: attached_id,
        },
        SubtypeChange::HumanToVampire,
    );
    g.settle_controls();
    let mut t = Trace::new("controlled-foreign-successor", g);
    play(&mut t, 0, &held, &original);
    t.finish();
    let h = successor(&t);
    assert_eq!((h.owner, h.controller), (1, 1));
    assert!(t.room.game.view(0).pending_choice.is_some());
    assert!(t.room.game.view(1).pending_choice.is_none());
    let hidden = t.room.game.view(0).regions[2]
        .characters
        .iter()
        .find(|c| c.instance_id == h.id)
        .unwrap()
        .clone();
    assert!(hidden.card_id.is_none());
    select(&mut t, 0, Some(3));
    assert_eq!(t.room.game.board(&h.id).unwrap().0, 3);
    assert!(t.room.game.players[0]
        .graveyard
        .iter()
        .any(|c| c.definition == "JC036"));
}
#[test]
fn wm062_real_police_response_retires_target_and_cancels_whole_paid_transaction() {
    let (mut g, held, target) = prepared(0, "JC087");
    u::fund(&mut g, 1, "JC063", 2);
    let police = u::held(&mut g, "JC063", 1);
    let mut t = Trace::new("target-concealed-response", g);
    play(&mut t, 0, &held, &target);
    let a = t
        .room
        .game
        .legal_actions(1)
        .into_iter()
        .find(|a| {
            a.action.card_id.as_deref() == Some(&police)
                && a.action.option.as_deref() == Some("hide")
                && a.action.target_id.as_deref() == Some(&target)
        })
        .unwrap()
        .action;
    t.action(1, a);
    t.finish();
    assert!(t.room.game.pending.is_none());
    assert!(t.room.game.board(&target).is_none());
    assert_eq!(
        t.room.game.regions[2]
            .cards
            .iter()
            .filter(|c| c.face_down)
            .count(),
        1
    );
    assert!(t.room.game.players[0]
        .graveyard
        .iter()
        .any(|c| c.definition == "WM062"));
}
#[test]
fn wm062_real_bounce_response_cancels_without_concealing_a_substitute() {
    let (mut g, held, target) = prepared(0, "JZ24");
    u::fund(&mut g, 1, "JC006", 2);
    let bounce = u::held(&mut g, "JC006", 1);
    let decoy = g.make_card("JZ24", 0);
    let decoy_id = decoy.id.clone();
    g.regions[1].cards.push(decoy);
    let mut t = Trace::new("target-bounced-response", g);
    play(&mut t, 0, &held, &target);
    let a = t.legal(1, "play", &bounce, Some(&target), None);
    t.action(1, a);
    t.finish();
    assert!(t.room.game.pending.is_none());
    assert!(t.room.game.board(&target).is_none());
    assert!(!t.room.game.board(&decoy_id).unwrap().1.face_down);
    assert!(t.room.game.players[0]
        .hand
        .iter()
        .any(|c| c.definition == "JZ24"));
}
#[test]
fn wm062_pause_resume_preserves_paid_pending_successor_and_rejects_moves_while_paused() {
    let (g, held, target) = prepared(0, "JC087");
    let mut t = Trace::new("pause-successor-resume", g);
    play(&mut t, 0, &held, &target);
    t.finish();
    let h = successor(&t);
    let choice = t.room.game.pending.as_ref().unwrap().choice.id.clone();
    t.command(0, SessionAction::PauseRoom, false);
    t.command(
        0,
        SessionAction::Game {
            action: Action {
                choice_id: Some(choice.clone()),
                selected: Some(vec!["region:3".into()]),
                ..Action::new("choose")
            },
        },
        true,
    );
    t.command(0, SessionAction::ResumeRoom, false);
    assert_eq!(t.room.game.pending.as_ref().unwrap().choice.id, choice);
    assert_eq!(successor(&t).id, h.id);
    select(&mut t, 0, Some(3));
    assert_eq!(t.room.game.board(&h.id).unwrap().0, 3);
}
#[test]
fn wm062_fast_in_end_window_and_no_destination_still_completes_conceal() {
    let (mut g, held, target) = prepared(0, "JC087");
    g.begin_window(Window::End);
    let mut t = Trace::new("fast-end-window", g);
    play(&mut t, 0, &held, &target);
    t.finish();
    select(&mut t, 0, None);
    let (mut g, held, target) = prepared(0, "JC087");
    g.world.clear();
    for (r, v) in g.regions.iter_mut().enumerate() {
        if r != 2 {
            v.vacant = true;
            v.influence = [0; 2];
            v.skip = false;
        }
    }
    let mut t = Trace::new("no-adjacent-destination", g);
    play(&mut t, 0, &held, &target);
    t.finish();
    assert!(t.room.game.pending.is_none());
    assert!(t.room.game.board(&target).is_none());
    assert!(t.room.game.regions[2].cards[0].face_down);
}
#[test]
fn wm062_rejects_teammate_enemy_hidden_noncriminal_and_premature_destination() {
    let (mut g, held, target) = prepared(0, "JC087");
    let mut invalid = vec![];
    for (id, owner, hidden) in [
        ("JC087", 1, false),
        ("JC087", 2, false),
        ("JC087", 0, true),
        ("JC125", 0, false),
    ] {
        let mut c = g.make_card(id, owner);
        c.face_down = hidden;
        invalid.push(c.id.clone());
        g.regions[2].cards.push(c);
    }
    let mut t = Trace::new("invalid-target-and-payload", g);
    for id in invalid {
        t.command(
            0,
            SessionAction::Game {
                action: Action {
                    card_id: Some(held.clone()),
                    target_id: Some(id),
                    ..Action::new("play")
                },
            },
            true,
        );
    }
    t.command(
        0,
        SessionAction::Game {
            action: Action {
                card_id: Some(held.clone()),
                target_id: Some(target.clone()),
                region: Some(1),
                ..Action::new("play")
            },
        },
        true,
    );
    play(&mut t, 0, &held, &target);
    t.finish();
    select(&mut t, 0, None);
}
#[test]
fn wm062_duel_uses_existing_adjacency_and_preserves_exhaustion() {
    let mut g = Game::new(
        "duel".into(),
        "LOCAL".into(),
        "duel".into(),
        "P0".into(),
        "watchers".into(),
        9,
    )
    .unwrap();
    g.join("P1".into(), "watchers".into()).unwrap();
    for p in &mut g.players {
        p.ready = true;
    }
    g.apply(0, Action::new("start")).unwrap();
    while let Some(p) = g.pending.clone() {
        g.apply(
            p.seat,
            Action {
                choice_id: Some(p.choice.id),
                selected: Some(vec![]),
                ..Action::new("choose")
            },
        )
        .unwrap();
    }
    for p in &mut g.players {
        p.hand.clear();
        p.assets.clear();
    }
    for r in &mut g.regions {
        r.cards.clear();
        r.influence = [0; 2];
    }
    g.begin_window(Window::Action(0));
    u::fund(&mut g, 0, "WM062", 2);
    let held = u::held(&mut g, "WM062", 0);
    let mut c = g.make_card("JC087", 0);
    c.exhausted = true;
    let target = c.id.clone();
    g.regions[0].cards.push(c);
    let mut t = Trace::new("duel-adjacent-move", g);
    play(&mut t, 0, &held, &target);
    t.finish();
    let h = successor(&t);
    select(&mut t, 0, Some(2));
    assert_eq!(t.room.game.board(&h.id).unwrap().0, 2);
    assert!(t.room.game.board(&h.id).unwrap().1.exhausted);
}

#[test]
fn wm062_last_other_criminal_defense_loss_settles_before_optional_move() {
    let (mut g, held, target) = prepared(0, "JC087");
    let mut robber = g.make_card("JZ48", 0);
    robber.damage = 1;
    let robber_id = robber.id.clone();
    g.regions[2].cards.push(robber);
    assert_eq!(g.defense(g.board(&robber_id).unwrap().1, 2), 2);
    let mut t = Trace::new("last-criminal-defense-loss", g);
    play(&mut t, 0, &held, &target);
    t.finish();
    let hidden = successor(&t);
    assert!(
        t.room.game.board(&robber_id).is_none(),
        "潜伏已完成，失去防御加成的致命角色不能留到可选移动后才清理"
    );
    assert!(t.room.game.players[0]
        .graveyard
        .iter()
        .any(|c| c.definition == "JZ48"));
    select(&mut t, 0, Some(1));
    assert_eq!(t.room.game.board(&hidden.id).unwrap().0, 1);
}


trait Scenario {
    fn new(name: &'static str, g: Game) -> Self;
}

impl Scenario for Trace {
    fn new(name: &'static str, g: Game) -> Self {
        Self::for_layout(name, g, "620000000000000000000001", "wm062")
    }
}
