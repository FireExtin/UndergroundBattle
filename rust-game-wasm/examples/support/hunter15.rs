use super::{
    dreamwalker::{attach, command, next_window, pick, see},
    dreamwalker02::{deploy, priority},
    next20::{choose, deck as library, field, fund, held, initial, reject, until},
    veil07::finish,
    *,
};

type Tape = (RoomEnvelope, Vec<Value>);
type Scenario = fn(Game, &str, &str) -> Tape;

const CASES: &[(&str, &[&str], Scenario)] = &[
    ("JC025", &["play", "reveal", "loyalty", "search"], badge),
    ("JZ11", &["barrier", "lost"], foot),
    ("JZ12", &["enter", "move"], companion),
    ("JZ13", &["enemy", "away", "own"], thief),
    ("JZ09", &["exact", "zero"], commander),
    ("JZ19", &["fairy", "human", "lost"], bridge),
    (
        "JC027",
        &["types", "attachment", "hide", "expire", "sweep", "seat"],
        statue,
    ),
    (
        "JC026",
        &["search", "decline", "first", "reveal", "later"],
        smith,
    ),
    ("JZ15", &["summer", "reveal", "winter", "other"], king),
    (
        "JZ18",
        &["enter", "decline", "winter", "change", "recheck"],
        general,
    ),
    ("JZ14", &["equal", "fewer", "none"], herald),
    ("JZ17", &["target", "area", "local", "away"], unicorn),
    ("JZ16", &["king", "other", "prepare"], queen),
    (
        "JZ10",
        &["kill", "decline", "survive", "prevent", "other"],
        shrike,
    ),
    (
        "LC02",
        &[
            "entry",
            "move",
            "low",
            "friendly",
            "loyalty",
            "inspect",
            "decline",
            "monitor",
            "passive",
            "destroy",
            "hiddenSweep",
            "area",
        ],
        oriole,
    ),
    ("JZ20", &["paid", "zero", "free", "winter"], autumn),
    (
        "WM082",
        &[
            "wild",
            "mountain",
            "destroyed",
            "both",
            "ordinary",
            "move",
            "barriers",
        ],
        elk,
    ),
];

fn visit(mut save: impl FnMut(Value)) {
    for (mode, seed) in [("duel", u64::MAX), ("teams", 9007199254740993)] {
        for &(id, branches, scenario) in CASES {
            for &branch in branches {
                let g = prepared_game(mode, "102938475610293847561048", seed);
                let (_, steps) = scenario(g, id, branch);
                save(
                    json!({"name":format!("p3b15-{id}-{branch}-{mode}"),"steps":steps,
                    "seed":seed.to_string(),"effectCards":[id],"syntheticInitialLayout":true,
                    "postInitialStateInjection":false}),
                );
            }
        }
        let mut draft = deck::preset("hunters").unwrap();
        draft.society_id = None;
        draft.cards = CASES
            .iter()
            .map(|(id, _, _)| catalog::DeckEntry {
                card_id: (*id).into(),
                count: 1,
            })
            .chain(std::iter::once(catalog::DeckEntry {
                card_id: "JC125".into(),
                count: 33,
            }))
            .collect();
        let mut over_limit = draft.clone();
        over_limit
            .cards
            .iter_mut()
            .find(|e| e.card_id == "JC025")
            .unwrap()
            .count = 4;
        over_limit.cards.last_mut().unwrap().count -= 3;
        assert!(deck::validate(over_limit).is_err());
        let (_, steps) = super::hunter13::start_lobby(mode, seed, draft);
        save(
            json!({"name":format!("p3b15-public-lobby-{mode}"),"steps":steps,"seed":seed.to_string(),
            "effectCards":CASES.iter().map(|c| c.0).collect::<Vec<_>>(),"postInitialStateInjection":false}),
        );
    }
}

pub(super) fn record(writer: &mut FixtureWriter) {
    visit(|case| writer.push(case));
}

#[test]
fn printed_cards() {
    visit(drop);
}

fn activate(id: &str, key: &str) -> Action {
    Action {
        ability_id: Some(key.into()),
        ..command("activate", id, None)
    }
}

fn hidden(g: &mut Game, id: &str, seat: usize, region: usize) -> String {
    let instance = field(g, id, seat, region);
    g.regions[region].cards.last_mut().unwrap().face_down = true;
    instance
}

