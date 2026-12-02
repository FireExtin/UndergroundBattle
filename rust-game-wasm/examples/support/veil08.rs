use super::{
    dreamwalker::{attach, command, pick, see},
    dreamwalker02::{deploy, priority},
    next20::{deck, field, fund, grave, held, initial, pass, reject, settle, until},
    veil07::finish,
    *,
};

type Tape = (RoomEnvelope, Vec<Value>);

const CASES: &[(&str, &[&str])] = &[
    (
        "XQ05",
        &["self", "mage", "otherSeat", "nonMage", "limit", "reenter"],
    ),
    ("XQ01", &["ready", "exhausted", "otherRegion", "otherActor"]),
    ("XG01", &["cast", "decline", "otherSeat", "free"]),
    (
        "XQ04",
        &[
            "character",
            "attachment",
            "spell",
            "reveal",
            "freeReveal",
            "handAbility",
            "gone",
        ],
    ),
    ("XG04", &["higher", "equalEnemy", "gone"]),
    ("XQ02", &["owners", "empty"]),
    (
        "XG05",
        &[
            "find", "miss", "pay", "decline", "broke", "skip", "ally", "effect", "response", "core",
        ],
    ),
    ("BQ106", &["entry", "hidden", "won"]),
    ("WM009", &["all", "shown", "decline", "noYellow"]),
    ("XG42", &["societies", "destroyedRegions"]),
    ("CQ37", &["moon", "plain"]),
    ("TK004", &["badge", "neutral", "leave", "attachments"]),
    (
        "WM077",
        &[
            "strategy",
            "plan",
            "conspiracy",
            "decline",
            "advance",
            "cross",
        ],
    ),
    (
        "XG03",
        &[
            "character",
            "attachment",
            "asset",
            "owner",
            "protected",
            "gone",
        ],
    ),
    (
        "WM092",
        &[
            "boost",
            "expiry",
            "inspect",
            "destroy",
            "ownInspect",
            "ownDestroy",
            "openDestroy",
        ],
    ),
    (
        "WM010",
        &["open", "secret", "noMoon", "grave", "decline", "loss"],
    ),
    (
        "XG02",
        &[
            "keep",
            "new",
            "gone",
            "counterCopy",
            "mode",
            "paid",
            "attachment",
            "pair",
            "districts",
            "computedX",
            "ward",
        ],
    ),
    (
        "XG06",
        &["match", "other", "exhausted", "otherSeat", "nonSpell"],
    ),
    ("XQ06", &["seal", "damage", "wound", "combat"]),
];

#[test]
fn actual_room_commands() {
    for &(id, branches) in CASES {
        for branch in branches {
            for mode in ["duel", "teams"] {
                eprintln!("{id} {branch} {mode}");
                case(id, branch, mode);
            }
        }
    }
}

pub(super) fn record(writer: &mut FixtureWriter) {
    for &(id, branches) in CASES {
        for branch in branches {
            for mode in ["duel", "teams"] {
                writer.push(case(id, branch, mode));
            }
        }
    }
}

fn case(id: &str, branch: &str, mode: &str) -> Value {
    let seed = if mode == "duel" {
        u64::MAX
    } else {
        9007199254740993
    };
    let mut g = prepared_game(mode, "102938475610293847561038", seed);
    for seat in 0..g.players.len() {
        deck(&mut g, seat, &["JC125"; 10]);
    }
    let (_, steps) = match id {
        "XQ05" => flame(g, branch),
        "XQ01" | "XG01" => spell_observers(g, id, branch),
        "XQ04" | "XG04" => counter(g, id, branch),
        "XQ02" => ritual(g, branch),
        "XG05" => cube(g, branch),
        "BQ106" => shield_master(g, branch),
        "WM009" | "XG42" => wave(g, id, branch),
        "CQ37" | "TK004" => alchemy(g, id, branch),
        "XG06" => relic(g, branch),
        "XQ06" => dreamer(g, branch),
        "WM077" => advisors(g, branch),
        "XG03" => curse(g, branch),
        "WM010" => flute(g, branch),
        "WM092" => occult(g, branch),
        "XG02" => sophia(g, branch),
        _ => panic!("unknown fixture {id}"),
    };
    json!({"name":format!("p3b08-{id}-{branch}-{mode}"),"seed":seed.to_string(),"steps":steps,
        "syntheticInitialLayout":true,"postInitialStateInjection":false,"effectCards":[id]})
}

fn act(id: &str, key: &str, target: Option<&str>) -> Action {
    Action {
        ability_id: Some(key.into()),
        ..command("activate", id, target)
    }
}

fn flame(mut g: Game, b: &str) -> Tape {
    let owner = usize::from(b == "otherSeat");
    if !matches!(b, "self" | "reenter") {
        field(&mut g, "XQ05", owner, 0);
    }
    let target = field(&mut g, "JC125", 0, 1);
    let play = held(
        &mut g,
        match b {
            "self" | "reenter" => "XQ05",
            "nonMage" => "JC125",
            _ => "XG01",
        },
        0,
    );
    let again = held(&mut g, "XG01", 0);
    let blink = (b == "reenter").then(|| held(&mut g, "JZ05", 0));
    let second = field(&mut g, "JC125", 0, 1);
    fund(&mut g, 0, "XQ05", 12);
    let (mut r, mut t) = initial(g);
    apply_game(&mut r, &mut t, 0, deploy(&play, Some(0)));
    finish(&mut r, &mut t, false, Some(&target));
    assert_eq!(
        see(&r, &target).unwrap().exhausted,
        !matches!(b, "otherSeat" | "nonMage")
    );
    if let Some(blink) = blink {
        let old = r.regions[0]
            .cards
            .iter()
            .find(|c| c.definition == "XQ05")
            .unwrap()
            .id
            .clone();
        priority(&mut r, &mut t, 0);
        apply_game(&mut r, &mut t, 0, command("play", &blink, Some(&old)));
        finish(&mut r, &mut t, false, Some(&second));
        assert!(see(&r, &old).is_none() && see(&r, &second).unwrap().exhausted);
    }
    if b == "limit" {
        priority(&mut r, &mut t, 0);
        apply_game(&mut r, &mut t, 0, deploy(&again, Some(0)));
        attachment_pass_top(&mut r, &mut t);
        assert!(r.pending.is_none() && r.stack.is_empty());
    }
    (r, t)
}

