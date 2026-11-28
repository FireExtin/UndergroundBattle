//! Restored room commands from the same pinned duel and team seeds as batch 02.
use super::{
    dreamwalker::{attach, command, next_window, pick, see},
    next20::{choose, deck, field, fund, grave, held, initial, pass, reject, settle, until},
    *,
};

const CASES: &[(&str, &[&str])] = &[
    ("DQBQ06", &["return"]),
    ("DQBQ04", &["redraw"]),
    ("WM084", &["three-modes"]),
    ("CQ33", &["prepare", "conquer", "equal"]),
    ("WM076", &["control", "penalty"]),
    ("WM090", &["hand", "hidden", "plan", "forecast"]),
    ("MSBQ04", &["hand", "hidden", "plan", "first", "second"]),
    ("JC111", &["peek", "shuffle"]),
    ("LC17", &["seal", "empty"]),
    ("JZ65", &["transform", "wounds"]),
    (
        "JZ66",
        &[
            "seal",
            "decline",
            "dies",
            "no-purple",
            "draw-step",
            "blocked",
        ],
    ),
    ("MSJC17", &["seal", "second", "recover", "bottom"]),
    ("MSWM04", &["mark", "cap", "summon", "reveal", "search"]),
    ("TEST043", &["exchange", "unpaid", "decline"]),
    ("WM067", &["exhaust", "no-mark", "already-tapped", "blank"]),
    ("WM069", &["shown", "no-purple", "loss"]),
    ("XQ51", &["truce"]),
    ("JZ75", &["ready", "exhausted"]),
    ("WM065", &["three-one", "zero-one", "tie", "empty"]),
    ("DQWM005", &["renown", "win-first"]),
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

fn case(id: &str, branch: &str, mode: &str) -> Value {
    let seed = if mode == "duel" {
        u64::MAX
    } else {
        9_007_199_254_740_993
    };
    let mut g = prepared_game(mode, "102938475610293847561031", seed);
    let enemy = g.players.len() / 2;
    for s in 0..g.players.len() {
        deck(&mut g, s, &["JC125"; 8]);
    }
    let mut steps = match id {
        "XQ51" => {
            fund(&mut g, 0, "JC125", 2);
            let id = held(&mut g, id, 0);
            let (mut r, mut t) = initial(g);
            apply_game(
                &mut r,
                &mut t,
                0,
                Action {
                    region: Some(0),
                    ..command("deploy", &id, None)
                },
            );
            pick(&mut r, &mut t, "trigger", "accept");
            next_window(&mut r, &mut t, |w| matches!(w, Window::After(0, 0)));
            pass(&mut r, &mut t);
            while r.window == Some(Window::After(0, 0)) {
                pass(&mut r, &mut t);
            }
            assert_eq!(r.window, Some(Window::Before(0, 2)));
            t
        }
        "JZ75" => {
            g.regions[0].card = g.make_card("DQJC108", 0);
            g.regions[1].card = g.make_card("DQJC107", 0);
            let mut r;
            let mut t;
            if branch == "ready" {
                fund(&mut g, 0, "JC125", 1);
                let src = held(&mut g, id, 0);
                (r, t) = initial(g);
                reject(
                    &mut r,
                    &mut t,
                    0,
                    Action {
                        region: Some(1),
                        ..command("play", &src, None)
                    },
                );
                apply_game(
                    &mut r,
                    &mut t,
                    0,
                    Action {
                        region: Some(0),
                        ..command("play", &src, None)
                    },
                );
            } else {
                let host = g.regions[0].card.id.clone();
                attach(&mut g, id, &host, 0);
                g.attachments.last_mut().unwrap().card.exhausted = true;
                (r, t) = initial(g);
            }
            next_window(&mut r, &mut t, |w| matches!(w, Window::Before(0, _)));
            assert_eq!(
                r.window,
                Some(Window::Before(0, usize::from(branch == "ready")))
            );
            t
        }
        "WM065" => {
            fund(&mut g, 0, "JZ62", 2);
            let src = field(&mut g, id, 0, 0);
            g.regions[0].cards[0].face_down = true;
            if branch != "empty" {
                field(&mut g, "JC003", enemy, 0);
            }
            let mine = match branch {
                "three-one" => 3,
                "tie" => 1,
                _ => 0,
            };
            for _ in 0..mine {
                field(&mut g, "JC003", 0, 0);
            }
            let (mut r, mut t) = initial(g);
            apply_game(&mut r, &mut t, 0, command("reveal", &src, None));
            pick(&mut r, &mut t, "trigger", "accept");
            next_window(&mut r, &mut t, |w| matches!(w, Window::After(0, 0)));
            if branch == "three-one" {
                let p = r.pending.as_ref().unwrap();
                assert_eq!(p.seat, enemy);
                assert_eq!(p.choice.options.len(), 1);
            } else {
                assert!(r.pending.is_none());
            }
            t
        }
        "DQWM005" => {
            g.regions[0].card = g.make_card(id, 0);
            let original = g.regions[0].card.id.clone();
            field(&mut g, "XQ51", 0, 0);
            field(&mut g, "JC002", 0, 0);
            if branch == "win-first" {
                g.regions[0].influence[0] = 7;
            }
            g.window = Some(Window::Before(0, 2));
            let (mut r, mut t) = initial(g);
            if branch == "renown" {
                pick(&mut r, &mut t, "trigger", "");
                pick(&mut r, &mut t, "trigger", "accept");
                settle(&mut r, &mut t);
                assert_eq!(r.regions[0].influence[0], 3);
            } else {
                next_window(&mut r, &mut t, |w| matches!(w, Window::Before(1, _)));
                assert_ne!(r.regions[0].card.id, original);
                assert_eq!(r.regions[0].influence, [0, 0]);
            }
            t
        }
        "DQBQ04" | "DQBQ06" => win_district(g, id),
        "WM084" => fate(g),
        "WM076" | "MSBQ04" if matches!(branch, "penalty" | "first" | "second") => {
            shown_modifier(g, id, branch)
        }
        "WM090" | "MSBQ04" | "JC111" => inspect(g, id, branch, enemy),
        "WM076" => undercover(g, enemy),
        "CQ33" | "LC17" => preparation(g, id, branch, enemy),
        "JZ65" | "MSJC17" | "MSWM04" => headquarters(g, id, branch, enemy),
        "JZ66" => sleeper(g, branch),
        "TEST043" => vortex(g, branch),
        "WM067" if branch != "blank" => mutant(g, branch, enemy),
        "WM067" | "WM069" => shown(g, branch, enemy),
        _ => panic!("{id}"),
    };
    let mut room =
        RoomEnvelope::from_persisted(steps.last().unwrap()["transition"]["state"].as_str().unwrap()).unwrap();
    if room.status == "playing" {
        settle(&mut room, &mut steps);
    }
    json!({"name":format!("p3b03-{id}-{branch}-{mode}"),"seed":seed.to_string(),"steps":steps,"syntheticInitialLayout":true})
}

fn activate(id: &str, key: &str, target: Option<&str>) -> Action {
    Action {
        ability_id: Some(key.into()),
        ..command("activate", id, target)
    }
}

fn hq(g: &mut Game, id: &str) -> String {
    let c = g.make_card(id, 0);
    let instance = c.id.clone();
    g.players[0].society_zone.card = Some(c);
    instance
}

fn sealed(g: &mut Game, id: &str, owner: usize, host: &str) {
    let card = g.make_card(id, owner);
    g.sealed_cards.push(hegemony_server::model::SealedCard {
        card,
        host_id: host.into(),
    });
}

fn default_choice(r: &mut RoomEnvelope, t: &mut Vec<Value>) {
    let (seat, action) = pick_choice(&r.game);
    apply_game(r, t, seat, action);
}

fn win_district(mut g: Game, id: &str) -> Vec<Value> {
    g.regions[0].card = g.make_card(id, 0);
    let original = g.regions[0].card.id.clone();
    g.regions[0].influence[0] = catalog::card(id).threshold.unwrap() - 1;
    field(&mut g, "JC002", 0, 0);
    let mut ids = Vec::new();
    for s in 0..g.players.len() {
        ids.push(if id == "DQBQ06" {
            field(&mut g, "JC125", s, 1)
        } else {
            held(&mut g, "JC125", s)
        });
    }
    g.window = Some(Window::Before(0, 2));
    let (mut r, mut t) = initial(g);
    while r.regions[0].card.id == original {
        if r.pending.is_some() {
            default_choice(&mut r, &mut t);
        } else {
            pass(&mut r, &mut t);
        }
    }
    pick(&mut r, &mut t, "trigger", "accept");
    let original_decks: Vec<_> = r.players.iter().map(|p| p.deck.len()).collect();
    for (s, id_) in ids.iter().enumerate() {
        let kind = if id == "DQBQ06" {
            "seatSelection"
        } else {
            "discard"
        };
        until(&mut r, &mut t, kind);
        assert_eq!(r.pending.as_ref().unwrap().seat, s);
        choose(
            &mut r,
            &mut t,
            if id == "DQBQ04" && s == 0 {
                vec![]
            } else {
                vec![id_.clone()]
            },
        );
    }
    assert!(r.players.iter().all(|p| p.hand.len() == 1));
    if id == "DQBQ04" {
        assert_eq!(r.players[0].deck.len(), original_decks[0]);
        assert_eq!(r.players[1].deck.len() + 1, original_decks[1]);
    }
    t
}

fn fate(mut g: Game) -> Vec<Value> {
    fund(&mut g, 0, "JC125", 1);
    let spell = held(&mut g, "WM084", 0);
    let mut entities = Vec::new();
    for s in 0..g.players.len() {
        let character = field(&mut g, "JC125", s, 0);
        let equipment = attach(&mut g, "CQ15", &character, s);
        let dead = grave(&mut g, "JC003", s);
        entities.push((equipment, character, dead));
        let team = g.team(s);
        g.regions[0].influence[team] += 1;
        g.regions[1].influence[team] += 1;
    }
    let (mut r, mut t) = initial(g);
    apply_game(&mut r, &mut t, 0, command("play", &spell, None));
    for (s, (equipment, character, dead)) in entities.into_iter().enumerate() {
        until(&mut r, &mut t, "seatModes");
        assert_eq!(r.pending.as_ref().unwrap().seat, s);
        choose(&mut r, &mut t, vec!["2".into(), "0".into(), "1".into()]);
        pick(&mut r, &mut t, "graveTarget", &dead);
        pick(&mut r, &mut t, "seatSelection", &equipment);
        pick(&mut r, &mut t, "seatSelection", &character);
        until(&mut r, &mut t, "seatSelection");
        choose(&mut r, &mut t, vec!["0:0".into(), "1:0".into()]);
        assert_eq!(r.players[s].hand.len(), 2);
    }
    assert_eq!(r.regions[0].influence, [0, 0]);
    t
}

fn inspect(mut g: Game, id: &str, branch: &str, enemy: usize) -> Vec<Value> {
    let src = match id {
        "JC111" => field(&mut g, id, 0, 0),
        "MSBQ04" => hq(&mut g, id),
        _ => held(&mut g, id, 0),
    };
    fund(&mut g, 0, "JC002", 3);
    let hidden = field(&mut g, "JC125", enemy, 0);
    g.regions[0].cards.last_mut().unwrap().face_down = true;
    let plan = attach(&mut g, "WM045", &format!("society:p{enemy}"), enemy);
    g.attachments.last_mut().unwrap().card.face_down = true;
    held(&mut g, "JC110", enemy);
    deck(&mut g, enemy, &["JC003", "JC125", "JC110", "JC042"]);
    let player = format!("p{enemy}");
    let target = match branch {
        "forecast" => None,
        "hidden" => Some(hidden.as_str()),
        "plan" => Some(plan.as_str()),
        _ => Some(player.as_str()),
    };
    let (mut r, mut t) = initial(g);
    let a = if id == "JC111" {
        activate(&src, branch, target)
    } else {
        Action {
            option: Some(branch.into()),
            ..if id == "MSBQ04" {
                activate(&src, "inspect", target)
            } else {
                command("play", &src, target)
            }
        }
    };
    apply_game(&mut r, &mut t, 0, a);
    match branch {
        "shuffle" => {
            settle(&mut r, &mut t);
            assert!(see(&r, &src).unwrap().exhausted);
        }
        "forecast" => {
            until(&mut r, &mut t, "investigation");
            default_choice(&mut r, &mut t);
        }
        _ => {
            until(&mut r, &mut t, "inspect");
            assert_eq!(
                r.game.view(0).pending_choice.unwrap().preview_cards.len(),
                1
            );
            assert!((1..r.players.len()).all(|s| r.game.view(s).pending_choice.is_none()));
            choose(&mut r, &mut t, vec![]);
        }
    }
    t
}

fn undercover(mut g: Game, enemy: usize) -> Vec<Value> {
    fund(&mut g, 0, "JZ62", 4);
    let src = held(&mut g, "WM076", 0);
    let hidden = field(&mut g, "JC125", 0, 0);
    g.regions[0].cards.last_mut().unwrap().face_down = true;
    let plan = attach(&mut g, "WM045", &format!("society:p{enemy}"), enemy);
    g.attachments.last_mut().unwrap().card.face_down = true;
    let (mut r, mut t) = initial(g);
    apply_game(
        &mut r,
        &mut t,
        0,
        Action {
            region: Some(0),
            ..command("deploy", &src, None)
        },
    );
    pick(&mut r, &mut t, "trigger", &format!("p{enemy}"));
    settle(&mut r, &mut t);
    let spy = r.regions[0]
        .cards
        .iter()
        .find(|c| c.definition == "WM076")
        .unwrap();
    assert_eq!((spy.owner, spy.controller), (0, enemy));
    for s in 0..r.players.len() {
        let reads = r.game.view(s).private_inspections;
        let ids: Vec<_> = reads
            .iter()
            .flat_map(|i| &i.cards)
            .map(|c| &c.instance_id)
            .collect();
        assert_eq!(
            ids.contains(&&hidden) && ids.contains(&&plan),
            r.team(s) != r.team(enemy)
        );
    }
    t
}

fn preparation(mut g: Game, id: &str, branch: &str, enemy: usize) -> Vec<Value> {
    let src = field(&mut g, id, 0, 0);
    let original = g.regions[0].card.id.clone();
    if branch == "conquer" || branch == "equal" {
        for _ in 0..7 {
            sealed(&mut g, "JC125", 0, &src);
        }
        g.players[0].society_zone.secrecy = 2;
        if branch == "equal" {
            g.players[enemy].society_zone.secrecy = 2;
        }
        let last = g.regions.len() - 1;
        g.window = Some(Window::After(last, 2));
        let (mut r, mut t) = initial(g);
        next_window(&mut r, &mut t, |w| matches!(w, Window::End));
        settle(&mut r, &mut t);
        if branch == "conquer" {
            while r.regions[0].card.id == original {
                if r.pending.is_some() {
                    default_choice(&mut r, &mut t)
                } else {
                    pass(&mut r, &mut t)
                }
            }
        } else {
            assert_eq!(r.regions[0].card.id, original);
        }
        return t;
    }
    let mut ids = Vec::new();
    if id == "CQ33" {
        for s in 0..g.players.len() {
            ids.push(field(&mut g, "JC125", s, 1));
        }
    }
    let grave_id = if branch == "seal" {
        grave(&mut g, "WM090", 0)
    } else {
        grave(&mut g, "JC125", 0)
    };
    g.window = Some(Window::End);
    let (mut r, mut t) = initial(g);
    pick(&mut r, &mut t, "jc035-preparation-order", &src);
    if id == "CQ33" {
        for (s, c) in ids.iter().enumerate() {
            until(&mut r, &mut t, "seatSelection");
            assert_eq!(r.pending.as_ref().unwrap().seat, s);
            choose(&mut r, &mut t, vec![c.clone()]);
        }
        assert_eq!(
            r.sealed_cards.iter().filter(|s| s.host_id == src).count(),
            ids.len()
        );
    } else {
        if branch == "seal" {
            pick(&mut r, &mut t, "graveSeal", &grave_id);
            until(&mut r, &mut t, "investigation");
            default_choice(&mut r, &mut t);
        } else {
            settle(&mut r, &mut t);
            assert!(r.sealed_cards.is_empty());
        }
    }
    t
}
fn headquarters(mut g: Game, id: &str, branch: &str, enemy: usize) -> Vec<Value> {
    if branch == "wounds" {
        let back = field(&mut g, "ZHJZ65", 0, 0);
        for _ in 0..3 {
            sealed(&mut g, "JC125", 0, &back);
        }
        let ally = field(&mut g, "JC004", 0, 0);
        let foe = field(&mut g, "JC004", enemy, 0);
        let spirit = field(&mut g, "JC111", enemy, 0);
        let remote = field(&mut g, "JC004", 0, 1);
        g.window = Some(Window::End);
        let (mut r, mut t) = initial(g);
        pick(&mut r, &mut t, "jc035-preparation-order", &back);
        settle(&mut r, &mut t);
        for id in [&ally, &foe, &back] {
            assert_eq!(see(&r, id).unwrap().wounds, 1);
        }
        for id in [&spirit, &remote] {
            assert_eq!(see(&r, id).unwrap().wounds, 0);
        }
        return t;
    }
    let society = if id == "JZ65" { "MSJC17" } else { id };
    let src = hq(&mut g, society);
    let target = field(&mut g, if id == "JZ65" { id } else { "JC125" }, enemy, 0);
    if id == "JZ65" {
        for _ in 0..2 {
            sealed(&mut g, "JC125", 0, &target);
        }
    }
    if society == "MSJC17" {
        fund(&mut g, 0, "JC125", 4);
        if branch == "second" {
            g.first_team = 1;
        }
        let spirit = grave(&mut g, "JC111", 0);
        deck(&mut g, 0, &["JC003", "JC110"]);
        if branch == "bottom" {
            g.window = Some(Window::Prepare);
        }
        let (mut r, mut t) = initial(g);
        if branch == "bottom" {
            next_window(&mut r, &mut t, |w| matches!(w, Window::Draw));
            assert_eq!(r.players[0].hand[0].definition, "JC110");
            return t;
        }
        let (key, bind) = if branch == "recover" {
            ("recover", &spirit)
        } else {
            ("seal", &target)
        };
        apply_game(&mut r, &mut t, 0, activate(&src, key, Some(bind)));
        settle(&mut r, &mut t);
        if branch == "recover" {
            assert_eq!(r.players[0].deck[0].definition, "JC111");
        } else {
            assert_eq!(
                r.sealed_cards
                    .iter()
                    .filter(|s| s.host_id == target)
                    .count(),
                if id == "JZ65" {
                    3
                } else {
                    usize::from(branch != "second")
                }
            );
        }
        if id == "JZ65" {
            assert_eq!(see(&r, &target).unwrap().definition, "ZHJZ65");
            assert_eq!(r.defense(see(&r, &target).unwrap(), 0), 3);
        }
        return t;
    }
    g.players[0].society_zone.revival = match branch {
        "cap" => 8,
        "mark" => 0,
        _ => 2,
    };
    let hidden = field(&mut g, "JZ65", 0, 0);
    g.regions[0].cards.last_mut().unwrap().face_down = true;
    let hand = held(&mut g, "JZ65", 0);
    let (mut r, mut t) = initial(g);
    match branch {
        "cap" | "mark" => {
            apply_game(&mut r, &mut t, 0, activate(&src, "revive", None));
            settle(&mut r, &mut t);
            assert_eq!(
                r.players[0].society_zone.revival,
                if branch == "cap" { 8 } else { 1 }
            );
        }
        "search" => {
            apply_game(&mut r, &mut t, 0, activate(&src, "search", None));
            settle(&mut r, &mut t);
            assert_eq!(r.players[0].society_zone.revival, 1);
        }
        _ => {
            apply_game(&mut r, &mut t, 0, activate(&src, "summon", None));
            until(&mut r, &mut t, "freeRevivalPlay");
            let want = if branch == "reveal" { &hidden } else { &hand };
            let choice = r
                .pending
                .as_ref()
                .unwrap()
                .choice
                .options
                .iter()
                .find(|o| {
                    serde_json::from_str::<Action>(&o.id)
                        .unwrap()
                        .card_id
                        .as_ref()
                        == Some(want)
                })
                .unwrap()
                .id
                .clone();
            choose(&mut r, &mut t, vec![choice]);
            assert!(!r.stack.is_empty());
            settle(&mut r, &mut t);
            assert!(r
                .regions
                .iter()
                .flat_map(|r| &r.cards)
                .any(|c| !c.face_down && c.definition == "JZ65"));
        }
    }
    t
}

fn sampler_district(g: &mut Game, id: &str) -> String {
    g.regions[0].card = g.make_card(id, 0);
    g.regions[0].influence[0] = catalog::card(id).threshold.unwrap() - 1;
    field(g, "JC002", 0, 0);
    g.window = Some(Window::Before(0, 2));
    g.regions[0].card.id.clone()
}

fn shown_modifier(mut g: Game, id: &str, branch: &str) -> Vec<Value> {
    if id == "WM076" {
        field(&mut g, id, 0, 1);
    } else {
        hq(&mut g, id);
    }
    if branch == "second" {
        g.first_team = 1;
    }
    for s in 0..g.players.len() {
        deck(&mut g, s, &["JC125", "JC004"]);
    }
    sampler_district(&mut g, "DQBQ05");
    let (mut r, mut t) = initial(g);
    pick(&mut r, &mut t, "trigger", "accept");
    until(&mut r, &mut t, "optionalContest");
    let accept = r.pending.as_ref().unwrap().choice.options[0].id.clone();
    choose(&mut r, &mut t, vec![accept]);
    for _ in 0..r.players.len() {
        until(&mut r, &mut t, "mystic-commit");
        let card = r.pending.as_ref().unwrap().choice.options[0].id.clone();
        choose(&mut r, &mut t, vec![card]);
    }
    let shown = &r.mystic_history.last().unwrap().shown;
    assert_eq!(
        shown.iter().find(|p| p.seat == 0).unwrap().value,
        match branch {
            "penalty" => -3,
            "first" => 1,
            _ => 0,
        }
    );
    assert!(shown.iter().filter(|p| p.seat != 0).all(|s| s.value == 0));
    while r
        .pending
        .as_ref()
        .is_some_and(|p| p.choice.kind == "mystic-reward")
    {
        choose(&mut r, &mut t, vec![]);
    }
    t
}

fn sleeper(mut g: Game, branch: &str) -> Vec<Value> {
    if branch == "dies" {
        fund(&mut g, 0, "JZ62", 3);
        let victim = field(&mut g, "JZ66", 0, 0);
        sealed(&mut g, "JC125", 0, &victim);
        let spell = held(&mut g, "XQ45", 0);
        g.regions[1].card = g.make_card("DQJC107", 0);
        let host = g.regions[1].card.id.clone();
        let (mut r, mut t) = initial(g);
        apply_game(&mut r, &mut t, 0, command("play", &spell, Some(&victim)));
        pick(&mut r, &mut t, "graveSealRegion", &host);
        assert!(r
            .sealed_cards
            .iter()
            .any(|s| s.host_id == host && s.card.definition == "JZ66"));
        assert!(!r.players[0]
            .graveyard
            .iter()
            .any(|c| c.definition == "JZ66"));
        return t;
    }
    if branch == "draw-step" || branch == "blocked" {
        field(&mut g, "JZ66", 0, 1);
        if branch == "draw-step" {
            g.window = Some(Window::Prepare);
            let (mut r, mut t) = initial(g);
            next_window(&mut r, &mut t, |w| matches!(w, Window::Draw));
            assert_eq!(r.players[0].hand.len(), 1);
            return t;
        }
        sampler_district(&mut g, "DQBQ05");
        let (mut r, mut t) = initial(g);
        pick(&mut r, &mut t, "trigger", "accept");
        pick(&mut r, &mut t, "optionalContest", "");
        assert!(r.players.iter().all(|p| p.hand.is_empty()));
        return t;
    }
    if branch != "no-purple" {
        fund(&mut g, 0, "JZ62", 1);
    }
    let card = held(&mut g, "JZ66", 0);
    g.regions[1].card = g.make_card("DQJC107", 0);
    let host = g.regions[1].card.id.clone();
    sampler_district(&mut g, "DQBQ04");
    let (mut r, mut t) = initial(g);
    pick(&mut r, &mut t, "trigger", "accept");
    pick(&mut r, &mut t, "discard", &card);
    if branch != "no-purple" {
        pick(
            &mut r,
            &mut t,
            "rumor",
            if branch == "seal" { &host } else { "" },
        );
    }
    settle(&mut r, &mut t);
    assert_eq!(
        r.sealed_cards.iter().any(|s| s.host_id == host),
        branch == "seal"
    );
    assert_eq!(
        r.players[0]
            .graveyard
            .iter()
            .any(|c| c.definition == "JZ66"),
        branch != "seal"
    );
    next_window(&mut r, &mut t, |w| matches!(w, Window::Before(1, _)));
    assert_eq!(
        r.window,
        Some(Window::Before(1, usize::from(branch == "seal")))
    );
    t
}

fn vortex(mut g: Game, branch: &str) -> Vec<Value> {
    fund(&mut g, 0, "JZ62", 3);
    if branch == "unpaid" {
        g.players[0].assets[0].exhausted = true;
        g.players[0].assets[1].exhausted = true;
    }
    let victim = field(&mut g, "JC125", 0, 0);
    attach(&mut g, "TEST043", "society:p0", 0);
    sealed(&mut g, "JC003", 0, &victim);
    let owner = g.players.len() / 2;
    sealed(&mut g, "JC110", owner, "society:p0");
    let spell = held(&mut g, "XQ45", 0);
    let (mut r, mut t) = initial(g);
    apply_game(&mut r, &mut t, 0, command("play", &spell, Some(&victim)));
    pick(
        &mut r,
        &mut t,
        "trigger",
        if branch == "decline" { "" } else { "accept" },
    );
    if branch == "exchange" {
        until(&mut r, &mut t, "recoverSeal");
        let ids = r
            .pending
            .as_ref()
            .unwrap()
            .choice
            .options
            .iter()
            .map(|o| o.id.clone())
            .collect::<Vec<_>>();
        assert_eq!(ids.len(), 1);
        choose(&mut r, &mut t, ids);
        assert!(r.players[0]
            .hand
            .iter()
            .any(|c| c.definition == "JC110" && c.owner == owner));
    } else {
        settle(&mut r, &mut t);
    }
    assert_eq!(
        r.sealed_cards.iter().any(|s| s.card.definition == "JC125"),
        branch != "decline"
    );
    t
}

fn mutant(mut g: Game, branch: &str, enemy: usize) -> Vec<Value> {
    let src = field(&mut g, "WM067", 0, 0);
    let target = field(&mut g, "JC003", enemy, 1);
    if branch == "already-tapped" {
        g.regions[1].cards[0].exhausted = true;
    }
    if branch != "no-mark" {
        g.players[0].society_zone.secrecy = 1;
    }
    let (mut r, mut t) = initial(g);
    apply_game(&mut r, &mut t, 0, activate(&src, "seal", Some(&target)));
    if branch == "exhaust" {
        pick(&mut r, &mut t, "hostReadiness", "exhaust");
    } else {
        settle(&mut r, &mut t);
    }
    assert_eq!(r.players[0].hand.len(), usize::from(branch == "exhaust"));
    assert!(r
        .sealed_cards
        .iter()
        .any(|s| s.host_id == target && s.card.definition == "WM067"));
    t
}

fn shown(mut g: Game, branch: &str, enemy: usize) -> Vec<Value> {
    if branch == "blank" {
        field(&mut g, "WM067", 0, 1);
    }
    let target = field(&mut g, "JC003", enemy, 1);
    if branch != "no-purple" {
        fund(&mut g, 0, "JZ62", 1);
    }
    g.regions[0].card = g.make_card("DQBQ05", 0);
    g.regions[0].influence[0] = catalog::card("DQBQ05").threshold.unwrap() - 1;
    field(&mut g, "JC002", 0, 0);
    for s in 0..g.players.len() {
        let id = if s == 0 {
            "WM069"
        } else if branch == "loss" && s == enemy {
            "JZ66"
        } else {
            "JC125"
        };
        deck(&mut g, s, &[id, "JC125"]);
    }
    g.window = Some(Window::Before(0, 2));
    let (mut r, mut t) = initial(g);
    pick(&mut r, &mut t, "trigger", "accept");
    until(&mut r, &mut t, "optionalContest");
    let accept = r.pending.as_ref().unwrap().choice.options[0].id.clone();
    choose(&mut r, &mut t, vec![accept]);
    for _ in 0..r.players.len() {
        until(&mut r, &mut t, "mystic-commit");
        let shown = r.pending.as_ref().unwrap().choice.options[0].id.clone();
        choose(&mut r, &mut t, vec![shown]);
    }
    if !matches!(branch, "blank" | "loss") {
        until(&mut r, &mut t, "shownSeal");
        for seat in 0..r.players.len() {
            let shown = r.game.view(seat).revealed_hands;
            assert_eq!(shown.len(), r.players.len());
            assert!(shown.iter().flat_map(|p| &p.cards).any(|c| c.card_id.as_deref() == Some("WM069")));
        }
        choose(&mut r, &mut t, vec![target.clone()]);
    }
    while r
        .pending
        .as_ref()
        .is_some_and(|p| p.choice.kind == "mystic-reward")
    {
        choose(&mut r, &mut t, vec![]);
    }
    if branch == "shown" {
        pick(&mut r, &mut t, "trigger", "accept");
        settle(&mut r, &mut t);
    }
    assert_eq!(
        r.mystic_history
            .last()
            .unwrap()
            .shown
            .iter()
            .find(|x| x.seat == 0)
            .unwrap()
            .value,
        if branch == "blank" { 4 } else { 5 }
    );
    if branch == "shown" {
        assert_eq!(r.icons(see(&r, &target).unwrap(), 1), Default::default());
    }
    t
}

#[cfg(test)]
macro_rules! card_cases {
    ($($test:ident => $card:literal),*) => { $(#[test] fn $test() {
        for mode in ["duel","teams"] {
            for branch in CASES.iter().find(|c|c.0==$card).unwrap().1.iter() {
                eprintln!("{} {branch} {mode}",$card);case($card,branch,mode);
            }
        }
    })* }
}
#[cfg(test)]
card_cases!(sun=>"DQBQ06", barcelona=>"DQBQ04", fate_spell=>"WM084", flesh=>"CQ33",
    spy=>"WM076", leaves=>"WM090", villa=>"MSBQ04", butterfly=>"JC111", lotus=>"LC17",
    twins=>"JZ65", sleep=>"JZ66", clan=>"MSJC17", matron=>"MSWM04", whirlpool=>"TEST043",
    shriek=>"WM067", calamity=>"WM069", lady=>"XQ51", crowd=>"JZ75", sophist=>"WM065", city=>"DQWM005");