fn badge(mut g: Game, id: &str, branch: &str) -> Tape {
    let badge = attach(&mut g, id, "society:p0", 0);
    let host = field(&mut g, "JC125", 0, 0);
    let hits = library(&mut g, 0, &["JC125", "LC30"]);
    fund(
        &mut g,
        0,
        if branch == "loyalty" { "JC125" } else { id },
        if branch == "reveal" { 3 } else { 1 },
    );
    let play = match branch {
        "reveal" => command("reveal", &hidden(&mut g, "JC022", 0, 0), None),
        "loyalty" => command("play", &held(&mut g, "XQ07", 0), Some(&host)),
        _ => command("play", &held(&mut g, id, 0), Some("society:p0")),
    };
    let (mut r, mut t) = initial(g);
    if branch == "search" {
        apply_game(&mut r, &mut t, 0, activate(&badge, "search"));
        assert!(r.players[0].graveyard.iter().any(|c| c.definition == id));
        until(&mut r, &mut t, "search");
        assert_eq!(r.pending.as_ref().unwrap().choice.options.len(), 1);
        choose(&mut r, &mut t, vec![hits[1].clone()]);
        assert!(r.players[0].hand.iter().any(|c| c.definition == "LC30"));
    } else {
        apply_game(&mut r, &mut t, 0, activate(&badge, "discount"));
        finish(&mut r, &mut t, false, None);
        priority(&mut r, &mut t, 0);
        if branch == "loyalty" {
            reject(&mut r, &mut t, 0, play);
            assert_eq!(r.modifiers[0].uses, 1);
        } else {
            apply_game(&mut r, &mut t, 0, play);
            finish(&mut r, &mut t, false, None);
            assert!(r.players[0].assets.iter().all(|c| c.exhausted));
            assert!(r.modifiers.iter().all(|m| m.uses == 0));
        }
    }
    (r, t)
}

fn foot(mut g: Game, id: &str, b: &str) -> Tape {
    let foe = g.capacity() / 2;
    let host = field(&mut g, "JC125", 0, 0);
    let foot = attach(&mut g, id, &host, 0);
    library(&mut g, 0, &["JC125", "JC014"]);
    let response = held(&mut g, "JC091", foe);
    fund(&mut g, foe, "JC091", 3);
    let (mut r, mut t) = initial(g);
    apply_game(&mut r, &mut t, 0, activate(&foot, "barrier"));
    assert!(r.players[0].graveyard.iter().any(|c| c.definition == id));
    if b == "lost" {
        priority(&mut r, &mut t, foe);
        apply_game(&mut r, &mut t, foe, command("play", &response, Some(&host)));
    }
    until(&mut r, &mut t, "investigation");
    assert_eq!(r.pending.as_ref().unwrap().seat, 0);
    assert_eq!(
        r.turn_attribute_modifiers
            .iter()
            .any(|m| m.target_instance == host && m.grants_barrier),
        b == "barrier"
    );
    finish(&mut r, &mut t, false, None);
    (r, t)
}

fn companion(mut g: Game, id: &str, b: &str) -> Tape {
    let other = field(&mut g, "JC125", 1, 0);
    let bridge = held(&mut g, "JZ19", 0);
    let actor = if b == "enter" {
        held(&mut g, id, 0)
    } else {
        field(&mut g, id, 0, 1)
    };
    fund(&mut g, 0, "JC014", 1);
    let (mut r, mut t) = initial(g);
    let a = if b == "enter" {
        deploy(&actor, Some(0))
    } else {
        Action {
            selected: Some(vec![actor.clone(), "region:0".into()]),
            ..command("play", &bridge, None)
        }
    };
    apply_game(&mut r, &mut t, 0, a);
    until(&mut r, &mut t, "trigger");
    assert_eq!(
        r.pending
            .as_ref()
            .unwrap()
            .choice
            .options
            .iter()
            .map(|o| &o.id)
            .collect::<Vec<_>>(),
        [&other]
    );
    choose(&mut r, &mut t, vec![other.clone()]);
    finish(&mut r, &mut t, false, None);
    assert_eq!(see(&r, &other).unwrap().permanent_combat_markers, 1);
    (r, t)
}

fn thief(mut g: Game, id: &str, b: &str) -> Tape {
    let foe = g.capacity() / 2;
    field(&mut g, id, 0, usize::from(b == "away"));
    let winner = if b == "own" { 0 } else { foe };
    field(&mut g, "JZ09", winner, 0);
    if g.capacity() == 4 {
        field(&mut g, "JZ09", winner + 1, 0);
    }
    library(&mut g, 0, &["XQ52", "JC125", "JC125"]);
    g.window = Some(Window::Before(0, 0));
    let (mut r, mut t) = initial(g);
    next_window(&mut r, &mut t, |w| *w == Window::After(0, 0));
    finish(&mut r, &mut t, false, None);
    assert_eq!(
        r.players[..foe].iter().map(|p| p.hand.len()).sum::<usize>(),
        usize::from(b != "away"),
        "{b}"
    );
    (r, t)
}

fn commander(mut g: Game, id: &str, b: &str) -> Tape {
    let leader = field(&mut g, id, 0, 0);
    library(&mut g, 0, &["JC125", "LC30", "JC022"]);
    fund(&mut g, 0, "JC125", 4);
    let (mut r, mut t) = initial(g);
    let a = Action {
        amount: Some(if b == "exact" { 4 } else { 0 }),
        ..activate(&leader, "recruit")
    };
    apply_game(&mut r, &mut t, 0, a.clone());
    until(&mut r, &mut t, "search");
    let opts = &r.pending.as_ref().unwrap().choice.options;
    assert_eq!(opts.len(), usize::from(b == "exact"));
    let selected = opts.iter().map(|o| o.id.clone()).collect();
    choose(&mut r, &mut t, selected);
    finish(&mut r, &mut t, false, None);
    assert_eq!(
        r.regions[0].cards.iter().any(|c| c.definition == "LC30"),
        b == "exact"
    );
    priority(&mut r, &mut t, 0);
    reject(
        &mut r,
        &mut t,
        0,
        Action {
            amount: Some(0),
            ..a
        },
    );
    (r, t)
}

