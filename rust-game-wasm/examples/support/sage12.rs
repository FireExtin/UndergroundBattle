use super::{
    dreamwalker::{command, next_window},
    dreamwalker02::deploy,
    next20::{deck, field, fund, held, initial, reject},
    veil07::finish,
    *,
};

type Tape = (RoomEnvelope, Vec<Value>);

const CASES: &[(&str, &[&str])] = &[
    ("XG37", &["show"]),
    ("XQ28", &["attachment", "empty"]),
    (
        "XG36",
        &["wild", "mountain", "destroyed", "both", "city", "show"],
    ),
    ("DQWM001", &["reduce", "decline", "win"]),
    ("XG39", &["play", "reveal", "free"]),
    ("XQ31", &["own", "other"]),
    ("XG38", &["ahead", "tie", "exposed", "show"]),
    ("XQ33", &["blades", "core", "destination"]),
    ("XG23", &["ahead", "tie", "exposed"]),
    ("XQ29", &["gain", "return", "lost"]),
    ("XG22", &["moon", "clear"]),
    ("XG24", &["moon", "clear", "nested", "granted", "keywords"]),
    ("DQXQ01", &["split", "odd", "absent", "decline"]),
    (
        "WM050",
        &["twilight", "dream", "selfSeal", "otherSeal", "combined"],
    ),
    (
        "WM055",
        &[
            "sealed",
            "store",
            "decline",
            "terminated",
            "lostTarget",
            "lostHost",
            "copy",
            "immediate",
            "grave",
            "teammate",
            "transaction",
            "moon",
            "clear",
        ],
    ),
    ("XQ30", &["sacrifice", "owner", "departed", "combat"]),
    ("XQ32", &["four", "five", "other", "short"]),
];

pub(super) fn record(writer: &mut FixtureWriter) {
    visit(|tape| writer.push(tape));
}

fn visit(mut save: impl FnMut(Value)) {
    for mode in ["duel", "teams"] {
        let seed = if mode == "duel" {
            u64::MAX
        } else {
            9007199254740993
        };
        for &(id, branches) in CASES {
            for &branch in branches {
                let mut g = prepared_game(mode, "102938475610293847561045", seed);
                for seat in 0..g.capacity() {
                    deck(&mut g, seat, &["JC125"; 8]);
                }
                let (_, steps) = match (id, branch) {
                    (_, "show") => shown(g, id),
                    ("XQ28", _) => practice(g, branch),
                    ("XG36", _) => hunter(g, branch),
                    ("DQWM001", _) => wuling(g, branch),
                    ("XG39", _) => singer(g, branch),
                    ("XQ31", _) => bishop(g, branch),
                    ("XG38" | "XG23", _) => mystic(g, id, branch),
                    ("XQ33", _) => mercy(g, branch),
                    ("XQ29", _) => cantor(g, branch),
                    ("XG22", _) => shield(g, branch),
                    ("XG24", _) => valley(g, branch),
                    ("DQXQ01", _) => vegas(g, branch),
                    ("WM050", _) => gawain(g, branch),
                    ("WM055", _) => storage(g, branch),
                    ("XQ30", _) => mist(g, branch),
                    ("XQ32", _) => meditation(g, branch),
                    _ => panic!("{id}"),
                };
                save(
                    json!({"name":format!("p3b12-{id}-{branch}-{mode}"),"seed":seed.to_string(),"steps":steps,
                    "effectCards":[id],"syntheticInitialLayout":true,"postInitialStateInjection":false}),
                );
            }
        }
    }
}

#[test]
fn printed_cards() {
    visit(drop);
}

fn shown(mut g: Game, id: &str) -> Tape {
    fund(&mut g, 0, "JC125", 1);
    let spell = held(&mut g, "WM083", 0);
    let c = held(&mut g, id, 0);
    for seat in 1..g.capacity() {
        held(&mut g, "JC125", seat);
    }
    let (mut r, mut t) = initial(g);
    if id != "XG38" {
        reject(&mut r, &mut t, 0, command("asset", &c, None));
    }
    apply_game(&mut r, &mut t, 0, command("play", &spell, None));
    finish(&mut r, &mut t, false, None);
    assert_eq!(
        r.mystic_history.last().unwrap().shown[0].value,
        match id {
            "XG36" => 3,
            "XG38" => 5,
            _ => 6,
        }
    );
    (r, t)
}

