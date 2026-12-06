//! Explicit native layouts; normal actions and both persistence loaders after setup.
use crate::{catalog, jc035, model::*, rules::*, unit_support as u};
use serde_json::Value;

fn attachment(g: &mut Game, actor: usize, region: usize) -> String {
    let c = g.make_card("JC035", actor); let id = c.id.clone();
    let host_id = g.regions[region].card.id.clone();
    g.attachments.push(Attachment { card: c, host_id }); id
}
fn hands(g: &mut Game, counts: &[usize]) {
    for (seat, count) in counts.iter().enumerate() {
        g.players[seat].hand.clear();
        for _ in 0..*count { u::held(g, "JC125", seat); }
    }
}
fn preparation(g: &mut Game) {
    g.jc035_preparation = None;
    g.begin_window(Window::Prepare);
    g.drive().unwrap();
    u::restore(g);
}
fn choose(g: &mut Game, source: &str) { u::choose(g, vec![source.into()]); }

#[test]
fn jc035_whole_print_and_closed_definition() {
    let c = catalog::card("JC035");
    assert_eq!((c.cost, c.color.as_str(), c.kind.as_str()), (3, "蓝", "attachment"));
    assert_eq!(c.loyalty, vec!["蓝色"]); assert_eq!(c.magic_icon, MagicIcon::Mind);
    assert_eq!(c.subtypes, vec!["结界", "媒体"]); assert!(!c.unique);
    assert_eq!(c.temporary_icons.investigation, 1);
}

#[test]
fn jc035_actual_paid_attachment_all_four_seats_and_temporary_icon() {
    for actor in 0..4 {
        let mut g = u::game(); g.first_team = g.team(actor); g.begin_window(Window::Action(g.team(actor)));
        u::fund(&mut g, actor, "JC029", 3); let source = u::held(&mut g, "JC035", actor);
        u::act(&mut g, actor, Action { card_id: Some(source.clone()), region: Some(0), ..Action::new("play") });
        assert_eq!(u::resources(&g, actor), 0); assert!(g.attachments.is_empty());
        u::top(&mut g);
        let a = g.attachments.iter().find(|a| a.card.definition == "JC035").unwrap();
        assert_ne!(a.card.id, source); assert_eq!(a.host_id, g.regions[0].card.id);
        assert!(g.pending.is_none()); assert_eq!(g.current_icons(&a.card, 0).investigation, 1);
        assert!(g.legal_actions(actor).iter().all(|legal| legal.action.kind != "activate"
            || legal.action.card_id.as_deref() != Some(a.card.id.as_str())));
    }
}

#[test]
fn jc035_temporary_investigation_is_local_ready_and_supports_real_rewards_and_privilege() {
    let mut g = u::game(); let source = attachment(&mut g, 0, 0);
    let c = g.attachments[0].card.clone();
    assert_eq!(g.contest_counts(0, 0), [1, 0]); assert_eq!(g.contributors(0, 0, 0), vec![0]);
    assert_eq!(g.current_icons(&c, 1), Icons::default());
    g.first_team = 1; assert_eq!(g.contest_counts(0, 0), [0, 0]);
    g.first_team = 0; g.attachments[0].card.exhausted = true;
    assert_eq!(g.contest_counts(0, 0), [0, 0]); assert!(g.contributors(0, 0, 0).is_empty());
    g.attachments[0].card.exhausted = false;
    let hand = g.players[0].hand.len();
    g.begin_window(Window::Before(0, 0)); g.close_window().unwrap(); g.drive().unwrap();
    assert_eq!(g.pending.as_ref().unwrap().seat, 0); u::resolve_choice(&mut g);
    assert_eq!(g.players[0].hand.len(), hand + 1);
    u::field(&mut g, "JC003", 2); u::fund(&mut g, 0, "JC029", 1);
    g.begin_window(Window::Before(0, 0)); assert_eq!(g.contest_counts(0, 0), [1, 1]);
    assert!(g.legal_actions(0).iter().any(|a| a.action.kind == "privilege"));
    u::act(&mut g, 0, Action::new("privilege")); assert_eq!(g.resources(0), 0);
    assert_eq!(g.pending.as_ref().unwrap().seat, 0); u::resolve_choice(&mut g);
    assert!(g.attachments.iter().any(|a| a.card.id == source));
}

