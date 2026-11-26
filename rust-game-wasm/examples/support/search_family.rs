//! Room commands on the main kernel, with a restore between every two commands.
use super::{
    next20::{choose, deck, field, fund, held, initial, pass, private, reject, settle, until},
    *,
};

pub(super) fn record(writer: &mut FixtureWriter) {
    for id in [
        "JC033",
        "CQ16",
        "CQ08",
        "CQ08-prepare",
        "CQ17",
        "JC032",
        "JZ28",
        "JZ51",
        "BQ036",
    ] {
        for branch in ["full", "no-hits", "empty", "departed"] {
            writer.push(scenario(id, branch));
        }
    }
    for id in ["JZ51", "BQ036"] {
        writer.push(scenario(id, "zero"));
    }
}

fn scenario(id: &str, branch: &str) -> Value {
    let teams = matches!(branch, "full" | "departed");
    let (mode, seed) = if teams {
        ("teams", 9007199254740993)
    } else {
        ("duel", u64::MAX)
    };
    let mut g = prepared_game(mode, "1234567890abcdef12345678", seed);
    let card = id.split('-').next().unwrap();
    let enemy = g.players.len() / 2;
    fund(&mut g, 0, card, 6);
    let (hit, top, kind) = match id {
        "JC033" => ("JC029", 0, "batch20_search"),
        "CQ16" => ("BQ054", 0, "batch20_search"),
        "CQ08" => ("CQ08", 0, "next-blue-gray-search"),
        "CQ08-prepare" => ("JZ28", 0, "next-blue-gray-search"),
        "CQ17" => ("CQ16", 0, "next-blue-gray-search"),
        "JC032" => ("JC029", 6, "jc032_top_six"),
        "JZ28" => ("JC029", 4, "next-blue-gray-search"),
        "JZ51" => ("XQ46", 8, "jz51-top-eight"),
        "BQ036" => ("BQ022", 6, "batch4-bq036-search"),
        _ => panic!("{id}"),
    };
    let mut defs = vec!["JC125"; if top == 0 { 5 } else { top + 1 }];
    if branch == "empty" {
        defs.clear();
    } else {
        if branch != "no-hits" {
            defs[0] = hit;
            defs[2] = hit;
        }
        if top > 0 {
            defs[top] = hit;
        }
    }
    let ids = deck(&mut g, 0, &defs);
    let mut action = Action::new("activate");
    if id == "JZ28" {
        field(&mut g, card, 0, 0);
        held(&mut g, "JC125", enemy);
        let attachment = held(&mut g, "JZ29", 0);
        action = Action {
            card_id: Some(attachment),
            target_id: Some("society:p0".into()),
            ..Action::new("play")
        };
    } else if id == "CQ08-prepare" {
        for region in [0, 1, 1] {
            field(&mut g, card, 0, region);
        }
        g.window = Some(Window::End);
        g.jc054_end_step_turn = Some(g.turn);
    } else if id == "JZ51" {
        action = Action {
            card_id: Some(held(&mut g, card, 0)),
            region: Some(0),
            ..Action::new("deploy")
        };
    } else if matches!(id, "BQ036" | "CQ08") {
        action = Action {
            card_id: Some(field(&mut g, card, 0, 0)),
            ..Action::new("reveal")
        };
        g.regions[0].cards.last_mut().unwrap().face_down = true;
    } else {
        let source = if id == "JC033" {
            let c = g.make_card(card, 0);
            let uid = c.id.clone();
            g.attachments.push(Attachment {
                card: c,
                host_id: "society:p0".into(),
            });
            action.region = Some(0);
            uid
        } else {
            field(&mut g, card, 0, 0)
        };
        action.card_id = Some(source);
        action.ability_id = Some(
            match id {
                "JC033" => "batch20-jc033-search",
                "CQ16" => "batch20-cq16-search",
                "CQ17" => "next-bg-cq17-search",
                _ => "top-six-vampire-hidden",
            }
            .into(),
        );
    }

    let (mut room, mut steps) = initial(g);
    if id == "CQ08-prepare" {
        until(&mut room, &mut steps, "jc035-preparation-order");
        let source = room.pending.as_ref().unwrap().choice.options[0].id.clone();
        choose(&mut room, &mut steps, vec![source]);
    } else {
        apply_game(&mut room, &mut steps, 0, action);
        if id == "JZ28" {
            until(&mut room, &mut steps, "trigger");
            choose(&mut room, &mut steps, vec![format!("p{enemy}")]);
            until(&mut room, &mut steps, "discard");
            let discarded = room.players[enemy].hand[0].id.clone();
            choose(&mut room, &mut steps, vec![discarded]);
        }
        if matches!(id, "JZ28" | "JZ51" | "CQ08" | "BQ036") {
            until(&mut room, &mut steps, "trigger");
            choose(&mut room, &mut steps, vec!["accept".into()]);
        }
    }
    // Start a separate saved layout at the region boundary. A declared region
    // target has already passed its guard when the private prompt is visible.
    if branch == "departed" {
        if id == "JC033" {
            until(&mut room, &mut steps, kind);
        }
        room.game.regions[0].card = room.game.make_card("DQJC107", 0);
        room.game.regions[0].cards.clear();
        (room, steps) = initial(room.game);
    }
    if id == "JC032" && matches!(branch, "empty" | "departed") {
        let rng = room.random;
        while !room.stack.is_empty() {
            pass(&mut room, &mut steps);
        }
        assert!(room.pending.is_none());
        assert_eq!(room.random, rng);
    } else {
        until(&mut room, &mut steps, kind);
        let choice = room
            .view(0, room.pacing.last_server_now_ms)
            .game
            .pending_choice
            .unwrap();
        let hits = if matches!(branch, "empty" | "no-hits") {
            vec![]
        } else {
            vec![ids[0].clone(), ids[2].clone()]
        };
        assert_eq!(
            choice
                .options
                .iter()
                .map(|o| o.id.clone())
                .collect::<Vec<_>>(),
            hits,
            "{id}/{branch}"
        );
        assert_eq!(
            choice
                .preview_cards
                .iter()
                .map(|c| &c.instance_id)
                .collect::<Vec<_>>(),
            ids.iter().take(top).collect::<Vec<_>>()
        );
        private(&room, 0, &ids);
        if branch == "full" {
            reject(
                &mut room,
                &mut steps,
                0,
                Action {
                    choice_id: Some(choice.id.clone()),
                    selected: Some(vec![ids[1].clone()]),
                    ..Action::new("choose")
                },
            );
        }
        let count = if branch == "zero" {
            0
        } else {
            choice.max.unwrap()
        };
        choose(
            &mut room,
            &mut steps,
            hits.into_iter().rev().take(count).collect(),
        );
        settle(&mut room, &mut steps);
    }
    json!({"name":format!("p2b-{id}-{branch}-{mode}"),"seed":seed.to_string(),"steps":steps,"syntheticInitialLayout":true})
}