fn bridge(mut g: Game, id: &str, b: &str) -> Tape {
    let foe = g.capacity() / 2;
    let mover = field(&mut g, if b == "fairy" { "JC022" } else { "JC125" }, 0, 0);
    let spell = held(&mut g, id, 0);
    let response = held(&mut g, "JC091", foe);
    fund(&mut g, 0, "JC014", 1);
    fund(&mut g, foe, "JC091", 3);
    let (mut r, mut t) = initial(g);
    let play = |region: &str| Action {
        selected: Some(vec![mover.clone(), region.into()]),
        ..command("play", &spell, None)
    };
    reject(&mut r, &mut t, 0, play("region:0"));
    apply_game(&mut r, &mut t, 0, play("region:1"));
    if b == "lost" {
        priority(&mut r, &mut t, foe);
        apply_game(
            &mut r,
            &mut t,
            foe,
            command("play", &response, Some(&mover)),
        );
    }
    finish(&mut r, &mut t, false, None);
    assert_eq!(
        r.regions[1].cards.iter().any(|c| c.id == mover),
        b != "lost"
    );
    assert_eq!(
        r.turn_attribute_modifiers
            .iter()
            .any(|m| m.target_instance == mover && m.black_combat == 1),
        b == "fairy"
    );
    (r, t)
}

fn society(g: &mut Game, seat: usize, face: &str) {
    let card = g.make_card(face, seat);
    g.players[seat].society_zone.card = Some(card);
}

fn statue(mut g: Game, id: &str, b: &str) -> Tape {
    let region = g.regions[0].card.id.clone();
    let statue = attach(&mut g, id, &region, 0);
    let foe = g.capacity() - 1;
    let wave = match b {
        "sweep" => {
            fund(&mut g, 0, "JC050", 5);
            held(&mut g, "JC050", 0)
        }
        "seat" => {
            g.active_team = g.team(foe);
            g.window = Some(Window::Action(g.active_team));
            fund(&mut g, foe, "JZ62", 5);
            held(&mut g, "XG33", foe)
        }
        _ => String::new(),
    };
    let chase = held(&mut g, "JC063", 0);
    let demolish = held(&mut g, "JC135", 0);
    let bridge = held(&mut g, "JZ19", 0);
    let rabbit = held(&mut g, "JZ11", 0);
    fund(&mut g, 0, "JC063", 4);
    fund(&mut g, 0, "JC014", 3);
    if b == "expire" {
        g.window = Some(Window::End);
    }
    let (mut r, mut t) = initial(g);
    apply_game(&mut r, &mut t, 0, activate(&statue, "goblin"));
    finish(&mut r, &mut t, false, None);
    let view = r.game.view(0).attachments.remove(0).card;
    assert_eq!(view.defense, Some(1));
    let icons = view.icons.unwrap();
    assert_eq!(
        (icons.investigation, icons.combat, icons.influence),
        (1, 1, 1)
    );
    assert!(view.current_subtypes.unwrap().contains(&"地精".to_string()));
    match b {
        "sweep" => {
            priority(&mut r, &mut t, 0);
            apply_game(&mut r, &mut t, 0, command("play", &wave, None));
            pick(&mut r, &mut t, "target", "region:0");
            finish(&mut r, &mut t, false, None);
            assert!(r.players[0].graveyard.iter().any(|c| c.definition == id));
        }
        "seat" => {
            priority(&mut r, &mut t, foe);
            apply_game(&mut r, &mut t, foe, command("play", &wave, Some("p0")));
            pick(&mut r, &mut t, "seatSelection", &statue);
            finish(&mut r, &mut t, false, None);
            assert!(r.players[0].graveyard.iter().any(|c| c.definition == id));
        }
        "attachment" => {
            priority(&mut r, &mut t, 0);
            apply_game(
                &mut r,
                &mut t,
                0,
                Action {
                    amount: Some(2),
                    ..command("play", &demolish, Some(&statue))
                },
            );
            finish(&mut r, &mut t, false, None);
            assert!(r.players[0].graveyard.iter().any(|c| c.definition == id));
        }
        "expire" => {
            next_window(&mut r, &mut t, |w| matches!(w, Window::Prepare));
            assert!(r.game.view(0).attachments[0].card.defense.is_none());
        }
        "hide" => {
            priority(&mut r, &mut t, 0);
            let a = r
                .legal_actions(0)
                .into_iter()
                .map(|a| a.action)
                .find(|a| {
                    a.card_id.as_ref() == Some(&chase) && a.target_id.as_ref() == Some(&statue)
                })
                .unwrap();
            apply_game(&mut r, &mut t, 0, a);
            finish(&mut r, &mut t, false, None);
            let back = r.regions[0]
                .cards
                .iter()
                .find(|c| c.definition == id && c.face_down)
                .unwrap()
                .id
                .clone();
            priority(&mut r, &mut t, 0);
            reject(&mut r, &mut t, 0, command("reveal", &back, None));
        }
        _ => {
            priority(&mut r, &mut t, 0);
            apply_game(&mut r, &mut t, 0, command("play", &rabbit, Some(&statue)));
            finish(&mut r, &mut t, false, None);
            assert!(r.attachments.iter().any(|a| a.host_id == statue));
            priority(&mut r, &mut t, 0);
            let a = Action {
                selected: Some(vec![statue.clone(), "region:1".into()]),
                ..command("play", &bridge, None)
            };
            apply_game(&mut r, &mut t, 0, a);
            finish(&mut r, &mut t, false, None);
            assert!(r
                .attachments
                .iter()
                .any(|a| a.card.id == statue && a.host_id == region));
        }
    }
    (r, t)
}

