use super::{
    dreamwalker::{attach, command, pick, see},
    dreamwalker02::{deploy, priority},
    next20::{deck, field, fund, held, initial, reject, settle},
    *,
};

type Tape = (RoomEnvelope, Vec<Value>);

const CASES: &[(&str, &[&str])] = &[
    ("WM062", &["locked"]),
    ("WM008", &["counter", "gone", "character"]),
    ("DQCQ02", &["endpoint", "immobile"]),
    ("JC117", &["response", "lost", "phase"]),
    ("JZ04", &["character", "hidden"]),
    ("JZ06", &["wave"]),
    ("WM002", &["exposure", "plain"]),
    ("LC28", &["immediate"]),
];

#[test]
fn actual_room_commands() {
    for &(id, branches) in CASES {
        for &b in branches { for m in ["duel", "teams"] { eprintln!("{id} {b} {m}"); case(id, b, m); } }
    }
}

pub(super) fn record(writer: &mut FixtureWriter) {
    for &(id, branches) in CASES {
        for &branch in branches {
            for mode in ["duel", "teams"] { writer.push(case(id, branch, mode)); }
        }
    }
}

fn case(id: &str, branch: &str, mode: &str) -> Value {
    let seed = if mode == "duel" { u64::MAX } else { 9007199254740993 };
    let mut g = prepared_game(mode, "102938475610293847561036", seed);
    for seat in 0..g.players.len() {
        deck(&mut g, seat, &["JC125"; 8]);
    }
    let (_, steps) = match id {
        "WM062" => locked_escape(g),
        "WM008" => counter(g, branch),
        "DQCQ02" | "JZ04" | "JC117" => movement(g, id, branch),
        "JZ06" | "LC28" => region_removal(g, id),
        "WM002" => observer(g, branch),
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
    Action { ability_id: Some(key.into()), ..command("activate", src, target) }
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
    } else {
        let target = field(&mut g, "JC086", 0, 0);
        (command("play", &held(&mut g, "WM062", 0), Some(&target)), target)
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
    if branch == "character" {
        reject(&mut r, &mut t, enemy, a);
    } else {
        apply_game(&mut r, &mut t, enemy, a);
        if branch == "gone" {
            priority(&mut r, &mut t, 0);
            apply_game(&mut r, &mut t, 0, command("play", &second, Some(&id)));
        }
        settle(&mut r, &mut t);
        assert!(see(&r, &target).is_some());
        assert!(r.players[0].graveyard.iter().any(|c| c.definition == "WM062"));
        assert_eq!(r.players[enemy].graveyard.last().unwrap().definition, "WM008");
    }
    (r, t)
}

fn movement(mut g: Game, id: &str, branch: &str) -> Tape {
    let enemy = g.players.len() - 1;
    let target = match branch {
        "hidden" => hidden(&mut g, "JC125", 0, 0),
        "immobile" => field(&mut g, "JZ72", 0, 0),
        _ => field(&mut g, "WM002", 0, 0),
    };
    let region = g.regions[0].card.id.clone();
    let dest = g.regions.len() - 1;
    let remote = field(&mut g, "WM002", 0, 1);
    let theirs = field(&mut g, "JC125", enemy, 0);
    let flight = |src: &str, dst: usize| Action {
        selected: Some(vec![target.clone(), format!("region:{dst}")]), ..act(src, "flight", None)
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
    if branch == "phase" { g.window = Some(Window::Prepare); }
    let (mut r, mut t) = initial(g);
    if id == "JC117" {
        if branch == "phase" { reject(&mut r, &mut t, 0, action); return (r,t); }
        reject(&mut r, &mut t, 0, flight(&src, 0));
        if branch == "response" {
            // A fast flight can respond while an action-phase card is on the stack.
            priority(&mut r, &mut t, enemy);
            apply_game(&mut r, &mut t, enemy, command("play", &bounce, Some(&remote)));
            priority(&mut r, &mut t, 0);
        }
    } else if id == "JZ04" {
        reject(&mut r, &mut t, 0, act(&src, "gate", Some(&remote)));
        reject(&mut r, &mut t, 0, act(&src, "gate", Some(&theirs)));
    }
    apply_game(&mut r, &mut t, 0, action);
    if branch == "lost" {
        priority(&mut r, &mut t, enemy);
        apply_game(&mut r, &mut t, enemy, command("play", &bounce, Some(&target)));
    }
    let to = if id == "DQCQ02" { 1 } else { dest };
    if branch != "immobile" && id != "JC117" {
        super::next20::until(&mut r,&mut t,"moveRegion");
        let opts = &r.pending.as_ref().unwrap().choice.options;
        assert!(!opts.iter().any(|o| o.id == "region:0"));
        if id == "DQCQ02" { assert_eq!(opts.len(), if r.mode == "duel" { 2 } else { 1 }); }
        pick(&mut r, &mut t, "moveRegion", &format!("region:{to}"));
    }
    settle(&mut r, &mut t);
    if branch == "lost" { assert!(see(&r,&target).is_none()); }
    else {
        let r2 = if branch == "immobile" { 0 } else { to };
        let c = r.regions[r2].cards.iter().find(|c| c.id == target).unwrap();
        assert_eq!(c.face_down, branch == "hidden");
        if id == "DQCQ02" { assert!(c.exhausted); }
    }
    (r, t)
}

fn region_removal(mut g: Game, id: &str) -> Tape {
    let enemy = g.players.len() - 1;
    let target = hidden(&mut g, "JC125", enemy, 0);
    for s in 0..g.players.len() { field(&mut g, "JC125", s, 0); }
    let remote = field(&mut g, "JC125", 0, 1);
    g.regions[0].card.time_markers = 3;
    g.regions[0].destroyed = true;
    g.regions[0].influence = [1, 2];
    fund(&mut g, 0, id, 5);
    let spell = held(&mut g, id, 0);
    let (mut r, mut t) = initial(g);
    apply_game(&mut r, &mut t, 0, command("play", &spell, (id == "LC28").then_some(&target)));
    if id == "JZ06" {
        pick(&mut r, &mut t, "waveRegion", "region:0");
        assert!(r.regions[0].cards.is_empty() && !r.regions[0].destroyed);
        assert_eq!((r.regions[0].card.time_markers, r.regions[0].influence), (0, [1,2]));
        for p in &r.players { assert_eq!(p.hand.len(), 1 + usize::from(p.seat == enemy)); }
        assert!(see(&r,&remote).is_some());
    } else {
        assert!(r.stack.is_empty() && see(&r,&target).is_none());
        assert_eq!(r.players[enemy].graveyard.last().unwrap().definition,"JC125");
    }
    (r,t)
}

fn observer(mut g: Game, branch: &str) -> Tape {
    let c = held(&mut g, "WM002", 0);
    g.players[0].society_zone.exposure = u32::from(branch == "exposure");
    fund(&mut g, 0, "WM002", 5);
    for s in 0..g.players.len() { held(&mut g, "JC125", s); }
    let (mut r, mut t) = initial(g);
    let action = deploy(&c,Some(0));
    if branch == "exposure" {
        reject(&mut r, &mut t, 0, action);
        apply_game(&mut r, &mut t, 0, Action { card_id:Some(c),region:Some(0),..Action::new("conceal") });
        priority(&mut r,&mut t,0);
        let id = r.regions[0].cards[0].id.clone();
        apply_game(&mut r,&mut t,0,command("reveal",&id,None));
    } else { apply_game(&mut r, &mut t, 0, action); }
    pick(&mut r,&mut t,"trigger","accept");
    settle(&mut r,&mut t);
    assert_eq!(r.mystic_history.len(),1);
    (r,t)
}
