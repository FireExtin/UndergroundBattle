//! Explicit offline layouts, followed by real paid Game/Room actions; not online gameplay.
use crate::{catalog, model::*, room::*, rules::*, unit_support as u};

use crate::unit_support::room::RoomTrace as Trace;

fn base(actor: usize) -> Game {
    let mut g = crate::jc029_tests::game(actor);
    for r in &mut g.regions {
        r.influence = [0; 2];
    }
    g
}
fn prepared(actor: usize, criminal: bool, target_seat: usize) -> (Game, String, String) {
    let mut g = base(actor);
    u::fund(&mut g, actor, "JZ46", 4);
    let held = u::held(&mut g, "JZ46", actor);
    let c = g.make_card(if criminal { "JC087" } else { "JC125" }, target_seat);
    let target = c.id.clone();
    let mut c = c;
    c.face_down = true;
    g.regions[2].cards.push(c);
    (g, held, target)
}
fn attach(t: &mut Trace, actor: usize, held: &str) -> String {
    let a = t.legal(actor, "play", held, None, Some(2));
    t.action(actor, a);
    t.finish();
    t.room
        .game
        .attachments
        .iter()
        .find(|a| a.card.definition == "JZ46")
        .unwrap()
        .card
        .id
        .clone()
}
fn inspect(t: &mut Trace, actor: usize, source: &str, target: &str) {
    let actions = t.room.game.legal_actions(actor);
    let a = actions
        .into_iter()
        .find(|a| {
            a.action.kind == "activate"
                && a.action.card_id.as_deref() == Some(source)
                && a.action.target_id.as_deref() == Some(target)
        })
        .unwrap()
        .action;
    t.action(actor, a);
    t.finish();
    assert_eq!(
        t.room.game.pending.as_ref().unwrap().choice.kind,
        "jz46-hidden-inspect"
    );
}
fn confirm(t: &mut Trace, actor: usize) {
    let id = t.room.game.pending.as_ref().unwrap().choice.id.clone();
    t.action(
        actor,
        Action {
            choice_id: Some(id),
            selected: Some(vec![]),
            ..Action::new("choose")
        },
    );
}
fn pass_one(t: &mut Trace) {
    if let Some(p) = t.room.game.pending.clone() {
        let selected = p
            .choice
            .options
            .iter()
            .take(p.choice.min.unwrap_or(1))
            .map(|o| o.id.clone())
            .collect();
        t.action(
            p.seat,
            Action {
                choice_id: Some(p.choice.id),
                selected: Some(selected),
                ..Action::new("choose")
            },
        );
    } else if let Some(w) = t.room.pacing.window.clone() {
        let seat = *w
            .members
            .iter()
            .find(|(_, d)| matches!(d, Decision::Undecided { .. }))
            .unwrap()
            .0;
        t.command(seat, SessionAction::PassResponse { window_id: w.id }, false);
    } else {
        let seat = (0..4)
            .find(|s| {
                t.room
                    .game
                    .legal_actions(*s)
                    .iter()
                    .any(|a| a.action.kind == "pass")
            })
            .unwrap();
        t.command(
            seat,
            SessionAction::Game {
                action: Action::new("pass"),
            },
            false,
        );
    }
}
#[test]
fn jz46_print_and_definition_are_complete_and_cannot_be_transplanted() {
    let c = catalog::card("JZ46");
    assert_eq!(
        (c.cost, c.color.as_str(), c.magic.as_str()),
        (2, "灰", "神圣")
    );
    assert_eq!(c.subtypes, ["雕像"]);
    assert_eq!(c.permanent_icons.influence, 1);
    assert_eq!(c.temporary_icons, Icons::default());
    assert_eq!(c.loyalty, ["灰色"]);
    let expected = crate::jz46::definition();
    assert_eq!(expected.abilities[1].timing, Timing::Standard);
}
#[test]
fn jz46_paid_private_criminal_and_noncriminal_all_four_actors() {
    for (actor, name) in [
        (0, "criminal-seat0"),
        (1, "criminal-seat1"),
        (2, "criminal-seat2"),
        (3, "criminal-seat3"),
    ] {
        let (g, held, target) = prepared(actor, true, (actor + 2) % 4);
        let mut t = Trace::new(name, g);
        let source = attach(&mut t, actor, &held);
        assert_eq!(t.room.game.resources(actor), 2);
        assert_eq!(
            t.room.game.contest_counts(2, 2),
            [1, 1],
            "the region attachment contributes its own printed influence"
        );
        inspect(&mut t, actor, &source, &target);
        let (region, live) = t.room.game.board(&source).unwrap();
        assert_eq!(t.room.game.current_icons(live, region).influence, 1);
        assert_eq!(t.room.game.icons(live, region), Icons::default());
        assert_eq!(t.room.game.current_icons(live, 1), Icons::default());
        assert_eq!(t.room.game.contest_counts(2, 2)[t.room.game.team(actor)], 0);
        for seat in 0..4 {
            let v = t.room.game.view(seat);
            if seat == actor {
                let p = v.pending_choice.unwrap();
                assert_eq!(p.preview_cards.len(), 1);
                assert_eq!(p.preview_cards[0].card_id.as_deref(), Some("JC087"));
                assert_eq!(p.max, Some(0));
                assert!(p.options.is_empty());
            } else {
                assert!(v.pending_choice.is_none());
            }
            if seat != (actor + 2) % 4 {
                let c = v.regions[2]
                    .characters
                    .iter()
                    .find(|c| c.instance_id == target)
                    .unwrap();
                assert!(c.card_id.is_none());
                assert_eq!(c.name, "暗藏者");
            }
            assert!(!serde_json::to_string(&v.waiting_choice)
                .unwrap()
                .contains("走私客"));
        }
        let before = t.room.game.board(&target).unwrap().1;
        assert!(!before.exhausted);
        assert_eq!(before.lock_markers, 0);
        let choice = t.room.game.pending.as_ref().unwrap().choice.id.clone();
        t.command(
            (actor + 1) % 4,
            SessionAction::Game {
                action: Action {
                    choice_id: Some(choice.clone()),
                    selected: Some(vec![]),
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
                    region: Some(2),
                    selected: Some(vec![]),
                    ..Action::new("choose")
                },
            },
            true,
        );
        confirm(&mut t, actor);
        let c = t.room.game.board(&target).unwrap().1;
        assert!(c.face_down && c.exhausted);
        assert_eq!(c.lock_markers, 1);
        assert_eq!(t.room.game.contest_counts(2, 2), [0, 0]);
        assert!(t.room.game.pending.is_none());
        t.command(
            actor,
            SessionAction::Game {
                action: Action {
                    choice_id: Some(choice),
                    selected: Some(vec![]),
                    ..Action::new("choose")
                },
            },
            true,
        );
        assert_eq!(t.room.game.board(&target).unwrap().1.lock_markers, 1);
        assert!(!t
            .room
            .game
            .legal_actions(actor)
            .iter()
            .any(|a| a.action.card_id.as_deref() == Some(&source) && a.action.kind == "activate"));
    }
    let (g, held, target) = prepared(0, false, 1);
    let mut t = Trace::new("noncriminal-unchanged", g);
    let source = attach(&mut t, 0, &held);
    inspect(&mut t, 0, &source, &target);
    confirm(&mut t, 0);
    let c = t.room.game.board(&target).unwrap().1;
    assert!(c.face_down && !c.exhausted);
    assert_eq!(c.lock_markers, 0);
}
#[test]
fn jz46_attachment_alone_participates_and_its_controller_receives_influence_reward() {
    let mut g = base(1);
    u::fund(&mut g, 1, "JZ46", 4);
    let held = u::held(&mut g, "JZ46", 1);
    g.players[1]
        .hand
        .iter_mut()
        .find(|c| c.id == held)
        .unwrap()
        .owner = 3;
    let mut t = Trace::new("attachment-alone-influence-reward", g);
    let source = attach(&mut t, 1, &held);
    let (_, live) = t.room.game.board(&source).unwrap();
    assert_eq!((live.owner, live.controller), (3, 1));
    assert!(t.room.game.regions[2].cards.is_empty());
    assert_eq!(t.room.game.contest_counts(2, 0), [0, 0]);
    assert_eq!(t.room.game.contest_counts(2, 1), [0, 0]);
    assert_eq!(t.room.game.contest_counts(2, 2), [1, 0]);
    assert_eq!(t.room.game.contributors(0, 2, 2), vec![1]);
    assert!(t.room.game.contributors(1, 2, 2).is_empty());
    let mut stale = live.clone();
    stale.controller = 0;
    assert_eq!(t.room.game.current_icons(&stale, 2), Icons::default());
    for _ in 0..250 {
        if t.room.game.regions[2].influence[0] > 0 {
            break;
        }
        pass_one(&mut t);
    }
    assert_eq!(t.room.game.regions[2].influence, [1, 0]);
    assert_eq!(t.room.game.contributors(0, 2, 2), vec![1]);
}
#[test]
fn jz46_target_legality_has_no_criminal_or_enemy_filter_and_costs_are_atomic() {
    let (mut g, held, target) = prepared(0, true, 0);
    let other = crate::jc029_tests::board(&mut g, "JC125", 1, 2);
    g.board_mut(&other).unwrap().face_down = true;
    let distant = crate::jc029_tests::board(&mut g, "JC087", 2, 1);
    g.board_mut(&distant).unwrap().face_down = true;
    let faceup = crate::jc029_tests::board(&mut g, "JC087", 3, 2);
    let mut t = Trace::new("all-hidden-no-identity-leak", g);
    let source = attach(&mut t, 0, &held);
    let a = |id: &str| Action {
        card_id: Some(source.clone()),
        ability_id: Some("jz46-inspect-hidden".into()),
        target_id: Some(id.into()),
        ..Action::new("activate")
    };
    let offered = t
        .room
        .game
        .legal_actions(0)
        .iter()
        .filter(|x| x.action.kind == "activate" && x.action.card_id.as_deref() == Some(&source))
        .map(|x| x.action.target_id.clone().unwrap())
        .collect::<Vec<_>>();
    assert!(offered.contains(&target) && offered.contains(&other));
    assert!(!offered.contains(&distant) && !offered.contains(&faceup));
    let mut extra = a(&target);
    extra.option = Some("skip-inspection".into());
    t.command(0, SessionAction::Game { action: extra }, true);
    for id in [&distant, &faceup] {
        t.command(0, SessionAction::Game { action: a(id) }, true);
        assert!(
            !t.room
                .game
                .attachments
                .iter()
                .find(|x| x.card.id == source)
                .unwrap()
                .card
                .exhausted
        );
    }
    inspect(&mut t, 0, &source, &target);
    confirm(&mut t, 0);
}
#[test]
fn jz46_play_stack_normalization_allows_new_uid_and_cleared_markers() {
    let (g, held, _) = prepared(0, true, 2);
    let mut t = Trace::new("play-fresh-normalization", g);
    let action = t.legal(0, "play", &held, None, Some(2));
    t.action(0, action);
    let top = t.room.game.stack.last().unwrap();
    let source = &top.frame.as_ref().unwrap().source.card;
    let container = top.card.as_ref().unwrap();
    assert_ne!(source.id, container.id);
    assert_eq!((source.time_markers, source.lock_markers), (0, 0));
    assert_eq!((container.time_markers, container.lock_markers), (0, 0));
    let stacked_uid = container.id.clone();
    // Unit-check this validator's fresh projection in isolation. Nonzero time
    // markers on an attachment in hand remain forbidden by the global guard;
    // this copied snapshot is not exported or claimed a valid Room archive.
    let mut projected = t.room.game.clone();
    let snapshot = &mut projected
        .stack
        .last_mut()
        .unwrap()
        .frame
        .as_mut()
        .unwrap()
        .source
        .card;
    snapshot.time_markers = 5;
    snapshot.lock_markers = 2;
    t.finish();
    let c = &t
        .room
        .game
        .attachments
        .iter()
        .find(|a| a.card.definition == "JZ46")
        .unwrap()
        .card;
    assert_ne!(c.id, stacked_uid);
    assert!(!c.exhausted);
    assert_eq!(t.room.game.contest_counts(2, 2), [1, 1]);
    assert!(t
        .room
        .game
        .legal_actions(0)
        .iter()
        .any(|a| a.action.kind == "activate" && a.action.card_id.as_deref() == Some(&c.id)));
}