fn smith(mut g: Game, id: &str, b: &str) -> Tape {
    let host = field(&mut g, "JC125", 0, 0);
    let play_smith = matches!(b, "search" | "decline" | "later");
    let smith = if play_smith {
        held(&mut g, id, 0)
    } else {
        field(&mut g, id, 0, 0)
    };
    let first = held(&mut g, "JZ11", 0);
    let second = held(&mut g, "JZ11", 0);
    let gear = hidden(&mut g, "JC121", 0, 0);
    let cards = library(&mut g, 0, &["JC125", "JC020", "JZ11"]);
    fund(&mut g, 0, "JC014", 6);
    let (mut r, mut t) = initial(g);
    if b == "later" {
        apply_game(&mut r, &mut t, 0, command("play", &first, Some(&host)));
        finish(&mut r, &mut t, false, None);
        priority(&mut r, &mut t, 0);
    }
    if play_smith {
        apply_game(&mut r, &mut t, 0, deploy(&smith, Some(0)));
        if b == "search" {
            dreamwalker::pick(&mut r, &mut t, "trigger", "accept");
            dreamwalker::pick(&mut r, &mut t, "search", &cards[2]);
            assert!(r.players[0]
                .hand
                .iter()
                .any(|c| c.definition == "JZ11" && c.id != first && c.id != second));
        } else {
            finish(&mut r, &mut t, true, None);
        }
    }
    if b == "reveal" {
        apply_game(&mut r, &mut t, 0, command("reveal", &gear, None));
        finish(&mut r, &mut t, true, None);
        assert_eq!(
            r.players[0].assets.iter().filter(|c| c.exhausted).count(),
            3
        );
    }
    if matches!(b, "first" | "reveal" | "later") {
        if b != "later" {
            priority(&mut r, &mut t, 0);
            let before = r.players[0].assets.iter().filter(|c| c.exhausted).count();
            apply_game(&mut r, &mut t, 0, command("play", &first, Some(&host)));
            finish(&mut r, &mut t, false, None);
            assert_eq!(
                r.players[0].assets.iter().filter(|c| c.exhausted).count(),
                before
            );
        }
        priority(&mut r, &mut t, 0);
        let before = r.players[0].assets.iter().filter(|c| c.exhausted).count();
        apply_game(&mut r, &mut t, 0, command("play", &second, Some(&host)));
        finish(&mut r, &mut t, false, None);
        assert_eq!(
            r.players[0].assets.iter().filter(|c| c.exhausted).count(),
            before + 1
        );
    }
    (r, t)
}

fn king(mut g: Game, id: &str, b: &str) -> Tape {
    let summer = matches!(b, "summer" | "reveal");
    society(&mut g, 0, if summer { "MSJZ02" } else { "ZHMSJZ02" });
    field(&mut g, id, 0, 0);
    let subject = if b == "other" { 1 } else { 0 };
    let fairy = if summer {
        if b == "reveal" {
            hidden(&mut g, "JC022", 0, 1)
        } else {
            held(&mut g, "JC022", 0)
        }
    } else {
        field(&mut g, "CQ06", subject, 1)
    };
    let killer = held(&mut g, "JZ55", 0);
    library(&mut g, 0, &["XQ52", "JC125"]);
    fund(&mut g, 0, "JC014", 4);
    fund(&mut g, 0, "JZ55", 2);
    let (mut r, mut t) = initial(g);
    if summer {
        apply_game(
            &mut r,
            &mut t,
            0,
            if b == "reveal" {
                command("reveal", &fairy, None)
            } else {
                deploy(&fairy, Some(0))
            },
        );
        finish(&mut r, &mut t, false, None);
        assert_eq!(
            r.players[0].assets.iter().filter(|c| c.exhausted).count(),
            if b == "reveal" { 4 } else { 2 }
        );
    } else {
        apply_game(&mut r, &mut t, 0, command("play", &killer, Some(&fairy)));
        finish(&mut r, &mut t, false, None);
        assert_eq!(
            r.players[0].hand.iter().any(|c| c.definition == "XQ52"),
            b == "winter"
        );
    }
    (r, t)
}

