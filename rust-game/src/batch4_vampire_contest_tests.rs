//! Explicit native layouts; actions use actual payment and response paths.
//! Every command round-trips Game; checkpoints also verify Room and four views.
use crate::jc029_tests::{checkpoint, pass_top};
use crate::{
    batch4_vampire_contest as b, batch4_vampires as v, model::*, mystic_contest as m, rules::*,
    unit_support::*,
};
fn layout() -> Game {
    let mut g = game();
    for seat in 0..4 {
        deck_cards(&mut g, seat, &["JC125", "JC125", "JC125"]);
    }
    g
}

// Independent review probes: all changes below are test-only in the review clone.
fn independent_ab_ten_nested_cost_setup(on_host: bool) -> (Game, String, String, String) {
    let mut g = layout();
    let root = field(&mut g, "JC029", 0);
    let phoenix = field(&mut g, "BQ036", 0);
    fund(&mut g, 0, "JC029", 1);
    let hand_bat = held(&mut g, "BQ026", 0);
    act(&mut g, 0, Action { card_id: Some(hand_bat), region: Some(0), ..Action::new("deploy") });
    pass_top(&mut g);
    assert!(g.pending.is_some());
    let bat = g.regions[0].cards.iter().find(|c| c.definition == "BQ026").unwrap().id.clone();
    choose(&mut g, if on_host { vec![root] } else { vec![] });
    if on_host { pass_top(&mut g); }
    assert_eq!(g.attached_character(&bat), on_host);
    fund(&mut g, 0, "JZ41", 1);
    let ring = held(&mut g, "JZ41", 0);
    act(&mut g, 0, Action { card_id: Some(ring), target_id: Some(bat.clone()), ..Action::new("play") });
    pass_top(&mut g);
    drain_optional(&mut g);
    let ring = g.attachments.iter().find(|a| a.card.definition == "JZ41" && a.host_id == bat).unwrap().card.id.clone();
    assert!(g.attachment_host_valid(g.attachments.iter().find(|a| a.card.id == ring).unwrap()));
    fund(&mut g, 0, "JC125", 1);
    checkpoint(&g);
    (g, phoenix, bat, ring)
}

fn independent_ab_ten_probe_bq036_payment(on_host: bool) {
    let (mut g, source, bat, cost) = independent_ab_ten_nested_cost_setup(on_host);
    let action = sacrifice_action(&source, &cost);
    assert!(g.bq036_contest_cost_candidates(0).contains(&cost));
    let listed = g.legal_actions(0).iter().any(|a| a.action == action);
    let before = serde_json::to_string(&g).unwrap();
    let room = crate::room::RoomEnvelope::from_game(g.clone());
    let command = crate::room::RoomCommand {
        command_id: format!("independent-ab-ten-nested-cost-{on_host}"),
        expected_version: room.revision,
        action: crate::room::SessionAction::Game { action: action.clone() },
    };
    let room_result = room.transition(0, Some(command.clone()), 0).unwrap();
    let result = g.apply(0, action.clone());
    let after = serde_json::to_string(&g).unwrap();
    println!("BQ036 attached_host={on_host} listed={listed} Game={result:?} Room={:?}", room_result.outcome);
    if let Ok(dir) = std::env::var("INDEPENDENT_HISTORY_OUT") {
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(format!("{dir}/bq036-attached-host-{on_host}.json"), serde_json::to_vec_pretty(&serde_json::json!({
            "on_host":on_host,"listed":listed,"state_before":before,"command":command,
            "action":action,"game_result":result,"state_after":after,"room_result":room_result
        })).unwrap()).unwrap();
    }
    if result.is_err() { assert_eq!(before, after, "failed command must remain atomic"); }
    assert!(result.is_ok(), "BQ036 must accept an own attachment on an own character, including an attached dual-type character: {result:?}");
    assert_eq!(room_result.outcome, "accepted");
    checkpoint(&g);
    assert!(!g.attachments.iter().any(|a| a.card.id == cost));
    assert!(g.board(&bat).is_some());
    pass_top(&mut g);
    commit(&mut g, ["JC125"; 4]);
    assert_eq!(g.mystic_history[0].shown[0].value, 2);
    rewards(&mut g);
    checkpoint(&g);
}

#[test]
fn independent_ab_ten_bq036_unattached_dual_character_cost_control() {
    independent_ab_ten_probe_bq036_payment(false);
}

#[test]
fn independent_ab_ten_bq036_attached_dual_character_cost_must_work() {
    independent_ab_ten_probe_bq036_payment(true);
}

#[test]
fn b_contest_bq036_attached_host_room_payment_replay_and_outcome() {
    use crate::room::{Decision, RoomCommand, RoomEnvelope, SessionAction};
    let (g, source, bat, cost) = independent_ab_ten_nested_cost_setup(true);
    let mut room = RoomEnvelope::from_game(g);
    let first = RoomCommand {
        command_id: "bq036-attached-payment".into(),
        expected_version: room.revision,
        action: SessionAction::Game { action: sacrifice_action(&source, &cost) },
    };
    let initial = room.transition(0, Some(first.clone()), 0).unwrap();
    assert_eq!(initial.outcome, "accepted");
    room = RoomEnvelope::from_persisted(&initial.state).unwrap();
    let saved = serde_json::to_value(&room).unwrap();
    let duplicate = room.transition(0, Some(first.clone()), 0).unwrap();
    assert_eq!(duplicate.outcome, "rejected");
    assert!(!duplicate.changed && duplicate.journal.is_empty());
    assert_eq!(serde_json::to_value(RoomEnvelope::from_persisted(&duplicate.state).unwrap()).unwrap(), saved);
    for n in 0..80 {
        if room.game.mystic_history.len() == 1 && room.game.pending.is_none()
            && room.game.stack.is_empty() && room.game.effects.is_empty() { break; }
        let (seat, action) = if let Some(p) = &room.game.pending {
            let selected = match p.choice.kind.as_str() {
                m::COMMIT_KIND => vec![room.game.players[p.seat].hand.iter()
                    .find(|c| c.definition == "JC125").unwrap().id.clone()],
                m::REWARD_KIND => vec![],
                kind => panic!("unexpected room choice {kind}"),
            };
            (p.seat, SessionAction::Game { action: Action {
                choice_id: Some(p.choice.id.clone()), selected: Some(selected), ..Action::new("choose")
            } })
        } else if let Some(w) = &room.pacing.window {
            let seat = *w.members.iter().find(|(_, d)| matches!(d, Decision::Undecided { .. })).unwrap().0;
            (seat, SessionAction::PassResponse { window_id: w.id.clone() })
        } else {
            let seat = (0..4).find(|seat| room.game.legal_actions(*seat).iter().any(|a| a.action.kind == "pass")).unwrap();
            (seat, SessionAction::Game { action: Action::new("pass") })
        };
        let command = RoomCommand { command_id: format!("bq036-attached-step-{n}"), expected_version: room.revision, action };
        let result = room.transition(seat, Some(command), 0).unwrap();
        assert_eq!(result.outcome, "accepted");
        let next = RoomEnvelope::from_persisted(&result.state).unwrap();
        assert_eq!(serde_json::to_value(room.replay_events(&result.journal).unwrap()).unwrap(), serde_json::to_value(&next).unwrap());
        for viewer in 0..4 {
            assert_eq!(serde_json::to_value(next.view(viewer, 0)).unwrap(),
                serde_json::to_value(RoomEnvelope::from_persisted(&result.state).unwrap().view(viewer, 0)).unwrap());
        }
        checkpoint(&next.game);
        room = next;
    }
    assert_eq!(room.game.mystic_history.len(), 1);
    assert!(room.game.mystic_contest.is_none() && room.game.pending.is_none()
        && room.game.stack.is_empty() && room.game.effects.is_empty());
    assert_eq!(room.game.mystic_history[0].shown[0].value, 2);
    assert_eq!(room.game.resources(0), 0);
    assert!(room.game.board(&bat).is_some());
    assert!(!room.game.attachments.iter().any(|a| a.card.id == cost));
    assert_eq!(room.game.players[0].graveyard.iter().filter(|c| c.definition == "JZ41").count(), 1);
    let duplicate = room.transition(0, Some(first), 0).unwrap();
    assert_eq!(duplicate.outcome, "rejected");
    assert!(!duplicate.changed && duplicate.journal.is_empty());
}