fn practice(mut g: Game, b: &str) -> Tape {
    fund(&mut g, 0, "JC080", 2);
    let c = held(&mut g, "XQ28", 0);
    let library = deck(
        &mut g,
        0,
        if b == "attachment" {
            &["JC125", "LC15", "JC125"]
        } else {
            &["JC125"; 3]
        },
    );
    let (mut r, mut t) = initial(g);
    apply_game(&mut r, &mut t, 0, deploy(&c, Some(0)));
    super::dreamwalker::pick(&mut r, &mut t, "trigger", "accept");
    super::dreamwalker::pick(
        &mut r,
        &mut t,
        "search",
        if b == "attachment" { &library[1] } else { "" },
    );
    assert_eq!(
        r.players[0].deck[0].definition,
        if b == "attachment" { "LC15" } else { "JC125" }
    );
    (r, t)
}

fn hunter(mut g: Game, b: &str) -> Tape {
    fund(&mut g, 0, "JC125", 2);
    let c = held(&mut g, "XG36", 0);
    g.regions[0].card = g.make_card(
        match b {
            "wild" | "both" => "DQCQ01",
            "mountain" => "DQBQ06",
            _ => "DQJC112",
        },
        0,
    );
    g.regions[0].destroyed = matches!(b, "destroyed" | "both");
    let (mut r, mut t) = initial(g);
    reject(
        &mut r,
        &mut t,
        0,
        Action {
            region: Some(0),
            ..command("conceal", &c, None)
        },
    );
    apply_game(&mut r, &mut t, 0, deploy(&c, Some(0)));
    finish(&mut r, &mut t, false, None);
    assert_eq!(
        r.current_icons(&r.regions[0].cards[0], 0).investigation,
        u32::from(b != "city")
    );
    (r, t)
}

fn wuling(mut g: Game, b: &str) -> Tape {
    let by = g.capacity() / 2 - 1;
    g.regions[0].card = g.make_card("DQWM001", by);
    field(&mut g, "WM077", by, 0);
    for seat in 0..g.capacity() {
        held(&mut g, "JC125", seat);
    }
    if b == "win" {
        for _ in 0..(g.win_score() - 2) / 2 {
            let score = g.make_card("DQJC113", 0);
            g.players[0].score_cards.push(score);
        }
    }
    g.regions[0].influence[0] = 2;
    g.window = Some(Window::Before(0, 2));
    let (mut r, mut t) = initial(g);
    next_window(&mut r, &mut t, |w| matches!(w, Window::Win(0, _)));
    next_window(&mut r, &mut t, |w| !matches!(w, Window::Win(..)));
    finish(&mut r, &mut t, b == "decline", None);
    let base = r.win_score();
    assert_eq!(
        r.team_win_scores,
        (b != "decline").then_some([base - 2, base])
    );
    assert_eq!(r.winner_team, (b == "win").then_some(0));
    if b != "win" {
        assert_eq!(r.mystic_history.len(), 1);
    }
    assert_eq!(
        r.game.view(0).players[by].score,
        if b == "win" && by == 0 { base - 2 } else { 0 }
    );
    (r, t)
}

use super::{
    dreamwalker::{attach, pick, see},
    dreamwalker02::priority,
    next20::{choose, grave, until},
    sage11::{act, region_action},
};

fn singer(mut g: Game, b: &str) -> Tape {
    field(&mut g, "XG39", 0, 0);
    g.players[0].society_zone.secrecy = 1;
    fund(&mut g, 0, "JC080", 10);
    let c = held(&mut g, "JC080", 0);
    let h = field(&mut g, "JC080", 0, 0);
    g.regions[0].cards.last_mut().unwrap().face_down = true;
    let cheaper = held(&mut g, "JC125", 0);
    let society = g.make_card("MSWM04", 0);
    let society_id = society.id.clone();
    g.players[0].society_zone.card = Some(society);
    g.players[0].society_zone.revival = 6;
    let (mut r, mut t) = initial(g);
    apply_game(&mut r, &mut t, 0, deploy(&cheaper, Some(0)));
    finish(&mut r, &mut t, true, None);
    if b == "free" {
        apply_game(&mut r, &mut t, 0, act(&society_id, "summon", None));
        until(&mut r, &mut t, "freeRevivalPlay");
        let option = r
            .pending
            .as_ref()
            .unwrap()
            .choice
            .options
            .iter()
            .find(|o| o.id.contains(&h))
            .unwrap()
            .id
            .clone();
        choose(&mut r, &mut t, vec![option]);
        finish(&mut r, &mut t, true, None);
    }
    let play = deploy(&c, Some(0));
    let reveal = command("reveal", &h, None);
    let (first, second) = if b == "reveal" {
        (reveal, play)
    } else {
        (play, reveal)
    };
    apply_game(&mut r, &mut t, 0, first);
    assert_eq!(
        r.players[0].assets.iter().filter(|c| c.exhausted).count(),
        4
    );
    finish(&mut r, &mut t, true, None);
    if b != "free" {
        apply_game(&mut r, &mut t, 0, second);
        assert_eq!(
            r.players[0].assets.iter().filter(|c| c.exhausted).count(),
            10
        );
    }
    (r, t)
}

