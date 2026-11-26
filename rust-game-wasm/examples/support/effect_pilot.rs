//! Small prepared layouts, followed by production Room commands. The recorder
//! restores every transition, including trigger, response and private choices.
use super::*;

pub(super) fn record(writer: &mut FixtureWriter) {
    for card in [
        "JC050", "XQ27", "XQ37", "JZ22", "XQ23", "JZ50", "BQ104", "XQ48", "XQ44", "JZ02",
    ] {
        writer.push(scenario(card, "full", "teams"));
    }
    for card in ["JZ50", "BQ104", "XQ48", "XQ44", "JZ02"] {
        writer.push(scenario(card, "empty", "duel"));
    }
    for card in ["JZ50", "XQ48"] {
        writer.push(scenario(card, "zero", "duel"));
    }
    for card in ["JZ22", "XQ48", "BQ104"] {
        writer.push(scenario(card, "departed-region", "teams"));
    }
    writer.push(scenario("XQ44", "lethal-response", "teams"));
    for card in ["XQ44", "JZ02"] {
        writer.push(scenario(card, "response", "teams"));
        writer.push(scenario(card, "departed-after-search", "duel"));
    }
}

fn initial(room: &RoomEnvelope) -> Vec<Value> {
    vec![step(
        room,
        "initialFixture",
        json!([serde_json::to_string(room).unwrap()]),
        0,
    )]
}

