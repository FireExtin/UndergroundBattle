//! Identical commands on both kernels, with a persisted Room receipt between choices.
use super::{
    next20::{choose, deck, field, fund, grave, held, initial, reject, settle, until},
    *,
};

pub(super) fn record(writer: &mut FixtureWriter) {
    for mode in ["duel", "teams"] {
        for id in [
            "JZ31", "JZ61", "JC007", "JC131", "WM003", "CQ11", "CQ27", "BQ037", "XQ46", "BQ046",
            "JC049", "WM037", "JC075", "JC006",
        ] {
            writer.push(case(mode, id, "hit"));
        }
        for branch in ["miss", "decline"] {
            writer.push(case(mode, "JZ61", branch));
        }
        writer.push(case(mode, "BQ037", "order"));
        writer.push(case(mode, "CQ27", "empty"));
        writer.push(case(mode, "JC052", "hit"));
        writer.push(case(mode, "CQ13", "leave"));
        writer.push(case(mode, "TK003", "generate"));
        writer.push(case(mode, "JC067", "renown"));
        for id in ["JC086", "BQ080", "JZ53", "XQ38"] {
            writer.push(case(mode, id, "recover"));
        }
    }
}

fn case(mode: &str, id: &str, branch: &str) -> Value {
    let seed = if mode == "teams" {
        9007199254740993
    } else {
        u64::MAX
    };
    let mut g = prepared_game(mode, "1234567890abcdef12345678", seed);
    let mut action = Action::new("deploy");
    let mut chosen = Vec::new();
    match id {
        "JZ31" | "JZ61" => {
            let victim = field(&mut g, id, 0, 0);
            fund(&mut g, 0, "JC102", 2);
            action = Action {
                card_id: Some(held(&mut g, "JC102", 0)),
                target_id: Some(victim),
                ..Action::new("play")
            };
            let hit = if branch == "miss" { "JC125" } else { "JZ58" };
            chosen = deck(&mut g, 0, &["JC125", hit, "JC046"]);
        }
        "JC007" | "JC131" | "WM003" => {
            chosen = deck(&mut g, 0, &["JC125", "JC102", "JC046"]);
            fund(&mut g, 0, if id == "JC131" { "JC014" } else { id }, 5);
            action = match id {
                "WM003" => Action {
                    card_id: Some(field(&mut g, id, 0, 0)),
                    ability_id: Some("search-any-private".into()),
                    ..Action::new("activate")
                },
                "JC007" => Action {
                    card_id: Some(held(&mut g, id, 0)),
                    region: Some(0),
                    ..action
                },
                _ => Action {
                    card_id: Some(held(&mut g, id, 0)),
                    ..Action::new("play")
                },
            };
        }
        "JC086" | "BQ080" | "JZ53" | "XQ38" => {
            let target = grave(&mut g, "CQ27", 0);
            fund(&mut g, 0, "BQ092", 4);
            if id == "XQ38" {
                action = Action {
                    card_id: Some(field(&mut g, id, 0, 0)),
                    ability_id: Some("recover-grave-discard".into()),
                    target_id: Some(target),
                    cost_selected: Some(vec![held(&mut g, "JC125", 0)]),
                    ..Action::new("activate")
                };
            } else {
                chosen.push(target);
                action.card_id = Some(held(&mut g, id, 0));
                action.region = Some(0);
            }
        }
        "TK003" => {
            fund(&mut g, 0, "BQ064", 3);
            action = Action {
                card_id: Some(held(&mut g, "XG19", 0)),
                ability_id: Some("xg19-negotiation".into()),
                option: Some("generate".into()),
                region: Some(0),
                ..Action::new("play")
            };
        }
        "JC067" => {
            let enemy = g.players.len() / 2;
            field(&mut g, id, 0, 0);
            field(&mut g, "JC038", enemy, 0);
            g.window = Some(Window::Before(0, 2));
        }
        "JC052" | "CQ13" => {
            let enemy = g.players.len() / 2;
            field(&mut g, "JC125", 0, 0);
            field(&mut g, "JC125", enemy, 0);
            g.regions[0].cards.last_mut().unwrap().face_down = true;
            field(&mut g, "JC125", enemy, 1);
            if id == "JC052" {
                fund(&mut g, 0, id, 7);
                action.card_id = Some(held(&mut g, id, 0));
                action.region = Some(0);
            } else {
                let victim = field(&mut g, id, 0, 0);
                fund(&mut g, 0, "JC102", 2);
                action = Action {
                    card_id: Some(held(&mut g, "JC102", 0)),
                    target_id: Some(victim),
                    ..Action::new("play")
                };
            }
        }
        "CQ11" | "XQ46" => {
            fund(&mut g, 0, id, 2);
            action.card_id = Some(held(&mut g, id, 0));
            action.region = Some(0);
        }
        "CQ27" => {
            chosen.push(field(&mut g, id, 0, 1));
            if branch != "empty" {
                chosen.push(grave(&mut g, "JC125", 0));
            }
            g.window = Some(Window::End);
            g.jc054_end_step_turn = Some(g.turn);
        }
        "BQ037" => {
            field(&mut g, id, 0, 2);
            let entered = if branch == "order" { "JZ22" } else { "JC029" };
            fund(&mut g, 0, entered, 2);
            action.card_id = Some(held(&mut g, entered, 0));
            action.region = Some(0);
            for blood in ["XQ14", "BQ040"] {
                chosen.push(grave(&mut g, blood, 0));
            }
        }
        "BQ046" | "JC049" | "WM037" => {
            deck(&mut g, 0, &["JC102", "JZ58", "JC125"]);
            if id == "BQ046" {
                g.players[0].honor = 1;
                action = Action {
                    card_id: Some(field(&mut g, id, 0, 0)),
                    ability_id: Some("bq046-bottom-hand".into()),
                    ..Action::new("activate")
                };
            } else {
                fund(&mut g, 0, id, 2);
                action = Action {
                    card_id: Some(held(&mut g, id, 0)),
                    ..Action::new("play")
                };
                if id == "JC049" {
                    action.cost_selected = Some(vec![field(&mut g, "JC125", 0, 0)]);
                } else {
                    chosen.push(held(&mut g, "JC125", 0));
                }
            }
        }
        "JC075" | "JC006" => {
            let seat = if id == "JC075" {
                0
            } else {
                g.players.len() / 2
            };
            let target = field(&mut g, "LC12", seat, 1);
            fund(&mut g, 0, id, 2);
            action = if id == "JC075" {
                Action {
                    card_id: Some(field(&mut g, id, 0, 0)),
                    ability_id: Some("rescue".into()),
                    target_id: Some(target),
                    ..Action::new("activate")
                }
            } else {
                Action {
                    card_id: Some(held(&mut g, id, 0)),
                    target_id: Some(target),
                    ..Action::new("play")
                }
            };
        }
        _ => panic!("unknown fixture {id}"),
    }
    let (mut r, mut steps) = initial(g);
    if id == "XQ46" {
        reject(
            &mut r,
            &mut steps,
            0,
            Action {
                kind: "conceal".into(),
                ..action.clone()
            },
        );
    }
    if id == "JC067" {
        until(&mut r, &mut steps, "trigger");
        choose(&mut r, &mut steps, vec!["accept".into()]);
    } else if id == "CQ27" {
        until(&mut r, &mut steps, "jc035-preparation-order");
        choose(&mut r, &mut steps, vec![chosen[0].clone()]);
    } else {
        apply_game(&mut r, &mut steps, 0, action);
    }
    if matches!(id, "JC086" | "BQ080" | "JZ53") {
        until(&mut r, &mut steps, "trigger");
        choose(&mut r, &mut steps, chosen.clone());
    }
    if id == "BQ037" && branch == "order" {
        until(&mut r, &mut steps, "batch3-entry-order");
        let option = r
            .pending
            .as_ref()
            .unwrap()
            .choice
            .options
            .iter()
            .find(|o| o.id.ends_with("batch3-bq037-feed"))
            .unwrap()
            .id
            .clone();
        choose(&mut r, &mut steps, vec![option]);
    }
    if matches!(id, "JZ31" | "JZ61" | "JC007" | "CQ11" | "BQ037" | "JC052") {
        until(&mut r, &mut steps, "trigger");
        choose(&mut r, &mut steps, vec!["accept".into()]);
    }
    if id == "BQ037" && branch == "order" {
        until(&mut r, &mut steps, "trigger");
        choose(&mut r, &mut steps, vec![]);
    }
    if matches!(id, "JZ61" | "JC007" | "JC131" | "WM003") && branch != "miss" {
        until(&mut r, &mut steps, "search");
        let choice_id = Some(r.pending.as_ref().unwrap().choice.id.clone());
        reject(
            &mut r,
            &mut steps,
            0,
            Action {
                choice_id,
                selected: Some(vec!["absent".into()]),
                ..Action::new("choose")
            },
        );
        choose(
            &mut r,
            &mut steps,
            if branch == "decline" {
                vec![]
            } else {
                vec![chosen[1].clone()]
            },
        );
    }
    if id == "CQ27" && branch != "empty" {
        until(&mut r, &mut steps, "cq27-bottom");
        choose(&mut r, &mut steps, vec![chosen[1].clone()]);
    }
    if id == "BQ037" {
        for blood in chosen.iter() {
            until(&mut r, &mut steps, "batch3-blood");
            choose(&mut r, &mut steps, vec![blood.clone()]);
        }
    }
    if id == "WM037" {
        until(&mut r, &mut steps, "discard");
        choose(&mut r, &mut steps, chosen.clone());
    }
    settle(&mut r, &mut steps);
    match id {
        "JC052" | "CQ13" => {
            assert_eq!(r.regions[0].cards.len(), usize::from(id == "JC052"));
            assert_eq!(r.regions[1].cards.len(), 1);
        }
        "JC086" | "BQ080" | "JZ53" | "XQ38" => assert!(r.players[0].hand.iter().any(|c| c.definition == "CQ27")),
        "TK003" => assert_eq!(r.regions[0].cards.iter().filter(|c| c.definition == id && c.generated.is_some() && !c.face_down).count(), 2),
        "JC067" => {
            assert_eq!(r.influence_contests[0].completed, 2);
            assert_eq!(r.regions[0].influence[0], 1);
        }
        "JZ31" => assert_eq!(r.regions[0].influence[0], 1),
        "JZ61" | "JC007" | "JC131" | "WM003" if branch == "hit" => assert!(r.players[0]
            .hand
            .iter()
            .any(|c| c.definition == if id == "JZ61" { "JZ58" } else { "JC102" })),
        "JZ61" => assert!(r.players[0].hand.is_empty()),
        "CQ11" | "CQ27" => assert!(r.regions[usize::from(id == "CQ27")].cards.iter().any(|c| c
            .definition
            == if id == "CQ27" { "TK001" } else { "TK008" }
            && c.generated.is_some())),
        "BQ037" => assert_eq!(r.attachments.len(), 2),
        "XQ46" => assert!(r.players[0].graveyard.iter().any(|c| c.definition == id)),
        "BQ046" | "JC049" | "WM037" => {
            assert_eq!(r.players[0].hand.len(), if id == "BQ046" { 1 } else { 2 })
        }
        "JC075" | "JC006" => assert!(r
            .players
            .iter()
            .any(|p| p.hand.iter().any(|c| c.definition == "LC12"))),
        _ => {}
    }
    json!({"name":format!("p3s2b-{id}-{branch}-{mode}"),"seed":seed.to_string(),"steps":steps,"syntheticInitialLayout":true})
}
