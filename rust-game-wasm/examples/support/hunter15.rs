use super::{
    dreamwalker::{attach, command, next_window, see},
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
    ("JC027", &["types", "hide", "expire"], statue),
    (
        "JC026",
        &["search", "decline", "first", "reveal", "later"],
        smith,
    ),
    ("JZ15", &["summer", "reveal", "winter", "other"], king),
    ("JZ18", &["enter", "decline", "winter", "change"], general),
    ("JZ14", &["equal", "fewer", "none"], herald),
    ("JZ17", &["target", "local", "away"], unicorn),
    ("JZ16", &["king", "other", "prepare"], queen),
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
    let chase = held(&mut g, "JC063", 0);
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
    finish(&mut r, &mut t, b == "decline", None);
    let live = r.regions[0].cards.iter().find(|c| c.definition == id);
    assert_eq!(live.is_some(), matches!(b, "decline" | "winter"));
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
    super::dreamwalker::pick(&mut r, &mut t, "jc035-preparation-order", &queen);
    finish(&mut r, &mut t, false, None);
    assert!(r.regions[0]
        .cards
        .iter()
        .any(|c| c.definition == "TK006" && c.controller == 0));
    (r, t)
}