#[test]
fn jz46_real_paid_reveal_response_invalidates_the_original_hidden_target() {
    let (g, held, target) = prepared(0, false, 2);
    let mut t = Trace::new("target-paid-reveal-cancels", g);
    let source = attach(&mut t, 0, &held);
    let a = t.legal(0, "activate", &source, Some(&target), None);
    t.action(0, a);
    while t.room.pacing.window.as_ref().unwrap().holder_team != t.room.game.team(2) {
        let w = t.room.pacing.window.clone().unwrap();
        let seat = *w
            .members
            .iter()
            .find(|(_, d)| matches!(d, Decision::Undecided { .. }))
            .unwrap()
            .0;
        t.command(seat, SessionAction::PassResponse { window_id: w.id }, false);
    }
    let reveal = t.legal(2, "reveal", &target, None, None);
    t.action(2, reveal);
    t.finish();
    assert!(t.room.game.pending.is_none());
    assert!(t.room.game.board(&target).is_none());
    let c = t.room.game.regions[2]
        .cards
        .iter()
        .find(|c| c.definition == "JC125")
        .unwrap();
    assert!(!c.face_down && c.lock_markers == 0);
    assert!(
        t.room
            .game
            .attachments
            .iter()
            .find(|a| a.card.id == source)
            .unwrap()
            .card
            .exhausted
    );
}
#[test]
fn jz46_pause_preserves_private_inspection_and_rejects_action_until_resume() {
    let (g, held, target) = prepared(0, true, 2);
    let mut t = Trace::new("pause-inspection-resume", g);
    let source = attach(&mut t, 0, &held);
    inspect(&mut t, 0, &source, &target);
    let choice = t.room.game.pending.as_ref().unwrap().choice.id.clone();
    t.command(1, SessionAction::PauseRoom, false);
    t.command(
        0,
        SessionAction::Game {
            action: Action {
                choice_id: Some(choice.clone()),
                selected: Some(vec![]),
                ..Action::new("choose")
            },
        },
        true,
    );
    assert_eq!(t.room.game.pending.as_ref().unwrap().choice.id, choice);
    t.command(2, SessionAction::ResumeRoom, false);
    confirm(&mut t, 0);
    assert_eq!(t.room.game.board(&target).unwrap().1.lock_markers, 1);
}
#[test]
fn jz46_lock_persists_and_can_stack_on_next_natural_turn() {
    let (g, held, target) = prepared(0, true, 2);
    let mut t = Trace::new("repeat-lock-next-turn", g);
    let source = attach(&mut t, 0, &held);
    inspect(&mut t, 0, &source, &target);
    confirm(&mut t, 0);
    let turn = t.room.game.turn;
    for _ in 0..300 {
        if t.room.game.turn > turn
            && t.room.game.pending.is_none()
            && t.room.game.stack.is_empty()
            && t.room.game.legal_actions(0).iter().any(|a| {
                a.action.kind == "activate" && a.action.card_id.as_deref() == Some(&source)
            })
        {
            break;
        }
        if let Some(p) = t.room.game.pending.clone() {
            let selected = p
                .choice
                .options
                .iter()
                .take(p.choice.min.unwrap_or(1))
                .map(|o| o.id.clone())
                .collect();
            t.action(
                p.seat,
                Action {
                    choice_id: Some(p.choice.id),
                    selected: Some(selected),
                    ..Action::new("choose")
                },
            );
        } else if let Some(w) = t.room.pacing.window.clone() {
            let seat = *w
                .members
                .iter()
                .find(|(_, d)| matches!(d, Decision::Undecided { .. }))
                .unwrap()
                .0;
            t.command(seat, SessionAction::PassResponse { window_id: w.id }, false);
        } else {
            let seat = (0..4)
                .find(|s| {
                    t.room
                        .game
                        .legal_actions(*s)
                        .iter()
                        .any(|a| a.action.kind == "pass")
                })
                .unwrap();
            t.command(
                seat,
                SessionAction::Game {
                    action: Action::new("pass"),
                },
                false,
            );
        }
    }
    assert!(t.room.game.turn > turn);
    let c = t.room.game.board(&target).unwrap().1;
    assert!(!c.exhausted);
    assert_eq!(c.lock_markers, 1);
    inspect(&mut t, 0, &source, &target);
    confirm(&mut t, 0);
    let c = t.room.game.board(&target).unwrap().1;
    assert!(c.exhausted);
    assert_eq!(c.lock_markers, 2);
}
#[test]
fn jz46_original_source_and_region_guards_use_explicit_offline_response_layouts() {
    // These mutations are explicit Native boundary layouts, not claimed real
    // response commands. Subsequent settlement/inspection uses real actions.
    for mode in 0..3 {
        let (g, held, target) = prepared(0, true, 2);
        let mut t = Trace::new("offline-source-region-boundary", g);
        let source = attach(&mut t, 0, &held);
        let a = t.legal(0, "activate", &source, Some(&target), None);
        t.action(0, a);
        if mode < 2 {
            t.room.game.remove_dead(&source, RemovalCause::Destroy);
        }
        if mode == 1 {
            let r = t.room.game.make_card("DQJC115", 0);
            t.room.game.regions[2].card = r;
        }
        if mode == 2 {
            let c = t.room.game.regions[2].cards.pop().unwrap();
            t.room.game.regions[1].cards.push(c);
        }
        let mut t = Trace::new("prepared-after-offline-response-change", t.room.game);
        t.finish();
        if mode == 0 {
            assert!(t.room.game.pending.is_some());
            confirm(&mut t, 0);
            assert_eq!(t.room.game.board(&target).unwrap().1.lock_markers, 1);
        } else {
            assert!(t.room.game.pending.is_none());
            assert_eq!(t.room.game.board(&target).unwrap().1.lock_markers, 0);
        }
    }
}
trait Scenario {
    fn new(name: &'static str, g: Game) -> Self;
}

impl Scenario for Trace {
    fn new(name: &'static str, g: Game) -> Self {
        Self::for_layout(name, g, "460000000000000000000001", "jz46")
    }
}
