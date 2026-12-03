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
    ("XG36", &["wild", "mountain", "destroyed", "both", "city", "show"]),
    ("DQWM001", &["reduce", "decline", "win"]),
];

pub(super) fn record(writer: &mut FixtureWriter) {
    visit(|tape| writer.push(tape));
}

fn visit(mut save: impl FnMut(Value)) {
    for mode in ["duel", "teams"] {
        let seed = if mode == "duel" { u64::MAX } else { 9007199254740993 };
        for &(id, branches) in CASES {
            for &branch in branches {
                let mut g = prepared_game(mode, "102938475610293847561045", seed);
                for seat in 0..g.capacity() { deck(&mut g, seat, &["JC125"; 8]); }
                let (_, steps) = match (id, branch) {
                    (_, "show") => shown(g, id),
                    ("XQ28", _) => practice(g, branch),
                    ("XG36", _) => hunter(g, branch),
                    ("DQWM001", _) => wuling(g, branch),
                    _ => panic!("{id}"),
                };
                save(json!({"name":format!("p3b12-{id}-{branch}-{mode}"),"seed":seed.to_string(),"steps":steps,
                    "effectCards":[id],"syntheticInitialLayout":true,"postInitialStateInjection":false}));
            }
        }
    }
}

#[test]
fn printed_cards() { visit(drop); }

fn shown(mut g: Game, id: &str) -> Tape {
    fund(&mut g, 0, "JC125", 1);
    let spell = held(&mut g, "WM083", 0);
    let c = held(&mut g, id, 0);
    for seat in 1..g.capacity() { held(&mut g, "JC125", seat); }
    let (mut r, mut t) = initial(g);
    reject(&mut r, &mut t, 0, command("asset", &c, None));
    apply_game(&mut r, &mut t, 0, command("play", &spell, None));
    finish(&mut r, &mut t, false, None);
    assert_eq!(r.mystic_history.last().unwrap().shown[0].value, if id == "XG36" { 3 } else { 6 });
    (r, t)
}

fn practice(mut g: Game, b: &str) -> Tape {
    fund(&mut g, 0, "JC080", 2);
    let c = held(&mut g, "XQ28", 0);
    let library = deck(&mut g, 0, if b == "attachment" { &["JC125", "LC15", "JC125"] } else { &["JC125"; 3] });
    let (mut r, mut t) = initial(g);
    apply_game(&mut r, &mut t, 0, deploy(&c, Some(0)));
    super::dreamwalker::pick(&mut r, &mut t, "trigger", "accept");
    super::dreamwalker::pick(&mut r, &mut t, "search", if b == "attachment" { &library[1] } else { "" });
    assert_eq!(r.players[0].deck[0].definition, if b == "attachment" { "LC15" } else { "JC125" });
    (r, t)
}

fn hunter(mut g: Game, b: &str) -> Tape {
    fund(&mut g, 0, "JC125", 2);
    let c = held(&mut g, "XG36", 0);
    g.regions[0].card = g.make_card(match b { "wild" | "both" => "DQCQ01", "mountain" => "DQBQ06", _ => "DQJC112" }, 0);
    g.regions[0].destroyed = matches!(b, "destroyed" | "both");
    let (mut r, mut t) = initial(g);
    reject(&mut r, &mut t, 0, Action { region: Some(0), ..command("conceal", &c, None) });
    apply_game(&mut r, &mut t, 0, deploy(&c, Some(0)));
    finish(&mut r, &mut t, false, None);
    assert_eq!(r.current_icons(&r.regions[0].cards[0], 0).investigation, u32::from(b != "city"));
    (r, t)
}

fn wuling(mut g: Game, b: &str) -> Tape {
    let by = g.capacity() / 2 - 1;
    g.regions[0].card = g.make_card("DQWM001", by);
    field(&mut g, "WM077", by, 0);
    for seat in 0..g.capacity() { held(&mut g, "JC125", seat); }
    if b == "win" {
        for _ in 0..(g.win_score()-2)/2 {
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
    assert_eq!(r.team_win_scores, (b != "decline").then_some([base-2, base]));
    assert_eq!(r.winner_team, (b == "win").then_some(0));
    if b != "win" { assert_eq!(r.mystic_history.len(), 1); }
    assert_eq!(r.game.view(0).players[by].score, if b == "win" && by == 0 { base-2 } else { 0 });
    (r,t)
}