fn spell_observers(mut g: Game, id: &str, b: &str) -> Tape {
    let seat = usize::from(b == "otherSeat");
    field(&mut g, "XG01", seat, 0);
    if id == "XQ01" {
        let r = usize::from(b == "otherRegion");
        field(&mut g, "XQ01", 0, r);
        g.regions[r].cards.last_mut().unwrap().exhausted = b == "exhausted";
    }
    let subject = field(&mut g, "WM004", 0, 0);
    let spell = held(&mut g, "JZ05", 0);
    fund(&mut g, 0, "JZ05", 6);
    if b == "otherActor" {
        let ally = field(&mut g, "WM004", 1, 0);
        fund(&mut g, 1, "JZ05", 2);
        let (mut r, mut t) = initial(g);
        priority(&mut r, &mut t, 1);
        reject(&mut r, &mut t, 1, act(&ally, "blink", None));
        return (r, t);
    }
    if b == "free" {
        let society = g.make_card("MSWM04", 0);
        let id = society.id.clone();
        g.players[0].society_zone.card = Some(society);
        g.players[0].society_zone.revival = 2;
        let (mut r, mut t) = initial(g);
        apply_game(&mut r, &mut t, 0, act(&id, "summon", None));
        until(&mut r, &mut t, "freeRevivalPlay");
        let free = r
            .pending
            .as_ref()
            .unwrap()
            .choice
            .options
            .iter()
            .find(|o| {
                let action: Action = serde_json::from_str(&o.id).unwrap();
                action.card_id.as_ref() == Some(&spell)
                    && action.target_id.as_ref() == Some(&subject)
            })
            .unwrap()
            .id
            .clone();
        pick(&mut r, &mut t, "freeRevivalPlay", &free);
        finish(&mut r, &mut t, false, None);
        assert_eq!(r.players[0].hand.len(), 1);
        assert!(r.players[0].assets.iter().all(|a| !a.exhausted));
        return (r, t);
    }
    let (mut r, mut t) = initial(g);
    if b == "ready" {
        reject(&mut r, &mut t, 0, act(&subject, "blink", None));
    }
    apply_game(&mut r, &mut t, 0, command("play", &spell, Some(&subject)));
    finish(&mut r, &mut t, b == "decline", None);
    assert_eq!(
        r.players[seat].hand.len(),
        usize::from(!matches!(b, "decline" | "otherSeat" | "ready"))
    );
    (r, t)
}

fn counter(mut g: Game, id: &str, b: &str) -> Tape {
    let enemy = g.players.len() - 1;
    let target = field(&mut g, "JC086", 0, 0);
    let (orig, action) = match b {
        "spell" => (
            "WM062",
            command("play", &held(&mut g, "WM062", 0), Some(&target)),
        ),
        "attachment" => (
            "WM094",
            command("play", &held(&mut g, "WM094", 0), Some("society:p0")),
        ),
        "handAbility" => ("BQ011", act(&held(&mut g, "BQ011", 0), "gamble", None)),
        "freeReveal" => {
            let society = g.make_card("MSWM04", 0);
            let src = society.id.clone();
            g.players[0].society_zone.card = Some(society);
            g.players[0].society_zone.revival = 2;
            field(&mut g, "JZ65", 0, 0);
            g.regions[0].cards.last_mut().unwrap().face_down = true;
            ("JZ65", act(&src, "summon", None))
        }
        "reveal" => {
            let src = field(&mut g, "JC125", 0, 0);
            g.regions[0].cards.last_mut().unwrap().face_down = true;
            ("JC125", command("reveal", &src, None))
        }
        _ => ("JC125", deploy(&held(&mut g, "JC125", 0), Some(0))),
    };
    fund(&mut g, 0, "WM004", 8);
    fund(&mut g, 0, "WM062", 1);
    fund(&mut g, enemy, id, 4);
    let spell = held(&mut g, id, enemy);
    let other = held(&mut g, "XQ04", 0);
    g.players[enemy].society_zone.secrecy = 3;
    if b == "equalEnemy" {
        g.players[0].society_zone.secrecy = 3;
    }
    for s in 0..g.players.len() {
        held(&mut g, "JC125", s);
    }
    let (mut r, mut t) = initial(g);
    apply_game(&mut r, &mut t, 0, action);
    if b == "freeReveal" {
        until(&mut r, &mut t, "freeRevivalPlay");
        let id = r
            .pending
            .as_ref()
            .unwrap()
            .choice
            .options
            .iter()
            .find(|o| serde_json::from_str::<Action>(&o.id).unwrap().kind == "reveal")
            .unwrap()
            .id
            .clone();
        pick(&mut r, &mut t, "freeRevivalPlay", &id);
    }
    let stack = r.stack[0].id.clone();
    priority(&mut r, &mut t, enemy);
    let a = command("play", &spell, Some(&stack));
    if b == "handAbility" {
        reject(&mut r, &mut t, enemy, a);
        return (r, t);
    }
    apply_game(&mut r, &mut t, enemy, a);
    if b == "gone" {
        priority(&mut r, &mut t, 0);
        apply_game(&mut r, &mut t, 0, command("play", &other, Some(&stack)));
    }
    finish(&mut r, &mut t, false, None);
    assert_eq!(
        r.players[0].graveyard.iter().any(|c| c.definition == orig),
        b != "equalEnemy"
    );
    (r, t)
}

fn ritual(mut g: Game, b: &str) -> Tape {
    let enemy = g.players.len() - 1;
    if b == "owners" {
        grave(&mut g, "WM004", enemy);
        let foreign = g.make_card("WM001", 0);
        g.players[enemy].graveyard.push(foreign);
    }
    g.regions[0].influence[0] = 1;
    let spell = held(&mut g, "XQ02", 0);
    fund(&mut g, 0, "XQ02", 3);
    let (mut r, mut t) = initial(g);
    apply_game(
        &mut r,
        &mut t,
        0,
        command("play", &spell, Some(&format!("p{enemy}"))),
    );
    pick(&mut r, &mut t, "repressPlayer", "p0");
    settle(&mut r, &mut t);
    assert!(r.players[0].deck.iter().any(|c| c.definition == "XQ02"));
    assert!(r.players[enemy].graveyard.is_empty());
    assert_eq!(
        r.players[0].deck.iter().any(|c| c.definition == "WM001"),
        b == "owners"
    );
    assert_eq!(
        r.players[enemy]
            .deck
            .iter()
            .any(|c| c.definition == "WM004"),
        b == "owners"
    );
    (r, t)
}

