use super::{
    dreamwalker::{command, next_window, pick, see},
    dreamwalker02::{deploy, priority},
    next20::{choose, deck, field, fund, grave, held, initial, pass, reject, settle, until},
    veil07::finish,
    *,
};

type Tape = (RoomEnvelope, Vec<Value>);

const CASES: &[(&str, &[&str])] = &[
    ("BQ071", &["owner", "self", "otherSeat", "blink"]),
    ("JC133", &["human", "chaos", "graveGone"]),
    ("WM087", &["enemy", "earlier", "own", "combat", "sacrifice"]),
    ("JC072", &["win", "exhausted", "noIcon", "lose"]),
    ("BQ074", &["oldHand", "newHand", "game", "exposed"]),
];

pub(super) fn record(writer: &mut FixtureWriter) {
    for &(id, branches) in CASES {
        for branch in branches {
            for mode in ["duel", "teams"] {
                writer.push(case(id, branch, mode));
            }
        }
    }
}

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

fn case(id: &str, branch: &str, mode: &str) -> Value {
    let seed = if mode == "duel" { u64::MAX } else { 9007199254740993 };
    let mut g = prepared_game(mode, "102938475610293847561039", seed);
    for seat in 0..g.players.len() {
        deck(&mut g, seat, &["JC125"; 10]);
    }
    let (_, steps) = match id {
        "BQ071" => rescue(g, branch),
        "JC133" => animate(g, branch),
        "WM087" => lamb(g, branch),
        "JC072" => scholar(g, branch),
        "BQ074" => study(g, branch),
        _ => panic!("unknown scenario {id}"),
    };
    json!({"name":format!("p3b09-{id}-{branch}-{mode}"),"seed":seed.to_string(),"steps":steps,
        "syntheticInitialLayout":true,"postInitialStateInjection":false,"effectCards":[id]})
}

fn act(source: &str, key: &str, target: Option<&str>) -> Action {
    Action { ability_id: Some(key.into()), ..command("activate", source, target) }
}

fn district(card: &str, region: usize) -> Action {
    Action { region: Some(region), ..command("play", card, None) }
}

fn rescue(mut g: Game, b: &str) -> Tape {
    let enemy = g.capacity() - 1;
    let source = field(&mut g, "BQ071", 0, 0);
    let victim = field(&mut g, "JC125", enemy, 1);
    if b != "otherSeat" { g.regions[1].cards[0].controller = 0; }
    let kill = held(&mut g, "JC091", enemy);
    let blink = held(&mut g, "JZ05", 0);
    fund(&mut g, enemy, "JC091", 5);
    fund(&mut g, 0, "JZ05", 3);
    let (mut r, mut t) = initial(g);
    if b == "otherSeat" {
        reject(&mut r, &mut t, 0, act(&source, "rescue", Some(&victim)));
    } else {
        apply_game(&mut r, &mut t, 0, act(&source, "rescue", Some(if b == "self" { &source } else { &victim })));
        settle(&mut r, &mut t);
        if b == "self" { assert!(r.players[0].graveyard.iter().any(|c| c.definition == "BQ071")); }
        else {
            let target = if b == "blink" {
                priority(&mut r, &mut t, 0);
                apply_game(&mut r, &mut t, 0, command("play", &blink, Some(&victim)));
                finish(&mut r, &mut t, true, None);
                r.regions[1].cards[0].id.clone()
            } else { victim };
            priority(&mut r, &mut t, enemy);
            apply_game(&mut r, &mut t, enemy, command("play", &kill, Some(&target)));
            settle(&mut r, &mut t);
            if b == "blink" { assert!(r.regions[1].cards.is_empty()); }
            else { let c = &r.regions[1].cards[0]; assert!(c.controller == enemy && c.exhausted && c.id != target); }
        }
    }
    (r, t)
}

fn animate(mut g: Game, b: &str) -> Tape {
    let source = held(&mut g, "JC133", 0);
    let id = if b == "chaos" { "WM031" } else { "JC125" };
    if b == "chaos" { g.players[0].society_zone.exposure = 1; }
    let corpse = grave(&mut g, id, 0);
    let enemy = g.capacity() - 1;
    let other = held(&mut g, "XQ49", enemy);
    fund(&mut g, enemy, "XQ49", 4);
    fund(&mut g, 0, "JC091", 12);
    let (mut r, mut t) = initial(g);
    let action = |s: &str| Action { selected: Some(vec!["region:1".into(), corpse.clone()]), ..command("play", s, None) };
    apply_game(&mut r, &mut t, 0, action(&source));
    if b == "graveGone" {
        priority(&mut r, &mut t, enemy);
        apply_game(&mut r, &mut t, enemy, command("play", &other, Some(&corpse)));
        settle(&mut r, &mut t);
        assert!(r.regions.iter().all(|reg| reg.cards.iter().all(|c| c.definition != id)));
        return (r,t);
    }
    finish(&mut r, &mut t, true, None);
    let (region, c) = r.regions.iter().enumerate().find_map(|(i,reg)| reg.cards.iter().find(|c| c.definition == id).map(|c| (i,c))).unwrap();
    assert!(r.current_subtypes(c).contains(&"不死生物".into()) && !c.face_down);
    assert!(catalog::card(id).subtypes.iter().all(|s| r.current_subtypes(c).contains(s)));
    if b != "chaos" { assert_eq!(region, 1); }
    (r, t)
}