fn bishop(mut g: Game, b: &str) -> Tape {
    let enemy = g.capacity() - 1;
    let cleric = field(&mut g, "XQ31", 0, 0);
    let seat = if b == "own" { 0 } else { 1 };
    let knight = field(&mut g, "JC080", seat, 1);
    let district = g.regions[0].card.id.clone();
    let statue = attach(&mut g, "JZ73", &district, enemy);
    let fire = held(&mut g, "JC102", enemy);
    fund(&mut g, enemy, "JC102", 4);
    g.priority_team = 1;
    g.active_team = 1;
    g.window = Some(Window::Action(1));
    let (mut r, mut t) = initial(g);
    apply_game(&mut r, &mut t, enemy, act(&statue, "suppress", None));
    finish(&mut r, &mut t, false, None);
    assert_eq!(r.defense(see(&r, &cleric).unwrap(), 0), 3);
    assert_eq!(
        r.defense(see(&r, &knight).unwrap(), 1),
        catalog::card("JC080").defense.unwrap() + u32::from(seat == 0)
    );
    reject(&mut r, &mut t, enemy, command("play", &fire, Some(&cleric)));
    if seat == 0 {
        reject(&mut r, &mut t, enemy, command("play", &fire, Some(&knight)));
    } else {
        apply_game(&mut r, &mut t, enemy, command("play", &fire, Some(&knight)));
    }
    (r, t)
}

fn mystic(mut g: Game, id: &str, b: &str) -> Tape {
    let enemy = g.capacity() - 1;
    let cat = id == "XG38";
    let ahead = b != "tie";
    if b == "exposed" {
        for s in g.capacity() / 2..g.capacity() {
            g.players[s].society_zone.exposure = 2;
        }
    } else {
        g.players[0].society_zone.secrecy = 1;
        if !ahead {
            g.players[enemy].society_zone.secrecy = 1;
        }
    }
    fund(&mut g, 0, "JC080", 6);
    let c = held(&mut g, id, 0);
    for s in 0..g.capacity() {
        held(&mut g, if s == enemy { "LC14" } else { "JC125" }, s);
    }
    let angel = held(&mut g, "JC078", 0);
    let fire = held(&mut g, "JC102", enemy);
    let vest = held(&mut g, "XQ47", 0);
    let enemy_spell = held(&mut g, "XG43", enemy);
    fund(&mut g, enemy, "JC030", 8);
    fund(&mut g, enemy, "JC102", 2);
    let dead = grave(&mut g, "LC24", 0);
    let other = grave(&mut g, "JC125", if enemy == 1 { enemy } else { 1 });
    let soul = field(&mut g, "XQ29", enemy, 1);
    let (mut r, mut t) = initial(g);
    let size = r.players[0].deck.len();
    apply_game(
        &mut r,
        &mut t,
        0,
        if cat {
            deploy(&c, Some(0))
        } else {
            command("play", &c, None)
        },
    );
    if cat {
        pick(&mut r, &mut t, "trigger", "accept");
    }
    until(&mut r, &mut t, "mystic-commit");
    while r
        .pending
        .as_ref()
        .is_some_and(|p| p.choice.kind == "mystic-commit")
    {
        let p = r.pending.as_ref().unwrap();
        let sel = p.choice.options[0].id.clone();
        choose(&mut r, &mut t, vec![sel]);
    }
    while r
        .pending
        .as_ref()
        .is_some_and(|p| p.choice.kind == "mystic-reward")
    {
        let (s, a) = pick_choice(&r.game);
        apply_game(&mut r, &mut t, s, a);
    }
    finish(&mut r, &mut t, true, None);
    assert_eq!(r.mystic_history.last().unwrap().winner_team, Some(1));
    if cat {
        let target = r.regions[0].cards[0].id.clone();
        assert_eq!(r.players[0].deck.len(), size - usize::from(ahead));
        reject(&mut r, &mut t, 0, command("play", &angel, Some(&target)));
        reject(&mut r, &mut t, 0, command("play", &vest, Some(&target)));
        priority(&mut r, &mut t, enemy);
        reject(&mut r, &mut t, enemy, command("play", &fire, Some(&target)));
    } else {
        assert!(r.game.view(enemy).players[0].grave_barrier);
        assert_eq!(
            t.iter().any(|step| (0..r.capacity())
                .any(|s| step["views"][s]["pendingChoice"]["kind"] == "investigation")),
            ahead
        );
        priority(&mut r, &mut t, enemy);
        reject(
            &mut r,
            &mut t,
            enemy,
            command("play", &enemy_spell, Some("p0")),
        );
        let target = |id: &str| Action {
            option: Some("return".into()),
            ..act(&soul, "requiem", Some(id))
        };
        reject(&mut r, &mut t, enemy, target(&dead));
        apply_game(&mut r, &mut t, enemy, target(&other));
    }
    (r, t)
}

