use super::{
    dreamwalker::{attach, command, next_window, pick, see},
    dreamwalker02::{deploy, priority},
    next20::{deck, field, fund, grave, held, initial, reject, until},
    sage11::{act, region_action},
    veil07::finish,
    *,
};

const CASES: &[(&str, &[&str])] = &[
    ("MSJC15", &["place", "decline", "short"]),
    (
        "MSLC04",
        &["empty", "occupied", "exhausted", "threat", "ordinary"],
    ),
    (
        "MSLC05",
        &[
            "initiative",
            "second",
            "ahead",
            "tie",
            "eliminated",
            "ordinary",
        ],
    ),
    ("LC11", &["win", "rest", "twilight"]),
    (
        "WM049",
        &[
            "reveal",
            "showHermit",
            "showMeeting",
            "showBlank",
            "showShrine",
            "showShort",
            "score",
            "two",
        ],
    ),
    ("WM052", &["hermit", "noCharacter"]),
    ("LC14", &["omen", "wrongStep"]),
    ("LC10", &["wound", "zero"]),
    ("WM051", &["character", "attachment", "cost", "response"]),
    ("JZ73", &["suppress", "influence"]),
    (
        "LC15",
        &[
            "both",
            "lotus",
            "moon",
            "neither",
            "eternal",
            "seal",
            "bottom",
            "terminate",
            "free",
            "gravePlay",
            "freeModes",
        ],
    ),
];

pub(super) fn record(writer: &mut FixtureWriter) {
    visit_openings(|tape| writer.push(tape));
    for &(id, branches) in CASES {
        for b in branches {
            for mode in ["duel", "teams"] {
                writer.push(case(id, b, mode));
            }
        }
    }
}

fn visit_openings(mut visit: impl FnMut(Value)) {
    if let Some(path) = std::env::var_os("SAGE11_OPENINGS") {
        let games: Vec<Game> = serde_json::from_reader(std::fs::File::open(path).unwrap()).unwrap();
        for game in games {
            for accept in [true, false] {
                visit(opening(game.clone(), accept));
            }
        }
    }
}

#[test]
fn remaining_printed_abilities() {
    visit_openings(drop);
    for &(id, branches) in CASES {
        for b in branches {
            for mode in ["duel", "teams"] {
                case(id, b, mode);
            }
        }
    }
}

type Tape = (RoomEnvelope, Vec<Value>);

fn case(id: &str, b: &str, mode: &str) -> Value {
    let seed = if mode == "duel" {
        u64::MAX
    } else {
        9007199254740993
    };
    let mut g = prepared_game(mode, "102938475610293847561044", seed);
    for seat in 0..g.capacity() {
        deck(&mut g, seat, &["JC125"; 10]);
    }
    let (_, t) = match id {
        "MSJC15" | "WM052" => hidden(g, id, b),
        "MSLC04" => church(g, b),
        "MSLC05" | "LC11" => twilight(g, id, b),
        "WM049" => keeper(g, b),
        "LC14" => omen(g, b),
        "LC10" => heal(g, b),
        "WM051" => bubble(g, b),
        "JZ73" => statue(g, b),
        "LC15" if matches!(b, "free" | "gravePlay" | "freeModes") => free_cast(g, b),
        "LC15" => lotus(g, b),
        _ => panic!("{id}"),
    };
    json!({"name":format!("p3b11-{id}-{b}-{mode}"),"seed":seed.to_string(),"steps":t,"effectCards":[id],"syntheticInitialLayout":true,"postInitialStateInjection":false})
}

fn society(g: &mut Game, id: &str) -> String {
    let card = g.make_card(id, 0);
    let instance = card.id.clone();
    g.players[0].society_zone.card = Some(card);
    instance
}