fn cube(mut g: Game, b: &str) -> Tape {
    let enemy = g.players.len() - 1;
    if matches!(b, "find" | "miss") {
        let hits = deck(
            &mut g,
            0,
            &[
                "JC125",
                if b == "find" { "JC011" } else { "JC125" },
                "WM004",
            ],
        );
        let c = held(&mut g, "XG05", 0);
        fund(&mut g, 0, "XG05", 2);
        let (mut r, mut t) = initial(g);
        apply_game(&mut r, &mut t, 0, command("play", &c, Some("society:p0")));
        pick(&mut r, &mut t, "trigger", "accept");
        pick(
            &mut r,
            &mut t,
            "search",
            if b == "miss" { "" } else { &hits[1] },
        );
        assert_eq!(
            r.players[0].hand.iter().any(|c| c.definition == "JC011"),
            b == "find"
        );
        assert!(!r
            .log
            .iter()
            .any(|e| e.text.contains("展示") && e.text.contains("德莫斯提尼")));
        return (r, t);
    }
    attach(&mut g, "XG05", "society:p0", 0);
    if b == "core" {
        let core = field(&mut g, "BQ046", enemy, 0);
        g.regions[0].cards.last_mut().unwrap().exhausted = true;
        g.core_zones.push(
            serde_json::from_value(
                json!({"owner":enemy,"definition":"BQ046","rest":0,"card":null}),
            )
            .unwrap(),
        );
        let spell = held(&mut g, "BQ048", enemy);
        fund(&mut g, enemy, "JC042", 3);
        let (mut r, mut t) = initial(g);
        priority(&mut r, &mut t, enemy);
        apply_game(
            &mut r,
            &mut t,
            enemy,
            Action {
                option: Some("ready".into()),
                ..command("play", &spell, None)
            },
        );
        pick(&mut r, &mut t, "trigger", "accept");
        until(&mut r, &mut t, "readyPayment");
        assert_eq!(see(&r, &core).unwrap().permanent_combat_markers, 0);
        pick(&mut r, &mut t, "readyPayment", "");
        settle(&mut r, &mut t);
        let c = see(&r, &core).unwrap();
        assert!(c.exhausted);
        assert_eq!(c.permanent_combat_markers, 1);
        return (r, t);
    }
    let seat = if b == "ally" {
        if g.players.len() == 4 {
            1
        } else {
            0
        }
    } else {
        enemy
    };
    let effect = b == "effect";
    let bounce = (b == "response").then(|| {
        fund(&mut g, 0, "JC006", 4);
        held(&mut g, "JC006", 0)
    });
    let c = field(
        &mut g,
        if effect {
            "XQ22"
        } else if b == "response" {
            "WM004"
        } else {
            "JC125"
        },
        seat,
        0,
    );
    g.regions[0].cards.last_mut().unwrap().exhausted = true;
    if b != "broke" {
        fund(&mut g, seat, "JC125", 3);
    }
    if !effect {
        g.window = Some(Window::End);
    }
    let (mut r, mut t) = initial(g);
    if effect {
        priority(&mut r, &mut t, seat);
        apply_game(&mut r, &mut t, seat, act(&c, "batch3-xq22-orient", None));
        pick(&mut r, &mut t, "xq22-orientation", "ready");
    } else {
        let turn = r.turn;
        while r.turn == turn {
            pass(&mut r, &mut t);
        }
    }
    if b != "ally" {
        pick(
            &mut r,
            &mut t,
            "trigger",
            if b == "skip" { "" } else { "accept" },
        );
        if let Some(bounce) = bounce {
            priority(&mut r, &mut t, 0);
            apply_game(&mut r, &mut t, 0, command("play", &bounce, Some(&c)));
            settle(&mut r, &mut t);
            assert!(r.players[seat].hand.iter().any(|c| c.definition == "WM004"));
            assert!(r.players[seat].assets.iter().all(|c| !c.exhausted));
            return (r, t);
        }
        if !matches!(b, "skip" | "broke") {
            assert!(r.stack.last().is_some());
            pick(
                &mut r,
                &mut t,
                "readyPayment",
                if b == "pay" { "pay" } else { "" },
            );
        } else {
            settle(&mut r, &mut t);
        }
    }
    assert_eq!(
        see(&r, &c).unwrap().exhausted,
        matches!(b, "effect" | "decline" | "broke")
    );
    (r, t)
}

fn wave(mut g: Game, id: &str, b: &str) -> Tape {
    let enemy = g.players.len() - 1;
    let host = field(&mut g, "JC125", enemy, 0);
    let equipment = attach(&mut g, "JZ07", &host, enemy);
    let society = attach(&mut g, "WM094", "society:p0", 0);
    let secret = attach(&mut g, "WM045", &format!("society:p{enemy}"), enemy);
    g.attachments.last_mut().unwrap().card.face_down = true;
    let region = g.regions[0].card.id.clone();
    g.regions[0].destroyed = true;
    let local = attach(&mut g, "JZ04", &region, 0);
    let live_region = g.regions[1].card.id.clone();
    let live = attach(&mut g, "JZ04", &live_region, enemy);
    let spell = held(&mut g, id, 0);
    if b == "shown" || b == "decline" || b == "noYellow" {
        let gamble = held(&mut g, "BQ002", 0);
        fund(
            &mut g,
            0,
            if b == "noYellow" { "JC125" } else { "WM004" },
            5,
        );
        for s in 1..g.players.len() {
            held(&mut g, "JC125", s);
        }
        let (mut r, mut t) = initial(g);
        apply_game(&mut r, &mut t, 0, act(&gamble, "gamble", None));
        finish(&mut r, &mut t, b == "decline", Some(&secret));
        assert_eq!(
            r.attachments.iter().any(|a| a.card.id == secret),
            b != "shown"
        );
        return (r, t);
    }
    fund(&mut g, 0, if id == "XG42" { "JC042" } else { "WM004" }, 4);
    let (mut r, mut t) = initial(g);
    apply_game(
        &mut r,
        &mut t,
        0,
        Action {
            option: (id == "XG42").then(|| b.into()),
            ..command("play", &spell, None)
        },
    );
    settle(&mut r, &mut t);
    let alive = |id: &str| r.attachments.iter().any(|a| a.card.id == id);
    assert_eq!(alive(&equipment), id == "XG42");
    assert_eq!(alive(&live), id == "XG42");
    assert_eq!(alive(&society), b == "destroyedRegions");
    assert_eq!(alive(&secret), b == "destroyedRegions");
    assert_eq!(alive(&local), b == "societies");
    (r, t)
}