fn mercy(mut g: Game, b: &str) -> Tape {
    let enemy = g.capacity() - 1;
    let blades = field(&mut g, "JC045", 0, 0);
    attach(&mut g, "BQ026", &blades, enemy);
    if b != "blades" {
        field(&mut g, "BQ045", 0, 0);
        g.core_zones.push(
            serde_json::from_value(json!({"owner":0,"definition":"BQ045","card":null,"rest":0}))
                .unwrap(),
        );
    }
    field(&mut g, "XG36", enemy, 0);
    field(&mut g, "JC125", 0, 0);
    field(&mut g, "JC045", enemy, 1);
    fund(&mut g, 0, "JC080", 4);
    let c = held(&mut g, "XQ33", 0);
    let (mut r, mut t) = initial(g);
    apply_game(
        &mut r,
        &mut t,
        0,
        region_action(command("play", &c, None), 0),
    );
    if b != "blades" {
        pick(&mut r, &mut t, "core-return", b);
    }
    finish(&mut r, &mut t, false, None);
    assert!(r.players[enemy]
        .deck
        .iter()
        .any(|c| c.definition == "BQ026"));
    assert_eq!(
        r.players[0].deck.iter().any(|c| c.definition == "BQ045"),
        b == "destination"
    );
    assert_eq!(r.regions[0].cards.len(), 1);
    assert_eq!(r.regions[1].cards.len(), 1);
    assert!(r.players[0].deck.iter().any(|c| c.definition == "JC045"));
    assert!(r.players[enemy].deck.iter().any(|c| c.definition == "XG36"));
    (r, t)
}

fn cantor(mut g: Game, b: &str) -> Tape {
    let enemy = g.capacity() - 1;
    let singer = field(&mut g, "XQ29", 0, 0);
    let other = field(&mut g, "XQ29", enemy, 1);
    let dead = (b != "gain").then(|| grave(&mut g, "LC24", enemy));
    fund(&mut g, 0, "JC125", 2);
    fund(&mut g, enemy, "JC125", 1);
    let activate = |src: &str| Action {
        option: Some(if dead.is_some() { "return" } else { "gain" }.into()),
        ..act(src, "requiem", dead.as_deref())
    };
    let (mut r, mut t) = initial(g);
    apply_game(&mut r, &mut t, 0, activate(&singer));
    if b == "lost" {
        priority(&mut r, &mut t, enemy);
        apply_game(&mut r, &mut t, enemy, activate(&other));
    }
    finish(&mut r, &mut t, false, None);
    assert_eq!(
        r.current_icons(see(&r, &singer).unwrap(), 0).investigation,
        u32::from(b != "lost")
    );
    if dead.is_some() {
        assert_eq!(r.players[enemy].deck.last().unwrap().definition, "LC24");
    }
    reject(
        &mut r,
        &mut t,
        0,
        Action {
            option: Some("gain".into()),
            ..act(&singer, "requiem", None)
        },
    );
    (r, t)
}