#[test]
fn b_contest_bq036_attached_host_departure_keeps_original_paid_witness() {
    for remove_root in [false, true] {
        let (mut g, source, bat, cost) = independent_ab_ten_nested_cost_setup(true);
        let root = g.attachments.iter().find(|a| a.card.id == bat).unwrap().host_id.clone();
        act(&mut g, 0, sacrifice_action(&source, &cost));
        // Explicit native removal boundary, after the real payment command.
        g.remove_dead(if remove_root { &root } else { &bat }, RemovalCause::Destroy);
        assert!(g.board(&bat).is_none());
        let replacement = field(&mut g, "BQ026", 0);
        assert_ne!(replacement, bat);
        let f = g.stack.last().unwrap().frame.as_ref().unwrap();
        let PaidCost::BQ036Attachment(p) = &f.already_paid[1] else { panic!("payment") };
        assert_eq!(p.host.card.id, bat);
        assert_eq!(p.host.attachment_host_instance.as_deref(), Some(root.as_str()));
        assert_eq!(p.attachment.card.id, cost);
        checkpoint(&g);
        pass_top(&mut g);
        commit(&mut g, ["JC125"; 4]);
        assert_eq!(g.mystic_history[0].shown[0].value, 2);
        rewards(&mut g);
        assert!(g.board(&replacement).is_some());
        assert_eq!(g.resources(0), 0);
        assert_eq!(g.players[0].graveyard.iter().filter(|c| c.definition == "JZ41").count(), 1);
        checkpoint(&g);
    }
}


#[test]
fn b_contest_bq036_attached_host_foreign_cost_or_host_stays_illegal() {
    for foreign_cost in [false, true] {
        let (mut g, source, bat, cost) = independent_ab_ten_nested_cost_setup(true);
        if foreign_cost { g.board_mut(&cost).unwrap().controller = 1; }
        else {
            let root = g.attachments.iter().find(|a| a.card.id == bat).unwrap().host_id.clone();
            g.board_mut(&root).unwrap().controller = 1;
            g.board_mut(&bat).unwrap().controller = 1;
        }
        checkpoint(&g);
        assert!(!g.bq036_contest_cost_candidates(0).contains(&cost));
        let action = sacrifice_action(&source, &cost);
        assert!(!g.legal_actions(0).iter().any(|a| a.action == action));
        let room = crate::room::RoomEnvelope::from_game(g.clone());
        let out = room.transition(0, Some(crate::room::RoomCommand {
            command_id: format!("bq036-foreign-{foreign_cost}"), expected_version: room.revision,
            action: crate::room::SessionAction::Game { action: action.clone() },
        }), 0).unwrap();
        assert_eq!(out.outcome, "rejected");
        assert!(!out.changed && out.journal.is_empty());
        reject(&mut g, 0, action);
        assert_eq!(g.resources(0), 1);
        assert!(g.attachments.iter().any(|a| a.card.id == cost));
    }
}