fn general(mut g: Game, id: &str, b: &str) -> Tape {
    let winter = matches!(b, "winter" | "change");
    society(&mut g, 0, if winter { "ZHMSJZ02" } else { "MSJZ02" });
    field(&mut g, "JZ12", 0, 0);
    field(&mut g, "JC022", 0, 1);
    field(&mut g, "JC022", 1, 1);
    let general = if b == "change" {
        field(&mut g, id, 0, 0)
    } else {
        held(&mut g, id, 0)
    };
    let clock = held(&mut g, "JZ42", 0);
    let response = (b == "recheck").then(|| {
        let keeper = field(&mut g, "JC119", 0, 1);
        let song = super::dreamwalker02::sealed(&mut g, "JZ20", 0, &keeper);
        let kill = held(&mut g, "JC091", 0);
        fund(&mut g, 0, "JC091", 3);
        fund(&mut g, 0, "JC014", 1);
        (keeper, song, kill)
    });
    fund(&mut g, 0, "JC044", if b == "change" { 19 } else { 3 });
    let (mut r, mut t) = initial(g);
    if b == "change" {
        apply_game(
            &mut r,
            &mut t,
            0,
            Action {
                cost_selected: Some(vec![]),
                ..command("play", &clock, None)
            },
        );
    } else {
        apply_game(&mut r, &mut t, 0, deploy(&general, Some(0)));
    }
    if let Some((keeper, song, kill)) = response {
        pick(&mut r, &mut t, "trigger", "accept");
        priority(&mut r, &mut t, 0);
        apply_game(&mut r, &mut t, 0, command("play", &kill, Some(&keeper)));
        pick(&mut r, &mut t, "trigger", "accept");
        free_autumn(&mut r, &mut t, &song);
        pick(&mut r, &mut t, "search", "");
    }
    finish(&mut r, &mut t, b == "decline", None);
    let live = r.regions[0].cards.iter().find(|c| c.definition == id);
    assert_eq!(
        live.is_some(),
        matches!(b, "decline" | "winter" | "recheck")
    );
    if let Some(c) = live {
        assert_eq!(r.defense(c, 0), 2);
        let icons = r.current_icons(c, 0);
        assert_eq!((icons.combat, icons.influence), (2, 2));
    }
    (r, t)
}

fn herald(mut g: Game, id: &str, b: &str) -> Tape {
    let herald = field(&mut g, id, 0, 0);
    let def = if b == "equal" { "JC022" } else { "JZ12" };
    let hit = held(&mut g, def, if b == "none" { 1 } else { 0 });
    held(&mut g, "JZ15", 0);
    held(&mut g, "JC125", 0);
    fund(&mut g, 0, "JC125", 2);
    let (mut r, mut t) = initial(g);
    apply_game(&mut r, &mut t, 0, activate(&herald, "herald"));
    if b != "none" {
        until(&mut r, &mut t, "showCharacter");
        assert_eq!(r.pending.as_ref().unwrap().choice.options.len(), 1);
        choose(&mut r, &mut t, vec![hit]);
    }
    finish(&mut r, &mut t, true, None);
    assert_eq!(
        r.regions[0].cards.iter().any(|c| c.definition == def),
        b != "none"
    );
    (r, t)
}

fn unicorn(mut g: Game, id: &str, b: &str) -> Tape {
    let foe = g.capacity() / 2;
    let unicorn = field(&mut g, id, 0, 0);
    if b == "area" {
        let area = held(&mut g, "JC050", 0);
        fund(&mut g, 0, "JC050", 5);
        let (mut r, mut t) = initial(g);
        apply_game(&mut r, &mut t, 0, command("play", &area, None));
        pick(&mut r, &mut t, "target", "region:0");
        finish(&mut r, &mut t, false, None);
        assert!(r.players[0].graveyard.iter().any(|c| c.definition == id));
        return (r, t);
    }
    let searcher = held(&mut g, "JC122", 0);
    let lock = field(&mut g, "JC122", foe, 0);
    let entry = held(&mut g, "JZ50", 0);
    let own = held(&mut g, "JZ19", 0);
    fund(&mut g, 0, "JZ50", 5);
    fund(&mut g, 0, "JC014", 2);
    fund(&mut g, foe, "JC125", 2);
    let (mut r, mut t) = initial(g);
    if b == "target" {
        reject(
            &mut r,
            &mut t,
            0,
            Action {
                selected: Some(vec![unicorn.clone(), "region:1".into()]),
                ..command("play", &own, None)
            },
        );
        apply_game(&mut r, &mut t, 0, deploy(&searcher, Some(0)));
        priority(&mut r, &mut t, foe);
        let action_key = &catalog::card("JC122")
            .abilities
            .iter()
            .find(|a| !a.triggered)
            .unwrap()
            .key;
        reject(
            &mut r,
            &mut t,
            foe,
            Action {
                ability_id: Some(action_key.clone()),
                ..command("activate", &lock, Some(&unicorn))
            },
        );
    } else {
        let dst = usize::from(b == "away");
        apply_game(&mut r, &mut t, 0, deploy(&entry, Some(dst)));
        finish(&mut r, &mut t, false, None);
        let c = r.regions[dst]
            .cards
            .iter()
            .find(|c| c.definition == "JZ50")
            .unwrap();
        assert_eq!(c.exhausted, b == "local");
    }
    (r, t)
}