fn lamb(mut g: Game, b: &str) -> Tape {
    let enemy = g.capacity() - 1;
    let source = held(&mut g, "WM087", 0);
    let subject = if b == "sacrifice" { "BQ071" } else { "JC125" };
    let victim = field(&mut g, subject, 0, 0);
    if b == "enemy" { g.regions[0].cards[0].owner = enemy; }
    let by = if b == "own" { 0 } else { enemy };
    let kill = held(&mut g, "JC091", by);
    fund(&mut g, by, "JC091", 4);
    fund(&mut g, 0, "JC078", 4);
    fund(&mut g, 0, "JC018", 3);
    for reg in &mut g.regions { reg.skip = true; }
    if b == "combat" {
        g.regions[0].skip = false;
        field(&mut g, "JC086", enemy, 0);
        g.window = Some(Window::Before(0, 1));
    }
    let (mut r, mut t) = initial(g);
    if b == "earlier" {
        priority(&mut r, &mut t, by);
        apply_game(&mut r, &mut t, by, command("play", &kill, Some(&victim)));
        settle(&mut r, &mut t);
    }
    priority(&mut r, &mut t, 0);
    apply_game(&mut r, &mut t, 0, district(&source, 0));
    settle(&mut r, &mut t);
    if b == "combat" {
        until(&mut r, &mut t, "damage");
        let p = r.pending.as_ref().unwrap();
        let seat = p.seat;
        let a = Action { choice_id: Some(p.choice.id.clone()), allocations: Some([(victim.clone(), p.choice.amount.unwrap())].into()), ..Action::new("choose") };
        apply_game(&mut r, &mut t, seat, a);
    } else if b == "sacrifice" {
        priority(&mut r,&mut t,0);
        apply_game(&mut r,&mut t,0,act(&victim,"rescue",Some(&victim)));
        settle(&mut r,&mut t);
    } else if b != "earlier" {
        priority(&mut r, &mut t, by);
        apply_game(&mut r, &mut t, by, command("play", &kill, Some(&victim)));
        settle(&mut r, &mut t);
    }
    let turn = r.turn;
    while r.turn == turn {
        if r.pending.is_some() { let (s, a) = pick_choice(&r); apply_game(&mut r, &mut t, s, a); }
        else { pass(&mut r,&mut t); }
    }
    assert_eq!(r.regions[0].cards.iter().any(|c| c.definition == subject && c.id != victim && c.controller == if b == "enemy" { enemy } else { 0 }), !matches!(b, "own" | "sacrifice"));
    (r, t)
}

fn scholar(mut g: Game, b: &str) -> Tape {
    let enemy = g.capacity() - 1;
    let s = field(&mut g, "JC072", 0, 0);
    g.regions[0].cards[0].exhausted = b == "exhausted";
    if b == "noIcon" { g.turn_attribute_modifiers.push(hegemony_server::model::TurnAttributeModifier { target_instance:s.clone(),expires_turn:g.turn,lose_icons:true,..Default::default() }); }
    field(&mut g, "JC072", if b == "lose" { enemy } else { 0 }, 0);
    if b == "lose" { field(&mut g, "JC072", enemy, 0); }
    g.window = Some(Window::Before(0,0));
    let (mut r, mut t) = initial(g);
    next_window(&mut r,&mut t, |w| *w == Window::After(0,0));
    finish(&mut r,&mut t,false,None);
    assert_eq!(r.turn_attribute_modifiers.iter().any(|m| m.target_instance == s && m.grants_renown), b == "win");
    (r,t)
}

fn study(mut g: Game, b: &str) -> Tape {
    let spell = held(&mut g,"BQ074",0);
    let old = held(&mut g,"LC22",0);
    let drawn = deck(&mut g,0,&["JC125";4]);
    fund(&mut g,0,"BQ074",6);
    if b == "exposed" { g.players[0].society_zone.exposure = 1; }
    let (mut r,mut t) = initial(g);
    if b == "game" {
        apply_game(&mut r,&mut t,0,act(&spell,"contest",None));
        finish(&mut r,&mut t,false,None);
        assert!(!r.mystic_history.is_empty() && r.players[0].graveyard.iter().any(|c| c.definition == "BQ074"));
    } else if b == "exposed" {
        reject(&mut r,&mut t,0,command("asset",&spell,None));
    } else {
        apply_game(&mut r,&mut t,0,command("play",&spell,None));
        until(&mut r,&mut t,"discard");
        let target = if b == "oldHand" { old } else { r.players[0].hand.last().unwrap().id.clone() };
        pick(&mut r,&mut t,"discard",&target);
        assert_eq!(r.players[0].hand.len(),3);
        assert!(r.players[0].deck.len() < drawn.len());
    }
    (r,t)
}