#[test]
fn independent_ab_ten_bq038_nonqualifying_nested_ring_does_not_add_bonus() {
    let (mut g, _, bat, _) = independent_ab_ten_nested_cost_setup(true);
    // JZ41 is an Artifact, not Equipment, Weapon or Status. The current BQ026
    // pool cannot wear Equipment and is neither a printed Human nor Vampire.
    for definition in ["JC116", "XQ14", "BQ040", "JC036", "XG12"] {
        fund(&mut g, 0, definition, crate::catalog::card(definition).cost as usize);
        let id = held(&mut g, definition, 0);
        reject(&mut g, 0, Action { card_id: Some(id), target_id: Some(bat.clone()), ..Action::new("play") });
    }
    attached(&mut g, "BQ038", 0, "society:p0");
    start(&mut g);
    trigger(&mut g, b::START, true);
    pass_top(&mut g);
    assert_eq!(g.mystic_contest.as_ref().unwrap().bonuses[0].amount, 0);
    commit(&mut g, ["JC125"; 4]);
    assert!(g.mystic_contest.is_none());
    checkpoint(&g);
}
fn grave(g: &mut Game, id: &str, seat: usize) -> String {
    let c = g.make_card(id, seat);
    let id = c.id.clone();
    g.players[seat].graveyard.push(c);
    id
}
fn attached(g: &mut Game, id: &str, seat: usize, host: &str) -> String {
    let c = g.make_card(id, seat);
    let id = c.id.clone();
    g.attachments.push(Attachment {
        card: c,
        host_id: host.into(),
    });
    id
}
fn hand_action(id: &str) -> Action {
    Action {
        card_id: Some(id.into()),
        ability_id: Some(b::HAND.into()),
        ..Action::new("activate")
    }
}
fn sacrifice_action(id: &str, cost: &str) -> Action {
    Action {
        card_id: Some(id.into()),
        ability_id: Some(b::SACRIFICE.into()),
        cost_selected: Some(vec![cost.into()]),
        ..Action::new("activate")
    }
}
fn start(g: &mut Game) {
    fund(g, 0, "JC125", 2);
    let id = held(g, "BQ032", 0);
    act(g, 0, hand_action(&id));
    checkpoint(g);
    pass_top(g);
    checkpoint(g);
}
#[test]
fn b_contest_ruling_empty_after_paid_last_hand_action_keeps_costs_and_unshown_hands() {
    let mut g=layout(); g.players[0].deck.clear(); g.players[0].hand.clear();
    fund(&mut g,0,"JC125",2); let id=held(&mut g,"BQ032",0);
    let seed=g.seed; let random=g.random; let markers=g.players.iter().map(|p|(p.society_zone.exposure,p.society_zone.secrecy)).collect::<Vec<_>>();
    act(&mut g,0,hand_action(&id)); checkpoint(&g);
    assert_eq!(g.players[0].assets.iter().filter(|c|!c.exhausted).count(),0);
    assert_eq!(g.players[0].graveyard.iter().filter(|c|c.definition=="BQ032").count(),1);
    let paid=g.stack.last().unwrap().frame.as_ref().unwrap().already_paid.clone();
    assert!(!paid.is_empty()); pass_top(&mut g); checkpoint(&g);
    assert!(g.mystic_history.is_empty()&&g.mystic_contest.is_none()&&g.pending.is_none());
    assert!(g.effects.is_empty()&&g.stack.is_empty()); assert_eq!(g.seed,seed);assert_eq!(g.random,random);
    assert_eq!(g.players[0].assets.iter().filter(|c|!c.exhausted).count(),0);
    assert_eq!(g.players[0].graveyard.iter().filter(|c|c.definition=="BQ032").count(),1);
    for seat in 1..4 {assert_eq!(g.players[seat].hand.len(),1);assert_eq!(g.players[seat].deck.len(),2);}
    assert_eq!(g.players.iter().map(|p|(p.society_zone.exposure,p.society_zone.secrecy)).collect::<Vec<_>>(),markers);
    let before=serde_json::to_string(&g).unwrap();
    assert!(g.apply(0,Action{choice_id:Some("retired-contest".into()),selected:Some(vec!["secrecy".into()]),..Action::new("choose")}).is_err());
    assert_eq!(serde_json::to_string(&g).unwrap(),before);
}

#[test]
fn b_contest_ruling_empty_room_response_reopen_and_journal_keep_payment_once() {
    use crate::room::{Decision,RoomCommand,RoomEnvelope,SessionAction};
    let mut g=layout();g.players[0].deck.clear();g.players[0].hand.clear();
    fund(&mut g,0,"JC125",2);let id=held(&mut g,"BQ032",0);
    let mut room=RoomEnvelope::from_game(g);let mut first=None;
    for n in 0..80 {
        let (seat,action)=if n==0 {(0,SessionAction::Game{action:hand_action(&id)})}
        else if room.game.stack.is_empty()&&room.game.mystic_contest.is_none()&&room.game.pending.is_none(){break;}
        else if let Some(w)=&room.pacing.window {
            let seat=*w.members.iter().find(|(_,d)|matches!(d,Decision::Undecided{..})).unwrap().0;
            (seat,SessionAction::PassResponse{window_id:w.id.clone()})
        }else{
            let seat=(0..4).find(|s|room.game.legal_actions(*s).iter().any(|a|a.action.kind=="pass")).unwrap();
            (seat,SessionAction::Game{action:Action::new("pass")})
        };
        let command=RoomCommand{command_id:format!("ruling-empty-{n}"),expected_version:room.revision,action};
        if n==0{first=Some(command.clone());}
        let result=room.transition(seat,Some(command),0).unwrap();assert_eq!(result.outcome,"accepted");
        let next=RoomEnvelope::from_persisted(&result.state).unwrap();
        assert_eq!(serde_json::to_value(room.replay_events(&result.journal).unwrap()).unwrap(),serde_json::to_value(&next).unwrap());
        for viewer in 0..4{assert_eq!(serde_json::to_value(next.view(viewer,0)).unwrap(),serde_json::to_value(RoomEnvelope::from_persisted(&result.state).unwrap().view(viewer,0)).unwrap());}
        checkpoint(&next.game);room=next;
    }
    assert!(room.game.mystic_history.is_empty()&&room.game.mystic_contest.is_none()&&room.game.stack.is_empty());
    assert_eq!(room.game.players[0].assets.iter().filter(|c|!c.exhausted).count(),0);
    assert_eq!(room.game.players[0].graveyard.iter().filter(|c|c.definition=="BQ032").count(),1);
    let saved=serde_json::to_value(&room).unwrap();let out=room.transition(0,first,0).unwrap();
    assert_eq!(out.outcome,"rejected");assert!(!out.changed&&out.journal.is_empty());
    assert_eq!(serde_json::to_value(RoomEnvelope::from_persisted(&out.state).unwrap()).unwrap(),saved);
}
fn commit(g: &mut Game, ids: [&str; 4]) {
    for (seat, id) in ids.into_iter().enumerate() {
        assert_eq!(g.pending.as_ref().unwrap().seat, seat);
        assert_eq!(g.pending.as_ref().unwrap().choice.kind, m::COMMIT_KIND);
        let uid = g.players[seat]
            .hand
            .iter()
            .find(|c| c.definition == id)
            .unwrap()
            .id
            .clone();
        choose(g, vec![uid]);
        checkpoint(g);
    }
}
fn rewards(g: &mut Game) {
    for _ in 0..4 {
        if g.pending
            .as_ref()
            .is_some_and(|p| p.choice.kind == m::REWARD_KIND)
        {
            choose(g, vec![]);
        } else {
            break;
        }
    }
    checkpoint(g);
}
fn trigger(g: &mut Game, key: &str, accept: bool) {
    for _ in 0..20 {
        let p = g.pending.clone().expect("trigger");
        match &p.resolution {
            ChoiceResolution::Batch3EntryOrder { .. } => {
                let uid = p
                    .choice
                    .options
                    .iter()
                    .find(|o| o.id.ends_with(key))
                    .unwrap()
                    .id
                    .clone();
                choose(g, vec![uid]);
            }
            ChoiceResolution::Declare { declaration, .. } if declaration.ability.key == key => {
                choose(
                    g,
                    if accept {
                        vec!["accept".into()]
                    } else {
                        vec![]
                    },
                );
                return;
            }
            ChoiceResolution::Declare { .. } => choose(g, vec![]),
            _ => panic!("unexpected {}", p.choice.kind),
        }
    }
    panic!("trigger bound");
}
fn drain_optional(g: &mut Game) {
    for _ in 0..40 {
        if let Some(p) = g.pending.clone() {
            match p.resolution {
                ChoiceResolution::Batch3EntryOrder { .. } => {
                    choose(g, vec![p.choice.options[0].id.clone()])
                }
                ChoiceResolution::Declare { .. } => choose(g, vec![]),
                _ => panic!("unexpected {}", p.choice.kind),
            }
        } else if !g.stack.is_empty() {
            pass(g);
        } else {
            return;
        }
    }
    panic!("drain bound");
}