fn queen(mut g: Game, id: &str, b: &str) -> Tape {
    let queen = field(&mut g, id, 0, 0);
    if b != "prepare" {
        field(&mut g, "JZ15", usize::from(b == "other"), 1);
    }
    g.window = Some(Window::End);
    let (mut r, mut t) = initial(g);
    let c = r.game.view(0).regions[0]
        .characters
        .iter()
        .find(|c| c.instance_id == queen)
        .unwrap()
        .clone();
    assert_eq!(c.current_leader.is_some(), b != "king");
    assert_eq!(c.current_barrier == Some(true), b == "king");
    next_window(&mut r, &mut t, |w| *w == Window::Prepare);
    pick(&mut r, &mut t, "jc035-preparation-order", &queen);
    finish(&mut r, &mut t, false, None);
    assert!(r.regions[0]
        .cards
        .iter()
        .any(|c| c.definition == "TK006" && c.controller == 0));
    (r, t)
}

fn shrike(mut g: Game, id: &str, b: &str) -> Tape {
    let foe = g.capacity() - 1;
    let bird = hidden(&mut g, id, 0, 0);
    let victim = field(
        &mut g,
        if matches!(b, "survive" | "other") {
            "JC061"
        } else {
            "JC125"
        },
        foe,
        0,
    );
    if b == "prevent" {
        attach(&mut g, "BQ024", &victim, foe);
    }
    let bystander = field(&mut g, "JC125", foe, 1);
    let murder = held(&mut g, "JC091", 0);
    fund(&mut g, 0, "JC014", 4);
    fund(&mut g, 0, "JC091", 3);
    let (mut r, mut t) = initial(g);
    apply_game(&mut r, &mut t, 0, command("reveal", &bird, None));
    pick(&mut r, &mut t, "trigger", &victim);
    if matches!(b, "kill" | "decline") {
        until(&mut r, &mut t, "trigger");
        choose(
            &mut r,
            &mut t,
            if b == "kill" {
                vec!["accept".into()]
            } else {
                vec![]
            },
        );
        if b == "kill" {
            pick(&mut r, &mut t, "moveRegion", "region:1");
        }
        assert!(see(&r.game, &victim).is_none());
    } else {
        finish(&mut r, &mut t, false, None);
        assert_eq!(
            see(&r.game, &victim).unwrap().wounds,
            u32::from(b != "prevent")
        );
        if b == "other" {
            priority(&mut r, &mut t, 0);
            apply_game(
                &mut r,
                &mut t,
                0,
                command("play", &murder, Some(&bystander)),
            );
        }
    }
    finish(&mut r, &mut t, false, None);
    let live = r.regions[usize::from(b == "kill")]
        .cards
        .iter()
        .find(|c| c.definition == id)
        .unwrap();
    assert_eq!(live.face_down, b == "kill");
    (r, t)
}

