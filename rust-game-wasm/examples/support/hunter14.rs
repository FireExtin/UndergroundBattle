use super::{
    dreamwalker::{attach, command, pick},
    dreamwalker02::deploy,
    next20::{choose, field, fund, held, initial, until},
    veil07::finish,
    *,
};

type Tape = (RoomEnvelope, Vec<Value>);
type Scenario = fn(Game, &str, &str) -> Tape;

const CASES: &[(&str, &[&str], Scenario)] = &[
    ("JC021", &["own", "enemy", "both", "lost"], encounter),
    ("JC019", &["self", "enemy"], gun),
    ("CQ38", &["moon", "sun", "decline", "region"], blade),
    ("XQ50", &["paid", "zero", "free"], storm),
    ("JC024", &["mobilize", "self", "external"], directors),
    ("JC023", &["deploy", "reveal"], milton),
    (
        "XG46",
        &[
            "public",
            "cancel",
            "split",
            "district",
            "depart",
            "win",
            "threshold",
        ],
        club,
    ),
    ("DQBQ10", &["win", "decline", "entry"], washington),
    ("JC022", &["win", "tapped", "absent", "noDamage"], guide),
    ("WM096", &["cage", "move", "trigger"], cage),
    (
        "XG48",
        &["criminal", "other", "ally", "notCharacter", "day"],
        boxing,
    ),
    ("JC135", &["zero", "two", "lost"], aftershock),
    ("JC017", &["enemy", "bare", "lost"], cleanse),
    ("CQ06", &["spell", "win"], queen),
    ("XG47", &["reset", "show", "readyEffect", "retreat"], sleepy),
    ("BQ108", &["each", "oneSeat"], sacrifice),
    ("JC113", &["each", "oneSeat"], sacrifice),
];