fn hidden(mut g: Game, id: &str, b: &str) -> Tape {
    let hermit = society(&mut g, "MSJC15");
    fund(&mut g, 0, "JC080", 3);
    let dst = g.regions.len() - 1;
    let public = (b != "noCharacter").then(|| held(&mut g, "JZ47", 0));
    for _ in 0..if b == "short" { 2 } else { 3 } {
        held(&mut g, "LC13", 0);
    }
    let a = if id == "WM052" {
        command("play", &held(&mut g, id, 0), None)
    } else {
        act(&hermit, "hide", None)
    };
    let (mut r, mut t) = initial(g);
    apply_game(&mut r, &mut t, 0, region_action(a, dst));
    if b != "short" && b != "noCharacter" {
        pick(
            &mut r,
            &mut t,
            "showCharacter",
            if b == "decline" {
                ""
            } else {
                public.as_deref().unwrap()
            },
        );
    }
    if id == "WM052" {
        until(&mut r, &mut t, "investigation");
    }
    finish(&mut r, &mut t, false, None);
    assert_eq!(
        r.regions[dst]
            .cards
            .iter()
            .any(|c| c.definition == "JZ47" && c.face_down),
        matches!(b, "hermit" | "place")
    );
    if id == "MSJC15" {
        assert!(r.players[0].assets.iter().all(|c| c.exhausted));
    }
    (r, t)
}

fn church(mut g: Game, b: &str) -> Tape {
    let s = society(&mut g, "MSLC04");
    fund(&mut g, 0, "JC125", 3);
    if b == "threat" {
        g.campaign_threat = Some(1);
    }
    let enemy = g.capacity() - 1;
    let monk = field(&mut g, "JC070", 0, 1);
    g.regions[1].cards[0].exhausted = b == "exhausted";
    field(&mut g, "LC06", if enemy == 3 { 1 } else { enemy }, 1);
    if b == "occupied" {
        g.regions[1].influence[1] = 1;
    }
    let influence = !matches!(b, "ordinary" | "threat");
    let (mut r, mut t) = initial(g);
    apply_game(
        &mut r,
        &mut t,
        0,
        act(&s, if influence { "influence" } else { "threat" }, None),
    );
    if influence && b != "exhausted" {
        until(&mut r, &mut t, "exhaustForInfluence");
        assert_eq!(r.pending.as_ref().unwrap().choice.options.len(), 1);
        pick(&mut r, &mut t, "exhaustForInfluence", &monk);
    }
    finish(&mut r, &mut t, false, None);
    assert_eq!(r.campaign_threat, (b == "threat").then_some(0));
    assert_eq!(
        r.regions[1].influence,
        [u32::from(b == "empty"), u32::from(b == "occupied")]
    );
    assert_eq!(see(&r, &monk).unwrap().exhausted, influence);
    (r, t)
}

fn twilight(mut g: Game, id: &str, b: &str) -> Tape {
    let district = g.regions[0].card.id.clone();
    let enemy = g.capacity() - 1;
    if id == "MSLC05" {
        let s = society(&mut g, id);
        if matches!(b, "initiative" | "second") {
            g.first_team = usize::from(b == "second");
            fund(&mut g, 0, "JC125", 3);
            let (mut r, mut t) = initial(g);
            apply_game(
                &mut r,
                &mut t,
                0,
                region_action(act(&s, "twilight", None), 0),
            );
            finish(&mut r, &mut t, false, None);
            assert_eq!(
                r.attachments
                    .iter()
                    .any(|a| a.host_id == district && a.card.definition == "TK002"),
                b == "initiative"
            );
            return (r, t);
        }
        if b != "ordinary" {
            attach(&mut g, "TK002", &district, 0);
        }
        for _ in 0..2 {
            held(&mut g, "JC125", 0);
        }
        if b == "tie" || b == "eliminated" && g.capacity() == 4 {
            for _ in 0..2 {
                held(&mut g, "JC125", enemy);
            }
        }
        if b == "eliminated" && g.capacity() == 4 {
            g.players[enemy].eliminated = true;
        }
        if g.capacity() == 4 {
            for _ in 0..3 {
                held(&mut g, "JC125", 1);
            }
        }
        g.window = Some(Window::After(0, 0));
    } else {
        if b == "twilight" {
            attach(&mut g, "TK002", &district, 0);
        }
        field(&mut g, id, 0, 0);
        g.regions[0].cards[0].exhausted = b == "rest";
        field(&mut g, "JC072", 0, 0);
        g.window = Some(Window::Before(0, 0));
    }
    let (mut r, mut t) = initial(g);
    if id == "LC11" {
        next_window(&mut r, &mut t, |w| *w == Window::After(0, 0));
        finish(&mut r, &mut t, false, None);
    }
    next_window(&mut r, &mut t, |w| matches!(w, Window::Before(0, 1 | 2)));
    assert_eq!(
        r.window,
        Some(Window::Before(
            0,
            if matches!(b, "rest" | "tie" | "ordinary") {
                1
            } else {
                2
            }
        ))
    );
    (r, t)
}