fn oriole(mut g: Game, id: &str, b: &str) -> Tape {
    let foe = g.capacity() - 1;
    let owner = if b == "friendly" {
        usize::from(g.capacity() == 4)
    } else {
        foe
    };
    let bird = hidden(&mut g, id, owner, 0);
    let subject = if b == "low" { "JC122" } else { "JC124" };
    let entrant = if b == "move" {
        field(&mut g, subject, 0, 1)
    } else {
        held(&mut g, subject, 0)
    };
    let monitor = field(&mut g, "JC057", 0, 0);
    let inspector = if b == "passive" {
        field(&mut g, "WM076", foe, 0)
    } else {
        monitor.clone()
    };
    let other = hidden(&mut g, "JC125", owner, 1);
    let visitor = held(&mut g, id, 0);
    let spell = match b {
        "inspect" | "decline" => "JC062",
        "area" => "JC050",
        "hiddenSweep" => "XQ27",
        "move" => "JZ19",
        _ => "LC28",
    };
    let cast = held(&mut g, spell, 0);
    library(&mut g, 0, &["XQ52", "JC125"]);
    fund(&mut g, 0, "JC014", 6);
    fund(&mut g, 0, spell, 5);
    if b != "loyalty" {
        fund(&mut g, owner, "JC014", 1);
    }
    let (mut r, mut t) = initial(g);
    reject(&mut r, &mut t, 0, deploy(&visitor, Some(0)));
    match b {
        "move" => apply_game(
            &mut r,
            &mut t,
            0,
            Action {
                selected: Some(vec![entrant, "region:0".into()]),
                ..command("play", &cast, None)
            },
        ),
        "entry" | "low" | "friendly" | "loyalty" => {
            apply_game(&mut r, &mut t, 0, deploy(&entrant, Some(0)))
        }
        "inspect" | "decline" => apply_game(
            &mut r,
            &mut t,
            0,
            Action {
                selected: Some(vec![bird.clone(), other]),
                ..command("play", &cast, None)
            },
        ),
        "monitor" | "passive" => apply_game(
            &mut r,
            &mut t,
            0,
            command("inspect-hidden", &inspector, Some(&bird)),
        ),
        "destroy" => apply_game(&mut r, &mut t, 0, command("play", &cast, Some(&bird))),
        _ => {
            apply_game(&mut r, &mut t, 0, command("play", &cast, None));
            if b == "area" {
                pick(&mut r, &mut t, "target", "region:0");
            }
        }
    }
    if matches!(b, "low" | "friendly" | "loyalty") {
        finish(&mut r, &mut t, false, None);
        assert!(see(&r.game, &bird).unwrap().face_down);
    } else {
        until(&mut r, &mut t, "trigger");
        assert_eq!(
            r.pending.as_ref().unwrap().choice.player_id,
            format!("p{owner}")
        );
        assert!(r.inspection_receipts.is_empty());
        assert!(r.game.view(0).private_inspections.is_empty());
        choose(
            &mut r,
            &mut t,
            if matches!(b, "decline" | "passive") {
                vec![]
            } else {
                vec!["accept".into()]
            },
        );
        if b == "passive" {
            let seen = r.game.view(0).private_inspections;
            assert!(seen
                .iter()
                .any(|s| s.cards.iter().any(|c| c.card_id.as_deref() == Some(id))));
            assert!(see(&r.game, &bird).unwrap().face_down);
        } else if b == "decline" {
            until(&mut r, &mut t, "jc062-inspection");
            assert!(r
                .game
                .view(0)
                .pending_choice
                .unwrap()
                .preview_cards
                .iter()
                .any(|c| c.card_id.as_deref() == Some(id)));
            choose(&mut r, &mut t, vec![]);
            assert!(r.players[0].hand.iter().any(|c| c.definition == "XQ52"));
        } else {
            pick(&mut r, &mut t, "trigger", &monitor);
            finish(&mut r, &mut t, false, None);
            assert!(see(&r.game, &monitor).is_none());
            assert!(see(&r.game, &bird).is_none());
            assert_eq!(
                r.regions[0]
                    .cards
                    .iter()
                    .any(|c| c.definition == id && !c.face_down),
                b != "area"
            );
            if b == "inspect" {
                assert!(r.players[0].hand.iter().all(|c| c.definition != "XQ52"));
            }
            assert!(r.inspection_receipts.is_empty());
        }
    }
    (r, t)
}

fn free_autumn(r: &mut RoomEnvelope, t: &mut Vec<Value>, sealed: &str) {
    until(r, t, "freeSealedPlay");
    let option = r
        .pending
        .as_ref()
        .unwrap()
        .choice
        .options
        .iter()
        .find(|o| {
            let a: Action = serde_json::from_str(&o.id).unwrap();
            a.card_id.as_deref() == Some(sealed) && a.region == Some(1)
        })
        .unwrap()
        .id
        .clone();
    choose(r, t, vec![option]);
}