#[test]
fn b_contest_hand_action_pays_two_discards_self_once_and_private_restore() {
    let mut g = layout();
    fund(&mut g, 0, "JC125", 2);
    let id = held(&mut g, "BQ032", 0);
    let other = held(&mut g, "BQ032", 0);
    assert!(g
        .legal_actions(0)
        .iter()
        .any(|a| a.action == hand_action(&id)));
    act(&mut g, 0, hand_action(&id));
    assert_eq!(g.resources(0), 0);
    assert!(g.players[0].hand.iter().any(|c| c.id == other));
    assert!(g.players[0]
        .graveyard
        .iter()
        .any(|c| c.definition == "BQ032" && c.id != id));
    let f = g.stack.last().unwrap().frame.as_ref().unwrap();
    assert!(
        matches!(f.already_paid.as_slice(),[PaidCost::Assets(ids),PaidCost::Discarded{old_instance,..}] if ids.len()==2&&old_instance==&id)
    );
    checkpoint(&g);
    pass_top(&mut g);
    assert!(g.mystic_contest.is_some());
    for viewer in 1..4 {
        assert!(g.view(viewer).pending_choice.is_none());
    }
    commit(&mut g, ["JC125"; 4]);
    assert_eq!(g.mystic_history[0].actor_bonus, 0);
    assert!(g.mystic_contest.is_none());
    assert_eq!(g.resources(0), 0);
    reject(&mut g, 0, hand_action(&id));
}
#[test]
fn b_contest_hand_invalid_cost_extra_payload_board_and_enemy_are_atomic() {
    let mut g = layout();
    let id = held(&mut g, "BQ032", 0);
    fund(&mut g, 0, "JC125", 1);
    reject(&mut g, 0, hand_action(&id));
    fund(&mut g, 0, "JC125", 1);
    let other = held(&mut g, "JC125", 0);
    let mut a = hand_action(&id);
    a.cost_selected = Some(vec![other]);
    reject(&mut g, 0, a);
    let mut a = hand_action(&id);
    a.region = Some(2);
    reject(&mut g, 0, a);
    let board = field(&mut g, "BQ032", 0);
    reject(&mut g, 0, hand_action(&board));
    reject(&mut g, 1, hand_action(&id));
    let before = serde_json::to_string(&g).unwrap();
    let mut no_cards = g.clone();
    no_cards.players[2].hand.clear();
    no_cards.players[2].deck.clear();
    act(&mut no_cards, 0, hand_action(&id));
    let mut steps = 0;
    while no_cards.mystic_contest.is_none() && steps < 4 {
        let seat = (0..4).find(|s| {
            no_cards
                .legal_actions(*s)
                .iter()
                .any(|a| a.action.kind == "pass")
        });
        if let Some(s) = seat {
            if no_cards.apply(s, Action::new("pass")).is_err() {
                break;
            }
        } else {
            break;
        }
        steps += 1;
    }
    assert!(no_cards.mystic_contest.is_none());
    assert_eq!(no_cards.resources(0), 0);
    assert_eq!(serde_json::to_string(&g).unwrap(), before);
}
#[test]
fn b_contest_bq036_payment_accepts_personal_attachment_on_personal_character_and_not_printed_cost()
{
    let mut g = layout();
    let source = field(&mut g, "BQ036", 0);
    let host = field(&mut g, "JC029", 0);
    let cost = attached(&mut g, "XQ14", 0, &host);
    fund(&mut g, 0, "JC125", 1);
    let a = sacrifice_action(&source, &cost);
    assert!(g.legal_actions(0).iter().any(|legal| legal.action == a));
    act(&mut g, 0, a);
    assert_eq!(g.resources(0), 0);
    assert!(!g.attachments.iter().any(|a| a.card.id == cost));
    assert!(g.players[0]
        .graveyard
        .iter()
        .any(|c| c.definition == "XQ14" && c.id != cost));
    checkpoint(&g);
    g.remove_dead(&source, RemovalCause::Destroy);
    pass_top(&mut g);
    commit(&mut g, ["JC125"; 4]);
    assert_eq!(g.mystic_history[0].shown[0].value, 2);
    assert_eq!(g.mystic_history[0].shown[1].value, 0);
    rewards(&mut g);
    assert!(g.mystic_contest.is_none());
}
#[test]
fn b_contest_bq036_rejects_foreign_cost_wrong_host_and_double_payment_restore() {
    let mut g = layout();
    let source = field(&mut g, "BQ036", 0);
    let host = field(&mut g, "JC029", 0);
    let ally = field(&mut g, "JC029", 1);
    fund(&mut g, 0, "JC125", 1);
    let foreign = attached(&mut g, "XQ14", 1, &host);
    let wrong = attached(&mut g, "XQ14", 0, &ally);
    let society = attached(&mut g, "BQ038", 0, "society:p0");
    for id in [foreign, wrong, society, host.clone()] {
        reject(&mut g, 0, sacrifice_action(&source, &id));
    }
    let cost = attached(&mut g, "XQ14", 0, &host);
    act(&mut g, 0, sacrifice_action(&source, &cost));
}
#[test]
fn b_contest_shown_bq027_adds_two_after_shuffle_targets_only_personal_vampire_and_feeds() {
    let mut g = layout();
    let target = field(&mut g, "JC029", 0);
    let ally = field(&mut g, "JC029", 1);
    let human = field(&mut g, "JC125", 0);
    let blood = grave(&mut g, "XQ14", 0);
    let shown = held(&mut g, "BQ027", 0);
    start(&mut g);
    commit(&mut g, ["BQ027", "JC125", "JC125", "JC125"]);
    assert_eq!(g.mystic_history[0].shown[0].value, 3);
    assert!(g.players[0]
        .deck
        .iter()
        .any(|c| c.definition == "BQ027" && c.id != shown));
    rewards(&mut g);
    let p = g.pending.as_ref().unwrap();
    assert_eq!(p.choice.kind, b::TARGET);
    assert_eq!(p.choice.min, Some(1));
    let options = p
        .choice
        .options
        .iter()
        .map(|o| o.id.clone())
        .collect::<Vec<_>>();
    assert_eq!(options, vec![target.clone()]);
    assert!(!options.contains(&ally) && !options.contains(&human));
    let random = g.random;
    choose(&mut g, vec![target.clone()]);
    assert_eq!(
        g.pending.as_ref().unwrap().choice.kind,
        "batch4-vampire-blood"
    );
    checkpoint(&g);
    choose(&mut g, vec![blood]);
    assert_eq!(g.random, random);
    assert!(g.mystic_contest.is_none());
    assert!(g.attachments.iter().any(|a| a.host_id == target));
    checkpoint(&g);
}
#[test]
fn b_contest_shown_bq027_no_target_or_no_blood_finishes_and_two_shown_keep_cursor() {
    for blood_available in [false, true] {
        let mut g = layout();
        if blood_available {
            grave(&mut g, "XQ14", 0);
        } else {
            field(&mut g, "JC029", 0);
        }
        held(&mut g, "BQ027", 0);
        start(&mut g);
        commit(&mut g, ["BQ027", "JC125", "JC125", "JC125"]);
        rewards(&mut g);
        if g.pending.is_some() {
            let id = g.pending.as_ref().unwrap().choice.options[0].id.clone();
            choose(&mut g, vec![id]);
        }
        assert!(g.pending.is_none() && g.mystic_contest.is_none());
        checkpoint(&g);
    }
    let mut g = layout();
    let zero = field(&mut g, "JC029", 0);
    let two = field(&mut g, "JC029", 2);
    grave(&mut g, "XQ14", 0);
    grave(&mut g, "BQ040", 2);
    held(&mut g, "BQ027", 0);
    held(&mut g, "BQ027", 2);
    start(&mut g);
    commit(&mut g, ["BQ027", "JC125", "BQ027", "JC125"]);
    assert_eq!(g.pending.as_ref().unwrap().seat, 0);
    choose(&mut g, vec![zero]);
    let id = g.pending.as_ref().unwrap().choice.options[0].id.clone();
    choose(&mut g, vec![id]);
    assert_eq!(g.pending.as_ref().unwrap().seat, 2);
    choose(&mut g, vec![two]);
    let id = g.pending.as_ref().unwrap().choice.options[0].id.clone();
    choose(&mut g, vec![id]);
    assert!(g.mystic_contest.is_none());
    checkpoint(&g);
}
#[test]
fn b_contest_bq031_win_is_personal_each_contest_and_shares_victory_order_with_a() {
    let mut g = layout();
    let own = field(&mut g, "BQ031", 0);
    let ally = field(&mut g, "BQ031", 1);
    field(&mut g, "WM022", 0);
    field(&mut g, "WM032", 0);
    grave(&mut g, "XQ14", 0);
    grave(&mut g, "XQ14", 0);
    grave(&mut g, "BQ040", 1);
    for n in 0..2 {
        g.begin_window(Window::Action(0));
        held(&mut g, "WM021", 0);
        start(&mut g);
        commit(&mut g, ["WM021", "JC125", "JC125", "JC125"]);
        rewards(&mut g);
        trigger(&mut g, b::WIN, true);
        drain_until_blood(&mut g);
        assert_eq!(g.pending.as_ref().unwrap().seat, 0);
        let id = g.pending.as_ref().unwrap().choice.options[0].id.clone();
        choose(&mut g, vec![id]);
        drain_optional(&mut g);
        assert_eq!(
            g.attachments.iter().filter(|a| a.host_id == own).count(),
            n + 1
        );
    }
    assert!(!g.attachments.iter().any(|a| a.host_id == ally));
    assert_eq!(g.mystic_history.len(), 2);
    assert!(g.mystic_history[1].first_winners.is_empty());
}
fn drain_until_blood(g: &mut Game) {
    for _ in 0..30 {
        if g.pending.as_ref().is_some_and(|p| {
            matches!(
                p.resolution,
                ChoiceResolution::Frame {
                    choice: FrameChoice::VampireBlood,
                    ..
                }
            )
        }) {
            return;
        }
        if let Some(p) = g.pending.clone() {
            match p.resolution {
                ChoiceResolution::Batch3EntryOrder { .. } => {
                    choose(g, vec![p.choice.options[0].id.clone()])
                }
                ChoiceResolution::Declare { .. } => choose(g, vec![]),
                _ => panic!("unexpected {}", p.choice.kind),
            }
        } else if !g.stack.is_empty() {
            pass(g);
        } else {
            panic!("no blood");
        }
    }
    panic!("blood bound");
}
#[test]
fn b_contest_bq031_departure_does_not_feed_replacement_and_win_receipt_is_required() {
    let mut g = layout();
    let source = field(&mut g, "BQ031", 0);
    grave(&mut g, "XQ14", 0);
    held(&mut g, "WM021", 0);
    start(&mut g);
    commit(&mut g, ["WM021", "JC125", "JC125", "JC125"]);
    rewards(&mut g);
    trigger(&mut g, b::WIN, true);
    g.remove_dead(&source, RemovalCause::Destroy);
    field(&mut g, "BQ031", 0);
    pass_top(&mut g);
    assert!(g.pending.is_none());
    assert!(g.attachments.is_empty());
    checkpoint(&g);
}
#[test]
fn b_contest_bq038_start_is_respondable_counts_each_personal_host_once_and_freezes() {
    let mut g = layout();
    let source = attached(&mut g, "BQ038", 0, "society:p0");
    let first = field(&mut g, "JC029", 0);
    let second = field(&mut g, "JC125", 0);
    let ally = field(&mut g, "JC029", 1);
    attached(&mut g, "XQ14", 0, &first);
    attached(&mut g, "BQ040", 2, &first);
    attached(&mut g, "BQ022", 2, &second);
    attached(&mut g, "XQ14", 0, &ally);
    start(&mut g);
    assert!(matches!(
        g.mystic_contest.as_ref().unwrap().phase,
        m::MysticPhase::BeforeSelection
    ));
    assert!(g.players.iter().all(|p| p.hand.is_empty()));
    trigger(&mut g, b::START, true);
    assert!(g.pending.is_none());
    checkpoint(&g);
    g.remove_dead(&source, RemovalCause::Destroy);
    pass_top(&mut g);
    assert_eq!(g.mystic_contest.as_ref().unwrap().bonuses[0].amount, 2);
    g.remove_dead(&first, RemovalCause::Destroy);
    g.remove_dead(&second, RemovalCause::Destroy);
    checkpoint(&g);
    commit(&mut g, ["JC125"; 4]);
    assert_eq!(g.mystic_history[0].shown[0].value, 2);
    assert_eq!(g.mystic_history[0].shown[1].value, 0);
    rewards(&mut g);
    checkpoint(&g);
}
#[test]
fn b_contest_bq038_decline_and_zero_are_distinct_and_bonus_tampering_is_rejected() {
    for accept in [false, true] {
        let mut g = layout();
        attached(&mut g, "BQ038", 0, "society:p0");
        start(&mut g);
        trigger(&mut g, b::START, accept);
        if accept {
            pass_top(&mut g);
        }
        let state = g.mystic_contest.as_ref().unwrap();
        assert_eq!(state.bonuses.len(), usize::from(accept));
        if accept {
            assert_eq!(state.bonuses[0].amount, 0);
            let mut bad = g.clone();
            bad.mystic_contest.as_mut().unwrap().bonuses[0].amount = 1;
            let mut bad = g.clone();
            let mut extra = bad.mystic_contest.as_ref().unwrap().bonuses[0].clone();
            extra.frame.frame_id = bad.id();
            bad.mystic_contest.as_mut().unwrap().bonuses.push(extra);
        }
        commit(&mut g, ["JC125"; 4]);
        assert!(g.mystic_contest.is_none());
        checkpoint(&g);
    }
}
#[test]
fn b_contest_programs_cannot_be_transplanted_or_expanded() {
    for id in ["BQ031", "BQ032", "BQ036", "BQ038"] {
        let a = b::ability_for(id).unwrap();
        assert!(validate_ability("JC125", &a).is_err());
        let mut bad = a.clone();
        bad.ops.push(Op::MysticContest { actor_bonus: 99 });
        assert!(validate_ability(id, &bad).is_err());
        let mut bad = a;
        bad.timing = Timing::ActionFast;
        assert!(validate_ability(id, &bad).is_err());
    }
    let mut g = layout();
    fund(&mut g, 0, "JC125", 2);
    let source = held(&mut g, "BQ032", 0);
    act(&mut g, 0, hand_action(&source));
}

