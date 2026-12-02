use super::{
    dreamwalker::{attach, command, pick, see},
    dreamwalker02::{deploy, priority},
    next20::{deck, field, fund, held, initial, reject, settle},
    *,
};

type Tape = (RoomEnvelope, Vec<Value>);

const CASES: &[(&str, &[&str])] = &[
    (
        "WM094",
        &[
            "pay", "decline", "broke", "free", "freePay", "blink", "zero",
        ],
    ),
    ("JZ07", &["borrow", "decline", "collect", "removed"]),
    ("MSCQ01", &["divine", "empty", "contest", "forecast"]),
    (
        "MSJC10",
        &["seal", "noStar", "gain", "lose", "release", "anchor"],
    ),
    (
        "MSLC01",
        &[
            "forecast", "behind", "tie", "most", "noHit", "ordinary", "crisis", "decline", "second",
        ],
    ),
    (
        "WM006",
        &["count", "exposure", "enemy", "decline", "two", "drawStep"],
    ),
    ("WM062", &["locked"]),
    ("WM008", &["counter", "gone", "character", "ability"]),
    ("DQCQ02", &["endpoint", "immobile", "JC041", "JC046"]),
    ("JC117", &["response", "lost", "phase"]),
    ("JZ04", &["character", "hidden"]),
    ("JZ06", &["wave"]),
    ("WM002", &["exposure", "plain"]),
    ("LC28", &["immediate"]),
    ("WM004", &["blink", "discard", "yellow", "short", "decline"]),
    (
        "WM005",
        &[
            "both",
            "yellow",
            "blood",
            "lose",
            "guard",
            "deploy",
            "missingBlood",
        ],
    ),
    ("WM001", &["enter", "yellow", "short"]),
    ("WM007", &["fire", "yellow", "mind", "short"]),
    ("LC18", &["armed", "plain"]),
    ("CQ36", &["cast", "decline", "win"]),
];

#[test]
fn actual_room_commands() {
    for &(id, branches) in CASES {
        for &branch in branches {
            for mode in ["duel", "teams"] {
                case(id, branch, mode);
            }
        }
    }
}

