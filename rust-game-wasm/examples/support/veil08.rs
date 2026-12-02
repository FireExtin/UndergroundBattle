use super::{
    dreamwalker::{command, pick, see},
    dreamwalker02::{deploy, priority},
    next20::{deck, field, fund, grave, held, initial, reject, settle},
    veil07::finish,
    *,
};

type Tape = (RoomEnvelope, Vec<Value>);

const CASES: &[(&str, &[&str])] = &[
    ("XQ05", &["self", "mage", "otherSeat", "nonMage", "limit"]),
    ("XQ01", &["ready", "exhausted", "otherRegion"]),
    ("XG01", &["cast", "decline", "otherSeat"]),
    ("XQ04", &["character", "attachment", "spell", "reveal", "handAbility", "gone"]),
    ("XG04", &["higher", "equalEnemy", "gone"]),
    ("XQ02", &["owners", "empty"]),
];

#[test]
fn actual_room_commands() {
    for &(id, branches) in CASES {
        for branch in branches {
            for mode in ["duel", "teams"] { eprintln!("{id} {branch} {mode}"); case(id, branch, mode); }
        }
    }
}

pub(super) fn record(writer: &mut FixtureWriter) {
    for &(id, branches) in CASES {
        for branch in branches {
            for mode in ["duel", "teams"] { writer.push(case(id, branch, mode)); }
        }
    }
}

fn case(id: &str, branch: &str, mode: &str) -> Value {
    let seed = if mode == "duel" { u64::MAX } else { 9007199254740993 };
    let mut g = prepared_game(mode, "102938475610293847561038", seed);
    for seat in 0..g.players.len() {
        deck(&mut g, seat, &["JC125"; 10]);
    }
    let (_, steps) = match id {
        "XQ05" => flame(g, branch),
        "XQ01" | "XG01" => spell_observers(g, id, branch),
        "XQ04" | "XG04" => counter(g, id, branch),
        "XQ02" => ritual(g, branch),
        _ => panic!("unknown fixture {id}"),
    };
    json!({"name":format!("p3b08-{id}-{branch}-{mode}"),"seed":seed.to_string(),"steps":steps,
        "syntheticInitialLayout":true,"postInitialStateInjection":false,"effectCards":[id]})
}

fn act(id: &str, key: &str, target: Option<&str>) -> Action {
    Action { ability_id: Some(key.into()), ..command("activate", id, target) }
}

fn flame(mut g: Game, b: &str) -> Tape {
    let owner = usize::from(b == "otherSeat");
    if b != "self" { field(&mut g, "XQ05", owner, 0); }
    let target = field(&mut g, "JC125", 0, 1);
    let play = held(&mut g, match b { "self" => "XQ05", "nonMage" => "JC125", _ => "XG01" }, 0);
    let again = held(&mut g, "XG01", 0);
    fund(&mut g, 0, "XQ05", 12);
    let (mut r, mut t) = initial(g);
    apply_game(&mut r, &mut t, 0, deploy(&play, Some(0)));
    finish(&mut r, &mut t, false, Some(&target));
    assert_eq!(see(&r, &target).unwrap().exhausted, !matches!(b, "otherSeat" | "nonMage"));
    if b == "limit" {
        priority(&mut r, &mut t, 0);
        apply_game(&mut r, &mut t, 0, deploy(&again, Some(0)));
        attachment_pass_top(&mut r, &mut t);
        assert!(r.pending.is_none() && r.stack.is_empty());
    }
    (r,t)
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
    let (mut r, mut t) = initial(g);
    if b == "ready" { reject(&mut r, &mut t, 0, act(&subject,"blink",None)); }
    apply_game(&mut r, &mut t, 0, command("play", &spell, Some(&subject)));
    finish(&mut r, &mut t, b == "decline", None);
    assert_eq!(r.players[seat].hand.len(), usize::from(!matches!(b,"decline"|"otherSeat"|"ready")));
    (r,t)
}

fn counter(mut g: Game, id: &str, b: &str) -> Tape {
    let enemy = g.players.len() - 1;
    let target = field(&mut g, "JC086", 0, 0);
    let (orig, action) = match b {
        "spell" => ("WM062", command("play", &held(&mut g,"WM062",0), Some(&target))),
        "attachment" => ("WM094", command("play",&held(&mut g,"WM094",0),Some("society:p0"))),
        "handAbility" => ("BQ011",act(&held(&mut g,"BQ011",0),"gamble",None)),
        "reveal" => {
            let src = field(&mut g, "JC125", 0, 0);
            g.regions[0].cards.last_mut().unwrap().face_down = true;
            ("JC125",command("reveal",&src,None))
        }
        _ => ("JC125",deploy(&held(&mut g,"JC125",0),Some(0))),
    };
    fund(&mut g, 0, "WM004", 8);
    fund(&mut g, 0, "WM062", 1);
    fund(&mut g, enemy, id, 4);
    let spell = held(&mut g, id, enemy);
    let other = held(&mut g,"XQ04",0);
    g.players[enemy].society_zone.secrecy = 3;
    if b == "equalEnemy" { g.players[0].society_zone.secrecy = 3; }
    for s in 0..g.players.len() { held(&mut g,"JC125",s); }
    let (mut r, mut t) = initial(g);
    apply_game(&mut r,&mut t,0,action);
    let stack = r.stack[0].id.clone();
    priority(&mut r,&mut t,enemy);
    let a = command("play",&spell,Some(&stack));
    if b == "handAbility" { reject(&mut r,&mut t,enemy,a); return (r,t); }
    apply_game(&mut r,&mut t,enemy,a);
    if b == "gone" {
        priority(&mut r,&mut t,0);
        apply_game(&mut r,&mut t,0,command("play",&other,Some(&stack)));
    }
    finish(&mut r,&mut t,false,None);
    assert_eq!(r.players[0].graveyard.iter().any(|c|c.definition==orig),b!="equalEnemy");
    (r,t)
}

fn ritual(mut g: Game, b: &str) -> Tape {
    let enemy = g.players.len()-1;
    if b == "owners" {
        grave(&mut g,"WM004",enemy);
        let foreign = g.make_card("WM001",0);
        g.players[enemy].graveyard.push(foreign);
    }
    g.regions[0].influence[0] = 1;
    let spell=held(&mut g,"XQ02",0);
    fund(&mut g,0,"XQ02",3);
    let (mut r,mut t)=initial(g);
    apply_game(&mut r,&mut t,0,command("play",&spell,Some(&format!("p{enemy}"))));
    pick(&mut r,&mut t,"repressPlayer","p0");
    settle(&mut r,&mut t);
    assert!(r.players[0].deck.iter().any(|c|c.definition=="XQ02"));
    assert!(r.players[enemy].graveyard.is_empty());
    assert_eq!(r.players[0].deck.iter().any(|c|c.definition=="WM001"),b=="owners");
    assert_eq!(r.players[enemy].deck.iter().any(|c|c.definition=="WM004"),b=="owners");
    (r,t)
}