#[test]
fn jc035_borrowed_attachment_uses_original_controller_for_condition_and_reward() {
    let mut g = u::game(); hands(&mut g, &[4, 4, 3, 4]);
    let source = attachment(&mut g, 2, 0);
    g.attachments[0].card.controller = 0; // Explicit initial shared-control layout.
    preparation(&mut g); assert_eq!(g.pending.as_ref().unwrap().seat, 0);
    choose(&mut g, &source); u::top(&mut g);
    assert_eq!(g.regions[0].influence, [1, 0]);
    assert_eq!(g.attachments[0].card.owner, 2);
}

#[test]
fn jc035_rejects_underpayment_wrong_loyalty_and_unprinted_play_payload_atomically() {
    let mut g = u::game(); let source = u::held(&mut g, "JC035", 0);
    let action = Action { card_id: Some(source), region: Some(0), ..Action::new("play") };
    u::fund(&mut g, 0, "JC029", 2); u::reject(&mut g, 0, action.clone());
    let mut other = g.clone(); other.players[0].assets.clear(); u::fund(&mut other, 0, "JC046", 3);
    u::reject(&mut other, 0, action.clone());
    u::fund(&mut g, 0, "JC029", 1);
    for variant in 0..5 {
        let mut a = action.clone();
        match variant { 0 => a.target_id = Some("region:0".into()), 1 => a.option = Some("invented".into()),
            2 => a.cost_selected = Some(vec![g.players[0].assets[0].id.clone()]),
            3 => a.ability_id = Some(jc035::KEY.into()), _ => a.selected = Some(vec![]), }
        u::reject(&mut g.clone(), 0, a);
    }
}

#[test]
fn jc035_preparation_threshold_enemy_relation_and_elimination_matrix() {
    for actor in 0..4 {
        for enemy_count in [0, 3, 4] {
            let mut g = u::game(); hands(&mut g, &[4, 4, 4, 4]);
            let enemy = (0..4).find(|s| g.team(*s) != g.team(actor)).unwrap();
            g.players[enemy].hand.truncate(enemy_count);
            let source = attachment(&mut g, actor, 0);
            preparation(&mut g);
            if enemy_count <= 3 {
                assert_eq!(g.pending.as_ref().unwrap().seat, actor);
                choose(&mut g, &source); assert_eq!(g.regions[0].influence, [0, 0]);
                assert_eq!(g.stack.len(), 1); u::top(&mut g);
                assert_eq!(g.regions[0].influence[g.team(actor)], 1);
            } else { assert!(g.pending.is_none() && g.stack.is_empty()); }
        }
        let mut g = u::game(); hands(&mut g, &[4, 4, 4, 4]);
        let teammate = (0..4).find(|s| *s != actor && g.team(*s) == g.team(actor)).unwrap();
        g.players[teammate].hand.clear(); attachment(&mut g, actor, 0); preparation(&mut g);
        assert!(g.pending.is_none(), "A teammate is not an opponent");
        let enemy = (0..4).find(|s| g.team(*s) != g.team(actor)).unwrap();
        g.players[enemy].eliminated = true; g.players[enemy].hand.clear();
        preparation(&mut g); assert!(g.pending.is_none(), "An eliminated enemy does not qualify");
    }
}

#[test]
fn jc035_optional_decline_once_per_preparation_and_no_draw_yet() {
    let mut g = u::game(); hands(&mut g, &[4, 4, 3, 4]); let source = attachment(&mut g, 0, 0);
    let sizes = g.players.iter().map(|p| p.hand.len()).collect::<Vec<_>>();
    preparation(&mut g);
    assert_eq!(g.players.iter().map(|p| p.hand.len()).collect::<Vec<_>>(), sizes);
    assert_eq!(g.window, Some(Window::Prepare));
    u::choose(&mut g, vec![]); assert!(g.stack.is_empty());
    assert!(matches!(g.jc035_preparation.as_ref().unwrap().entries[0].decision, Some(jc035::PreparationDecision::Declined)));
    g.begin_window(Window::Prepare); g.drive().unwrap(); u::restore(&mut g);
    assert!(g.pending.is_none()); assert_eq!(g.regions[0].influence, [0, 0]);
    assert!(g.attachments.iter().any(|a| a.card.id == source));
}

