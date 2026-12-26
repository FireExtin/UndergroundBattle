use hegemony_server::{
    matchmaking::{self, MatchDeck, MatchRequest},
    model::Action,
    room::{
        RoomCommand, RoomEnvelope, RoomTransition, RoomView, SessionAction, INTENT_DURATION_MS,
    },
};
use std::collections::BTreeMap;

// Start with ordinary shuffled presets. Only play commands offered to a seat.
fn practice(deck: &str, seed: u64) -> RoomEnvelope {
    let entrant = MatchRequest {
        mode: "duel".into(),
        name: "练习".into(),
        deck: MatchDeck::Id(deck.into()),
        bot_deck: Some(MatchDeck::Id("watchers".into())),
        bot_difficulty: None,
        allow_bots: true,
        bot_after_seconds: 0,
        ticket: None,
        game_seed: None,
        my_seat: None,
        first_team: None,
    }
    .entrant(seed)
    .unwrap();
    matchmaking::open(
        "practice".into(),
        "SOLO".into(),
        "duel".into(),
        vec![entrant],
        seed,
    )
    .unwrap()
}
fn human(view: &RoomView) -> SessionAction {
    if let Some(choice) = &view.pending_choice {
        return Action {
            choice_id: Some(choice.id.clone()),
            selected: Some(vec![]),
            ..Action::new("choose")
        }
        .into();
    }
    if let Some(window) = &view.response_window {
        return SessionAction::PassResponse {
            window_id: window.id.clone(),
        };
    }
    let legal = |kind: &str, id: &str| {
        view.legal_actions
            .iter()
            .find(|a| a.action.kind == kind && a.action.card_id.as_deref() == Some(id))
    };
    let emblem = "JC053";
    let other = |c: &&hegemony_server::model::CardView| c.card_id.as_deref() != Some(emblem);
    view.hand
        .iter()
        .find(|c| c.card_id.as_deref() == Some(emblem))
        .and_then(|c| legal("play", &c.instance_id))
        .or_else(|| {
            view.hand
                .iter()
                .filter(other)
                .find(|c| c.color.as_deref() == Some("红"))
                .and_then(|c| legal("asset", &c.instance_id))
        })
        .or_else(|| {
            view.hand
                .iter()
                .filter(other)
                .find_map(|c| legal("asset", &c.instance_id))
        })
        .or_else(|| view.legal_actions.iter().find(|a| a.action.kind == "pass"))
        .unwrap()
        .action
        .clone()
        .into()
}
fn cmd(room: &RoomEnvelope, action: SessionAction) -> RoomCommand {
    RoomCommand {
        command_id: format!("human:{}", room.revision),
        expected_version: room.revision,
        action,
    }
}
fn submit(room: &RoomEnvelope, seat: usize, command: RoomCommand) -> RoomTransition {
    let result = room
        .transition(seat, Some(command), 10_000 + 30 * room.revision)
        .unwrap();
    assert_eq!(result.outcome, "accepted", "{:?}", result.error_message);
    result
}
fn until(mut room: RoomEnvelope, stop: impl Fn(&RoomView) -> bool) -> RoomEnvelope {
    while room.revision < 140 {
        let view = room.view(0, room.pacing.last_server_now_ms);
        if stop(&view) {
            return room;
        }
        let (seat, command) =
            matchmaking::next_bot(&room).unwrap_or_else(|| (0, cmd(&room, human(&view))));
        room = RoomEnvelope::from_persisted(&submit(&room, seat, command).state).unwrap();
    }
    panic!("No matching opportunity in the first 140 decisions");
}
fn undo(after: &RoomEnvelope, before: &RoomEnvelope, now: u64) -> RoomEnvelope {
    let command = cmd(
        after,
        SessionAction::RewindPractice {
            step: before.revision,
        },
    );
    let checkpoint = serde_json::to_string(before).unwrap();
    let result = after
        .transition_with_checkpoint(0, Some(command), now, Some(&checkpoint))
        .unwrap();
    assert_eq!(result.outcome, "accepted");
    assert!(!result.save_practice);
    assert_eq!(
        serde_json::to_string(&before.replay_events(&result.journal).unwrap()).unwrap(),
        result.state
    );
    RoomEnvelope::from_persisted(&result.state).unwrap()
}

