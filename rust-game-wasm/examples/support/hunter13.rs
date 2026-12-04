use super::{
    dreamwalker::{attach, command, pick, see},
    dreamwalker02::{deploy, priority},
    next20::{deck, field, fund, grave, held, initial, reject, until},
    sage11::act,
    veil07::finish,
    *,
};

type Tape = (RoomEnvelope, Vec<Value>);

const CASES: &[(&str, &[&str])] = &[
    ("LC25", &["second"]),
    ("BQ021", &["equipment", "status", "empty", "show"]),
    ("XQ52", &["lobby"]),
    ("BQ017", &["return", "exposed", "barrier"]),
    ("CQ05", &["copy", "show"]),
    ("BQ110", &["recover", "first"]),
    ("BQ023", &["search", "fast"]),
    (
        "LC26",
        &["throw", "tapped", "hostGone", "targetGone", "JC125", "XQ52"],
    ),
    (
        "WM086",
        &["asset", "hand", "noPsychic", "cost", "loyalty", "lostHost"],
    ),
    ("BQ020", &["move", "lost", "day", "night", "contest"]),
];

pub(super) fn record(writer: &mut FixtureWriter) {
    visit(|case| writer.push(case));
}

fn visit(mut save: impl FnMut(Value)) {
    for (mode, seed) in [("duel", u64::MAX), ("teams", 9007199254740993)] {
        for &(id, branches) in CASES {
            for &branch in branches {
                let g = prepared_game(mode, "102938475610293847561046", seed);
                let (_, steps) = match id {
                    "LC25" => dagger(g),
                    "BQ021" => equipment(g, branch),
                    "XQ52" => lobby(mode, seed),
                    "BQ017" => aoi(g, branch),
                    "CQ05" if branch == "copy" => copy(g),
                    "CQ05" => mystic(g, id, false),
                    "BQ110" => recover(g, id, branch),
                    "BQ023" => armory(g, branch),
                    "LC26" => molotov(g, branch),
                    "WM086" => telekinesis(g, branch),
                    "BQ020" if branch == "contest" => mystic(g, id, true),
                    "BQ020" => patrol(g, branch),
                    _ => panic!("{id}"),
                };
                save(
                    json!({"name":format!("p3b13-{id}-{branch}-{mode}"),"steps":steps,
                    "seed":seed.to_string(),"effectCards":[id],"syntheticInitialLayout":id!="XQ52",
                    "postInitialStateInjection":false}),
                );
            }
        }
    }
}

#[test]
fn printed_cards() {
    visit(drop);
}

fn dagger(mut g: Game) -> Tape {
    let foe = g.capacity() / 2;
    let host = field(&mut g, "JC125", foe, 0);
    let vampire = field(&mut g, "JC029", foe, 0);
    let c = held(&mut g, "LC25", 0);
    fund(&mut g, 0, "JC125", 2);
    let (mut r, mut t) = initial(g);
    reject(&mut r, &mut t, 0, command("play", &c, Some(&vampire)));
    apply_game(&mut r, &mut t, 0, command("play", &c, Some(&host)));
    finish(&mut r, &mut t, false, None);
    assert_eq!(r.current_icons(see(&r, &host).unwrap(), 0).combat, 1);
    assert_eq!(
        r.game.view(0).regions[0].characters[0].current_wound,
        Some(1)
    );
    (r, t)
}

fn equipment(mut g: Game, branch: &str) -> Tape {
    let c = held(&mut g, "BQ021", 0);
    fund(&mut g, 0, "JC014", 1);
    let library = if branch == "empty" {
        vec!["JC125"]
    } else {
        vec!["JC125", "LC25", "XQ14"]
    };
    let ids = deck(&mut g, 0, &library);
    let contest = held(&mut g, "WM083", 0);
    for seat in 1..g.capacity() {
        held(&mut g, "JC125", seat);
    }
    let (mut r, mut t) = initial(g);
    reject(&mut r, &mut t, 0, command("asset", &c, None));
    if branch == "show" {
        apply_game(&mut r, &mut t, 0, command("play", &contest, None));
        finish(&mut r, &mut t, false, None);
        assert_eq!(r.mystic_history.last().unwrap().shown[0].value, 4);
    } else {
        apply_game(&mut r, &mut t, 0, command("play", &c, None));
        let i = if branch == "status" { 2 } else { 1 };
        pick(
            &mut r,
            &mut t,
            "search",
            if branch == "empty" { "" } else { &ids[i] },
        );
        if branch != "empty" {
            assert!(r.players[0].hand.iter().any(|h| h.definition == library[i]));
        }
    }
    (r, t)
}