fn autumn(mut g: Game, id: &str, b: &str) -> Tape {
    society(&mut g, 0, if b == "winter" { "ZHMSJZ02" } else { "MSJZ02" });
    let society_id = g.players[0].society_zone.card.as_ref().unwrap().id.clone();
    let fairy = field(&mut g, "JZ12", 0, 0);
    let second = field(&mut g, "JC022", 0, 1);
    let other = field(&mut g, "JC022", 1, 0);
    let hits = library(&mut g, 0, &["JZ14", "JZ12", "JC125", "JC022"]);
    fund(&mut g, 0, "JC014", 3);
    let (mut r, mut t) = if b == "free" {
        let keeper = field(&mut g, "JC119", 0, 1);
        let sealed = super::dreamwalker02::sealed(&mut g, id, 0, &keeper);
        let kill = held(&mut g, "JC091", 0);
        fund(&mut g, 0, "JC091", 3);
        let (mut r, mut t) = initial(g);
        apply_game(&mut r, &mut t, 0, command("play", &kill, Some(&keeper)));
        pick(&mut r, &mut t, "trigger", "accept");
        free_autumn(&mut r, &mut t, &sealed);
        (r, t)
    } else {
        let spell = held(&mut g, id, 0);
        let (mut r, mut t) = initial(g);
        let play = Action {
            region: Some(1),
            ..command("play", &spell, None)
        };
        reject(
            &mut r,
            &mut t,
            0,
            Action {
                cost_selected: Some(vec![other]),
                ..play.clone()
            },
        );
        reject(
            &mut r,
            &mut t,
            0,
            Action {
                cost_selected: Some(vec![fairy.clone(), fairy.clone()]),
                ..play.clone()
            },
        );
        apply_game(&mut r, &mut t, 0, play);
        until(&mut r, &mut t, "sacrificeCharacters");
        choose(
            &mut r,
            &mut t,
            if b == "paid" {
                vec![fairy.clone(), second.clone()]
            } else {
                vec![]
            },
        );
        (r, t)
    };
    until(&mut r, &mut t, "search");
    let choice = &r.pending.as_ref().unwrap().choice;
    assert_eq!(
        choice.options.iter().map(|o| &o.id).collect::<Vec<_>>(),
        if b == "paid" {
            vec![&hits[0], &hits[1]]
        } else {
            vec![]
        }
    );
    assert_eq!(
        r.players[0].society_zone.card.as_ref().unwrap().definition,
        if b == "winter" { "ZHMSJZ02" } else { "MSJZ02" }
    );
    let rng = r.random;
    choose(
        &mut r,
        &mut t,
        if b == "paid" {
            vec![hits[1].clone()]
        } else {
            vec![]
        },
    );
    finish(&mut r, &mut t, true, None);
    assert_ne!(r.random, rng);
    assert_eq!(
        r.regions[1].cards.iter().any(|c| c.definition == "JZ12"),
        b == "paid"
    );
    assert_eq!(see(&r.game, &fairy).is_none(), b == "paid");
    assert_eq!(see(&r.game, &second).is_none(), b == "paid");
    let face = r.players[0].society_zone.card.as_ref().unwrap();
    assert_eq!(
        (&face.id, face.definition.as_str()),
        (&society_id, "ZHMSJZ02")
    );
    (r, t)
}

fn elk(mut g: Game, id: &str, b: &str) -> Tape {
    let foe = g.capacity() - 1;
    let terrain = match b {
        "wild" | "both" | "move" => "DQCQ01",
        "mountain" => "DQBQ06",
        _ => "DQJC115",
    };
    g.regions[0].card = g.make_card(terrain, 0);
    g.regions[0].destroyed = matches!(b, "destroyed" | "both");
    let elk = if b == "move" {
        field(&mut g, id, 0, 1)
    } else {
        held(&mut g, id, 0)
    };
    let bridge = held(&mut g, "JZ19", 0);
    let white = field(&mut g, "JZ17", 0, 1);
    let target = field(&mut g, "JC125", 0, 1);
    let rabbit = attach(&mut g, "JZ11", &target, 0);
    let shield = field(&mut g, "JZ18", foe, 1);
    field(&mut g, "JC022", foe, 1);
    society(&mut g, foe, "ZHMSJZ02");
    let gear = held(&mut g, "JZ11", 0);
    let remove = held(&mut g, "JC050", 0);
    library(&mut g, 0, &["XQ52", "JC125"]);
    fund(&mut g, 0, "JC014", 6);
    fund(&mut g, 0, "JC050", 5);
    let (mut r, mut t) = initial(g);
    if b == "move" {
        apply_game(
            &mut r,
            &mut t,
            0,
            Action {
                selected: Some(vec![elk, "region:0".into()]),
                ..command("play", &bridge, None)
            },
        );
    } else {
        apply_game(&mut r, &mut t, 0, deploy(&elk, Some(0)));
    }
    finish(&mut r, &mut t, false, None);
    assert_eq!(
        r.players[0]
            .hand
            .iter()
            .filter(|c| c.definition == "XQ52")
            .count(),
        usize::from(!matches!(b, "ordinary" | "barriers"))
    );
    if b == "barriers" {
        let live = r.regions[0]
            .cards
            .iter()
            .find(|c| c.definition == id)
            .unwrap()
            .id
            .clone();
        priority(&mut r, &mut t, 0);
        reject(&mut r, &mut t, 0, command("play", &gear, Some(&live)));
        reject(
            &mut r,
            &mut t,
            0,
            Action {
                selected: Some(vec![white, "region:0".into()]),
                ..command("play", &bridge, None)
            },
        );
        apply_game(&mut r, &mut t, 0, activate(&rabbit, "barrier"));
        finish(&mut r, &mut t, false, None);
        for cid in [&shield, &target] {
            assert_ne!(
                r.game.view(0).regions[1]
                    .characters
                    .iter()
                    .find(|v| &v.instance_id == cid)
                    .unwrap()
                    .current_barrier,
                Some(true)
            );
        }
        priority(&mut r, &mut t, 0);
        apply_game(&mut r, &mut t, 0, command("play", &remove, None));
        pick(&mut r, &mut t, "target", "region:0");
        finish(&mut r, &mut t, false, None);
        let v = &r.game.view(0).regions[1].characters;
        assert_eq!(
            v.iter()
                .find(|c| c.instance_id == shield)
                .unwrap()
                .current_barrier,
            Some(true)
        );
        assert_ne!(
            v.iter()
                .find(|c| c.instance_id == target)
                .unwrap()
                .current_barrier,
            Some(true)
        );
    }
    (r, t)
}
