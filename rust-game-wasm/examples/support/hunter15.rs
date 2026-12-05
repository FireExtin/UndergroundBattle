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
    assert_eq!(r.players[..foe].iter().map(|p| p.hand.len()).sum::<usize>(), usize::from(b != "away"), "{b}");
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