fn shield(mut g: Game, b: &str) -> Tape {
    fund(&mut g, 0, "JC080", 1);
    let c = held(&mut g, "XG22", 0);
    g.players[0].society_zone.secrecy = u32::from(b == "moon");
    let cards = deck(&mut g, 0, &["JC125", "JC078"]);
    let (mut r, mut t) = initial(g);
    apply_game(&mut r, &mut t, 0, deploy(&c, Some(0)));
    finish(&mut r, &mut t, true, None);
    let live = &r.regions[0].cards[0];
    assert_eq!(live.exhausted, b == "clear");
    let id = live.id.clone();
    if b == "moon" {
        apply_game(&mut r, &mut t, 0, act(&id, "shield", None));
        pick(&mut r, &mut t, "search", &cards[1]);
        assert_eq!(r.players[0].hand.last().unwrap().definition, "JC078");
    }
    (r, t)
}

fn valley(mut g: Game, b: &str) -> Tape {
    if matches!(b, "granted" | "keywords") {
        g.regions[0].card = g.make_card("DQCQ02", 0);
        let id = if b == "granted" {
            field(&mut g, "BQ026", 0, 0)
        } else {
            attach(&mut g, "LC15", "society:p0", 0)
        };
        let c = held(&mut g, "XG24", 0);
        fund(&mut g, 0, "JC080", 4);
        let (mut r, mut t) = initial(g);
        apply_game(&mut r, &mut t, 0, command("play", &c, Some(&id)));
        finish(&mut r, &mut t, true, None);
        if b == "granted" {
            reject(&mut r, &mut t, 0, act(&id, "highway", None));
        } else {
            assert_eq!(
                r.game
                    .view(0)
                    .attachments
                    .iter()
                    .find(|a| a.card.instance_id == id)
                    .unwrap()
                    .card
                    .current_barrier,
                Some(true)
            );
        }
        return (r, t);
    }
    let host = field(&mut g, "JC125", 0, 0);
    let vest = attach(&mut g, "XQ47", &host, 0);
    let target = field(&mut g, "JC125", 0, 1);
    let c = held(&mut g, "XG24", 0);
    let second = (b == "nested").then(|| held(&mut g, "XG24", 0));
    fund(&mut g, 0, "JC080", 5);
    g.players[0].society_zone.secrecy = u32::from(b == "moon");
    let (mut r, mut t) = initial(g);
    apply_game(&mut r, &mut t, 0, command("play", &c, Some(&vest)));
    finish(&mut r, &mut t, false, None);
    assert_eq!(
        r.players[0].hand.len(),
        usize::from(b == "moon" || b == "nested")
    );
    assert!(r
        .attachments
        .iter()
        .any(|a| a.card.definition == "XG24" && a.host_id == vest));
    assert_eq!(r.defense(see(&r, &host).unwrap(), 0), 1);
    reject(&mut r, &mut t, 0, command("activate", &vest, Some(&target)));
    if let Some(second) = second {
        let valley = r.attachments.last().unwrap().card.id.clone();
        apply_game(&mut r, &mut t, 0, command("play", &second, Some(&valley)));
        finish(&mut r, &mut t, true, None);
        assert!(r.defense(see(&r, &host).unwrap(), 0) > 1);
    }
    (r, t)
}
fn vegas(mut g: Game, b: &str) -> Tape {
    g.regions[0].card = g.make_card("DQXQ01", 0);
    field(&mut g, "WM077", 0, 0);
    g.regions[0].influence[0] = 3;
    g.window = Some(Window::Before(0, 2));
    let mut tops = vec![];
    for s in 0..g.capacity() {
        let top = match (b, s) {
            ("odd", 0) => "XG37",
            ("absent", 0) => "ZHWM048",
            (_, 0) => "XG36",
            _ => "JC125",
        };
        tops.push(deck(&mut g, s, &[top, "JC078", "LC24", "JC125"])[0].clone());
    }
    let (mut r, mut t) = initial(g);
    next_window(&mut r, &mut t, |w| matches!(w, Window::Win(0, _)));
    next_window(&mut r, &mut t, |w| !matches!(w, Window::Win(..)));
    pick(
        &mut r,
        &mut t,
        "trigger",
        if b == "decline" { "" } else { "accept" },
    );
    if b != "decline" {
        for (s, top) in tops.iter().enumerate() {
            if b == "odd" && s == 0 {
                continue;
            }
            until(&mut r, &mut t, "seatSelection");
            assert_eq!(r.pending.as_ref().unwrap().seat, s);
            let accept = s % 2 == 0;
            pick(
                &mut r,
                &mut t,
                "seatSelection",
                if accept { top } else { "" },
            );
            if accept {
                assert!(!r.players[s].assets.last().unwrap().exhausted);
            } else {
                assert_eq!(&r.players[s].deck[0].id, top);
            }
        }
        if b == "odd" {
            assert!(r.players[0].deck.iter().any(|c| c.id == tops[0]));
            assert!(r.players[0].assets.is_empty());
        }
    }
    assert_eq!(
        r.players[0].score_cards.last().unwrap().definition,
        "DQXQ01"
    );
    (r, t)
}