#[test]
fn public_resources_are_the_same_for_both_seats_and_rewinding_restores_the_emblem() {
    let ready = until(practice("rb-sacrifice", 5), |v| {
        v.legal_actions
            .iter()
            .any(|a| a.action.ability_id.as_deref() == Some("jc053-discount"))
    });
    let play = ready
        .view(0, 0)
        .legal_actions
        .iter()
        .find(|a| a.action.ability_id.as_deref() == Some("jc053-discount"))
        .unwrap()
        .action
        .clone();
    let used = submit(&ready, 0, cmd(&ready, play.into()));
    assert!(used.save_practice);
    assert!(
        !used
            .view
            .practice
            .as_ref()
            .unwrap()
            .steps
            .last()
            .unwrap()
            .passed
    );
    let spent = RoomEnvelope::from_persisted(&used.state).unwrap();
    let back = undo(&spent, &ready, 60_000);
    for (room, exhausted) in [(&ready, false), (&spent, true), (&back, false)] {
        let own = room.view(0, 60_000);
        let peer = room.view(1, 60_000);
        assert!(peer.practice.is_none());
        assert!(peer.hand.iter().all(|c| c.owner == peer.you));
        assert!(own.hand.iter().all(|c| c.owner == own.you));
        let symbols = |v: &RoomView| {
            v.assets
                .iter()
                .filter(|c| c.controller == "p0")
                .map(|asset| {
                    assert!(asset.card_id.is_some() && asset.icons.is_none() && asset.defense.is_none());
                    (
                        asset.instance_id.clone(),
                        (asset.card_id.clone(), asset.color.clone(), asset.magic.clone(), asset.exhausted),
                    )
                })
                .collect::<BTreeMap<_, _>>()
        };
        assert_eq!(symbols(&own), symbols(&peer));
        assert_eq!(symbols(&peer).len(), 2);
        assert!(symbols(&peer)
            .values()
            .any(|(_, color, _, used)| color.as_deref() == Some("红") && *used));
        for v in [&own, &peer] {
            let badge = v
                .attachments
                .iter()
                .find(|a| a.card.card_id.as_deref() == Some("JC053"))
                .unwrap();
            assert_eq!(badge.card.exhausted, exhausted);
            assert_eq!(badge.card.controller, "p0");
        }
    }
    assert!(back.players[0].asset_used);
    assert_eq!(back.random, ready.random);
    assert!(back
        .view(0, 60_000)
        .legal_actions
        .iter()
        .any(|a| a.action.ability_id.as_deref() == Some("jc053-discount")));
}

#[test]
fn rewind_preserves_a_composing_intent_but_cancel_and_timeout_only_record_passes() {
    let offered = until(practice("responders", 6), |v| {
        v.response_window.as_ref().is_some_and(|w| w.can_begin)
    });
    let window = offered.view(0, 0).response_window.unwrap();
    let begin = cmd(
        &offered,
        SessionAction::BeginResponse {
            window_id: window.id.clone(),
            intent_id: "slow".into(),
        },
    );
    let selecting =
        RoomEnvelope::from_persisted(&submit(&offered, 0, begin.clone()).state).unwrap();
    let cancel = cmd(
        &selecting,
        SessionAction::CancelAndPass {
            window_id: window.id.clone(),
            intent_id: "slow".into(),
        },
    );
    let cancelled = submit(&selecting, 0, cancel.clone());
    assert!(!cancelled.save_practice);
    let response = selecting
        .view(0, 0)
        .legal_actions
        .iter()
        .find(|a| a.action.ability_id.as_deref() == Some("ceasefire"))
        .unwrap().action.clone();
    let sent = submit(
        &selecting,
        0,
        cmd(
            &selecting,
            SessionAction::SubmitResponse {
                window_id: window.id.clone(),
                intent_id: "slow".into(),
                action: response,
            },
        ),
    );
    assert!(sent.save_practice);
    let editing = undo(
        &RoomEnvelope::from_persisted(&sent.state).unwrap(),
        &selecting,
        60_000,
    );
    let view = editing.view(0, 60_000);
    let current = view.response_window.as_ref().unwrap();
    assert_ne!(current.id, window.id);
    assert_eq!(current.my_intent_id.as_deref(), Some("slow"));
    assert!(view
        .legal_actions
        .iter()
        .any(|a| a.action.ability_id.as_deref() == Some("ceasefire")));
    assert!(!editing.transition(0, Some(cancel), 65_000).unwrap().changed);
    let fresh = undo(&editing, &offered, 90_000);
    let fresh_id = fresh.view(0, 90_000).response_window.unwrap().id;
    assert_ne!(fresh_id, current.id);
    let late = fresh.transition(0, Some(begin), 110_000).unwrap();
    assert!(!late.changed);
    assert_eq!(late.error_code.as_deref(), Some("version_conflict"));
    let timeout = fresh
        .transition(0, None, 90_000 + INTENT_DURATION_MS)
        .unwrap();
    assert!(!timeout.save_practice);
    assert!(
        timeout
            .view
            .practice
            .as_ref()
            .unwrap()
            .steps
            .last()
            .unwrap()
            .passed
    );
    let expired = RoomEnvelope::from_persisted(&timeout.state).unwrap();
    let command = cmd(
        &expired,
        SessionAction::RewindPractice {
            step: fresh.revision,
        },
    );
    let rejected = expired.transition(0, Some(command), 150_000).unwrap();
    assert!(rejected.error_message.unwrap().contains("让过不保存快照"));
}