fn visit(mut save: impl FnMut(Value)) {
    for (mode, seed) in [("duel", u64::MAX), ("teams", 9007199254740993)] {
        let mut draft = deck::preset("hunters").unwrap();
        draft.cards = CASES
            .iter()
            .filter(|(id, _, _)| *id != "DQBQ10")
            .map(|(id, _, _)| catalog::DeckEntry {
                card_id: (*id).into(),
                count: 1,
            })
            .chain([catalog::DeckEntry {
                card_id: "JC125".into(),
                count: 34,
            }])
            .collect();
        for invalid in ["DQBQ10", "TK006"] {
            let mut illegal = draft.clone();
            illegal.cards[0].card_id = invalid.into();
            assert!(deck::validate(illegal).is_err());
        }
        let (_, steps) = hunter13::start_lobby(mode, seed, draft);
        save(
            json!({"name":format!("p3b14-public-lobby-{mode}"),"steps":steps,"seed":seed.to_string(),
            "syntheticInitialLayout":false,"postInitialStateInjection":false}),
        );
        for &(id, branches, run) in CASES {
            for &branch in branches {
                let g = prepared_game(mode, "102938475610293847561047", seed);
                let (_, steps) = run(g, id, branch);
                save(
                    json!({"name":format!("p3b14-{id}-{branch}-{mode}"),"steps":steps,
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

fn sacrifice(mut g: Game, id: &str, branch: &str) -> Tape {
    let card = held(&mut g, id, 0);
    fund(&mut g, 0, "JC125", 2);
    let mut choices = Vec::new();
    for seat in 0..g.capacity() {
        if branch == "oneSeat" && seat != g.capacity() - 1 {
            continue;
        }
        let host = field(&mut g, "JC125", seat, 0);
        choices.push((seat, attach(&mut g, "LC25", &host, seat)));
        attach(&mut g, "LC25", &host, seat);
    }
    let (mut r, mut t) = initial(g);
    apply_game(
        &mut r,
        &mut t,
        0,
        if id == "JC113" {
            deploy(&card, Some(0))
        } else {
            command("play", &card, None)
        },
    );
    for (seat, gear) in choices {
        until(&mut r, &mut t, "seatSelection");
        assert_eq!(r.pending.as_ref().unwrap().seat, seat);
        choose(&mut r, &mut t, vec![gear]);
        assert_eq!(
            r.players[seat]
                .graveyard
                .iter()
                .filter(|c| c.definition == "LC25")
                .count(),
            1
        );
    }
    if id == "BQ108" {
        until(&mut r, &mut t, "repressPlayer");
        let player = r
            .pending
            .as_ref()
            .unwrap()
            .choice
            .options
            .last()
            .unwrap()
            .id
            .clone();
        pick(&mut r, &mut t, "repressPlayer", &player);
    }
    finish(&mut r, &mut t, false, None);
    (r, t)
}

fn washington(mut g: Game, _: &str, branch: &str) -> Tape {
    let start = g.capacity() - 1;
    let original = dreamwalker04::winning_layout(&mut g, "DQBQ10");
    g.regions[0].cards[0].controller = start;
    g.regions[0].influence = [0, 3];
    g.first_team = 1;
    let first = held(
        &mut g,
        if branch == "entry" { "JC113" } else { "JC014" },
        start,
    );
    let old_gear = if branch == "entry" {
        let host = field(&mut g, "JC125", 0, 1);
        Some(attach(&mut g, "LC25", &host, 0))
    } else {
        None
    };
    let equip = held(&mut g, "LC25", 0);
    for seat in 1..start {
        held(&mut g, "JC125", seat);
    }
    let (mut r, mut t) = initial(g);
    while r.regions[0].card.id == original {
        dreamwalker04::advance(&mut r, &mut t);
    }
    pick(&mut r, &mut t, "trigger", "accept");
    until(&mut r, &mut t, "handPermanent");
    assert_eq!(r.pending.as_ref().unwrap().seat, start);
    pick(
        &mut r,
        &mut t,
        "handPermanent",
        if branch == "decline" { "" } else { &first },
    );
    if branch == "entry" {
        pick(&mut r, &mut t, "handDestination", "region:1");
        pick(&mut r, &mut t, "seatSelection", &old_gear.unwrap());
        until(&mut r, &mut t, "handPermanent");
        assert_eq!(r.pending.as_ref().unwrap().seat, 0);
    }
    if branch == "win" {
        pick(&mut r, &mut t, "handDestination", "region:1");
        let host = r.regions[1]
            .cards
            .iter()
            .find(|c| c.definition == "JC014")
            .unwrap()
            .id
            .clone();
        pick(&mut r, &mut t, "handPermanent", &equip);
        pick(&mut r, &mut t, "handDestination", &host);
        assert!(r
            .attachments
            .iter()
            .any(|a| a.host_id == host && a.card.controller == 0));
    }
    finish(&mut r, &mut t, true, None);
    (r, t)
}

fn guide(mut g: Game, id: &str, b: &str) -> Tape {
    let foe = g.capacity() / 2;
    field(&mut g, id, 0, usize::from(b == "absent"));
    if b == "tapped" {
        g.regions[0].cards[0].exhausted = true;
    }
    field(&mut g, "JC014", 0, 0);
    if b != "noDamage" {
        field(&mut g, "JC125", foe, 0);
    }
    next20::deck(&mut g, 0, &["XQ52", "JC125"]);
    g.window = Some(Window::Before(0, 1));
    let (mut r, mut t) = initial(g);
    if b == "noDamage" {
        until(&mut r, &mut t, "trigger");
    } else {
        until(&mut r, &mut t, "damage");
        let (s, a) = pick_choice(&r.game);
        apply_game(&mut r, &mut t, s, a);
    }
    finish(&mut r, &mut t, false, None);
    assert_eq!(
        r.players[0].hand.iter().any(|c| c.definition == "XQ52"),
        matches!(b, "win" | "noDamage")
    );
    (r, t)
}

fn cage(mut g: Game, id: &str, branch: &str) -> Tape {
    if branch == "trigger" {
        let host = field(&mut g, "CQ06", 0, 0);
        attach(&mut g, id, &host, 1);
        let spell = held(&mut g, "BQ009", 0);
        fund(&mut g, 0, "JC125", 1);
        let (mut r, mut t) = initial(g);
        apply_game(&mut r, &mut t, 0, command("play", &spell, None));
        finish(&mut r, &mut t, false, Some("region:1"));
        assert!(r.regions[1].cards.iter().any(|c| c.definition == "TK006"));
        return (r, t);
    }
    if branch == "move" {
        let host = field(&mut g, "JC125", 0, 0);
        attach(&mut g, id, &host, 1);
        let spell = held(&mut g, "JC021", 0);
        fund(&mut g, 0, "JC014", 2);
        let (mut r, mut t) = initial(g);
        apply_game(
            &mut r,
            &mut t,
            0,
            Action {
                option: Some("own".into()),
                selected: Some(vec![host.clone(), "region:1".into()]),
                ..command("play", &spell, None)
            },
        );
        finish(&mut r, &mut t, false, None);
        assert!(r.regions[0].cards.iter().any(|c| c.id == host));
        return (r, t);
    }
    let host = field(&mut g, "BQ017", 0, 0);
    fund(&mut g, 0, "JC125", 1);
    attach(&mut g, id, &host, 1);
    let (mut r, mut t) = initial(g);
    next20::reject(&mut r, &mut t, 0, sage11::act(&host, "barrier", None));
    let c = dreamwalker::see(&r, &host).unwrap();
    assert_eq!(r.icons(c, 0), Default::default());
    assert_ne!(r.current_icons(c, 0), Default::default());
    (r, t)
}

fn boxing(mut g: Game, id: &str, b: &str) -> Tape {
    let ring = held(&mut g, id, 0);
    fund(&mut g, 0, "JC086", 2);
    let printed = match b {
        "criminal" => "JC088",
        "notCharacter" => "XG48",
        _ => "JC125",
    };
    if b == "day" {
        g.players[0].society_zone.exposure = 1;
    } else {
        g.players[0].society_zone.secrecy = 1;
    }
    held(&mut g, printed, 0);
    for seat in 1..g.capacity() {
        held(&mut g, if b == "ally" { "JC088" } else { "JC125" }, seat);
    }
    g.first_team = 1;
    let (mut r, mut t) = initial(g);
    if b == "day" {
        next20::reject(&mut r, &mut t, 0, command("asset", &ring, None));
    }
    apply_game(
        &mut r,
        &mut t,
        0,
        command("play", &ring, Some("society:p0")),
    );
    finish(&mut r, &mut t, false, None);
    let shown = &r.mystic_history.last().unwrap().shown;
    for s in shown {
        let d = catalog::card(&s.card.definition);
        let bonus = if s.seat == 0 && b == "criminal" {
            d.permanent_icons.combat + d.temporary_icons.combat
        } else {
            0
        };
        assert_eq!(s.value, i64::from(d.cost + bonus));
    }
    (r, t)
}

fn aftershock(mut g: Game, id: &str, b: &str) -> Tape {
    let host = field(&mut g, "JC125", 1, 0);
    let region = g.regions[0].card.id.clone();
    let (gear, cost) = if b == "zero" {
        (attach(&mut g, "TK002", &region, 1), 0)
    } else {
        (attach(&mut g, "LC25", &host, 1), 2)
    };
    let spell = held(&mut g, id, 0);
    let foe = g.capacity() / 2;
    let response = held(&mut g, "BQ108", foe);
    fund(&mut g, 0, "JC125", 4);
    fund(&mut g, foe, "JC125", 1);
    let (mut r, mut t) = initial(g);
    let a = Action {
        amount: Some(cost),
        ..command("play", &spell, Some(&gear))
    };
    next20::reject(
        &mut r,
        &mut t,
        0,
        Action {
            amount: Some(cost + 1),
            ..a.clone()
        },
    );
    apply_game(&mut r, &mut t, 0, a);
    if b == "lost" {
        dreamwalker02::priority(&mut r, &mut t, foe);
        apply_game(&mut r, &mut t, foe, command("play", &response, None));
    }
    finish(&mut r, &mut t, false, None);
    assert!(!r.attachments.iter().any(|a| a.card.id == gear));
    assert_eq!(
        r.players[0].assets.iter().filter(|c| c.exhausted).count(),
        2 + cost as usize
    );
    (r, t)
}

fn cleanse(mut g: Game, id: &str, b: &str) -> Tape {
    let host = field(&mut g, "JC125", 0, 0);
    let friendly = (b != "bare").then(|| attach(&mut g, "LC25", &host, 0));
    let foe = g.capacity() / 2;
    let kill = held(&mut g, "JC091", foe);
    fund(&mut g, foe, "JC091", 3);
    if b == "enemy" {
        for seat in g.capacity() / 2..g.capacity() {
            attach(&mut g, "LC25", &host, seat);
        }
    }
    let c = held(&mut g, id, 0);
    fund(&mut g, 0, "JC014", 3);
    let (mut r, mut t) = initial(g);
    apply_game(&mut r, &mut t, 0, deploy(&c, Some(1)));
    if b == "lost" {
        pick(&mut r, &mut t, "trigger", &host);
        dreamwalker02::priority(&mut r, &mut t, foe);
        apply_game(&mut r, &mut t, foe, command("play", &kill, Some(&host)));
        finish(&mut r, &mut t, false, None);
        assert!(r
            .turn_attribute_modifiers
            .iter()
            .all(|m| m.target_instance != host));
        return (r, t);
    }
    finish(&mut r, &mut t, false, Some(&host));
    assert_eq!(
        r.attachments.iter().map(|a| &a.card.id).collect::<Vec<_>>(),
        friendly.iter().collect::<Vec<_>>()
    );
    assert_eq!(
        r.game.view(0).regions[0].characters[0].current_barrier,
        Some(true)
    );
    (r, t)
}

fn queen(mut g: Game, id: &str, b: &str) -> Tape {
    let queen = field(&mut g, id, 0, 0);
    let fairy = field(&mut g, "JC022", 0, 1);
    let other = field(&mut g, "JC022", 1, 2);
    let spell = held(&mut g, if b == "win" { "WM083" } else { "BQ009" }, 0);
    held(&mut g, "JC086", 0);
    for seat in 1..g.capacity() {
        held(&mut g, "JC125", seat);
    }
    fund(&mut g, 0, "JC125", 1);
    let (mut r, mut t) = initial(g);
    let printed = |id: &str, first: bool| {
        let c = catalog::card(id);
        c.permanent_icons.investigation
            + if first {
                c.temporary_icons.investigation
            } else {
                0
            }
    };
    for (id, region, bonus) in [(&queen, 0, 0), (&fairy, 1, 1), (&other, 2, 0)] {
        let c = dreamwalker::see(&r, id).unwrap();
        assert_eq!(
            r.current_icons(c, region).investigation,
            printed(&c.definition, r.team(c.controller) == r.first_team) + bonus
        );
    }
    apply_game(&mut r, &mut t, 0, command("play", &spell, None));
    finish(&mut r, &mut t, false, Some("region:1"));
    assert!(r.regions[1]
        .cards
        .iter()
        .any(|c| c.definition == "TK006" && c.controller == 0 && c.generated.is_some()));
    (r, t)
}

fn sleepy(mut g: Game, id: &str, b: &str) -> Tape {
    if b == "show" {
        let spell = held(&mut g, "WM083", 0);
        held(&mut g, id, 0);
        fund(&mut g, 0, "JC125", 1);
        for seat in 1..g.capacity() {
            held(&mut g, "JC125", seat);
        }
        let (mut r, mut t) = initial(g);
        apply_game(&mut r, &mut t, 0, command("play", &spell, None));
        finish(&mut r, &mut t, false, None);
        assert_eq!(r.mystic_history.last().unwrap().shown[0].value, 6);
        return (r, t);
    }
    if b == "retreat" {
        let region = dreamwalker04::winning_layout(&mut g, "DQJC115");
        attach(&mut g, id, &region, 0);
        let (mut r, mut t) = initial(g);
        while r.players[0].hand.iter().all(|c| c.definition != id) {
            dreamwalker04::advance(&mut r, &mut t);
        }
        return (r, t);
    }
    let region = g.regions[0].card.id.clone();
    attach(&mut g, id, &region, 0);
    if b == "readyEffect" {
        let src = field(&mut g, "JC108", 0, 1);
        let host = field(&mut g, "JC125", 0, 0);
        g.regions[0].cards[0].exhausted = true;
        fund(&mut g, 0, "JC125", 1);
        next20::deck(&mut g, 0, &["JC110"]);
        let (mut r, mut t) = initial(g);
        apply_game(
            &mut r,
            &mut t,
            0,
            sage11::act(&src, "seal-top", Some(&host)),
        );
        pick(&mut r, &mut t, "trigger", "accept");
        pick(&mut r, &mut t, "hostReadiness", "ready");
        assert!(!dreamwalker::see(&r, &host).unwrap().exhausted);
        return (r, t);
    }
    for seat in 0..g.capacity() {
        field(&mut g, "JC125", seat, 0);
        let c = g.regions[0].cards.last_mut().unwrap();
        c.face_down = seat % 2 == 1;
        c.exhausted = true;
    }
    field(&mut g, "JC125", 0, 1);
    g.regions[1].cards[0].exhausted = true;
    g.window = Some(Window::End);
    let (mut r, mut t) = initial(g);
    dreamwalker::next_window(&mut r, &mut t, |w| matches!(w, Window::Prepare));
    assert!(r.regions[0].cards.iter().all(|c| c.exhausted));
    assert!(!r.regions[1].cards[0].exhausted);
    (r, t)
}
fn encounter(mut g: Game, id: &str, b: &str) -> Tape {
    let foe = g.capacity() - 1;
    let own = field(&mut g, "JC125", 0, 0);
    let enemy = field(&mut g, "JC125", foe, 1);
    let ally = field(&mut g, "JC125", 1, 0);
    let spell = held(&mut g, id, 0);
    let response = held(&mut g, "JC091", foe);
    fund(&mut g, 0, "JC014", 2);
    fund(&mut g, foe, "JC091", 3);
    let (mut r, mut t) = initial(g);
    let play = |mode: &str, ids: Vec<String>| Action {
        option: Some(mode.into()),
        selected: Some(ids),
        ..command("play", &spell, None)
    };
    next20::reject(
        &mut r,
        &mut t,
        0,
        play("both", vec![own.clone(), enemy.clone(), "region:0".into()]),
    );
    if r.capacity() == 4 {
        next20::reject(
            &mut r,
            &mut t,
            0,
            play("enemy", vec![ally, "region:2".into()]),
        );
    }
    let (mode, mut selected) = match b {
        "own" => ("own", vec![own.clone()]),
        "enemy" => ("enemy", vec![enemy.clone()]),
        _ => ("both", vec![own.clone(), enemy.clone()]),
    };
    selected.push("region:2".into());
    let action = play(mode, selected);
    assert!(r
        .legal_actions(0)
        .iter()
        .any(|x| x.action.selected == action.selected && x.action.card_id == action.card_id));
    apply_game(&mut r, &mut t, 0, action);
    if b == "lost" {
        dreamwalker02::priority(&mut r, &mut t, foe);
        apply_game(
            &mut r,
            &mut t,
            foe,
            command("play", &response, Some(&enemy)),
        );
    }
    finish(&mut r, &mut t, false, None);
    assert_eq!(
        r.regions[2].cards.iter().any(|c| c.id == own),
        matches!(b, "both" | "own")
    );
    assert_eq!(
        r.regions[2].cards.iter().any(|c| c.id == enemy),
        matches!(b, "both" | "enemy")
    );
    (r, t)
}

fn gun(mut g: Game, id: &str, b: &str) -> Tape {
    let foe = g.capacity() / 2;
    let host = field(&mut g, "JZ64", 0, 0);
    let victim = field(&mut g, "JC081", foe, 0);
    let human = field(&mut g, "JC125", foe, 0);
    let far = field(&mut g, "JC022", foe, 1);
    let gear = attach(&mut g, id, &host, foe);
    let protected = if b == "self" { 0 } else { foe };
    field(&mut g, "TK006", protected, 0);
    field(&mut g, "TK006", protected, 0);
    let target = if b == "self" { &host } else { &victim };
    let (mut r, mut t) = initial(g);
    assert!(r.spirit_protected(dreamwalker::see(&r, target).unwrap()));
    let shot = |source: &str, target: &str| sage11::act(source, "milton-shot", Some(target));
    next20::reject(&mut r, &mut t, 0, shot(&host, &human));
    next20::reject(&mut r, &mut t, 0, shot(&host, &far));
    next20::reject(&mut r, &mut t, 0, shot(&gear, target));
    assert!(r
        .legal_actions(0)
        .iter()
        .any(|a| a.action == shot(&host, target)));
    apply_game(&mut r, &mut t, 0, shot(&host, target));
    assert!(dreamwalker::see(&r, &host).unwrap().exhausted);
    finish(&mut r, &mut t, false, None);
    let hit = dreamwalker::see(&r, target).unwrap();
    assert_eq!((hit.damage, hit.wounds), (1, 0));
    (r, t)
}

fn blade(mut g: Game, id: &str, b: &str) -> Tape {
    let other = g.capacity() - 1;
    let region = if b == "region" {
        Some(dreamwalker04::winning_layout(&mut g, "DQJC115"))
    } else {
        None
    };
    let host = field(&mut g, "JC125", if region.is_some() { 0 } else { other }, 0);
    let blade = attach(&mut g, id, &host, other);
    g.attachments.last_mut().unwrap().card.controller = 0;
    g.players[0].society_zone.secrecy = u32::from(b != "sun");
    let kill = held(&mut g, "JC091", 0);
    fund(&mut g, 0, "JC091", 3);
    next20::deck(&mut g, 0, &["XQ52", "JC125", "JC125"]);
    let (mut r, mut t) = initial(g);
    assert_eq!(
        r.current_icons(dreamwalker::see(&r, &host).unwrap(), 0)
            .influence,
        1
    );
    if let Some(original) = region {
        while r.regions[0].card.id == original && dreamwalker::see(&r, &host).is_some() {
            dreamwalker04::advance(&mut r, &mut t);
        }
    } else {
        apply_game(&mut r, &mut t, 0, command("play", &kill, Some(&host)));
    }
    finish(&mut r, &mut t, b == "decline", None);
    assert!(r.awaiting_collection.is_empty());
    assert!(!r.attachments.iter().any(|a| a.card.id == blade));
    assert_eq!(
        r.players[other].hand.iter().any(|c| c.definition == id),
        b != "decline"
    );
    assert_eq!(
        r.players[0].hand.iter().any(|c| c.definition == "XQ52"),
        !matches!(b, "sun" | "decline")
    );
    (r, t)
}

fn storm(mut g: Game, id: &str, b: &str) -> Tape {
    let foe = g.capacity() - 1;
    let host = field(&mut g, "JC125", foe, 1);
    let site = g.regions[0].card.id.clone();
    let token = attach(&mut g, "TK002", &site, 0);
    let gear = attach(&mut g, "LC25", &host, foe);
    let high = attach(&mut g, "WM096", &host, 0);
    let (mut r, mut t) = if b == "free" {
        let keeper = field(&mut g, "JC119", 0, 0);
        let sealed = dreamwalker02::sealed(&mut g, id, 0, &keeper);
        let kill = held(&mut g, "JC091", 0);
        fund(&mut g, 0, "JC091", 3);
        let (mut r, mut t) = initial(g);
        apply_game(&mut r, &mut t, 0, command("play", &kill, Some(&keeper)));
        pick(&mut r, &mut t, "trigger", "accept");
        until(&mut r, &mut t, "freeSealedPlay");
        let choice = r
            .pending
            .as_ref()
            .unwrap()
            .choice
            .options
            .iter()
            .find(|o| {
                let a: Action = serde_json::from_str(&o.id).unwrap();
                a.card_id.as_ref() == Some(&sealed)
            })
            .unwrap()
            .id
            .clone();
        choose(&mut r, &mut t, vec![choice]);
        assert_eq!(r.players[0].assets.len(), 3);
        (r, t)
    } else {
        let spell = held(&mut g, id, 0);
        fund(&mut g, 0, "JC125", 3);
        fund(&mut g, 0, if b == "zero" { "JC125" } else { "LC25" }, 1);
        let spent = g.players[0].assets.last().unwrap().id.clone();
        let (mut r, mut t) = initial(g);
        apply_game(&mut r, &mut t, 0, command("play", &spell, None));
        pick(&mut r, &mut t, "sacrificeAsset", &spent);
        assert_eq!(r.players[0].assets.len(), 3);
        (r, t)
    };
    finish(&mut r, &mut t, false, None);
    assert!(!r.attachments.iter().any(|a| a.card.id == token));
    assert_eq!(r.attachments.iter().any(|a| a.card.id == gear), b != "paid");
    assert!(r.attachments.iter().any(|a| a.card.id == high));
    (r, t)
}

fn directors(mut g: Game, id: &str, b: &str) -> Tape {
    let own = field(&mut g, "JC125", 0, 0);
    field(&mut g, "JC125", 1, 0);
    if b == "mobilize" {
        let src = held(&mut g, id, 0);
        fund(&mut g, 0, "JC014", 6);
        let (mut r, mut t) = initial(g);
        apply_game(&mut r, &mut t, 0, deploy(&src, Some(0)));
        finish(&mut r, &mut t, false, None);
        let v = r.game.view(0);
        for c in &v.regions[0].characters {
            assert_eq!(c.current_mobility == Some(true), c.instance_id == own);
        }
        return (r, t);
    }
    let src = field(&mut g, id, 0, 0);
    let chase = held(&mut g, "JC063", 0);
    fund(&mut g, 0, "JC063", 3);
    g.window = Some(Window::End);
    let (mut r, mut t) = initial(g);
    let action = if b == "external" {
        Action {
            option: Some("hide".into()),
            ..command("play", &chase, Some(&src))
        }
    } else {
        sage11::act(&src, "conceal-board", None)
    };
    apply_game(&mut r, &mut t, 0, action);
    finish(&mut r, &mut t, false, None);
    assert!(r.regions[0]
        .cards
        .iter()
        .any(|c| c.definition == id && c.face_down));
    dreamwalker::next_window(&mut r, &mut t, |w| matches!(w, Window::Prepare));
    finish(&mut r, &mut t, false, None);
    assert_eq!(
        r.regions[0]
            .cards
            .iter()
            .find(|c| c.definition == id)
            .unwrap()
            .face_down,
        b == "external"
    );
    (r, t)
}

fn milton(mut g: Game, id: &str, b: &str) -> Tape {
    let foe = g.capacity() / 2;
    let victim = field(&mut g, "JC014", foe, 0);
    for seat in 0..g.capacity() {
        field(&mut g, "JC125", seat, 0);
        g.regions[0].cards.last_mut().unwrap().face_down = true;
    }
    let src = if b == "deploy" {
        held(&mut g, id, 0)
    } else {
        let src = field(&mut g, id, 0, 0);
        g.regions[0].cards.last_mut().unwrap().face_down = true;
        src
    };
    fund(&mut g, 0, "JC014", 6);
    let (mut r, mut t) = initial(g);
    apply_game(
        &mut r,
        &mut t,
        0,
        if b == "deploy" {
            deploy(&src, Some(0))
        } else {
            command("reveal", &src, None)
        },
    );
    finish(&mut r, &mut t, false, Some(&victim));
    for c in r.regions[0].cards.iter().filter(|c| c.face_down) {
        let printed = r.current_icons(c, 0).influence;
        assert_eq!(
            r.icons(c, 0).influence,
            if c.controller < foe { printed } else { 0 }
        );
    }
    assert_eq!(
        dreamwalker::see(&r, &victim).map(|c| c.damage).unwrap_or(2),
        if b == "reveal" { 2 } else { 0 }
    );
    (r, t)
}

fn club(mut g: Game, id: &str, b: &str) -> Tape {
    let foe = g.capacity() / 2;
    let original = g.regions[0].card.id.clone();
    let threshold = catalog::card(&g.regions[0].card.definition)
        .threshold
        .unwrap();
    let club = attach(&mut g, id, &original, foe);
    if b == "district" {
        g.attachments.last_mut().unwrap().card.team_influence = Some([0, 1]);
        field(&mut g, "JZ24", 0, 0);
        let dahlia = field(&mut g, "WM060", 0, 0);
        g.regions[0].cards.last_mut().unwrap().face_down = true;
        fund(&mut g, 0, "WM060", 6);
        let (mut r, mut t) = initial(g);
        apply_game(&mut r, &mut t, 0, command("reveal", &dahlia, None));
        finish(&mut r, &mut t, false, None);
        assert_eq!(r.game.view(0).regions[0].influence, [0, 0]);
        assert_eq!(r.attachments.last().unwrap().card.team_influence, None);
        return (r, t);
    }
    let show = held(&mut g, "WM083", 0);
    for seat in 0..g.capacity() {
        held(&mut g, if seat < foe { "JC086" } else { "JC125" }, seat);
    }
    let artist = held(&mut g, "XG48", 0);
    let extra = (1..foe)
        .map(|seat| held(&mut g, "XG39", seat))
        .collect::<Vec<_>>();
    let another = held(&mut g, "XG48", 0);
    let destroy = held(&mut g, "JC005", foe);
    fund(&mut g, 0, "JC125", 1);
    fund(&mut g, foe, "JC005", 4);
    if matches!(b, "cancel" | "split") {
        g.regions[0].influence[1] = 1;
    }
    if b == "split" {
        g.attachments.last_mut().unwrap().card.team_influence = Some([0, 1]);
    }
    if b == "threshold" {
        g.regions[0].influence[0] = threshold - 1;
    }
    let (mut r, mut t) = initial(g);
    if b == "win" {
        apply_game(&mut r, &mut t, 0, command("play", &show, None));
        finish(&mut r, &mut t, false, None);
        assert_eq!(
            r.attachments
                .iter()
                .find(|a| a.card.id == club)
                .unwrap()
                .card
                .team_influence,
            Some([foe as u32, 0])
        );
    } else {
        let act = |cost: &str| Action {
            cost_selected: Some(vec![cost.into()]),
            ..sage11::act(&club, "performance", None)
        };
        assert!(r.legal_actions(0).iter().any(|a| a.action == act(&artist)));
        apply_game(&mut r, &mut t, 0, act(&artist));
        if b == "split" {
            until(&mut r, &mut t, "influenceSource");
            assert_eq!(r.pending.as_ref().unwrap().seat, foe);
            pick(&mut r, &mut t, "influenceSource", &format!("{club}#0"));
            assert_eq!(r.regions[0].influence, [0, 1]);
            assert_eq!(r.game.view(0).regions[0].influence, [0, 1]);
            return (r, t);
        }
        finish(&mut r, &mut t, false, None);
        if b == "threshold" {
            assert_eq!(r.window, Some(Window::Win(0, 0)));
        } else {
            let visible = r.game.view(0);
            let total = if b == "cancel" { 0 } else { 1 };
            assert_eq!(visible.regions[0].influence, [total, 0]);
            assert_eq!(r.regions[0].influence, [0, 0]);
            dreamwalker02::priority(&mut r, &mut t, 0);
            next20::reject(&mut r, &mut t, 0, act(&another));
            if b == "public" {
                for (i, cost) in extra.iter().enumerate() {
                    let seat = i + 1;
                    dreamwalker02::priority(&mut r, &mut t, seat);
                    apply_game(&mut r, &mut t, seat, act(cost));
                    finish(&mut r, &mut t, false, None);
                }
                assert_eq!(r.game.view(0).regions[0].influence, [foe as u32, 0]);
            }
            if b == "depart" {
                dreamwalker02::priority(&mut r, &mut t, foe);
                apply_game(&mut r, &mut t, foe, command("play", &destroy, Some(&club)));
                finish(&mut r, &mut t, false, None);
                assert_eq!(r.game.view(0).regions[0].influence, [0, 0]);
            }
        }
    }
    (r, t)
}