fn keeper(mut g: Game, b: &str) -> Tape {
    let c = field(&mut g, "WM049", 0, 0);
    if matches!(b, "two" | "score") {
        g.window = Some(Window::End);
        g.players[0].society_zone.secrecy = if b == "two" { 2 } else { 3 };
        let (mut r, mut t) = initial(g);
        next_window(&mut r, &mut t, |w| *w == Window::Prepare);
        if b == "score" {
            pick(&mut r, &mut t, "jc035-preparation-order", &c);
        }
        finish(&mut r, &mut t, false, None);
        assert_eq!(
            r.players[0]
                .score_cards
                .iter()
                .any(|c| c.definition == "WM049"),
            b == "score"
        );
        assert_eq!(r.game.view(0).players[0].score, u32::from(b == "score"));
        return (r, t);
    }
    g.regions[0].cards[0].face_down = true;
    let sun = b == "reveal";
    g.players[0].society_zone.exposure = u32::from(sun);
    fund(&mut g, 0, "JC080", 4);
    let shown = match b {
        "showHermit" => "WM052",
        "showMeeting" | "showBlank" => "WM053",
        "showShrine" | "showShort" => "WM054",
        _ => "JC125",
    };
    if b == "showBlank" {
        let enemy = g.capacity() - 1;
        field(&mut g, "WM067", enemy, 1);
    }
    if b == "showHermit" {
        society(&mut g, "MSJC15");
    }
    for seat in 0..g.capacity() {
        held(&mut g, if seat == 0 { shown } else { "JC125" }, seat);
        if seat == 0 && b != "showShort" {
            for _ in 0..3 {
                held(&mut g, "JC125", 0);
            }
        }
    }
    let (mut r, mut t) = initial(g);
    apply_game(&mut r, &mut t, 0, command("reveal", &c, None));
    until(&mut r, &mut t, "mystic-commit");
    assert_eq!(
        r.game.view(0).regions[0].characters[0].current_public,
        Some(sun)
    );
    finish(&mut r, &mut t, false, None);
    let result = r.mystic_history.last().unwrap();
    let expected = i64::from(catalog::card(shown).cost)
        + 1
        + match b {
            "showHermit" => 5,
            "showMeeting" => 1,
            "showShrine" => 2,
            _ => 0,
        };
    assert_eq!(result.shown[0].value, expected);
    assert!(result.shown[1..].iter().all(|s| s.value == 0));
    (r, t)
}

fn omen(mut g: Game, b: &str) -> Tape {
    let c = held(&mut g, "LC14", 0);
    let target = field(&mut g, "JC070", 0, 0);
    let wrong = field(&mut g, "JC125", 0, 0);
    let fire = held(&mut g, "JC102", 0);
    fund(&mut g, 0, "JC102", 4);
    if b == "omen" {
        g.window = Some(Window::Prepare);
    }
    let (mut r, mut t) = initial(g);
    if b == "wrongStep" {
        reject(&mut r, &mut t, 0, act(&c, "omen", Some(&target)));
        return (r, t);
    }
    reject(&mut r, &mut t, 0, act(&c, "omen", Some(&wrong)));
    apply_game(&mut r, &mut t, 0, act(&c, "omen", Some(&target)));
    finish(&mut r, &mut t, false, None);
    assert!(r.players[0].hand.iter().any(|h| h.id == c));
    priority(&mut r, &mut t, 0);
    reject(&mut r, &mut t, 0, act(&c, "omen", Some(&target)));
    next_window(&mut r, &mut t, |w| matches!(w, Window::Action(0)));
    apply_game(&mut r, &mut t, 0, command("play", &fire, Some(&target)));
    finish(&mut r, &mut t, false, None);
    assert_eq!(see(&r, &target).unwrap().damage, 0);
    (r, t)
}