fn lobby(mode: &str, seed: u64) -> Tape {
    let mut draft = deck::preset("hunters").unwrap();
    draft.cards = [("JC125", 5), ("XQ52", 43), ("LC25", 1), ("BQ021", 1)]
        .into_iter()
        .map(|(id, count)| catalog::DeckEntry {
            card_id: id.into(),
            count,
        })
        .collect();
    let mut illegal = draft.clone();
    illegal.cards[2].count = 4;
    assert!(deck::validate(illegal).is_err());
    let mut g = Game::new_with_deck(
        "102938475610293847561046".into(),
        "HUNTER".into(),
        mode.into(),
        "玩家0".into(),
        draft.clone(),
        seed,
    )
    .unwrap();
    for seat in 1..g.capacity() {
        g.join_with_deck(format!("玩家{seat}"), draft.clone())
            .unwrap();
    }
    let (mut r, mut t) = initial(g);
    for seat in 0..r.capacity() {
        apply_game(&mut r, &mut t, seat, Action::new("ready"));
    }
    apply_game(&mut r, &mut t, 0, Action::new("start"));
    assert!(r.players.iter().all(|p| !p.hand.is_empty()));
    (r, t)
}

fn aoi(mut g: Game, branch: &str) -> Tape {
    let host = if branch == "barrier" {
        let id = field(&mut g, "BQ017", 0, 0);
        g.regions[0].cards[0].exhausted = true;
        id
    } else {
        held(&mut g, "BQ017", 0)
    };
    let equipment = grave(&mut g, "LC25", 0);
    grave(&mut g, "XQ14", 0);
    g.players[0].society_zone.exposure = u32::from(branch == "exposed");
    fund(&mut g, 0, "JC014", 2);
    let (mut r, mut t) = initial(g);
    if branch == "barrier" {
        apply_game(&mut r, &mut t, 0, act(&host, "barrier", None));
        finish(&mut r, &mut t, false, None);
        assert_eq!(
            r.game.view(0).regions[0].characters[0].current_barrier,
            Some(true)
        );
    } else {
        apply_game(&mut r, &mut t, 0, deploy(&host, Some(0)));
        finish(&mut r, &mut t, false, Some(&equipment));
        assert_eq!(
            r.attachments
                .iter()
                .any(|a| a.card.definition == "LC25" && a.host_id == r.regions[0].cards[0].id),
            branch == "return"
        );
    }
    (r, t)
}

fn copy(mut g: Game) -> Tape {
    let foe = g.capacity() / 2;
    let copy = field(&mut g, "CQ05", 0, 0);
    let first = field(&mut g, "BQ017", foe, 1);
    g.regions[1].cards[0].permanent_combat_markers = 2;
    attach(&mut g, "LC25", &first, foe);
    let second = field(&mut g, "JC125", foe, 2);
    let kill = held(&mut g, "JC091", 0);
    fund(&mut g, 0, "JC091", 10);
    let (mut r, mut t) = initial(g);
    apply_game(
        &mut r,
        &mut t,
        0,
        act(&copy, "copy-character", Some(&first)),
    );
    finish(&mut r, &mut t, false, None);
    let face = &r.game.view(0).regions[0].characters[0];
    assert_eq!(face.name, "换生灵马克西姆");
    assert_eq!(face.icons.unwrap().combat, 1);
    assert!(face.current_wound.is_none());
    priority(&mut r, &mut t, 0);
    apply_game(&mut r, &mut t, 0, act(&copy, "barrier", None));
    finish(&mut r, &mut t, false, None);
    priority(&mut r, &mut t, 0);
    apply_game(
        &mut r,
        &mut t,
        0,
        act(&copy, "copy-character", Some(&second)),
    );
    finish(&mut r, &mut t, false, None);
    assert_eq!(see(&r, &copy).unwrap().definition, "JC125");
    priority(&mut r, &mut t, 0);
    reject(&mut r, &mut t, 0, act(&copy, "barrier", None));
    apply_game(&mut r, &mut t, 0, command("play", &kill, Some(&copy)));
    finish(&mut r, &mut t, false, None);
    assert!(r.players[0]
        .graveyard
        .iter()
        .any(|c| c.definition == "CQ05"));
    (r, t)
}