fn shield_master(mut g: Game, b: &str) -> Tape {
    let other = g.players.len() - 1;
    let friendly = field(&mut g, "JC125", 0, 1);
    let wrong = field(&mut g, "JC125", 1, 0);
    if b == "hidden" {
        g.regions[1].cards.last_mut().unwrap().face_down = true;
    }
    let mestre = held(&mut g, "BQ106", 0);
    fund(&mut g, 0, "WM004", 8);
    let cast = held(&mut g, "JZ05", 0);
    let gamble = held(&mut g, "BQ002", 0);
    let bounce = if b == "entry" {
        held(&mut g, "JC006", other)
    } else {
        String::new()
    };
    fund(&mut g, other, "JC006", 4);
    for s in 1..g.players.len() {
        held(&mut g, "JC125", s);
    }
    let (mut r, mut t) = initial(g);
    apply_game(&mut r, &mut t, 0, deploy(&mestre, Some(0)));
    settle(&mut r, &mut t);
    let master = r.regions[0]
        .cards
        .iter()
        .find(|c| c.definition == "BQ106")
        .unwrap()
        .id
        .clone();
    assert_eq!(see(&r, &master).unwrap().shield, 1);
    if b == "entry" {
        priority(&mut r, &mut t, other);
        apply_game(
            &mut r,
            &mut t,
            other,
            command("play", &bounce, Some(&master)),
        );
        settle(&mut r, &mut t);
        assert_eq!(see(&r, &master).unwrap().shield, 0);
    } else {
        priority(&mut r, &mut t, 0);
        if b == "won" {
            apply_game(&mut r, &mut t, 0, act(&gamble, "gamble", None));
            finish(&mut r, &mut t, false, Some(&friendly));
        } else {
            apply_game(&mut r, &mut t, 0, command("play", &cast, Some(&master)));
            until(&mut r, &mut t, "trigger");
            assert!(!r
                .pending
                .as_ref()
                .unwrap()
                .choice
                .options
                .iter()
                .any(|o| o.id == wrong));
            pick(&mut r, &mut t, "trigger", &friendly);
            settle(&mut r, &mut t);
        }
        assert_eq!(see(&r, &friendly).unwrap().shield, 1);
    }
    (r, t)
}

fn alchemy(mut g: Game, id: &str, b: &str) -> Tape {
    let mage = held(&mut g, "CQ37", 0);
    fund(&mut g, 0, "JC029", 3);
    fund(&mut g, 0, "WM009", 3);
    let shown = held(&mut g, "JC125", 0);
    g.players[0].society_zone.secrecy = u32::from(b == "moon");
    for s in 1..g.players.len() {
        held(&mut g, "JC125", s);
    }
    let second = held(&mut g, "BQ002", 0);
    held(&mut g, if b == "badge" { "CQ37" } else { "BQ106" }, 0);
    let a = held(&mut g, "JZ07", 0);
    let remove = held(&mut g, "JZ06", 0);
    let blessing = (b == "attachments").then(|| {
        field(&mut g, "XG02", 0, 1);
        held(&mut g, "BQ039", 0)
    });
    fund(&mut g, 0, "JC006", 5);
    for s in 1..g.players.len() {
        held(&mut g, "JC125", s);
    }
    let (mut r, mut t) = initial(g);
    apply_game(&mut r, &mut t, 0, deploy(&mage, Some(0)));
    pick(&mut r, &mut t, "trigger", "accept");
    pick(&mut r, &mut t, "mystic-commit", &shown);
    finish(&mut r, &mut t, false, Some("region:1"));
    assert_eq!(
        r.mystic_history[0]
            .shown
            .iter()
            .find(|s| s.seat == 0)
            .unwrap()
            .value,
        4
    );
    let token = r.regions[1]
        .cards
        .iter()
        .find(|c| c.definition == "TK004")
        .unwrap()
        .clone();
    assert_eq!((token.owner, token.controller), (0, 0));
    assert!(token.generated.is_some());
    let lemes = r.game.view(0).regions[0]
        .characters
        .iter()
        .find(|c| c.card_id.as_deref() == Some("CQ37"))
        .unwrap()
        .current_leader;
    assert_eq!(lemes, (b == "moon").then_some(true));
    if id == "TK004" {
        priority(&mut r, &mut t, 0);
        reject(
            &mut r,
            &mut t,
            0,
            Action {
                option: Some("borrow".into()),
                ..command("play", &a, Some(&token.id))
            },
        );
        if let Some(blessing) = blessing {
            reject(
                &mut r,
                &mut t,
                0,
                command("play", &blessing, Some(&token.id)),
            );
            let legal = r.regions[0]
                .cards
                .iter()
                .find(|c| c.definition == "CQ37")
                .unwrap()
                .id
                .clone();
            apply_game(&mut r, &mut t, 0, command("play", &blessing, Some(&legal)));
            pick(&mut r, &mut t, "trigger", "accept");
            until(&mut r, &mut t, "copyTarget");
            assert!(r
                .pending
                .as_ref()
                .unwrap()
                .choice
                .options
                .iter()
                .all(|o| o.id != token.id));
            pick(&mut r, &mut t, "copyTarget", "");
            settle(&mut r, &mut t);
            assert!(r.attachments.iter().any(|a| a.host_id == legal));
        } else if b == "leave" {
            apply_game(&mut r, &mut t, 0, command("play", &remove, None));
            pick(&mut r, &mut t, "waveRegion", "region:1");
            settle(&mut r, &mut t);
            assert!(!r.players[0].hand.iter().any(|c| c.definition == "TK004"));
            assert!(see(&r, &token.id).is_none());
        } else {
            apply_game(&mut r, &mut t, 0, act(&second, "gamble", None));
            finish(&mut r, &mut t, false, None);
            let x = r
                .mystic_history
                .last()
                .unwrap()
                .shown
                .iter()
                .find(|s| s.seat == 0)
                .unwrap();
            assert_eq!(
                x.value,
                i64::from(catalog::card(&x.card.definition).cost) + i64::from(b == "badge")
            );
        }
    }
    (r, t)
}

