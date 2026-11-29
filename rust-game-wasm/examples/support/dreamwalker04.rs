use super::{
    dreamwalker::{command, pick, see},
    next20::{choose, deck, field, fund, held, initial, pass, reject, settle, until},
    *,
};
use hegemony_server::model::SealedCard;

const CASES: &[(&str, &[&str])] = &[
    ("WM075", &["host", "ordinary"]),
    ("XG34", &["ten", "zero", "short"]),
    ("WM089", &["play", "rumor"]),
    ("WM072", &["two", "zero"]),
    ("WM073", &["eyes"]),
    ("XG29", &["nightmare", "ordinary", "lost"]),
    ("XG31", &["play", "reveal", "wound"]),
];

pub(super) fn record(writer: &mut FixtureWriter) {
    for mode in ["duel", "teams"] {
        for &(id, branches) in CASES {
            for branch in branches {
                writer.push(case(id, branch, mode));
            }
        }
    }
}

fn activate(source: &str, key: &str, target: Option<&str>) -> Action {
    Action {
        ability_id: Some(key.into()),
        ..command("activate", source, target)
    }
}

fn seal(g: &mut Game, id: &str, owner: usize, host: &str) -> String {
    let card = g.make_card(id, owner);
    let instance = card.id.clone();
    g.sealed_cards.push(SealedCard {
        card,
        host_id: host.into(),
    });
    instance
}