#[test]
fn jc035_multiple_optional_sources_are_ordered_by_controller_then_responded_to() {
    let mut g = u::game(); hands(&mut g, &[3, 3, 3, 3]);
    let a = attachment(&mut g, 0, 0); let b = attachment(&mut g, 0, 1);
    let c = attachment(&mut g, 1, 2); let d = attachment(&mut g, 2, 3);
    preparation(&mut g); assert_eq!(g.pending.as_ref().unwrap().seat, 0);
    choose(&mut g, &b); assert_eq!(g.pending.as_ref().unwrap().seat, 0);
    choose(&mut g, &a); assert_eq!(g.pending.as_ref().unwrap().seat, 1);
    choose(&mut g, &c); assert_eq!(g.pending.as_ref().unwrap().seat, 2);
    u::choose(&mut g, vec![]);
    assert!(g.stack.iter().all(|s| s.frame.as_ref().unwrap().ability_key == jc035::KEY));
    assert_eq!(g.stack.iter().map(|s| s.frame.as_ref().unwrap().source.card.id.clone()).collect::<Vec<_>>(), vec![b, a, c]);
    u::top(&mut g); u::top(&mut g); u::top(&mut g);
    assert_eq!(g.regions[0].influence[0], 1); assert_eq!(g.regions[1].influence[0], 1);
    assert_eq!(g.regions[2].influence[0], 1); assert_eq!(g.regions[3].influence, [0, 0]);
    assert!(g.attachments.iter().any(|a| a.card.id == d));
}

#[test]
fn jc035_preparation_condition_is_event_time_snapshot_not_later_hand_changes() {
    let mut g = u::game(); hands(&mut g, &[4, 4, 3, 4]); let source = attachment(&mut g, 0, 0);
    preparation(&mut g); u::held(&mut g, "JC125", 2);
    u::restore(&mut g); choose(&mut g, &source); u::top(&mut g);
    assert_eq!(g.players[2].hand.len(), 4); assert_eq!(g.regions[0].influence[0], 1);
    let mut g = u::game(); hands(&mut g, &[4, 4, 4, 4]); attachment(&mut g, 0, 0);
    preparation(&mut g); g.players[2].hand.clear();
    g.begin_window(Window::Prepare); g.drive().unwrap(); u::restore(&mut g);
    assert!(g.pending.is_none() && g.stack.is_empty()); assert_eq!(g.regions[0].influence, [0, 0]);
}

#[test]
fn jc035_source_destroyed_by_real_fast_reply_still_rewards_original_region() {
    let mut g = u::game(); hands(&mut g, &[4, 4, 3, 4]); let source = attachment(&mut g, 0, 0);
    let reply = u::held(&mut g, "JC005", 2); u::fund(&mut g, 2, "JC005", 3);
    // The spell replaces one of the three observed hand cards.
    g.players[2].hand.remove(0);
    preparation(&mut g); choose(&mut g, &source);
    while g.priority_team != 1 { u::pass(&mut g); }
    u::act(&mut g, 2, Action { card_id: Some(reply), target_id: Some(source.clone()), ..Action::new("play") });
    u::top(&mut g); assert!(g.board(&source).is_none());
    u::top(&mut g); assert_eq!(g.regions[0].influence[0], 1);
    assert!(g.players[0].graveyard.iter().any(|c| c.definition == "JC035" && c.id != source));
}

#[test]
fn jc035_replaced_region_does_not_receive_old_reward_or_inherit_host() {
    let mut g = u::game(); hands(&mut g, &[4, 4, 3, 4]); let source = attachment(&mut g, 0, 0);
    preparation(&mut g); choose(&mut g, &source);
    // Shared replacement primitive layout, separate from the normal-command oracle.
    let old = g.regions[0].card.id.clone(); g.host_leaves(&old);
    g.regions[0].card = g.make_card("DQJC115", 0);
    u::restore(&mut g); u::top(&mut g);
    assert_eq!(g.regions[0].influence, [0, 0]); assert!(g.board(&source).is_none());
}

#[test]
fn jc035_partial_decline_and_next_turn_can_offer_again_after_real_cleanup() {
    let mut g = u::game(); hands(&mut g, &[4, 4, 3, 4]);
    let a = attachment(&mut g, 0, 0); let b = attachment(&mut g, 0, 1);
    preparation(&mut g); choose(&mut g, &b); u::choose(&mut g, vec![]); u::top(&mut g);
    assert_eq!(g.regions[0].influence[0], 0); assert_eq!(g.regions[1].influence[0], 1);
    g.begin_window(Window::End);
    let turn = g.turn;
    for _ in 0..12 {
        if g.pending.is_some() { break; } u::pass(&mut g);
    }
    assert_eq!(g.turn, turn + 1); assert_eq!(g.window, Some(Window::Prepare));
    let ids = g.pending.as_ref().unwrap().choice.options.iter().map(|o| o.id.clone()).collect::<Vec<_>>();
    assert!(ids.contains(&a) && ids.contains(&b));
}