pub(super) fn record(writer: &mut FixtureWriter) {
    for &(id, branches) in CASES {
        for &branch in branches {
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
    let mut g = prepared_game(mode, "102938475610293847561036", seed);
    for seat in 0..g.players.len() {
        deck(&mut g, seat, &["JC125"; 8]);
    }
    let (_, steps) = match id {
        "WM094" => headquarters(g, branch),
        "JZ07" => book(g, branch),
        "MSCQ01" => water_moon(g, branch),
        "MSJC10" => tapir(g, branch),
        "MSLC01" => meeting(g, branch),
        "WM006" => network(g, branch),
        "WM062" => locked_escape(g),
        "WM008" => counter(g, branch),
        "DQCQ02" | "JZ04" | "JC117" => movement(g, id, branch),
        "JZ06" | "LC28" => region_removal(g, id),
        "WM002" => observer(g, branch),
        "WM001" if branch == "enter" => student(g),
        "WM004" if matches!(branch, "blink" | "discard") => phase(g, branch),
        "WM007" if branch == "fire" => fire(g),
        "WM005" if matches!(branch, "deploy" | "missingBlood") => emissary(g, branch),
        "WM005" if branch == "guard" => guard(g),
        "LC18" => machine_nine(g, branch),
        "CQ36" if branch != "win" => machine_eight(g, branch),
        "WM001" | "WM004" | "WM005" | "WM007" | "CQ36" => shown(g, id, branch),
        _ => panic!("missing fixture {id}"),
    };
    json!({"name":format!("p3b07-{id}-{branch}-{mode}"),"seed":seed.to_string(),"steps":steps,
        "syntheticInitialLayout":true,"postInitialStateInjection":false,"effectCards":[id]})
}

fn locked_escape(mut g: Game) -> Tape {
    field(&mut g, "JC122", 1, 1);
    let target = field(&mut g, "JC086", 0, 0);
    g.regions[0].cards.last_mut().unwrap().lock_markers = 17;
    fund(&mut g, 0, "WM062", 2);
    let escape = held(&mut g, "WM062", 0);
    let (mut r, mut t) = initial(g);
    apply_game(&mut r, &mut t, 0, command("play", &escape, Some(&target)));
    settle(&mut r, &mut t);
    let c = see(&r, &target).unwrap();
    assert!(!c.face_down && c.lock_markers == 17);
    assert!(r.regions[0].cards.iter().any(|c| c.id == target));
    assert!(r.pending.is_none() && r.players[0].assets.iter().all(|c| c.exhausted));
    assert_eq!(r.players[0].graveyard.last().unwrap().definition, "WM062");
    (r, t)
}

fn act(src: &str, key: &str, target: Option<&str>) -> Action {
    Action {
        ability_id: Some(key.into()),
        ..command("activate", src, target)
    }
}

fn hidden(g: &mut Game, id: &str, seat: usize, r: usize) -> String {
    let src = field(g, id, seat, r);
    g.regions[r].cards.last_mut().unwrap().face_down = true;
    src
}

fn counter(mut g: Game, branch: &str) -> Tape {
    let enemy = g.players.len() - 1;
    let (original, target) = if branch == "character" {
        (deploy(&held(&mut g, "JC125", 0), Some(0)), String::new())
    } else if branch == "ability" {
        (
            act(&held(&mut g, "BQ011", 0), "gamble", None),
            String::new(),
        )
    } else {
        let target = field(&mut g, "JC086", 0, 0);
        (
            command("play", &held(&mut g, "WM062", 0), Some(&target)),
            target,
        )
    };
    fund(&mut g, 0, "WM062", 5);
    fund(&mut g, enemy, "WM008", 2);
    fund(&mut g, 0, "WM008", 2);
    let counter = held(&mut g, "WM008", enemy);
    let second = held(&mut g, "WM008", 0);
    let (mut r, mut t) = initial(g);
    apply_game(&mut r, &mut t, 0, original);
    priority(&mut r, &mut t, enemy);
    let id = r.stack[0].id.clone();
    let a = command("play", &counter, Some(&id));
    if matches!(branch, "character" | "ability") {
        reject(&mut r, &mut t, enemy, a);
    } else {
        apply_game(&mut r, &mut t, enemy, a);
        if branch == "gone" {
            priority(&mut r, &mut t, 0);
            apply_game(&mut r, &mut t, 0, command("play", &second, Some(&id)));
        }
        settle(&mut r, &mut t);
        assert!(see(&r, &target).is_some());
        assert!(r.players[0]
            .graveyard
            .iter()
            .any(|c| c.definition == "WM062"));
        assert_eq!(
            r.players[enemy].graveyard.last().unwrap().definition,
            "WM008"
        );
    }
    (r, t)
}

fn movement(mut g: Game, id: &str, branch: &str) -> Tape {
    let enemy = g.players.len() - 1;
    let target = match branch {
        "hidden" => hidden(&mut g, "JC125", 0, 0),
        "immobile" => field(&mut g, "JZ72", 0, 0),
        "JC041" | "JC046" => field(&mut g, branch, 0, 0),
        _ => field(&mut g, "WM002", 0, 0),
    };
    let region = g.regions[0].card.id.clone();
    let dest = g.regions.len() - 1;
    let remote = field(&mut g, "WM002", 0, 1);
    let theirs = field(&mut g, "JC125", enemy, 0);
    let flight = |src: &str, dst: usize| Action {
        selected: Some(vec![target.clone(), format!("region:{dst}")]),
        ..act(src, "flight", None)
    };
    let (src, action) = match id {
        "DQCQ02" => {
            g.regions[0].card = g.make_card(id, 0);
            (target.clone(), act(&target, "highway", None))
        }
        "JZ04" => {
            let src = attach(&mut g, id, &region, 0);
            (src.clone(), act(&src, "gate", Some(&target)))
        }
        _ => {
            fund(&mut g, 0, "JC125", 1);
            let src = attach(&mut g, id, "society:p0", 0);
            (src.clone(), flight(&src, dest))
        }
    };
    let bounce = held(&mut g, "JC006", enemy);
    fund(&mut g, enemy, "JC006", 4);
    if branch == "phase" {
        g.window = Some(Window::Prepare);
    }
    let (mut r, mut t) = initial(g);
    if id == "JC117" {
        if branch == "phase" {
            reject(&mut r, &mut t, 0, action);
            return (r, t);
        }
        reject(&mut r, &mut t, 0, flight(&src, 0));
        if branch == "response" {
            // A fast flight can respond while an action-phase card is on the stack.
            priority(&mut r, &mut t, enemy);
            apply_game(
                &mut r,
                &mut t,
                enemy,
                command("play", &bounce, Some(&remote)),
            );
            priority(&mut r, &mut t, 0);
        }
    } else if id == "JZ04" {
        reject(&mut r, &mut t, 0, act(&src, "gate", Some(&remote)));
        reject(&mut r, &mut t, 0, act(&src, "gate", Some(&theirs)));
    }
    apply_game(&mut r, &mut t, 0, action);
    if branch == "lost" {
        priority(&mut r, &mut t, enemy);
        apply_game(
            &mut r,
            &mut t,
            enemy,
            command("play", &bounce, Some(&target)),
        );
    }
    let to = if id == "DQCQ02" { 1 } else { dest };
    if branch != "immobile" && id != "JC117" {
        super::next20::until(&mut r, &mut t, "moveRegion");
        let opts = &r.pending.as_ref().unwrap().choice.options;
        assert!(!opts.iter().any(|o| o.id == "region:0"));
        if id == "DQCQ02" {
            assert_eq!(opts.len(), if r.mode == "duel" { 2 } else { 1 });
        }
        pick(&mut r, &mut t, "moveRegion", &format!("region:{to}"));
    }
    settle(&mut r, &mut t);
    if branch == "lost" {
        assert!(see(&r, &target).is_none());
    } else {
        let r2 = if branch == "immobile" { 0 } else { to };
        let c = r.regions[r2].cards.iter().find(|c| c.id == target).unwrap();
        assert_eq!(c.face_down, branch == "hidden");
        if id == "DQCQ02" {
            assert!(c.exhausted);
        }
    }
    (r, t)
}

fn region_removal(mut g: Game, id: &str) -> Tape {
    let enemy = g.players.len() - 1;
    let target = hidden(&mut g, "JC125", enemy, 0);
    for s in 0..g.players.len() {
        field(&mut g, "JC125", s, 0);
    }
    let remote = field(&mut g, "JC125", 0, 1);
    g.regions[0].card.time_markers = 3;
    g.regions[0].destroyed = true;
    g.regions[0].influence = [1, 2];
    fund(&mut g, 0, id, 5);
    let spell = held(&mut g, id, 0);
    let (mut r, mut t) = initial(g);
    apply_game(
        &mut r,
        &mut t,
        0,
        command("play", &spell, (id == "LC28").then_some(&target)),
    );
    if id == "JZ06" {
        pick(&mut r, &mut t, "waveRegion", "region:0");
        assert!(r.regions[0].cards.is_empty() && !r.regions[0].destroyed);
        assert_eq!(
            (r.regions[0].card.time_markers, r.regions[0].influence),
            (0, [1, 2])
        );
        for p in &r.players {
            assert_eq!(p.hand.len(), 1 + usize::from(p.seat == enemy));
        }
        assert!(see(&r, &remote).is_some());
    } else {
        assert!(r.stack.is_empty() && see(&r, &target).is_none());
        assert_eq!(
            r.players[enemy].graveyard.last().unwrap().definition,
            "JC125"
        );
    }
    (r, t)
}

fn observer(mut g: Game, branch: &str) -> Tape {
    let c = held(&mut g, "WM002", 0);
    g.players[0].society_zone.exposure = u32::from(branch == "exposure");
    fund(&mut g, 0, "WM002", 5);
    for s in 0..g.players.len() {
        held(&mut g, "JC125", s);
    }
    let (mut r, mut t) = initial(g);
    let action = deploy(&c, Some(0));
    if branch == "exposure" {
        reject(&mut r, &mut t, 0, action);
        apply_game(
            &mut r,
            &mut t,
            0,
            Action {
                card_id: Some(c),
                region: Some(0),
                ..Action::new("conceal")
            },
        );
        priority(&mut r, &mut t, 0);
        let id = r.regions[0].cards[0].id.clone();
        apply_game(&mut r, &mut t, 0, command("reveal", &id, None));
    } else {
        apply_game(&mut r, &mut t, 0, action);
    }
    pick(&mut r, &mut t, "trigger", "accept");
    settle(&mut r, &mut t);
    assert_eq!(r.mystic_history.len(), 1);
    (r, t)
}

pub(super) fn finish(r: &mut RoomEnvelope, t: &mut Vec<Value>, decline: bool, target: Option<&str>) {
    for _ in 0..120 {
        if let Some(p) = &r.pending {
            let kind = p.choice.kind.clone();
            if kind == "mystic-commit" {
                let selected = vec![p.choice.options[0].id.clone()];
                super::next20::choose(r, t, selected);
            } else if kind == "trigger" || kind == "payAssets" {
                let selected = if decline && p.choice.min == Some(0) {
                    vec![]
                } else {
                    let o = p
                        .choice
                        .options
                        .iter()
                        .find(|o| Some(o.id.as_str()) == target)
                        .unwrap_or(&p.choice.options[0]);
                    vec![o.id.clone()]
                };
                super::next20::choose(r, t, selected);
            } else {
                let (s, a) = pick_choice(&r.game);
                apply_game(r, t, s, a);
            }
        } else if !r.stack.is_empty() {
            attachment_pass_top(r, t);
        } else {
            return;
        }
    }
    panic!("unfinished card effect");
}

fn student(mut g: Game) -> Tape {
    fund(&mut g, 0, "WM004", 1);
    let student = held(&mut g, "WM001", 0);
    held(&mut g, "JC125", 0);
    deck(&mut g, 0, &["JC006", "JC125"]);
    let (mut r, mut t) = initial(g);
    apply_game(&mut r, &mut t, 0, deploy(&student, Some(0)));
    pick(&mut r, &mut t, "trigger", "accept");
    super::next20::until(&mut r, &mut t, "discard");
    let drawn = r.players[0].hand.last().unwrap().id.clone();
    pick(&mut r, &mut t, "discard", &drawn);
    assert_eq!(r.players[0].graveyard.last().unwrap().definition, "JC006");
    (r, t)
}

fn phase(mut g: Game, b: &str) -> Tape {
    let src = field(&mut g, "WM004", 0, 0);
    let pay = held(&mut g, "JC125", 0);
    fund(&mut g, 0, "JC125", 2);
    let (mut r, mut t) = initial(g);
    let action = if b == "blink" {
        act(&src, "blink", None)
    } else {
        reject(&mut r, &mut t, 0, act(&src, "return", None));
        Action {
            cost_selected: Some(vec![pay]),
            ..act(&src, "return", None)
        }
    };
    apply_game(&mut r, &mut t, 0, action);
    if b == "discard" {
        assert_eq!(r.players[0].graveyard.last().unwrap().definition, "JC125");
    }
    settle(&mut r, &mut t);
    assert!(see(&r, &src).is_none());
    if b == "blink" {
        assert!(!r.regions[0].cards[0].face_down);
    } else {
        assert_eq!(r.players[0].hand[0].definition, "WM004");
    }
    (r, t)
}

fn fire(mut g: Game) -> Tape {
    let enemy = g.players.len() - 1;
    let target = field(&mut g, "JC125", enemy, 0);
    let ready = field(&mut g, "JC125", enemy, 0);
    g.regions[0].cards[0].exhausted = true;
    fund(&mut g, 0, "WM007", 2);
    let c = held(&mut g, "WM007", 0);
    let (mut r, mut t) = initial(g);
    reject(&mut r, &mut t, 0, command("play", &c, Some(&ready)));
    apply_game(&mut r, &mut t, 0, command("play", &c, Some(&target)));
    settle(&mut r, &mut t);
    assert!(see(&r, &target).is_none() && see(&r, &ready).is_some());
    (r, t)
}

fn emissary(mut g: Game, branch: &str) -> Tape {
    let c = held(&mut g, "WM005", 0);
    fund(&mut g, 0, "WM001", 1);
    fund(&mut g, 0, "JC125", 4);
    let seat = if branch == "deploy" { 0 } else { 1 };
    fund(&mut g, seat, "JC029", 1);
    let (mut r, mut t) = initial(g);
    let action = deploy(&c, Some(0));
    if branch == "deploy" {
        apply_game(&mut r, &mut t, 0, action);
        settle(&mut r, &mut t);
        assert!(r.regions[0].cards.iter().any(|c| c.definition == "WM005"));
    } else {
        reject(&mut r, &mut t, 0, action);
    }
    (r, t)
}

fn guard(mut g: Game) -> Tape {
    g.players[0].society_zone.exposure = 1;
    let src = field(&mut g, "WM005", 0, 0);
    let other = field(&mut g, "WM005", 1, 0);
    let (mut r, mut t) = initial(g);
    let v = r.game.view(0);
    assert_eq!(
        v.regions[0]
            .characters
            .iter()
            .find(|c| c.instance_id == src)
            .unwrap()
            .current_guard,
        Some(2)
    );
    assert_eq!(
        v.regions[0]
            .characters
            .iter()
            .find(|c| c.instance_id == other)
            .unwrap()
            .current_guard
            .unwrap_or(0),
        0
    );
    super::next20::pass(&mut r, &mut t);
    (r, t)
}

fn machine_nine(mut g: Game, b: &str) -> Tape {
    let target = field(&mut g, "LC18", 0, 0);
    if b == "armed" {
        attach(&mut g, "BQ022", &target, 0);
        fund(&mut g, 0, "WM004", 2);
    } else {
        fund(&mut g, 0, "WM004", 1);
    }
    let ally = field(&mut g, "WM005", 0, 0);
    let enemy = g.players.len() - 1;
    let foe = field(&mut g, "WM005", enemy, 0);
    let remote = field(&mut g, "WM005", enemy, 1);
    g.regions[0].cards[0].exhausted = true;
    let shot = held(&mut g, "WM007", 0);
    fund(&mut g, 0, "WM007", 2);
    let (mut r, mut t) = initial(g);
    let view = r.game.view(0);
    assert_eq!(
        view.regions[0].characters[0].current_wound.unwrap_or(0),
        u32::from(b == "armed")
    );
    apply_game(&mut r, &mut t, 0, command("play", &shot, Some(&target)));
    finish(&mut r, &mut t, false, None);
    assert!(see(&r, &target).is_none());
    for id in [&foe, &ally] {
        assert_eq!(see(&r, id).unwrap().damage, u32::from(b == "armed"));
    }
    assert_eq!(see(&r, &remote).unwrap().damage, 0);
    (r, t)
}

fn machine_eight(mut g: Game, b: &str) -> Tape {
    let src = field(&mut g, "CQ36", 0, 0);
    let enemies: Vec<_> = (0..g.players.len()).filter(|&s| g.team(s) != 0).collect();
    let targets: Vec<_> = enemies
        .iter()
        .map(|&s| field(&mut g, "JC125", s, 0))
        .collect();
    let tied = field(&mut g, "CQ36", enemies[0], 0);
    g.regions[0]
        .cards
        .last_mut()
        .unwrap()
        .permanent_combat_markers = 1;
    let remote = field(&mut g, "JC125", enemies[0], 1);
    let spell = held(&mut g, "JZ05", 0);
    let ally = field(&mut g, "JC125", 0, 1);
    fund(&mut g, 0, "JZ05", 4);
    let (mut r, mut t) = initial(g);
    apply_game(&mut r, &mut t, 0, command("play", &spell, Some(&ally)));
    pick(&mut r, &mut t, "trigger", "accept");
    pick(
        &mut r,
        &mut t,
        "payAssets",
        if b == "decline" { "" } else { "pay" },
    );
    settle(&mut r, &mut t);
    assert_eq!(see(&r, &src).unwrap().permanent_combat_markers, 1);
    for id in targets {
        assert_eq!(see(&r, &id).unwrap().exhausted, b == "cast");
    }
    assert!(!see(&r, &tied).unwrap().exhausted && !see(&r, &remote).unwrap().exhausted);
    (r, t)
}

fn shown(mut g: Game, id: &str, b: &str) -> Tape {
    let src = held(&mut g, "BQ002", 0);
    fund(&mut g, 0, "JC125", 2);
    if matches!(b, "yellow" | "both" | "lose" | "decline") {
        fund(&mut g, 0, "WM001", if id == "WM004" { 3 } else { 1 });
    }
    if b == "short" && id == "WM004" {
        fund(&mut g, 0, "WM001", 2);
    }
    if matches!(b, "blood" | "both" | "lose") {
        fund(&mut g, 0, "JC029", 1);
    }
    if b == "mind" || (b == "short" && id == "WM007") {
        fund(&mut g, 0, "JC122", if b == "mind" { 2 } else { 1 });
    }
    let target = field(&mut g, "JC125", 0, 0);
    let eight = if id == "CQ36" {
        Some(field(&mut g, id, 0, 0))
    } else {
        None
    };
    if id == "WM005" {
        field(&mut g, id, 0, 1);
    }
    for s in 0..g.players.len() {
        let winning_opponent = b == "lose" && g.team(s) != g.team(0);
        held(
            &mut g,
            if s == 0 {
                if id == "CQ36" {
                    "WM007"
                } else {
                    id
                }
            } else if winning_opponent {
                "WM006"
            } else {
                "JC125"
            },
            s,
        );
    }
    let (mut r, mut t) = initial(g);
    apply_game(&mut r, &mut t, 0, act(&src, "gamble", None));
    finish(&mut r, &mut t, b == "decline", Some(&target));
    let outcome = r.mystic_history.last().unwrap();
    let value = outcome.shown.iter().find(|s| s.seat == 0).unwrap().value;
    let saw = |kind: &str| {
        t.iter()
            .any(|s| s["views"][0]["pendingChoice"]["kind"] == kind)
    };
    match id {
        "WM001" => {
            assert_eq!(value, 4);
            assert_eq!(saw("investigation"), b == "yellow");
        }
        "WM004" => assert_eq!(see(&r, &target).is_none(), b == "yellow"),
        "WM005" => {
            assert_eq!(outcome.winner_team == Some(r.team(0)), b != "lose");
            assert_eq!(r.players[0].hand.len(), 2 + usize::from(b == "both"));
        }
        "WM007" => {
            assert_eq!(value, 3);
            assert_eq!(see(&r, &target).unwrap().exhausted, b != "short");
        }
        "CQ36" => assert_eq!(
            see(&r, &eight.unwrap()).unwrap().permanent_combat_markers,
            1
        ),
        _ => panic!("unknown shown ability"),
    }
    (r, t)
}

fn society(g: &mut Game, id: &str) -> String {
    let c = g.make_card(id, 0);
    let src = c.id.clone();
    g.players[0].society_zone.card = Some(c);
    src
}

fn headquarters(mut g: Game, b: &str) -> Tape {
    let h = attach(&mut g, "WM094", "society:p0", 0);
    let id = if matches!(b, "free" | "freePay") {
        "JC041"
    } else if b == "blink" {
        "WM004"
    } else {
        "JC125"
    };
    if matches!(b, "free" | "freePay") {
        g.regions[0].card = g.make_card("DQJC107", 0);
    }
    let c = if b == "blink" {
        field(&mut g, id, 0, 0)
    } else {
        hidden(&mut g, id, 0, 0)
    };
    fund(&mut g, 0, "WM004", if b == "broke" { 2 } else { 8 });
    let (mut r, mut t) = initial(g);
    if b == "blink" {
        apply_game(&mut r, &mut t, 0, act(&c, "blink", None));
    } else {
        let lock = |n| Action {
            amount: Some(n),
            ..act(&h, "lock", Some(&c))
        };
        reject(&mut r, &mut t, 0, lock(9));
        apply_game(&mut r, &mut t, 0, lock(if b == "zero" { 0 } else { 2 }));
        assert!(r.stack.is_empty());
        assert_eq!(
            see(&r, &c).unwrap().lock_markers,
            if b == "zero" { 0 } else { 2 }
        );
        priority(&mut r, &mut t, 0);
        let a = if matches!(b, "free" | "freePay") {
            act(&c, "jc041-water-hidden-reveal", None)
        } else {
            command("reveal", &c, None)
        };
        apply_game(&mut r, &mut t, 0, a);
    }
    if matches!(b, "decline" | "free" | "freePay" | "pay") {
        pick(
            &mut r,
            &mut t,
            "revealLocks",
            if matches!(b, "pay" | "freePay") {
                "pay"
            } else {
                ""
            },
        );
    }
    finish(&mut r, &mut t, false, None);
    let failed = matches!(b, "decline" | "broke" | "free");
    assert_eq!(
        r.regions[0]
            .cards
            .iter()
            .any(|c| c.definition == id && !c.face_down),
        !failed
    );
    assert_eq!(
        r.players[0].graveyard.iter().any(|c| c.definition == id),
        failed
    );
    (r, t)
}

fn book(mut g: Game, b: &str) -> Tape {
    let holder = field(&mut g, "WM004", 0, 0);
    let tome = held(&mut g, "JZ07", 0);
    let foe = g.players.len() - 1;
    let removal = held(&mut g, "JC005", foe);
    fund(&mut g, foe, "JC005", 3);
    fund(&mut g, 0, "JZ07", 8);
    let (mut r, mut t) = initial(g);
    let direct = b == "collect";
    let play = |mode: &str, target: &str| Action {
        option: Some(mode.into()),
        ..command("play", &tome, Some(target))
    };
    reject(&mut r, &mut t, 0, play("collect", "society:p1"));
    apply_game(
        &mut r,
        &mut t,
        0,
        play(
            if direct { "collect" } else { "borrow" },
            if direct { "society:p0" } else { &holder },
        ),
    );
    settle(&mut r, &mut t);
    let src = r
        .attachments
        .iter()
        .find(|a| a.card.definition == "JZ07")
        .unwrap()
        .card
        .id
        .clone();
    priority(&mut r, &mut t, 0);
    if direct {
        apply_game(&mut r, &mut t, 0, act(&src, "forecast", None));
        finish(&mut r, &mut t, false, None);
    } else {
        reject(&mut r, &mut t, 0, act(&src, "forecast", None));
        apply_game(&mut r, &mut t, 0, act(&holder, "blink", None));
        if b == "removed" {
            pick(&mut r, &mut t, "trigger", "accept");
            priority(&mut r, &mut t, foe);
            apply_game(&mut r, &mut t, foe, command("play", &removal, Some(&src)));
        } else {
            pick(
                &mut r,
                &mut t,
                "trigger",
                if b == "decline" { "" } else { "accept" },
            );
        }
        finish(&mut r, &mut t, false, None);
        assert_eq!(
            r.players[0].hand.len(),
            if matches!(b, "decline" | "removed") {
                0
            } else {
                2
            }
        );
    }
    assert_eq!(
        r.attachments
            .iter()
            .any(|a| a.card.id == src && a.host_id == "society:p0"),
        !matches!(b, "decline" | "removed")
    );
    assert!(r.awaiting_collection.is_empty());
    (r, t)
}

fn water_moon(mut g: Game, b: &str) -> Tape {
    let s = society(&mut g, "MSCQ01");
    g.players[0].society_zone.divination = if matches!(b, "contest" | "forecast") {
        2
    } else {
        0
    };
    fund(&mut g, 0, "JZ05", 5);
    let spell = held(&mut g, "JZ05", 0);
    let target = field(&mut g, "JC125", 0, 0);
    for p in 0..g.players.len() {
        held(&mut g, "JC125", p);
    }
    let (mut r, mut t) = initial(g);
    let a = match b {
        "divine" => act(&s, "divine", None),
        "forecast" => command("play", &spell, Some(&target)),
        _ => act(&s, "contest", None),
    };
    apply_game(&mut r, &mut t, 0, a);
    if b == "forecast" {
        pick(&mut r, &mut t, "trigger", "accept");
        super::next20::until(&mut r, &mut t, "investigation");
        let options = &r.pending.as_ref().unwrap().choice.options;
        assert_eq!(options.len(), 2);
        assert!((1..r.players.len()).all(|seat| r.game.view(seat).pending_choice.is_none()));
    }
    finish(&mut r, &mut t, false, None);
    if b == "divine" {
        assert_eq!(r.players[0].society_zone.divination, 1);
    }
    if matches!(b, "contest" | "empty") {
        assert_eq!(r.mystic_history.len(), usize::from(b == "contest"));
        assert!(r.players[0].society_zone.card.as_ref().unwrap().exhausted);
    }
    if b == "contest" {
        assert_eq!(r.mystic_history[0].actor_bonus, 2);
    }
    (r, t)
}

fn tapir(mut g: Game, b: &str) -> Tape {
    let s = society(&mut g, "MSJC10");
    fund(&mut g, 0, "JC125", 5);
    let target = field(&mut g, if b == "lose" { "JC111" } else { "JC125" }, 1, 0);
    let star = held(&mut g, if b == "seal" { "JZ07" } else { "JC125" }, 0);
    let mut seals = Vec::new();
    for (def, owner) in [("BQ008", 0), ("JZ07", 1), ("JC125", 1)] {
        if b == "anchor" && !seals.is_empty() {
            break;
        }
        let c = g.make_card(def, owner);
        seals.push(c.id.clone());
        g.sealed_cards.push(hegemony_server::model::SealedCard {
            card: c,
            host_id: "society:p0".into(),
        });
    }
    let (mut r, mut t) = initial(g);
    let a = match b {
        "seal" | "noStar" => act(&s, "seal", None),
        "gain" | "lose" => Action {
            cost_selected: Some(vec![seals[1].clone()]),
            ..act(&s, "spirit", Some(&target))
        },
        _ => Action {
            region: Some(1),
            cost_selected: Some(seals.iter().take(2).cloned().collect()),
            ..act(&s, "release", None)
        },
    };
    if b == "anchor" {
        reject(&mut r, &mut t, 0, a);
        return (r, t);
    }
    apply_game(&mut r, &mut t, 0, a);
    if b == "seal" {
        pick(&mut r, &mut t, "handSeal", &star);
    }
    if matches!(b, "gain" | "lose") {
        pick(&mut r, &mut t, "spirit", b);
    }
    if b == "release" {
        pick(&mut r, &mut t, "sealed", &seals[2]);
    }
    finish(&mut r, &mut t, false, None);
    match b {
        "seal" => {
            assert_eq!(r.sealed_cards.len(), 4);
            assert_eq!(r.players[0].hand.len(), 1);
            assert_eq!(r.players[0].hand[0].definition, "JC125");
        }
        "noStar" => {
            assert_eq!(r.players[0].deck.len(), 8);
            assert!(r.players[0].society_zone.card.as_ref().unwrap().exhausted);
        }
        "release" => {
            assert!(r.sealed_cards.is_empty());
            assert!(r.regions[1]
                .cards
                .iter()
                .any(|c| c.definition == "JC125" && c.controller == 0 && c.owner == 1));
        }
        _ => {
            assert_eq!(r.players[0].deck.last().unwrap().owner, 1);
            let m = r.turn_attribute_modifiers.last().unwrap();
            assert_eq!(
                (m.target_instance.as_str(), m.grants_spirit, m.loses_spirit),
                (target.as_str(), b == "gain", b == "lose")
            );
        }
    }
    (r, t)
}

fn meeting(mut g: Game, b: &str) -> Tape {
    use super::next20::{choose, until};
    let s = society(&mut g, "MSLC01");
    if matches!(b, "ordinary" | "crisis" | "decline" | "second") {
        g.first_team = if b == "second" { 0 } else { 1 };
        g.window = Some(Window::End);
        if b != "ordinary" {
            let c = g.make_card("JZ07", 1);
            g.crisis_hand.push(c);
        }
        let (mut r, mut t) = initial(g);
        super::dreamwalker::next_window(&mut r, &mut t, |w| matches!(w, Window::Prepare));
        if b == "second" {
            assert!(r
                .jc035_preparation
                .as_ref()
                .is_none_or(|p| p.entries.iter().all(|e| e.source.card.id != s)));
            return (r, t);
        }
        pick(&mut r, &mut t, "jc035-preparation-order", &s);
        if b != "ordinary" {
            pick(
                &mut r,
                &mut t,
                "inspectCrisis",
                if b == "decline" { "" } else { "look" },
            );
            if b == "crisis" {
                until(&mut r, &mut t, "inspect");
                for seat in 0..r.players.len() {
                    let v = r.game.view(seat);
                    assert_eq!(
                        v.pending_choice
                            .is_some_and(|p| !p.preview_cards.is_empty()),
                        seat == 0
                    );
                }
                choose(&mut r, &mut t, vec![]);
            }
        }
        finish(&mut r, &mut t, false, None);
        return (r, t);
    }
    fund(&mut g, 0, "WM004", 6);
    let enemies: Vec<_> = (0..g.players.len())
        .filter(|&p| g.team(p) != g.team(0))
        .collect();
    field(&mut g, "JC125", enemies[0], 0);
    field(&mut g, "JC125", *enemies.last().unwrap(), 1);
    if b == "most" {
        field(&mut g, "JC125", enemies[0], 1);
    }
    if b == "behind" {
        for _ in 0..2 {
            field(&mut g, "JC125", 0, 0);
        }
    }
    if let Some(ally) = (1..g.players.len()).find(|&p| g.team(p) == g.team(0)) {
        for _ in 0..4 {
            field(&mut g, "JC125", ally, 0);
        }
    }
    if b != "noHit" {
        deck(&mut g, 0, &["LC18", "JC125", "CQ36"]);
    }
    let (mut r, mut t) = initial(g);
    apply_game(
        &mut r,
        &mut t,
        0,
        act(
            &s,
            if b == "forecast" {
                "forecast"
            } else {
                "construct"
            },
            None,
        ),
    );
    if matches!(b, "most" | "tie") {
        until(&mut r, &mut t, "search");
        let c = r.players[0].deck[0].id.clone();
        pick(&mut r, &mut t, "search", &c);
        if b == "tie" {
            pick(&mut r, &mut t, "mostEnemies", "1");
        }
    }
    finish(&mut r, &mut t, false, None);
    assert_eq!(
        r.regions[1]
            .cards
            .iter()
            .any(|c| c.definition == "LC18" && c.controller == 0),
        matches!(b, "tie" | "most")
    );
    (r, t)
}

fn network(mut g: Game, b: &str) -> Tape {
    let src = field(&mut g, "WM006", 0, 0);
    let enemy = g.players.len() - 1;
    if b == "count" {
        let score = g.make_card("CQ39", 0);
        g.players[0].score_cards.push(score);
        attach(&mut g, "WM094", "society:p0", 0);
        g.players[0].society_zone.secrecy = 1;
        if let Some(ally) = (1..g.players.len()).find(|&p| g.team(p) == g.team(0)) {
            attach(&mut g, "WM094", &format!("society:p{ally}"), ally);
        }
        for seat in 0..g.players.len() {
            held(&mut g, "JC125", seat);
        }
        let gamble = held(&mut g, "BQ002", 0);
        fund(&mut g, 0, "JC125", 2);
        let (mut r, mut t) = initial(g);
        let c = see(&r, &src).unwrap();
        assert_eq!(r.defense(c, 0), catalog::card("WM006").defense.unwrap() + 2);
        apply_game(&mut r, &mut t, 0, act(&gamble, "gamble", None));
        finish(&mut r, &mut t, false, None);
        assert_eq!(r.mystic_history[0].totals, [2, 0]);
        return (r, t);
    }
    g.players[0].society_zone.exposure = u32::from(b == "exposure");
    if b == "two" {
        g.regions[1].card = g.make_card("DQBQ05", 0);
        let original = g.regions[1].card.id.clone();
        g.regions[1].influence[0] = catalog::card("DQBQ05").threshold.unwrap() - 1;
        field(&mut g, "JC002", 0, 1);
        g.window = Some(Window::Before(1, 2));
        let (mut r, mut t) = initial(g);
        while r.regions[1].card.id == original {
            super::next20::pass(&mut r, &mut t);
        }
        pick(&mut r, &mut t, "trigger", "accept");
        pick(&mut r, &mut t, "optionalContest", "");
        finish(&mut r, &mut t, false, None);
        let enemies = (0..r.players.len())
            .filter(|&p| r.team(p) != r.team(0))
            .count();
        assert_eq!(r.players[0].hand.len(), 1 + enemies);
        return (r, t);
    }
    let drawers = vec![enemy];
    let mut spells = Vec::new();
    for &p in &drawers {
        fund(&mut g, p, "JC075", 4);
        spells.push(held(&mut g, "JC130", p));
    }
    if b == "drawStep" {
        g.window = Some(Window::Prepare);
        let (mut r, mut t) = initial(g);
        super::dreamwalker::next_window(&mut r, &mut t, |w| matches!(w, Window::Draw));
        assert!(r.pending.is_none() && r.stack.is_empty());
        return (r, t);
    }
    let (mut r, mut t) = initial(g);
    for (&p, c) in drawers.iter().zip(spells) {
        while r.window != Some(Window::Action(r.team(p))) {
            super::next20::pass(&mut r, &mut t);
        }
        priority(&mut r, &mut t, p);
        apply_game(&mut r, &mut t, p, command("play", &c, None));
        finish(&mut r, &mut t, b == "decline", None);
    }
    let copies = drawers.iter().filter(|&&s| r.team(s) != r.team(0)).count();
    assert_eq!(
        r.players[0].hand.len(),
        if matches!(b, "exposure" | "decline") {
            0
        } else {
            2 * copies
        }
    );
    (r, t)
}