fn case(id: &str, branch: &str, mode: &str) -> Value {
    let seed = if mode == "duel" {
        u64::MAX
    } else {
        9007199254740993
    };
    let mut g = prepared_game(mode, "102938475610293847561032", seed);
    let enemy = g.players.len() / 2;
    for s in 0..g.players.len() {
        deck(&mut g, s, &["JC125"; 8]);
    }
    let (mut r, mut t) = match id {
        "WM075" => {
            fund(&mut g, 0, "JZ62", 1);
            let host = field(
                &mut g,
                if branch == "host" { "JZ65" } else { "JC125" },
                enemy,
                0,
            );
            let old = g.current_icons(see(&g, &host).unwrap(), 0);
            seal(&mut g, "JC125", 0, &host);
            let src = held(&mut g, id, 0);
            let (mut r, mut t) = initial(g);
            apply_game(&mut r, &mut t, 0, command("play", &src, Some(&host)));
            settle(&mut r, &mut t);
            assert_eq!(
                r.current_icons(see(&r, &host).unwrap(), 0).investigation,
                old.investigation + u32::from(branch == "host")
            );
            (r, t)
        }
        "XG34" => {
            fund(&mut g, 0, "JZ62", 8);
            let mut defs = vec!["WM069", "JZ58", "JC125"];
            if branch != "short" {
                defs.extend(["JC125"; 7]);
                defs.push("JZ58");
            }
            let ids = deck(&mut g, 0, &defs);
            let src = held(&mut g, id, 0);
            if branch == "zero" {
                g.players[0].society_zone.exposure = 1;
            }
            let (mut r, mut t) = initial(g);
            if branch == "zero" {
                reject(&mut r, &mut t, 0, command("asset", &src, None));
            }
            apply_game(&mut r, &mut t, 0, command("play", &src, None));
            until(&mut r, &mut t, "search");
            let hits: Vec<_> = r
                .pending
                .as_ref()
                .unwrap()
                .choice
                .options
                .iter()
                .map(|o| o.id.clone())
                .collect();
            assert_eq!(hits, &ids[..2]);
            for s in 1..r.players.len() {
                assert!(r.game.view(s).pending_choice.is_none());
            }
            let picks = if branch == "zero" { vec![] } else { hits };
            choose(&mut r, &mut t, picks.clone());
            assert_eq!(r.players[0].hand.len(), picks.len());
            (r, t)
        }
        "WM089" if branch == "play" => {
            let src = held(&mut g, id, 0);
            let (mut r, mut t) = initial(g);
            reject(&mut r, &mut t, 0, command("play", &src, None));
            reject(&mut r, &mut t, 0, command("asset", &src, None));
            (r, t)
        }
        "WM089" => {
            let src = held(&mut g, id, 0);
            let host = field(&mut g, "JC125", 0, 1);
            g.regions[0].card = g.make_card("DQBQ04", 0);
            g.regions[0].influence[0] = catalog::card("DQBQ04").threshold.unwrap() - 1;
            field(&mut g, "JC002", 0, 0);
            g.window = Some(Window::Before(0, 2));
            let (mut r, mut t) = initial(g);
            pick(&mut r, &mut t, "trigger", "accept");
            pick(&mut r, &mut t, "discard", &src);
            pick(&mut r, &mut t, "rumor", &host);
            assert!(r
                .sealed_cards
                .iter()
                .any(|s| s.card.definition == id && s.host_id == host));
            (r, t)
        }
        "WM072" => {
            let n = if branch == "two" { 2 } else { 0 };
            g.regions[0].influence = [0, n];
            let src = held(&mut g, id, 0);
            fund(&mut g, 0, "JZ62", 3);
            let (mut r, mut t) = initial(g);
            apply_game(
                &mut r,
                &mut t,
                0,
                Action {
                    region: Some(0),
                    ..command("play", &src, None)
                },
            );
            settle(&mut r, &mut t);
            assert_eq!(r.regions[0].influence, [n, 0]);
            (r, t)
        }
        "WM073" => {
            let mine = field(&mut g, "JC032", 0, 0);
            field(&mut g, "JC094", enemy, 1);
            let no_eye = field(&mut g, "JC125", enemy, 2);
            let src = held(&mut g, id, 0);
            fund(&mut g, 0, "JZ62", 4);
            let (mut r, mut t) = initial(g);
            apply_game(&mut r, &mut t, 0, command("play", &src, None));
            settle(&mut r, &mut t);
            assert_eq!(see(&r, &mine).unwrap().wounds, 2);
            assert_eq!(see(&r, &no_eye).unwrap().wounds, 0);
            assert!(r.players[enemy]
                .graveyard
                .iter()
                .any(|c| c.definition == "JC094"));
            (r, t)
        }
        "XG29" => {
            let src = field(&mut g, id, 0, 0);
            let target = field(&mut g, "JC032", enemy, 1);
            let card = seal(
                &mut g,
                if branch == "ordinary" {
                    "JC125"
                } else {
                    "JZ58"
                },
                enemy,
                &src,
            );
            fund(&mut g, 0, "JZ62", 2);
            let response = held(&mut g, "JC063", enemy);
            fund(&mut g, enemy, "JC063", 3);
            let (mut r, mut t) = initial(g);
            let action = Action {
                selected: Some(vec![card.clone(), target.clone()]),
                ..activate(&src, "transfer", None)
            };
            assert!(r.legal_actions(0).iter().any(|a| a.action == action));
            apply_game(&mut r, &mut t, 0, action);
            if branch == "lost" {
                while r.priority_team != r.team(enemy) {
                    pass(&mut r, &mut t);
                }
                apply_game(
                    &mut r,
                    &mut t,
                    enemy,
                    Action {
                        option: Some("hide".into()),
                        ..command("play", &response, Some(&target))
                    },
                );
            }
            settle(&mut r, &mut t);
            let moved = r.sealed_cards.iter().find(|s| s.card.id == card).unwrap();
            assert_eq!(moved.card.owner, enemy);
            assert_eq!(
                moved.host_id,
                if branch == "lost" {
                    src
                } else {
                    target.clone()
                }
            );
            if branch != "lost" {
                assert_eq!(
                    see(&r, &target).unwrap().wounds,
                    u32::from(branch == "nightmare")
                );
            }
            (r, t)
        }
        "XG31" => {
            for s in enemy..g.players.len() {
                field(&mut g, "JC094", s, 0);
            }
            let target = field(&mut g, "JC032", enemy, 2);
            let count = 6 - (g.players.len() - enemy) - 1;
            fund(&mut g, 0, "JZ62", count);
            let action = match branch {
                "play" => command("deploy", &held(&mut g, id, 0), None),
                "reveal" => {
                    let src = field(&mut g, id, 0, 1);
                    g.regions[1].cards.last_mut().unwrap().face_down = true;
                    command("reveal", &src, None)
                }
                _ => activate(&field(&mut g, id, 0, 1), "wound", Some(&target)),
            };
            let (mut r, mut t) = initial(g);
            apply_game(&mut r, &mut t, 0, action);
            settle(&mut r, &mut t);
            if branch == "wound" {
                assert_eq!(see(&r, &target).unwrap().wounds, 1);
            } else {
                assert!(r.players[0].assets.iter().all(|c| c.exhausted));
            }
            (r, t)
        }
        _ => panic!("{id}"),
    };
    if r.status == "playing" {
        settle(&mut r, &mut t);
    }
    json!({"name":format!("p3b04-{id}-{branch}-{mode}"),"seed":seed.to_string(),"steps":t,"syntheticInitialLayout":true})
}

#[test]
fn batch_four_commands() {
    for &(id, branches) in CASES {
        for branch in branches {
            for mode in ["duel", "teams"] {
                eprintln!("{id} {branch} {mode}");
                case(id, branch, mode);
            }
        }
    }
}