fn relic(mut g: Game, b: &str) -> Tape {
    if matches!(b, "exhausted" | "otherSeat" | "nonSpell") {
        let seat = usize::from(b == "otherSeat");
        attach(&mut g, "XG06", "society:p0", 0);
        let source = &mut g.attachments.last_mut().unwrap().card;
        source.chosen_domain = Some("心灵".into());
        source.exhausted = b == "exhausted";
        let id = if b == "nonSpell" { "WM004" } else { "JZ05" };
        let printed = catalog::card(id).cost as usize;
        let c = held(&mut g, id, seat);
        let target = field(&mut g, "JC125", seat, 1);
        fund(&mut g, seat, "WM004", printed);
        let (mut r, mut t) = initial(g);
        priority(&mut r, &mut t, seat);
        let a = if b == "nonSpell" {
            deploy(&c, Some(0))
        } else {
            command("play", &c, Some(&target))
        };
        apply_game(&mut r, &mut t, seat, a);
        assert_eq!(
            r.players[seat]
                .assets
                .iter()
                .filter(|c| c.exhausted)
                .count(),
            printed
        );
        settle(&mut r, &mut t);
        return (r, t);
    }
    let c = held(&mut g, "XG06", 0);
    fund(&mut g, 0, "WM004", 3);
    let spell = held(&mut g, "JZ05", 0);
    let target = field(&mut g, "JC125", 0, 1);
    let (mut r, mut t) = initial(g);
    apply_game(&mut r, &mut t, 0, command("play", &c, Some("society:p0")));
    pick(&mut r, &mut t, "trigger", "accept");
    until(&mut r, &mut t, "domain");
    assert_eq!(r.pending.as_ref().unwrap().choice.options.len(), 5);
    pick(
        &mut r,
        &mut t,
        "domain",
        if b == "match" {
            &catalog::card("JZ05").magic
        } else {
            "死亡"
        },
    );
    priority(&mut r, &mut t, 0);
    apply_game(&mut r, &mut t, 0, command("play", &spell, Some(&target)));
    assert_eq!(
        r.players[0].assets.iter().filter(|c| c.exhausted).count(),
        if b == "match" { 2 } else { 3 }
    );
    settle(&mut r, &mut t);
    (r, t)
}

fn dreamer(mut g: Game, b: &str) -> Tape {
    let enemy = g.players.len() - 1;
    if b == "combat" {
        let mage = field(&mut g, "XQ06", 0, 0);
        field(&mut g, "WM004", enemy, 0);
        for _ in 0..2 {
            field(&mut g, "JC086", enemy, 0);
        }
        g.window = Some(Window::Before(0, 1));
        let (mut r, mut t) = initial(g);
        until(&mut r, &mut t, "damage");
        let p = r.pending.as_ref().unwrap();
        let seat = p.seat;
        let a = Action {
            choice_id: Some(p.choice.id.clone()),
            allocations: Some([(mage, p.choice.amount.unwrap())].into()),
            ..Action::new("choose")
        };
        apply_game(&mut r, &mut t, seat, a);
        assert!(r.players[0]
            .graveyard
            .iter()
            .any(|c| c.definition == "XQ06"));
        return (r, t);
    }
    let target = field(&mut g, "JC125", enemy, 0);
    g.regions[0].cards.last_mut().unwrap().exhausted = true;
    let ready = field(&mut g, "JC125", enemy, 0);
    let remote = field(&mut g, "JC125", enemy, 1);
    g.regions[1].cards.last_mut().unwrap().exhausted = true;
    let mage = held(&mut g, "XQ06", 0);
    fund(&mut g, 0, "WM004", 6);
    let caster = if b == "wound" { 0 } else { enemy };
    let hit = held(&mut g, if b == "wound" { "WM073" } else { "JC102" }, caster);
    fund(&mut g, caster, "JC102", 5);
    field(&mut g, "WM004", enemy, 0);
    let (mut r, mut t) = initial(g);
    apply_game(&mut r, &mut t, 0, deploy(&mage, Some(0)));
    until(&mut r, &mut t, "trigger");
    let options = &r.pending.as_ref().unwrap().choice.options;
    assert!(options.iter().any(|o| o.id == target));
    assert!(options.iter().all(|o| o.id != ready && o.id != remote));
    pick(&mut r, &mut t, "trigger", &target);
    settle(&mut r, &mut t);
    assert!(r
        .sealed_cards
        .iter()
        .any(|s| s.host_id == "society:p0" && s.card.definition == "JC125"));
    if b != "seal" {
        let src = r.regions[0]
            .cards
            .iter()
            .find(|c| c.definition == "XQ06")
            .unwrap()
            .id
            .clone();
        assert!(!r.spirit_protected(see(&r, &src).unwrap()));
        priority(&mut r, &mut t, caster);
        apply_game(
            &mut r,
            &mut t,
            caster,
            command("play", &hit, (b == "damage").then_some(&src)),
        );
        finish(&mut r, &mut t, false, None);
        if b == "damage" {
            assert_eq!(see(&r, &src).unwrap().damage, 0);
        } else {
            assert!(r.players[0]
                .graveyard
                .iter()
                .any(|c| c.definition == "XQ06"));
        }
    }
    (r, t)
}