fn mystic(mut g: Game, id: &str, hand_action: bool) -> Tape {
    let c = held(&mut g, id, 0);
    let spell = if hand_action {
        held(&mut g, "JC125", 0)
    } else {
        held(&mut g, "WM083", 0)
    };
    fund(&mut g, 0, "JC014", 2);
    for seat in 1..g.capacity() {
        held(&mut g, "JC125", seat);
    }
    let (mut r, mut t) = initial(g);
    let action = if hand_action {
        act(&c, "contest", None)
    } else {
        command("play", &spell, None)
    };
    apply_game(&mut r, &mut t, 0, action);
    finish(&mut r, &mut t, false, None);
    let shown = &r.mystic_history.last().unwrap().shown[0];
    if hand_action {
        assert!(r.players[0].graveyard.iter().any(|p| p.definition == id));
    } else {
        assert_eq!(shown.value, i64::from(catalog::card(id).cost) + 4);
    }
    (r, t)
}

fn recover(mut g: Game, id: &str, branch: &str) -> Tape {
    let foe = g.capacity() / 2;
    let host = field(&mut g, "JC125", if branch == "first" { 0 } else { foe }, 0);
    let card = held(&mut g, id, 0);
    g.players[0].hand.last_mut().unwrap().owner = foe;
    fund(&mut g, 0, "JC091", 6);
    let kill = held(&mut g, "JC091", 0);
    let (mut r, mut t) = initial(g);
    apply_game(&mut r, &mut t, 0, command("play", &card, Some(&host)));
    finish(&mut r, &mut t, false, None);
    let icons = r.current_icons(see(&r, &host).unwrap(), 0);
    assert_eq!(
        (icons.combat, icons.influence),
        (1, u32::from(branch == "first"))
    );
    priority(&mut r, &mut t, 0);
    apply_game(&mut r, &mut t, 0, command("play", &kill, Some(&host)));
    finish(&mut r, &mut t, false, None);
    assert!(r.players[0]
        .hand
        .iter()
        .any(|c| c.definition == id && c.owner == foe && c.controller == 0));
    (r, t)
}

fn armory(mut g: Game, b: &str) -> Tape {
    let armory = attach(&mut g, "BQ023", "society:p0", 0);
    let host = field(&mut g, "JC125", 0, 0);
    let equipment = held(&mut g, "LC25", 0);
    let other = held(&mut g, "XQ14", 0);
    fund(&mut g, 0, "JC014", 4);
    let library = deck(&mut g, 0, &["LC25", "JC125"]);
    if b == "fast" {
        g.window = Some(Window::Before(0, 0));
    }
    let (mut r, mut t) = initial(g);
    if b == "fast" {
        reject(&mut r, &mut t, 0, command("play", &other, Some(&host)));
        apply_game(&mut r, &mut t, 0, command("play", &equipment, Some(&host)));
        finish(&mut r, &mut t, false, None);
        assert!(r.attachments.iter().any(|a| a.host_id == host));
    } else {
        apply_game(&mut r, &mut t, 0, act(&armory, "search", None));
        pick(&mut r, &mut t, "search", &library[0]);
        assert!(r.attachments[0].card.exhausted);
        assert_eq!(
            r.players[0]
                .hand
                .iter()
                .filter(|c| c.definition == "LC25")
                .count(),
            2
        );
    }
    (r, t)
}

fn molotov(mut g: Game, b: &str) -> Tape {
    let foe = g.capacity() / 2;
    let grave_action = matches!(b, "JC125" | "XQ52");
    let host = field(&mut g, if grave_action { b } else { "JC125" }, 0, 0);
    g.regions[0].cards[0].exhausted = b == "tapped";
    let target = field(&mut g, "JC018", foe, 0);
    let other = field(&mut g, "XQ52", foe, 1);
    let c = if grave_action {
        grave(&mut g, "LC26", 0)
    } else {
        attach(&mut g, "LC26", &host, 0)
    };
    let kill = held(&mut g, "JC091", foe);
    fund(&mut g, 0, "JC125", 1);
    fund(&mut g, foe, "JC091", 4);
    let (mut r, mut t) = initial(g);
    if grave_action {
        let action = |who: String| Action {
            cost_selected: Some(vec![who]),
            ..act(&c, "recover", None)
        };
        reject(&mut r, &mut t, 0, action(other));
        apply_game(&mut r, &mut t, 0, action(host.clone()));
        finish(&mut r, &mut t, false, None);
        assert!(r.players[0].hand.iter().any(|c| c.definition == "LC26"));
        assert!(see(&r, &host).unwrap().exhausted);
    } else {
        reject(&mut r, &mut t, 0, act(&c, "throw", Some(&other)));
        apply_game(&mut r, &mut t, 0, act(&c, "throw", Some(&target)));
        assert!(r.players[0]
            .graveyard
            .iter()
            .any(|c| c.definition == "LC26"));
        if matches!(b, "hostGone" | "targetGone") {
            priority(&mut r, &mut t, foe);
            apply_game(
                &mut r,
                &mut t,
                foe,
                command(
                    "play",
                    &kill,
                    Some(if b == "hostGone" { &host } else { &target }),
                ),
            );
        }
        finish(&mut r, &mut t, false, None);
        if b != "hostGone" {
            assert_eq!(see(&r, &host).unwrap().exhausted, b != "targetGone");
        }
        if b != "targetGone" {
            assert_eq!(see(&r, &target).unwrap().wounds, 1);
        }
    }
    (r, t)
}