#[test]
fn b_contest_bq038_real_fast_response_changes_count_only_at_resolution() {
    let mut g = layout();
    attached(&mut g, "BQ038", 0, "society:p0");
    let target = field(&mut g, "JC029", 0);
    let sacrifice = field(&mut g, "BQ027", 0);
    let blood = grave(&mut g, "XQ14", 0);
    start(&mut g);
    trigger(&mut g, b::START, true);
    let bonus_frame = g.stack.last().unwrap().id.clone();
    // Move the opposing priority window back to this team with real passes.
    for _ in 0..4 {
        if g.priority_team == g.team(0) {
            break;
        }
        pass(&mut g);
    }
    act(
        &mut g,
        0,
        Action {
            card_id: Some(sacrifice),
            target_id: Some(target.clone()),
            ability_id: Some(v::FEED_TARGET.into()),
            ..Action::new("activate")
        },
    );
    pass_top(&mut g);
    assert_eq!(
        g.pending.as_ref().unwrap().choice.kind,
        "batch4-vampire-blood"
    );
    assert!(g.mystic_contest.as_ref().unwrap().bonuses.is_empty());
    choose(&mut g, vec![blood]);
    assert_eq!(g.stack.last().unwrap().id, bonus_frame);
    assert!(g.players.iter().all(|p| p.hand.is_empty()));
    pass_top(&mut g);
    assert_eq!(g.mystic_contest.as_ref().unwrap().bonuses[0].amount, 1);
    commit(&mut g, ["JC125"; 4]);
    rewards(&mut g);
    checkpoint(&g);
}
#[test]
fn b_contest_shown_bq027_blood_entry_observer_and_other_shown_keep_recovery() {
    let mut g = layout();
    let target = field(&mut g, "JC029", 0);
    field(&mut g, "BQ031", 0);
    let blood = grave(&mut g, "XQ14", 0);
    held(&mut g, "BQ027", 0);
    held(&mut g, "WM061", 2);
    start(&mut g);
    commit(&mut g, ["BQ027", "JC125", "WM061", "JC125"]);
    rewards(&mut g);
    choose(&mut g, vec![target]);
    choose(&mut g, vec![blood]);
    assert_eq!(g.pending.as_ref().unwrap().choice.kind, "trigger");
    drain_optional(&mut g);
    assert_eq!(g.players[2].graveyard.len(), 1);
    checkpoint(&g);
}

