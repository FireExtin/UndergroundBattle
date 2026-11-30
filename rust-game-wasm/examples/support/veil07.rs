use super::{
    dreamwalker::{command, see},
    next20::{deck, field, fund, held, initial, settle},
    *,
};

type Tape = (RoomEnvelope, Vec<Value>);

pub(super) fn record(writer: &mut FixtureWriter) {
    for mode in ["duel", "teams"] {
        writer.push(case("WM062", "locked", mode));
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