fn telekinesis(mut g: Game, b: &str) -> Tape {
    let foe = g.capacity() / 2;
    let equipment = grave(&mut g, "LC25", 0);
    let host = field(&mut g, "JC125", foe, 0);
    let illegal = field(&mut g, "JC029", foe, 0);
    field(&mut g, "JC018", if b == "noPsychic" { foe } else { 0 }, 1);
    let spell = if matches!(b, "hand" | "loyalty") {
        held(&mut g, "WM086", 0)
    } else {
        fund(&mut g, 0, "WM086", 1);
        g.players[0].assets[0].id.clone()
    };
    fund(
        &mut g,
        0,
        if b == "loyalty" { "JC125" } else { "BQ001" },
        if b == "cost" { 0 } else { 3 },
    );
    let kill = held(&mut g, "JC091", foe);
    fund(&mut g, foe, "JC091", 4);
    let pair = |id: &str| Action {
        selected: Some(vec![equipment.clone(), id.into()]),
        ..command("play", &spell, None)
    };
    let (mut r, mut t) = initial(g);
    reject(&mut r, &mut t, 0, pair(&illegal));
    if matches!(b, "noPsychic" | "cost" | "loyalty") {
        reject(&mut r, &mut t, 0, pair(&host));
    } else {
        apply_game(&mut r, &mut t, 0, pair(&host));
        if b == "lostHost" {
            priority(&mut r, &mut t, foe);
            apply_game(&mut r, &mut t, foe, command("play", &kill, Some(&host)));
        }
        finish(&mut r, &mut t, false, None);
        assert_eq!(
            r.attachments
                .iter()
                .any(|a| a.host_id == host && a.card.definition == "LC25"),
            b != "lostHost"
        );
        assert_eq!(
            r.players[0].graveyard.iter().any(|c| c.id == equipment),
            b == "lostHost"
        );
        assert!(r.players[0]
            .graveyard
            .iter()
            .any(|c| c.definition == "WM086"));
    }
    (r, t)
}

fn patrol(mut g: Game, b: &str) -> Tape {
    let foe = g.capacity() / 2;
    let c = held(&mut g, "BQ020", 0);
    let hidden = field(&mut g, "JC125", 0, 0);
    g.regions[0].cards[0].face_down = true;
    g.players[0].society_zone.exposure = u32::from(b == "day");
    fund(&mut g, 0, "JC014", 1);
    let reveal = held(&mut g, "JC063", foe);
    fund(&mut g, foe, "JC063", 4);
    deck(&mut g, 0, &["XQ52", "JC125"]);
    let (mut r, mut t) = initial(g);
    if b == "night" {
        apply_game(&mut r, &mut t, 0, command("asset", &c, None));
    } else if b == "day" {
        reject(&mut r, &mut t, 0, command("asset", &c, None));
    } else {
        apply_game(&mut r, &mut t, 0, command("play", &c, Some(&hidden)));
        if b == "lost" {
            priority(&mut r, &mut t, foe);
            apply_game(
                &mut r,
                &mut t,
                foe,
                Action {
                    option: Some("return".into()),
                    ..command("play", &reveal, Some(&hidden))
                },
            );
        } else {
            until(&mut r, &mut t, "moveRegion");
            assert_eq!(
                r.pending.as_ref().unwrap().choice.options.len(),
                if r.mode == "duel" { 2 } else { 1 }
            );
            pick(&mut r, &mut t, "moveRegion", "region:1");
        }
        finish(&mut r, &mut t, false, None);
        assert_eq!(
            r.players[0].hand.iter().any(|c| c.definition == "XQ52"),
            b != "lost"
        );
        if b != "lost" {
            assert!(r.regions[1].cards[0].face_down);
        }
    }
    (r, t)
}