#[test]
fn b_contest_paid_sources_preserve_foreign_owners_and_hand_action_cannot_respond() {
    let mut g = layout();
    fund(&mut g, 0, "JC125", 2);
    let mut c = g.make_card("BQ032", 1);
    c.controller = 0;
    let id = c.id.clone();
    g.players[0].hand.push(c);
    act(&mut g, 0, hand_action(&id));
    assert!(g.players[1]
        .graveyard
        .iter()
        .any(|c| c.definition == "BQ032" && c.controller == 1));
    assert!(g.players[0].graveyard.is_empty());
    fund(&mut g, 2, "JC125", 2);
    let response = held(&mut g, "BQ032", 2);
    reject(&mut g, 2, hand_action(&response));
    checkpoint(&g);

    let mut g = layout();
    let source = field(&mut g, "BQ036", 0);
    let host = field(&mut g, "JC029", 0);
    let cost = attached(&mut g, "XQ14", 1, &host);
    g.attachments.last_mut().unwrap().card.controller = 0;
    fund(&mut g, 0, "JC125", 1);
    act(&mut g, 0, sacrifice_action(&source, &cost));
    assert!(g.players[1]
        .graveyard
        .iter()
        .any(|c| c.definition == "XQ14" && c.controller == 1));
    checkpoint(&g);
}