fn advisors(mut g: Game, b: &str) -> Tape {
    let enemy = g.players.len() - 1;
    let study = if b == "cross" { "WM010" } else { "WM092" };
    let plan = attach(&mut g, study, &format!("society:p{enemy}"), enemy);
    g.attachments.last_mut().unwrap().card.face_down = true;
    let mage = held(&mut g, "WM077", 0);
    let victim = field(&mut g, "BQ106", enemy, 1);
    let hits = deck(&mut g, 0, &["JC125", "JC063", "WM010", "XG41"]);
    fund(&mut g, 0, "WM004", 3);
    let (mut r, mut t) = initial(g);
    apply_game(&mut r, &mut t, 0, deploy(&mage, Some(0)));
    settle(&mut r, &mut t);
    let source = r.regions[0]
        .cards
        .iter()
        .find(|c| c.definition == "WM077")
        .unwrap()
        .clone();
    assert_eq!(source.time_markers, 1);
    priority(&mut r, &mut t, 0);
    if b == "advance" || b == "cross" {
        apply_game(&mut r, &mut t, 0, act(&source.id, "advance", Some(&plan)));
        if b == "cross" {
            pick(&mut r, &mut t, "trigger", &victim);
            settle(&mut r, &mut t);
            assert_eq!(r.players[enemy].deck[0].definition, "BQ106");
        } else {
            settle(&mut r, &mut t);
            assert_eq!(
                r.attachments
                    .iter()
                    .find(|a| a.card.id == plan)
                    .unwrap()
                    .card
                    .advancement_markers,
                2
            );
        }
    } else {
        let research = Action {
            cost_selected: Some(vec![source.id.clone()]),
            ..act(&source.id, "research", None)
        };
        apply_game(&mut r, &mut t, 0, research.clone());
        until(&mut r, &mut t, "search");
        let options = &r.pending.as_ref().unwrap().choice.options;
        assert_eq!(options.len(), 3);
        let i = match b {
            "strategy" => 1,
            "plan" => 2,
            _ => 3,
        };
        pick(
            &mut r,
            &mut t,
            "search",
            if b == "decline" { "" } else { &hits[i] },
        );
        assert_eq!(see(&r, &source.id).unwrap().time_markers, 0);
        if b != "decline" {
            assert_eq!(r.players[0].deck[0].id, hits[i]);
        }
        priority(&mut r, &mut t, 0);
        reject(&mut r, &mut t, 0, research);
    }
    (r, t)
}

fn curse(mut g: Game, b: &str) -> Tape {
    let enemy = g.players.len() - 1;
    let plain = field(&mut g, "JC125", enemy, 0);
    let target = match b {
        "asset" => {
            fund(&mut g, enemy, "JC006", 1);
            g.players[enemy].assets[0].id.clone()
        }
        "attachment" => attach(&mut g, "XG05", &format!("society:p{enemy}"), enemy),
        _ => field(&mut g, "WM004", enemy, 1),
    };
    if b == "owner" {
        g.regions[1].cards.last_mut().unwrap().controller = 0;
    }
    let hidden = attach(&mut g, "WM010", "society:p0", 0);
    g.attachments.last_mut().unwrap().card.face_down = true;
    let spell = held(&mut g, "XG03", 0);
    fund(&mut g, 0, "WM004", 3);
    let response = held(&mut g, if b == "gone" { "JC006" } else { "WM008" }, enemy);
    fund(&mut g, enemy, "WM004", 2);
    let (mut r, mut t) = initial(g);
    for bad in [&plain, &hidden] {
        reject(&mut r, &mut t, 0, command("play", &spell, Some(bad)));
    }
    apply_game(&mut r, &mut t, 0, command("play", &spell, Some(&target)));
    if b == "protected" || b == "gone" {
        let stack = r.stack[0].id.clone();
        priority(&mut r, &mut t, enemy);
        apply_game(
            &mut r,
            &mut t,
            enemy,
            command(
                "play",
                &response,
                Some(if b == "gone" { &target } else { &stack }),
            ),
        );
    }
    settle(&mut r, &mut t);
    if b == "gone" {
        assert!(r.players[enemy]
            .hand
            .iter()
            .any(|c| c.definition == "WM004"));
    } else {
        assert_eq!(
            r.players[enemy].deck.last().unwrap().definition,
            match b {
                "asset" => "JC006",
                "attachment" => "XG05",
                _ => "WM004",
            }
        );
    }
    (r, t)
}

fn flute(mut g: Game, b: &str) -> Tape {
    let enemy = g.players.len() - 1;
    if matches!(b, "grave" | "decline" | "loss") {
        grave(&mut g, "WM010", 0);
        let gamble = held(&mut g, "BQ002", 0);
        held(&mut g, if b == "loss" { "JC125" } else { "WM004" }, 0);
        for s in 1..g.players.len() {
            held(
                &mut g,
                if s == enemy && b == "loss" {
                    "WM004"
                } else {
                    "JC125"
                },
                s,
            );
        }
        fund(&mut g, 0, "WM004", 2);
        let (mut r, mut t) = initial(g);
        apply_game(&mut r, &mut t, 0, act(&gamble, "gamble", None));
        finish(&mut r, &mut t, b == "decline", None);
        assert_eq!(
            r.players[0].hand.iter().any(|c| c.definition == "WM010"),
            b == "grave"
        );
        return (r, t);
    }
    g.players[0].society_zone.secrecy = u32::from(b != "noMoon");
    let weak = field(&mut g, "JC029", 0, 0);
    let target = field(&mut g, "BQ106", enemy, 1);
    g.regions[1].cards.last_mut().unwrap().controller = 0;
    let plan = held(&mut g, "WM010", 0);
    fund(&mut g, 0, "WM004", 3);
    let (mut r, mut t) = initial(g);
    let play = Action {
        option: (b != "open").then(|| "secret-plan".into()),
        ..command("play", &plan, Some("society:p0"))
    };
    if b == "noMoon" {
        reject(&mut r, &mut t, 0, play);
        return (r, t);
    }
    apply_game(&mut r, &mut t, 0, play);
    settle(&mut r, &mut t);
    let id = r.attachments.last().unwrap().card.id.clone();
    assert_eq!(r.attachments.last().unwrap().card.face_down, b == "secret");
    for n in 1..=2 {
        priority(&mut r, &mut t, 0);
        apply_game(&mut r, &mut t, 0, act(&id, "batch4-plan-advance", None));
        if n == 1 {
            assert!(r.stack.is_empty());
            assert_eq!(r.attachments.last().unwrap().card.advancement_markers, 1);
        }
    }
    until(&mut r, &mut t, "trigger");
    let pending = &r.pending.as_ref().unwrap().choice;
    assert_eq!(pending.min, Some(1));
    assert!(pending.options.iter().all(|o| o.id != weak));
    pick(&mut r, &mut t, "trigger", &target);
    assert_eq!(
        r.stack.last().unwrap().frame.as_ref().unwrap().ability_key,
        "batch4-plan-complete"
    );
    settle(&mut r, &mut t);
    assert_eq!(r.players[enemy].deck[0].definition, "BQ106");
    assert!(r.players[0]
        .graveyard
        .iter()
        .any(|c| c.definition == "WM010"));
    (r, t)
}