fn legal_restore_cases() -> Vec<Value> {
    let mut pending = u::game(); hands(&mut pending, &[4, 4, 3, 4]);
    let source = attachment(&mut pending, 0, 0); preparation(&mut pending);
    let mut queued = pending.clone();
    let ChoiceResolution::JC035PreparationOrder { declarations } = queued.pending.take().unwrap().resolution else { unreachable!() };
    queued.effects.extend(declarations.into_iter().map(|declaration| Effect::Declare { declaration }));
    let mut accepted = pending.clone(); choose(&mut accepted, &source);
    let mut declined = pending.clone(); u::choose(&mut declined, vec![]);
    let mut resolved = accepted.clone(); u::top(&mut resolved);
    assert!(matches!(declined.jc035_preparation.as_ref().unwrap().entries[0].decision, Some(jc035::PreparationDecision::Declined)));
    assert!(matches!(resolved.jc035_preparation.as_ref().unwrap().entries[0].decision, Some(jc035::PreparationDecision::Resolved { .. })));
    let mut eliminated_undecided = queued.clone(); eliminated_undecided.eliminate(0);
    let mut eliminated_accepted = accepted.clone(); eliminated_accepted.eliminate(0);
    assert_eq!(eliminated_undecided.status, "playing"); assert_eq!(eliminated_accepted.status, "playing");
    assert!(eliminated_undecided.effects.is_empty() && eliminated_accepted.stack.is_empty());
    let mut finished_undecided = pending.clone(); finished_undecided.finish(0);
    let mut finished_accepted = accepted.clone(); finished_accepted.finish(0);
    let mut departed = accepted.clone(); let host = departed.regions[0].card.id.clone(); departed.host_leaves(&host);
    assert!(departed.attachments.is_empty());
    // Explicit shared control layout, not a claim that JC129 targets attachments.
    let mut controlled = accepted.clone(); controlled.attachments[0].card.controller = 2;
    let layouts = vec![
        ("live-pending", pending), ("live-queued-undecided", queued), ("live-accepted", accepted),
        ("declined-without-container", declined), ("resolved-without-container", resolved),
        ("eliminated-actor-undecided", eliminated_undecided), ("eliminated-actor-accepted", eliminated_accepted),
        ("finished-undecided", finished_undecided), ("finished-accepted", finished_accepted),
        ("departed-source-accepted", departed), ("changed-controller-accepted", controlled),
    ];
    layouts.into_iter().enumerate().map(|(index, (name, mut game))| {
        game.room_id = format!("{:024x}", 890100 + index);
        let game_state = serde_json::to_string(&game).unwrap();
        let restored = Game::from_persisted(&game_state).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!(serde_json::to_string(&restored).unwrap(), game_state, "{name}: loading must not pump or rebuild");
        let room = crate::jc029_tests::envelope(&game);
        let state = serde_json::to_string(&room).unwrap();
        let restored = crate::room::RoomEnvelope::from_persisted(&state).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!(serde_json::to_string(&restored).unwrap(), state, "{name}: Room loading must not pump or rebuild");
        let views = (0..room.players.len()).map(|seat| room.view(seat, 0)).collect::<Vec<_>>();
        let continuation = (name == "live-pending").then(|| {
            let choice = game.pending.as_ref().unwrap();
            let command = crate::room::RoomCommand { command_id: "p2-restored-choice".into(), expected_version: room.revision,
                action: crate::room::SessionAction::Game { action: Action { choice_id: Some(choice.choice.id.clone()),
                    selected: Some(vec![source.clone()]), ..Action::new("choose") } } };
            let expected = room.transition(choice.seat, Some(command.clone()), 0).unwrap();
            assert!(expected.changed && expected.error_code.is_none());
            let after = crate::room::RoomEnvelope::from_persisted(&expected.state).unwrap();
            serde_json::json!({"seat":choice.seat,"command":command,"serverNowMs":"0","expected":expected,
                "views":(0..after.players.len()).map(|seat|after.view(seat,0)).collect::<Vec<_>>()})
        });
        serde_json::json!({"name":name,"gameState":game_state,"state":state,"views":views,"continuation":continuation})
    }).collect()
}

#[test]
fn jc035_legal_restore_keeps_live_containers_and_cancelled_or_completed_history() {
    assert_eq!(legal_restore_cases().len(), 11);
}