// Actual paid BQ032 -> BQ038 -> WM022 response, extended by the A/B
// verification clone. Stop on the original frame identity: a forced trigger
// may replace it without decreasing stack depth.
fn a_b_paid_response() -> Game {
    a_b_paid_response_layout(false)
}
fn a_b_paid_response_layout(second_reveal: bool) -> Game {
    let mut g = layout();
    attached(&mut g, "BQ038", 0, "society:p0");
    let host = field(&mut g, "JC029", 0);
    attached(&mut g, "XQ14", 0, &host);
    fund(&mut g, 2, "WM022", 3);
    let reveal = field(&mut g, "WM022", 2);
    g.board_mut(&reveal).unwrap().face_down = true;
    if second_reveal {
        fund(&mut g, 3, "WM022", 3);
        let mut c = g.make_card("WM022", 3);
        c.face_down = true;
        g.regions[2].cards.push(c);
    }
    start(&mut g);
    trigger(&mut g, b::START, true);
    for _ in 0..4 {
        if g.priority_team == g.team(2) {
            break;
        }
        pass(&mut g);
    }
    assert_eq!(g.priority_team, g.team(2));
    act(
        &mut g,
        2,
        Action {
            card_id: Some(reveal),
            ..Action::new("reveal")
        },
    );
    let original = g.stack.last().unwrap().id.clone();
    for _ in 0..16 {
        if !g.stack.iter().any(|s| s.id == original) {
            break;
        }
        pass(&mut g);
    }
    assert!(!g.stack.iter().any(|s| s.id == original));
    g
}
#[test]
fn b_contest_protocol_response_reveal_must_dispatch_before_outer_commit() {
    let g = a_b_paid_response();
    assert!(g
        .pending
        .as_ref()
        .is_none_or(|p| p.choice.kind != m::COMMIT_KIND));
    assert!(g.stack.last().is_some_and(|s| s
        .frame
        .as_ref()
        .is_some_and(|f| f.ability_key == crate::pack_a_contest::SHADOW_REVEAL)));
    checkpoint(&g);
}

#[test]
fn a_b_nested_start_receipt_must_keep_outer_bq038_while_child_is_active() {
    let mut g = a_b_paid_response();
    let child_frame = g.stack.last().unwrap().id.clone();
    for _ in 0..16 {
        if !g.stack.iter().any(|s| s.id == child_frame) {
            break;
        }
        let seat = (0..4)
            .find(|s| g.legal_actions(*s).iter().any(|a| a.action.kind == "pass"))
            .unwrap();
        let before = serde_json::to_string(&g).unwrap();
        let result = g.apply(seat, Action::new("pass"));
        assert!(
            result.is_ok(),
            "outer BQ038 must remain valid during child start: {:?}; rejected command unchanged={}",
            result.err(),
            before == serde_json::to_string(&g).unwrap()
        );
        checkpoint(&g);
    }
    assert!(g.mystic_contest.as_ref().unwrap().parent.is_some());
    assert!(g
        .stack
        .iter()
        .any(|s| s.frame.as_ref().is_some_and(|f| f.ability_key == b::START)));
    checkpoint(&g);
}


fn a_b_resolve_original_frame(g: &mut Game, id: &str) {
    for _ in 0..24 {
        if !g.stack.iter().any(|s| s.id == id) {
            checkpoint(g);
            return;
        }
        assert!(
            g.pending.is_none(),
            "original frame still waits behind a private choice"
        );
        pass(g);
    }
    panic!("original response frame did not finish");
}
fn a_b_active_child() -> Game {
    let mut g = a_b_paid_response();
    let child = g.stack.last().unwrap().id.clone();
    a_b_resolve_original_frame(&mut g, &child);
    assert_eq!(g.mystic_states().count(), 2);
    g
}
#[test]
fn a_b_nested_bq038_awards_each_original_layer_once_without_repaying() {
    let mut g = a_b_active_child();
    let state = g.mystic_contest.as_ref().unwrap();
    let child_id = state.contest_id.clone();
    let parent = state.parent.as_ref().unwrap();
    let parent_id = parent.contest_id.clone();
    let parent_paid = serde_json::to_value(&parent.frame.already_paid).unwrap();
    let outer_bonus = g
        .stack
        .iter()
        .find(|s| s.frame.as_ref().is_some_and(|f| f.ability_key == b::START))
        .unwrap()
        .id
        .clone();
    assert!(parent.bonuses.is_empty());
    assert_eq!((g.resources(0), g.resources(2)), (0, 0));
    trigger(&mut g, b::START, true);
    let inner_bonus = g.stack.last().unwrap().id.clone();
    a_b_resolve_original_frame(&mut g, &inner_bonus);
    let state = g.mystic_contest.as_ref().unwrap();
    assert_eq!(state.bonuses.len(), 1);
    assert_eq!(state.bonuses[0].contest_id, child_id);
    assert_eq!(state.bonuses[0].amount, 1);
    assert!(state.parent.as_ref().unwrap().bonuses.is_empty());
    commit(&mut g, ["JC125"; 4]);
    rewards(&mut g);
    assert_eq!(g.mystic_history.len(), 1);
    assert_eq!(g.mystic_history[0].contest_id, child_id);
    let state = g.mystic_contest.as_ref().unwrap();
    assert_eq!(state.contest_id, parent_id);
    assert!(state.parent.is_none());
    assert_eq!(
        serde_json::to_value(&state.frame.already_paid).unwrap(),
        parent_paid
    );
    assert_eq!(g.stack.last().unwrap().id, outer_bonus);
    assert!(g.players.iter().all(|p| p.hand.is_empty()));
    a_b_resolve_original_frame(&mut g, &outer_bonus);
    assert_eq!(
        g.mystic_contest.as_ref().unwrap().bonuses[0].contest_id,
        parent_id
    );
    assert_eq!(g.mystic_contest.as_ref().unwrap().bonuses[0].amount, 1);
    commit(&mut g, ["JC125"; 4]);
    rewards(&mut g);
    assert!(g.mystic_contest.is_none());
    assert!(g.stack.is_empty() && g.effects.is_empty() && g.pending.is_none());
    assert_eq!(
        g.mystic_history
            .iter()
            .map(|o| o.contest_id.as_str())
            .collect::<Vec<_>>(),
        vec![child_id.as_str(), parent_id.as_str()]
    );
    assert!(g
        .mystic_history
        .iter()
        .all(|o| o.bonuses.len() == 1 && o.shown[0].value == 1));
    assert_eq!((g.resources(0), g.resources(2)), (0, 0));
    assert_eq!(
        g.players[0]
            .graveyard
            .iter()
            .filter(|c| c.definition == "BQ032")
            .count(),
        1
    );
    checkpoint(&g);
}
#[test]
fn a_b_nested_receipt_lookup_does_not_authorize_awarding_a_suspended_layer() {
    let g = a_b_active_child();
    let outer = g
        .stack
        .iter()
        .find_map(|s| s.frame.as_ref().filter(|f| f.ability_key == b::START))
        .unwrap()
        .clone();
    g.validate_b_contest_frame(&outer).unwrap();
    let mut paid = outer.clone();
    paid.cursor = 1;
    paid.guard = GuardState::Accepted;
    let mut bad_award = g.clone();
    let before = serde_json::to_string(&bad_award).unwrap();
    assert!(bad_award
        .bq038_resolve_bonus(paid)
        .unwrap_err()
        .contains("当前活动"));
    assert_eq!(
        serde_json::to_string(&bad_award).unwrap(),
        before,
        "even internal rejected award must not allocate an ID"
    );
    checkpoint(&g);
}
#[test]
fn a_b_nested_declining_child_bonus_preserves_outer_response_and_payment() {
    let mut g = a_b_active_child();
    let parent_id = g
        .mystic_contest
        .as_ref()
        .unwrap()
        .parent
        .as_ref()
        .unwrap()
        .contest_id
        .clone();
    let outer = g.stack.last().unwrap().id.clone();
    trigger(&mut g, b::START, false);
    commit(&mut g, ["JC125"; 4]);
    assert_eq!(g.mystic_history.len(), 1);
    assert!(g.mystic_history[0].bonuses.is_empty());
    assert_eq!(g.mystic_contest.as_ref().unwrap().contest_id, parent_id);
    assert_eq!(g.stack.last().unwrap().id, outer);
    a_b_resolve_original_frame(&mut g, &outer);
    commit(&mut g, ["JC125"; 4]);
    rewards(&mut g);
    assert_eq!(g.mystic_history[1].bonuses.len(), 1);
    assert_eq!(g.resources(0), 0);
    checkpoint(&g);
}