fn heal(mut g: Game, b: &str) -> Tape {
    let host = g.regions[0].card.id.clone();
    let church = attach(&mut g, "LC10", &host, 0);
    let monk = field(&mut g, "JC070", 0, 0);
    let other = g.capacity() - 1;
    let other = field(&mut g, "JC070", if other == 3 { 1 } else { other }, 0);
    let target = field(&mut g, "JZ47", 0, 0);
    g.regions[0].cards[2].wounds = u32::from(b == "wound");
    let (mut r, mut t) = initial(g);
    assert_eq!(r.defense(see(&r, &monk).unwrap(), 0), 2);
    assert_eq!(r.defense(see(&r, &other).unwrap(), 0), 1);
    let action = |who: &str| Action {
        cost_selected: Some(vec![who.into()]),
        ..act(&church, "heal", Some(&target))
    };
    reject(&mut r, &mut t, 0, action(&other));
    apply_game(&mut r, &mut t, 0, act(&church, "heal", Some(&target)));
    pick(&mut r, &mut t, "exhaustCost", &monk);
    until(&mut r, &mut t, "investigation");
    assert_eq!(see(&r, &target).unwrap().wounds, 0);
    finish(&mut r, &mut t, false, None);
    (r, t)
}

fn bubble(mut g: Game, b: &str) -> Tape {
    let enemy = g.capacity() - 1;
    let host = g.regions[0].card.id.clone();
    let target = if b == "attachment" {
        attach(&mut g, "WM054", &format!("society:p{enemy}"), enemy)
    } else {
        let t = field(&mut g, if b == "cost" { "LC24" } else { "JC070" }, enemy, 0);
        g.regions[0].cards[0].controller = 0;
        t
    };
    let c = held(&mut g, "WM051", 0);
    fund(&mut g, 0, "JC080", 1);
    let rescue = held(&mut g, "LC29", 0);
    fund(&mut g, 0, "JC125", 2);
    let (mut r, mut t) = initial(g);
    let a = command("play", &c, Some(&target));
    if b == "cost" {
        reject(&mut r, &mut t, 0, a);
        return (r, t);
    }
    apply_game(&mut r, &mut t, 0, a);
    if b == "response" {
        priority(&mut r, &mut t, 0);
        apply_game(
            &mut r,
            &mut t,
            0,
            Action {
                option: Some("rescue".into()),
                ..command("play", &rescue, Some(&target))
            },
        );
    }
    finish(&mut r, &mut t, false, None);
    assert_eq!(
        r.sealed_cards
            .iter()
            .any(|s| s.host_id == format!("society:p{enemy}") && s.card.owner == enemy),
        b != "response"
    );
    if b == "response" {
        assert!(r.players[enemy]
            .hand
            .iter()
            .any(|c| c.definition == "JC070"));
    }
    assert_eq!(r.regions[0].card.id, host);
    (r, t)
}