pub(super) fn scenario(id: &str, branch: &str, mode: &str) -> Value {
    let seed = if mode == "duel" {
        u64::MAX
    } else {
        9007199254740993
    };
    let mut game = prepared_game(mode, "223344556677889900112233", seed);
    game.regions[2].influence = [1, 0];
    let enemy = game.players.len() / 2;
    let spell = catalog::card(id).kind == "spell";
    for _ in 0..6 {
        let asset = game.make_card(id, 0);
        game.players[0].assets.push(asset);
    }
    let source = game.make_card(id, 0);
    let source_id = source.id.clone();
    let mut host = game.make_card("JC125", enemy);
    host.face_down = id == "XQ27";
    let mut host_id = host.id.clone();
    game.regions[2].cards.push(host);
    let action = match id {
        "JZ50" => {
            let mut hidden = source;
            hidden.face_down = true;
            game.regions[2].cards.push(hidden);
            Action {
                card_id: Some(source_id),
                ..Action::new("reveal")
            }
        }
        "XQ23" => {
            game.regions[2].cards.push(source);
            Action {
                card_id: Some(source_id),
                ability_id: Some("xq23-return-asset-become-asset".into()),
                target_id: Some(game.players[0].assets[5].id.clone()),
                ..Action::new("activate")
            }
        }
        _ => {
            game.players[0].hand.push(source);
            Action {
                card_id: Some(source_id),
                region: (!spell).then_some(2),
                target_id: (id == "XQ44").then(|| host_id.clone()),
                ..Action::new(if spell { "play" } else { "deploy" })
            }
        }
    };
    let lethal = branch == "lethal-response";
    let response = lethal || branch == "response";
    let reply_definition = if lethal { "JC102" } else { "JC063" };
    let reply = game.make_card(reply_definition, enemy);
    let reply_id = reply.id.clone();
    game.players[enemy].hand.push(reply);
    for _ in 0..2 {
        let asset = game.make_card(reply_definition, enemy);
        game.players[enemy].assets.push(asset);
    }
    let deck = if branch == "empty" {
        vec!["JC047"; 4]
    } else if id == "JZ62" {
        vec!["JC103", "JZ58", "XQ44", "XQ41", "JC032", "JZ62"]
    } else {
        vec!["JC032", "XQ36", "JC125", "JC125", "JC125", "XQ45", "JC005"]
    };
    game.players[0].deck = deck.iter().map(|d| game.make_card(d, 0)).collect();
    let mut room = RoomEnvelope::from_game(game);
    let mut steps = initial(&room);
    if matches!(id, "JC050" | "XQ27" | "XQ23") {
        let mut bad = action.clone();
        bad.region = Some(3);
        let command = RoomCommand {
            command_id: "rejected:fixture".into(),
            expected_version: room.revision,
            action: bad.into(),
        };
        let t = room.transition(0, Some(command.clone()), 0).unwrap();
        assert_eq!(t.outcome, "rejected");
        record_transition(
            &mut room,
            &mut steps,
            "applyRoom",
            json!([0, command, "0"]),
            t,
        );
    }
    apply_game(&mut room, &mut steps, 0, action);
    let mut searches = 0;
    let mut triggers = 0;
    let mut responded = false;
    for _ in 0..50 {
        if let Some(p) = room.pending.clone() {
            let kind = &p.choice.kind;
            let selected = if kind == "trigger" {
                triggers += 1;
                if matches!(id, "JZ02" | "JZ62") {
                    host_id = room.regions[2]
                        .cards
                        .iter()
                        .find(|c| c.definition == id)
                        .unwrap()
                        .id
                        .clone();
                }
                if branch == "departed-region" {
                    // Begin this independent continuation after the original
                    // region and its inhabitants have left the board.
                    let replacement = room.game.make_card("DQJC107", 0);
                    room.game.regions[2].card = replacement;
                    room.game.regions[2].cards.clear();
                    steps = initial(&room);
                }
                vec!["accept".into()]
            } else if kind == "target" {
                vec!["region:2".into()]
            } else {
                searches += 1;
                assert!(kind.ends_with("_search"), "{id} {kind}");
                assert_eq!(
                    p.choice.options.is_empty(),
                    branch == "empty",
                    "{id} {branch}"
                );
                if branch == "departed-after-search" {
                    room.game.regions[2].cards.retain(|c| c.id != host_id);
                    steps = initial(&room);
                }
                let n = if branch == "zero" {
                    0
                } else {
                    p.choice.max.unwrap()
                };
                p.choice
                    .options
                    .iter()
                    .take(n)
                    .map(|o| o.id.clone())
                    .collect()
            };
            apply_game(
                &mut room,
                &mut steps,
                p.seat,
                Action {
                    choice_id: Some(p.choice.id),
                    selected: Some(selected),
                    ..Action::new("choose")
                },
            );
        } else if !room.stack.is_empty() {
            let seat = (0..room.players.len())
                .find(|s| room.team(*s) == room.priority_team && !room.passed.contains(s))
                .unwrap();
            if response && !responded && seat == enemy && (id == "XQ44" || triggers > 0)
            {
                apply_game(
                    &mut room,
                    &mut steps,
                    seat,
                    Action {
                        card_id: Some(reply_id.clone()),
                        target_id: Some(host_id.clone()),
                        option: (!lethal).then(|| "hide".into()),
                        ..Action::new("play")
                    },
                );
                responded = true;
            } else {
                apply_game(&mut room, &mut steps, seat, Action::new("pass"));
            }
        } else {
            break;
        }
    }
    assert!(room.stack.is_empty() && room.pending.is_none());
    let search = matches!(id, "JZ50" | "BQ104" | "XQ48" | "XQ44" | "JZ02" | "JZ62");
    let skipped = response || id == "XQ48" && branch == "departed-region";
    assert_eq!(searches, usize::from(search && !skipped), "{id} {branch}");
    assert_eq!(responded, response);
    if lethal {
        assert!(room.players[enemy].graveyard.iter().any(|c| c.definition == "JC125"));
        assert!(room.players[0].graveyard.iter().any(|c| c.definition == "XQ44"));
        assert_eq!(room.players[0].assets.iter().filter(|c| c.exhausted).count(), 2);
        assert!(room.sealed_cards.is_empty());
    }
    if id == "JZ62" {
        let sealed = room
            .sealed_cards
            .iter()
            .filter(|s| s.host_id == host_id)
            .map(|s| s.card.definition.as_str())
            .collect::<Vec<_>>();
        assert_eq!(
            sealed,
            if branch == "full" {
                vec!["JZ58"]
            } else {
                vec![]
            }
        );
    }
    json!({"name":format!("p2-{id}-{branch}-{mode}"),"seed":seed.to_string(),"steps":steps,"syntheticInitialLayout":true})
}