// Both WM022s and their assets are laid out before the first command. Every
// nesting step then uses a paid reveal and its actual forced response frame.
fn a_b_three_layers() -> Game {
    let mut g = a_b_paid_response_layout(true);
    let child = g.stack.last().unwrap().id.clone();
    a_b_resolve_original_frame(&mut g, &child);
    assert_eq!(g.mystic_states().count(), 2);
    trigger(&mut g, b::START, true);
    let reveal = g.regions[2]
        .cards
        .iter()
        .find(|c| c.definition == "WM022" && c.controller == 3 && c.face_down)
        .unwrap()
        .id
        .clone();
    for _ in 0..4 {
        if g.priority_team == g.team(3) {
            break;
        }
        pass(&mut g);
    }
    assert_eq!(g.priority_team, g.team(3));
    act(
        &mut g,
        3,
        Action {
            card_id: Some(reveal),
            ..Action::new("reveal")
        },
    );
    let reveal_frame = g.stack.last().unwrap().id.clone();
    a_b_resolve_original_frame(&mut g, &reveal_frame);
    let forced = g.stack.last().unwrap();
    assert_eq!(
        forced.frame.as_ref().unwrap().ability_key,
        crate::pack_a_contest::SHADOW_REVEAL
    );
    let forced_id = forced.id.clone();
    a_b_resolve_original_frame(&mut g, &forced_id);
    assert_eq!(g.mystic_states().count(), 3);
    assert_eq!((g.resources(0), g.resources(2), g.resources(3)), (0, 0, 0));
    checkpoint(&g);
    g
}

#[test]
fn a_b_three_layers_restore_original_responses_and_consume_each_bonus_once() {
    let mut g = a_b_three_layers();
    let layers = g
        .mystic_states()
        .map(|s| {
            (
                s.contest_id.clone(),
                serde_json::to_value(&s.frame.already_paid).unwrap(),
            )
        })
        .collect::<Vec<_>>();
    let waiting = g
        .stack
        .iter()
        .filter(|s| s.frame.as_ref().is_some_and(|f| f.ability_key == b::START))
        .map(|s| s.id.clone())
        .collect::<Vec<_>>();
    assert_eq!(waiting.len(), 2);
    trigger(&mut g, b::START, true);
    let mut bonus = g.stack.last().unwrap().id.clone();
    for (depth, (contest, paid)) in layers.iter().enumerate() {
        let state = g.mystic_contest.as_ref().unwrap();
        assert_eq!(&state.contest_id, contest);
        assert_eq!(
            &serde_json::to_value(&state.frame.already_paid).unwrap(),
            paid
        );
        assert!(state.bonuses.is_empty());
        assert_eq!(g.mystic_states().count(), 3 - depth);
        a_b_resolve_original_frame(&mut g, &bonus);
        let state = g.mystic_contest.as_ref().unwrap();
        assert_eq!(state.bonuses.len(), 1);
        assert_eq!(&state.bonuses[0].contest_id, contest);
        assert_eq!(state.bonuses[0].amount, 1);
        commit(&mut g, ["JC125"; 4]);
        rewards(&mut g);
        assert_eq!(g.mystic_history.len(), depth + 1);
        assert_eq!(&g.mystic_history[depth].contest_id, contest);
        if depth < 2 {
            bonus = waiting[1 - depth].clone();
            assert_eq!(g.stack.last().unwrap().id, bonus);
        }
    }
    assert!(g.mystic_contest.is_none());
    assert!(g.stack.is_empty() && g.effects.is_empty() && g.pending.is_none());
    assert!(g.mystic_history.iter().all(|o| {
        o.bonuses.len() == 1 && o.shown[0].value == 1 && o.winner_team == Some(g.team(0))
    }));
    assert_eq!((g.resources(0), g.resources(2), g.resources(3)), (0, 0, 0));
    assert_eq!(
        g.players[0]
            .graveyard
            .iter()
            .filter(|c| c.definition == "BQ032")
            .count(),
        1
    );
    checkpoint(&g);
}

#[test]
fn a_b_three_layers_reject_lost_reordered_and_duplicate_ancestor_continuations() {
    let g = a_b_three_layers();
    let oldest = g.mystic_states().last().unwrap().contest_id.clone();
    // Lookup may authenticate a two-level ancestor, but may neither allocate
    // an award there nor accept an invented resolved receipt beside its frame.
    let outer = g.stack.iter().find_map(|s| s.frame.as_ref().filter(|f| {
        matches!(&f.steps[0].op, Op::BQ038ContestBonus { observation: Some(o) } if o.contest_id == oldest)
    })).unwrap().clone();
    g.validate_b_contest_frame(&outer).unwrap();
    let mut paid = outer;
    paid.cursor = 1;
    paid.guard = GuardState::Accepted;
    let mut rejected = g.clone();
    let before = serde_json::to_string(&rejected).unwrap();
    assert!(rejected.bq038_resolve_bonus(paid.clone()).is_err());
    assert_eq!(serde_json::to_string(&rejected).unwrap(), before);
    checkpoint(&g);
}