fn statue(mut g: Game, b: &str) -> Tape {
    g.regions[0].influence = [2, 3];
    let enemy = g.capacity() - 1;
    let angel = field(&mut g, "LC14", enemy, 0);
    let c = held(&mut g, "JZ73", 0);
    let vampire = field(&mut g, "JC030", enemy, 0);
    attach(&mut g, "BQ026", &vampire, enemy);
    let fire = held(&mut g, "JC102", 0);
    let reset = held(&mut g, "JC127", 0);
    fund(&mut g, 0, "JC042", 3);
    fund(&mut g, 0, "JC102", 5);
    let (mut r, mut t) = initial(g);
    apply_game(&mut r, &mut t, 0, deploy(&c, Some(0)));
    finish(&mut r, &mut t, true, None);
    let statue = r
        .attachments
        .iter()
        .find(|a| a.card.definition == "JZ73")
        .unwrap()
        .card
        .clone();
    assert_eq!(r.defense(&statue, 0), 2);
    priority(&mut r, &mut t, 0);
    if b == "influence" {
        apply_game(
            &mut r,
            &mut t,
            0,
            region_action(command("play", &reset, None), 0),
        );
        finish(&mut r, &mut t, true, None);
        assert_eq!(r.defense(&statue, 0), 0);
    } else {
        reject(&mut r, &mut t, 0, command("play", &fire, Some(&angel)));
        apply_game(&mut r, &mut t, 0, act(&statue.id, "suppress", None));
        finish(&mut r, &mut t, false, None);
        priority(&mut r, &mut t, 0);
        reject(&mut r, &mut t, 0, command("play", &fire, Some(&vampire)));
        apply_game(&mut r, &mut t, 0, command("play", &fire, Some(&angel)));
        finish(&mut r, &mut t, false, None);
        assert!(r
            .turn_attribute_modifiers
            .iter()
            .any(|m| m.target_instance == angel && m.loses_barrier));
    }
    (r, t)
}

fn lotus(mut g: Game, b: &str) -> Tape {
    let enemy = g.capacity() - 1;
    let enemy_lotus = field(&mut g, "LC17", enemy, 1);
    if matches!(b, "both" | "lotus") {
        field(&mut g, "LC17", 0, 0);
    }
    if matches!(b, "both" | "moon") {
        field(&mut g, "LC16", 0, 1);
    }
    for domain in ["JC070", "JC001", "XQ42", "JC042", "JC093"] {
        fund(&mut g, 0, domain, 1);
    }
    let printed = held(&mut g, "LC15", 0);
    let fire = held(&mut g, "JC102", 0);
    let target = field(&mut g, "JC125", 0, 0);
    grave(&mut g, "JC005", 0);
    grave(&mut g, "LC16", 0);
    grave(&mut g, "JC125", 0);
    grave(&mut g, "JC102", enemy);
    let extra = match b {
        "eternal" => {
            fund(&mut g, 0, "JC001", 5);
            Some(held(&mut g, "WM009", 0))
        }
        "seal" => {
            g.players[0].society_zone.secrecy = 3;
            fund(&mut g, 0, "JC080", 1);
            Some(held(&mut g, "WM051", 0))
        }
        "bottom" => {
            fund(&mut g, 0, "JC001", 4);
            Some(held(&mut g, "XG03", 0))
        }
        "terminate" => {
            fund(&mut g, enemy, "JC001", 4);
            Some(held(&mut g, "XQ04", enemy))
        }
        _ => None,
    };
    let (mut r, mut t) = initial(g);
    apply_game(
        &mut r,
        &mut t,
        0,
        command("play", &printed, Some("society:p0")),
    );
    if b == "terminate" {
        let stack = r.stack.last().unwrap().id.clone();
        priority(&mut r, &mut t, enemy);
        apply_game(
            &mut r,
            &mut t,
            enemy,
            command("play", extra.as_deref().unwrap(), Some(&stack)),
        );
        finish(&mut r, &mut t, false, None);
        assert!(r.players[0]
            .graveyard
            .iter()
            .any(|c| c.definition == "LC15"));
        return (r, t);
    }
    finish(&mut r, &mut t, false, None);
    let host = r
        .attachments
        .iter()
        .find(|a| a.card.definition == "LC15")
        .unwrap()
        .card
        .id
        .clone();
    assert_eq!(
        r.sealed_cards.iter().filter(|s| s.host_id == host).count(),
        match b {
            "both" => 2,
            "lotus" | "moon" => 1,
            _ => 0,
        }
    );
    assert!(see(&r, &enemy_lotus).is_some());
    priority(&mut r, &mut t, 0);
    if let Some(extra) = extra {
        let a = command("play", &extra, (b != "eternal").then_some(host.as_str()));
        apply_game(&mut r, &mut t, 0, a);
        finish(&mut r, &mut t, false, None);
        assert_eq!(
            r.attachments.iter().any(|a| a.card.id == host),
            b == "eternal"
        );
        if b == "seal" {
            assert!(r
                .sealed_cards
                .iter()
                .any(|s| s.host_id == "society:p0" && s.card.definition == "LC15"));
        }
        if b == "bottom" {
            assert_eq!(r.players[0].deck.last().unwrap().definition, "LC15");
        }
    } else {
        if matches!(b, "both" | "lotus") {
            let before = r.players[0].assets.iter().filter(|c| c.exhausted).count();
            apply_game(&mut r, &mut t, 0, command("play", &fire, Some(&target)));
            finish(&mut r, &mut t, false, None);
            assert_eq!(
                r.players[0].assets.iter().filter(|c| c.exhausted).count(),
                before
            );
        } else {
            reject(&mut r, &mut t, 0, command("play", &fire, Some(&target)));
        }
        next_window(&mut r, &mut t, |w| *w == Window::Prepare);
        while r.pending.as_ref().is_some_and(|p| p.seat != 0) {
            super::next20::choose(&mut r, &mut t, vec![]);
        }
        if matches!(b, "both" | "moon") {
            pick(&mut r, &mut t, "jc035-preparation-order", &host);
        }
        finish(&mut r, &mut t, false, None);
        for id in ["JC005", "LC16"] {
            assert_eq!(
                r.players[0].hand.iter().any(|c| c.definition == id),
                matches!(b, "both" | "moon")
            );
        }
        assert!(r.players[0]
            .graveyard
            .iter()
            .any(|c| c.definition == "JC125"));
        assert!(r.players[enemy]
            .graveyard
            .iter()
            .any(|c| c.definition == "JC102"));
    }
    (r, t)
}