fn gawain(mut g: Game, b: &str) -> Tape {
    let knight = field(&mut g, "WM050", 0, 0);
    let other = field(&mut g, "JC060", 0, 0);
    let district = g.regions[0].card.id.clone();
    if matches!(b, "twilight" | "combined") {
        attach(&mut g, "TK002", &district, 0);
    }
    if matches!(b, "dream" | "combined") {
        field(&mut g, "WM066", 1, 0);
    }
    if matches!(b, "selfSeal" | "otherSeal" | "combined") {
        let mut card = g.make_card("JC125", 0);
        card.face_down = true;
        g.sealed_cards.push(hegemony_server::model::SealedCard {
            card,
            host_id: if b == "otherSeal" {
                other
            } else {
                knight.clone()
            },
        });
    }
    for p in &mut g.players {
        p.society_zone.exposure = (p.seat + 1) as u32;
    }
    if g.capacity() == 4 && b == "combined" {
        g.players[1].eliminated = true;
    }
    g.players[0].society_zone.secrecy = 1;
    let n: u32 = g
        .players
        .iter()
        .filter(|p| !p.eliminated)
        .map(|p| p.society_zone.exposure)
        .sum();
    let c = held(&mut g, "JC125", 0);
    let (mut r, mut t) = initial(g);
    apply_game(&mut r, &mut t, 0, deploy(&c, Some(1)));
    finish(&mut r, &mut t, true, None);
    let knight = see(&r, &knight).unwrap();
    let active = b != "otherSeal";
    assert_eq!(r.defense(knight, 0), 1 + n);
    assert_eq!(r.current_icons(knight, 0).combat, 1 + 2 * n);
    assert_eq!(r.current_magic_count(knight), 1 + u32::from(active));
    let v = &r.game.view(0).regions[0].characters[0];
    assert_eq!(v.current_renown, active.then_some(true));
    assert_eq!(v.current_barrier, active.then_some(true));
    assert_eq!(v.current_public, Some(true));
    assert_eq!(
        v.current_domains
            .as_ref()
            .unwrap()
            .iter()
            .any(|d| d.magic == "神圣" && d.count == 1),
        active
    );
    (r, t)
}