fn occult(mut g: Game, b: &str) -> Tape {
    let enemy = g.players.len() - 1;
    let positive = matches!(b, "inspect" | "destroy");
    if matches!(b, "boost" | "expiry") {
        let plan = attach(&mut g, "WM092", "society:p0", 0);
        let c = &mut g.attachments.last_mut().unwrap().card;
        c.face_down = true;
        c.advancement_markers = 3;
        if b == "expiry" {
            g.window = Some(Window::End);
        }
        let first = held(&mut g, "BQ002", 0);
        let second = held(&mut g, "BQ002", 0);
        for s in 0..g.players.len() {
            held(&mut g, "JC125", s);
            held(&mut g, "JC125", s);
        }
        fund(&mut g, 0, "JC125", 4);
        let (mut r, mut t) = initial(g);
        apply_game(&mut r, &mut t, 0, act(&plan, "study", None));
        settle(&mut r, &mut t);
        assert_eq!(r.players[0].next_shown_bonus, 3);
        if b == "expiry" {
            let turn = r.turn;
            while r.turn == turn {
                pass(&mut r, &mut t);
            }
            assert_eq!(r.players[0].next_shown_bonus, 0);
        } else {
            for (i, gamble) in [first, second].iter().enumerate() {
                priority(&mut r, &mut t, 0);
                apply_game(&mut r, &mut t, 0, act(gamble, "gamble", None));
                until(&mut r, &mut t, "mystic-commit");
                let shown = r.players[0]
                    .hand
                    .iter()
                    .find(|c| c.definition == "JC125")
                    .unwrap()
                    .id
                    .clone();
                pick(&mut r, &mut t, "mystic-commit", &shown);
                finish(&mut r, &mut t, false, None);
                let outcome = r.mystic_history.last().unwrap();
                assert!(outcome
                    .shown
                    .iter()
                    .all(|s| s.value == if i == 0 && s.seat == 0 { 3 } else { 0 }));
            }
        }
        return (r, t);
    }
    let seat = if matches!(b, "ownInspect" | "ownDestroy") {
        0
    } else {
        enemy
    };
    let plan = attach(&mut g, "WM092", "society:p0", 0);
    g.attachments.last_mut().unwrap().card.face_down = b != "openDestroy";
    g.window = Some(Window::Action(g.team(seat)));
    g.priority_team = g.team(seat);
    g.active_team = g.team(seat);
    let inspect = matches!(b, "inspect" | "ownInspect");
    let id = if inspect { "WM090" } else { "WM009" };
    let spell = held(&mut g, id, seat);
    fund(&mut g, seat, "WM004", 5);
    let (mut r, mut t) = initial(g);
    if inspect {
        apply_game(
            &mut r,
            &mut t,
            seat,
            Action {
                option: Some("plan".into()),
                ..command("play", &spell, Some(&plan))
            },
        );
        pick(&mut r, &mut t, "inspect", "");
    } else {
        apply_game(&mut r, &mut t, seat, command("play", &spell, None));
    }
    finish(&mut r, &mut t, false, None);
    assert_eq!(r.players[0].hand.len(), if positive { 2 } else { 0 });
    (r, t)
}