fn opening(g: Game, accept: bool) -> Value {
    let seed = g.seed.to_string();
    let mode = g.mode.clone();
    let (mut r, mut t) = initial(g);
    while r
        .pending
        .as_ref()
        .is_some_and(|p| p.choice.kind == "mulligan")
    {
        super::next20::choose(&mut r, &mut t, vec![]);
    }
    while let Some(p) = &r.pending {
        let chosen = if p.seat == 0 && accept {
            vec![p.choice.options[0].id.clone()]
        } else {
            vec![]
        };
        super::next20::choose(&mut r, &mut t, chosen);
    }
    finish(&mut r, &mut t, true, None);
    assert_eq!(r.players[0].society_zone.secrecy, u32::from(accept));
    json!({"name":format!("p3b11-MSJC15-start{}-{mode}", if accept {"Accept"} else {"Decline"}),"seed":seed,"steps":t,"effectCards":["MSJC15"],"syntheticInitialLayout":false,"postInitialStateInjection":false})
}

fn free_cast(mut g: Game, b: &str) -> Tape {
    let host = attach(&mut g, "LC15", "society:p0", 0);
    super::dreamwalker02::sealed(&mut g, "LC17", 0, &host);
    let c = match b {
        "gravePlay" => {
            field(&mut g, "CQ12", 0, 0);
            grave(&mut g, "CQ14", 0)
        }
        "freeModes" => held(&mut g, "CQ28", 0),
        _ => held(&mut g, "JC049", 0),
    };
    let (mut r, mut t) = initial(g);
    let a = r
        .legal_actions(0)
        .into_iter()
        .find(|a| a.action.kind == "play" && a.action.card_id.as_ref() == Some(&c))
        .unwrap()
        .action;
    apply_game(&mut r, &mut t, 0, a);
    if b == "gravePlay" {
        pick(&mut r, &mut t, "cq14-regions", "0:0");
    }
    if b == "freeModes" {
        for _ in 0..2 {
            let p = r.pending.as_ref().unwrap();
            let o = p.choice.options.last().unwrap().id.clone();
            super::next20::choose(&mut r, &mut t, vec![o]);
        }
    }
    finish(&mut r, &mut t, false, None);
    if b == "gravePlay" {
        assert!(r.regions[0].cards.iter().any(|c| c.definition == "TK008"));
    } else {
        assert_eq!(r.players[0].hand.len(), 2);
    }
    (r, t)
}