fn storage(mut g: Game, b: &str) -> Tape {
    let enemy = g.capacity() - 1;
    let holder = attach(&mut g, "WM055", "society:p0", 0);
    let actor = if b == "teammate" { 1 } else { 0 };
    let target = field(&mut g, "JC125", 0, 0);
    if b == "copy" {
        field(&mut g, "XG02", 0, 1);
    }
    if matches!(b, "moon" | "lostHost") {
        g.players[0].society_zone.secrecy = 1;
    }
    if matches!(b, "moon" | "clear") {
        let (mut r, mut t) = initial(g);
        apply_game(&mut r, &mut t, 0, act(&holder, "release", None));
        assert!(
            r.attachments
                .iter()
                .find(|a| a.card.id == holder)
                .unwrap()
                .card
                .exhausted
        );
        finish(&mut r, &mut t, true, None);
        assert_eq!(
            r.attachments.iter().any(|a| a.card.id == holder),
            b == "clear"
        );
        return (r, t);
    }
    if b == "sealed" {
        let keeper = field(&mut g, "JC119", 0, 0);
        let card = g.make_card("JC008", 0);
        let id = card.id.clone();
        g.sealed_cards.push(hegemony_server::model::SealedCard {
            card,
            host_id: keeper.clone(),
        });
        let kill = held(&mut g, "JC091", enemy);
        fund(&mut g, enemy, "JC091", 4);
        fund(&mut g, 0, "JC008", 1);
        let (mut r, mut t) = initial(g);
        priority(&mut r, &mut t, enemy);
        apply_game(&mut r, &mut t, enemy, command("play", &kill, Some(&keeper)));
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
                a.card_id.as_ref() == Some(&id) && a.target_id.as_ref() == Some(&target)
            })
            .unwrap()
            .id
            .clone();
        choose(&mut r, &mut t, vec![choice]);
        assert!(r.pending.is_none());
        finish(&mut r, &mut t, true, None);
        assert!(
            r.sealed_cards.is_empty()
                && r.players[0]
                    .graveyard
                    .iter()
                    .any(|c| c.definition == "JC008")
        );
        return (r, t);
    }
    if b == "grave" {
        field(&mut g, "CQ12", 0, 1);
        fund(&mut g, 0, "JC042", 3);
        let c = grave(&mut g, "CQ14", 0);
        let red = held(&mut g, "JC042", 0);
        let (mut r, mut t) = initial(g);
        apply_game(&mut r, &mut t, 0, command("play", &c, None));
        pick(&mut r, &mut t, "cq14-regions", "0:0");
        pick(&mut r, &mut t, "cq14-red", &red);
        assert!(r.pending.is_none());
        finish(&mut r, &mut t, true, None);
        assert!(r.sealed_cards.is_empty());
        return (r, t);
    }
    let printed = match b {
        "immediate" => "BQ015",
        "transaction" => "XQ03",
        _ => "JC008",
    };
    let spell = held(&mut g, printed, actor);
    fund(&mut g, actor, printed, 9);
    let counter = held(&mut g, "WM008", enemy);
    fund(&mut g, enemy, "WM008", 2);
    let kill = held(&mut g, "JC091", enemy);
    fund(&mut g, enemy, "JC091", 4);
    let break_host = held(&mut g, "JC005", enemy);
    fund(&mut g, enemy, "JC005", 5);
    let (mut r, mut t) = initial(g);
    priority(&mut r, &mut t, actor);
    apply_game(
        &mut r,
        &mut t,
        actor,
        command(
            "play",
            &spell,
            (b != "immediate").then_some(target.as_str()),
        ),
    );
    if b == "teammate" {
        assert!(r.pending.is_none());
    } else {
        pick(
            &mut r,
            &mut t,
            "trigger",
            if b == "decline" { "" } else { "accept" },
        );
        if b == "copy" {
            pick(&mut r, &mut t, "trigger", "accept");
        }
        if matches!(b, "terminated" | "lostTarget" | "lostHost") {
            attachment_pass_top(&mut r, &mut t);
            priority(&mut r, &mut t, enemy);
            let response = match b {
                "terminated" => command("play", &counter, Some(&r.stack[0].id)),
                "lostTarget" => command("play", &kill, Some(&target)),
                _ => command("play", &break_host, Some(&holder)),
            };
            apply_game(&mut r, &mut t, enemy, response);
        }
    }
    finish(&mut r, &mut t, false, None);
    let stores = matches!(b, "store" | "copy" | "immediate" | "transaction");
    assert_eq!(
        r.sealed_cards
            .iter()
            .filter(|s| s.host_id == holder && s.card.definition == printed)
            .count(),
        usize::from(stores)
    );
    assert_eq!(
        r.players[actor]
            .graveyard
            .iter()
            .filter(|c| c.definition == printed)
            .count(),
        usize::from(!stores)
    );
    (r, t)
}