fn sophia(mut g: Game, b: &str) -> Tape {
    let enemy = g.players.len() - 1;
    let source = field(&mut g, "XG02", 0, 1);
    let a = field(&mut g, "WM004", 0, 0);
    let other = field(&mut g, "WM004", 0, 0);
    let counter = held(&mut g, "WM008", enemy);
    fund(&mut g, enemy, "WM004", 4);
    if b == "ward" {
        g.players[0].society_zone.exposure = 1;
        let effect = held(&mut g, "JC102", 0);
        let wrong = held(&mut g, "JC125", 0);
        let bounce = held(&mut g, "JC006", enemy);
        let (mut r, mut t) = initial(g);
        assert_eq!(
            r.game.view(0).regions[1]
                .characters
                .iter()
                .find(|c| c.instance_id == source)
                .unwrap()
                .current_leader,
            Some(true)
        );
        let ward = |c: &str| Action {
            cost_selected: Some(vec![c.into()]),
            ..act(&source, "ward", None)
        };
        reject(&mut r, &mut t, 0, ward(&wrong));
        apply_game(&mut r, &mut t, 0, ward(&effect));
        settle(&mut r, &mut t);
        assert!(see(&r, &source).unwrap().exhausted);
        priority(&mut r, &mut t, enemy);
        reject(
            &mut r,
            &mut t,
            enemy,
            command("play", &bounce, Some(&source)),
        );
        super::dreamwalker::next_window(&mut r, &mut t, |w| *w == Window::Prepare);
        priority(&mut r, &mut t, enemy);
        apply_game(
            &mut r,
            &mut t,
            enemy,
            command("play", &bounce, Some(&source)),
        );
        settle(&mut r, &mut t);
        return (r, t);
    }
    if b == "mode" {
        let spell = held(&mut g, "CQ28", 0);
        fund(&mut g, 0, "CQ28", 4);
        let (mut r, mut t) = initial(g);
        apply_game(&mut r, &mut t, 0, command("play", &spell, None));
        pick(&mut r, &mut t, "cq28-before-payment", "item-3");
        pick(&mut r, &mut t, "cq28-before-payment", "item-3");
        pick(&mut r, &mut t, "trigger", "accept");
        settle(&mut r, &mut t);
        assert_eq!(r.players[0].hand.len(), 4);
        assert_eq!(
            r.players[0]
                .graveyard
                .iter()
                .filter(|c| c.definition == "CQ28")
                .count(),
            1
        );
        return (r, t);
    }
    if b == "districts" {
        let spell = held(&mut g, "CQ14", 0);
        fund(&mut g, 0, "JC042", 5);
        let (mut r, mut t) = initial(g);
        apply_game(&mut r, &mut t, 0, command("play", &spell, None));
        until(&mut r, &mut t, "cq14-regions");
        super::next20::choose(
            &mut r,
            &mut t,
            vec!["0:0".into(), "0:1".into(), "1:0".into()],
        );
        pick(&mut r, &mut t, "trigger", "accept");
        pick(&mut r, &mut t, "copyTarget", "region:1");
        let q = &r.pending.as_ref().unwrap().choice;
        assert_eq!(q.min, Some(1));
        assert!(q.options.iter().all(|o| o.id != "region:1"));
        pick(&mut r, &mut t, "copyTarget", "region:0");
        settle(&mut r, &mut t);
        for region in &r.regions[..2] {
            assert_eq!(
                region
                    .cards
                    .iter()
                    .filter(|c| c.definition == "TK008")
                    .count(),
                3
            );
        }
        return (r, t);
    }
    if b == "pair" {
        let first = field(&mut g, "WM004", enemy, 1);
        g.regions[1].cards.last_mut().unwrap().time_markers = 1;
        let second = field(&mut g, "WM004", enemy, 1);
        let spell = held(&mut g, "XQ20", 0);
        fund(&mut g, 0, "JC042", 2);
        let (mut r, mut t) = initial(g);
        apply_game(
            &mut r,
            &mut t,
            0,
            Action {
                selected: Some(vec![a.clone(), other]),
                ..command("play", &spell, None)
            },
        );
        pick(&mut r, &mut t, "trigger", "accept");
        pick(&mut r, &mut t, "copyTarget", &first);
        let q = &r.pending.as_ref().unwrap().choice;
        assert_eq!(q.min, Some(1));
        assert!(q.options.iter().all(|o| o.id != a && o.id != first));
        pick(&mut r, &mut t, "copyTarget", &second);
        settle(&mut r, &mut t);
        assert_eq!(see(&r, &second).unwrap().time_markers, 1);
        return (r, t);
    }
    if b == "computedX" {
        let spell = held(&mut g, "BQ012", 0);
        fund(&mut g, 0, "WM004", 3);
        let (mut r, mut t) = initial(g);
        apply_game(&mut r, &mut t, 0, command("play", &spell, None));
        pick(&mut r, &mut t, "trigger", "accept");
        finish(&mut r, &mut t, false, None);
        assert_eq!(r.players[0].hand.len(), 3);
        return (r, t);
    }
    let cleanup = (b == "attachment").then(|| {
        fund(&mut g, 0, "WM004", 4);
        held(&mut g, "WM009", 0)
    });
    let id = match b {
        "paid" => "BQ013",
        "attachment" => "BQ039",
        _ => "JC102",
    };
    let spell = held(&mut g, id, 0);
    fund(
        &mut g,
        0,
        match b {
            "paid" => "WM004",
            "attachment" => "JC029",
            _ => "JC102",
        },
        6,
    );
    let a0 = if b == "paid" {
        Action {
            cost_selected: Some(vec![source]),
            region: Some(0),
            ..command("play", &spell, None)
        }
    } else {
        command("play", &spell, Some(&a))
    };
    let (mut r, mut t) = initial(g);
    apply_game(&mut r, &mut t, 0, a0);
    let original = r.stack[0].id.clone();
    pick(&mut r, &mut t, "trigger", "accept");
    if b == "gone" {
        priority(&mut r, &mut t, enemy);
        apply_game(
            &mut r,
            &mut t,
            enemy,
            command("play", &counter, Some(&original)),
        );
        attachment_pass_top(&mut r, &mut t);
        assert!(r.stack.iter().all(|s| s.id != original));
    }
    let new = match b {
        "keep" | "counterCopy" => "",
        "paid" => "region:1",
        _ => &other,
    };
    pick(&mut r, &mut t, "copyTarget", new);
    let copy = r.stack.last().unwrap().card.as_ref().unwrap();
    assert!(copy.spell_copy && copy.is_generated());
    if b != "gone" {
        assert!(!r.stack[0].card.as_ref().unwrap().is_generated());
    }
    if b == "paid" {
        let copied = r.stack.last().unwrap().frame.as_ref().unwrap();
        assert_eq!(
            serde_json::to_value(&copied.already_paid).unwrap(),
            serde_json::to_value(&r.stack[0].frame.as_ref().unwrap().already_paid).unwrap()
        );
        assert_eq!(
            r.players[0].assets.iter().filter(|c| c.exhausted).count(),
            3
        );
    }
    if b == "counterCopy" {
        let id = r.stack.last().unwrap().id.clone();
        priority(&mut r, &mut t, enemy);
        apply_game(&mut r, &mut t, enemy, command("play", &counter, Some(&id)));
    }
    settle(&mut r, &mut t);
    if b == "attachment" {
        assert!(r
            .attachments
            .iter()
            .any(|v| v.card.spell_copy && v.host_id == other));
        assert!(r
            .attachments
            .iter()
            .any(|v| !v.card.spell_copy && v.host_id == a));
        priority(&mut r, &mut t, 0);
        apply_game(&mut r, &mut t, 0, command("play", &cleanup.unwrap(), None));
        finish(&mut r, &mut t, true, None);
        assert!(r.attachments.is_empty());
        assert_eq!(
            r.players[0]
                .graveyard
                .iter()
                .filter(|c| c.definition == id)
                .count(),
            1
        );
    } else {
        assert_eq!(
            r.players[0]
                .graveyard
                .iter()
                .filter(|c| c.definition == id)
                .count(),
            1
        );
        if b == "keep" {
            assert!(see(&r, &a).is_none());
        }
        if b == "new" || b == "gone" {
            assert_eq!(see(&r, &other).unwrap().damage, 1);
            assert_eq!(see(&r, &a).unwrap().damage, u32::from(b == "new"));
        }
        if b == "counterCopy" {
            assert_eq!(see(&r, &a).unwrap().damage, 1);
        }
    }
    (r, t)
}