fn mist(mut g: Game, b: &str) -> Tape {
    let enemy = g.capacity() - 1;
    let fog = attach(&mut g, "XQ30", "society:p0", 0);
    let victim = field(&mut g, "BQ071", 0, 0);
    if b == "owner" {
        g.regions[0].cards.last_mut().unwrap().owner = enemy;
    }
    let friend = field(&mut g, "XG36", 0, 0);
    let other_sage = match b {
        "owner" => "LC12",
        "sacrifice" => "LC06",
        _ => "XQ28",
    };
    let outsider = field(&mut g, other_sage, 1, 1);
    let common = field(&mut g, "JC125", enemy, 0);
    let before = grave(&mut g, "XQ29", 0);
    let kill = held(&mut g, "JC091", 0);
    fund(&mut g, 0, "JC091", 12);
    let kill2 = held(&mut g, "JC091", 0);
    let caster = field(&mut g, "XQ29", enemy, 1);
    fund(&mut g, enemy, "JC125", 1);
    if b == "combat" {
        field(&mut g, "JC086", enemy, 0);
        g.window = Some(Window::Before(0, 1));
    }
    let (mut r, mut t) = initial(g);
    assert_eq!(r.current_icons(see(&r, &friend).unwrap(), 0).combat, 0);
    assert_eq!(
        r.defense(see(&r, &friend).unwrap(), 0),
        catalog::card("XG36").defense.unwrap() + 1
    );
    assert_eq!(
        r.defense(see(&r, &outsider).unwrap(), 1),
        catalog::card(other_sage).defense.unwrap()
    );
    if b == "combat" {
        until(&mut r, &mut t, "damage");
        let p = r.pending.clone().unwrap();
        apply_game(
            &mut r,
            &mut t,
            p.seat,
            Action {
                choice_id: Some(p.choice.id),
                allocations: Some([(victim.clone(), p.choice.amount.unwrap())].into()),
                ..Action::new("choose")
            },
        );
        finish(&mut r, &mut t, true, None);
    } else {
        apply_game(&mut r, &mut t, 0, act(&victim, "rescue", Some(&victim)));
        finish(&mut r, &mut t, true, None);
        apply_game(&mut r, &mut t, 0, command("play", &kill, Some(&outsider)));
        finish(&mut r, &mut t, true, None);
        apply_game(&mut r, &mut t, 0, command("play", &kill2, Some(&common)));
        finish(&mut r, &mut t, true, None);
    }
    priority(&mut r, &mut t, 0);
    apply_game(&mut r, &mut t, 0, act(&fog, "return", None));
    if b == "departed" {
        let id = r.players[0]
            .graveyard
            .iter()
            .find(|c| c.definition == "BQ071")
            .unwrap()
            .id
            .clone();
        priority(&mut r, &mut t, enemy);
        apply_game(
            &mut r,
            &mut t,
            enemy,
            Action {
                option: Some("return".into()),
                ..act(&caster, "requiem", Some(&id))
            },
        );
    }
    finish(&mut r, &mut t, true, None);
    let owner = if b == "owner" { enemy } else { 0 };
    assert_eq!(
        r.players[owner]
            .hand
            .iter()
            .any(|c| c.definition == "BQ071"),
        b != "departed"
    );
    if b != "combat" {
        assert!(r.players[1].hand.iter().any(|c| c.definition == other_sage));
        assert!(r.players[enemy]
            .graveyard
            .iter()
            .any(|c| c.definition == "JC125"));
    }
    assert!(r.players[0].graveyard.iter().any(|c| c.id == before));
    (r, t)
}

fn meditation(mut g: Game, b: &str) -> Tape {
    let id = attach(&mut g, "XQ32", "society:p0", 0);
    let start = if b == "five" { 5 } else { 3 };
    g.attachments.last_mut().unwrap().card.meditation_markers = start;
    let actor = if b == "other" { 1 } else { 0 };
    field(&mut g, "XQ28", actor, 0);
    if b == "five" {
        field(&mut g, "JC080", 0, 1);
    }
    if b == "short" {
        deck(&mut g, 0, &["JC125"; 3]);
    }
    g.window = Some(Window::Before(0, 0));
    let (mut r, mut t) = initial(g);
    let pay = |n| Action {
        amount: Some(n),
        ..act(&id, "score", None)
    };
    reject(&mut r, &mut t, 0, pay(3));
    next_window(&mut r, &mut t, |w| matches!(w, Window::After(0, 0)));
    finish(&mut r, &mut t, false, None);
    let card = &r.attachments.iter().find(|a| a.card.id == id).unwrap().card;
    assert_eq!(card.meditation_markers, start + u32::from(b != "other"));
    if b == "other" {
        reject(&mut r, &mut t, 0, pay(4));
        return (r, t);
    }
    let hand = r.players[0].hand.len();
    let remaining = r.players[0].deck.len();
    priority(&mut r, &mut t, 0);
    reject(&mut r, &mut t, 0, pay(7));
    apply_game(&mut r, &mut t, 0, pay(if b == "five" { 5 } else { 4 }));
    assert_eq!(r.players[0].score_cards.last().unwrap().definition, "XQ32");
    assert_eq!(r.game.view(0).players[0].score, 1);
    assert_eq!(r.players[0].hand.len(), hand);
    if b == "five" {
        let before = r.regions[1].influence[0];
        pick(&mut r, &mut t, "trigger", "accept");
        finish(&mut r, &mut t, false, None);
        assert_eq!(r.regions[1].influence[0], before + 3);
    }
    finish(&mut r, &mut t, true, None);
    if b == "short" {
        assert!(r.players[0].eliminated);
    } else {
        assert_eq!(r.players[0].hand.len() - hand, 3.min(remaining));
    }
    (r, t)
}
