//! Restored room commands from the same pinned duel and team seeds as batch 02.
use super::{
    dreamwalker::{attach, command, next_window, pick, see},
    next20::{choose, deck, field, fund, grave, held, initial, pass, reject, settle, until},
    *,
};

const CASES: &[(&str, &[&str])] = &[
    ("XQ51", &["truce"]),
    ("JZ75", &["ready", "exhausted"]),
    ("WM065", &["three-one", "zero-one", "tie", "empty"]),
    ("DQWM005", &["renown", "win-first"]),
];

pub(super) fn record(writer: &mut FixtureWriter) {
    for mode in ["duel", "teams"] {
        for &(id, branches) in CASES {
            for branch in branches { writer.push(case(id, branch, mode)); }
        }
    }
}

fn case(id: &str, branch: &str, mode: &str) -> Value {
    let seed = if mode == "duel" { u64::MAX } else { 9_007_199_254_740_993 };
    let mut g = prepared_game(mode, "102938475610293847561031", seed);
    let enemy = g.players.len() / 2;
    for s in 0..g.players.len() { deck(&mut g, s, &["JC125"; 8]); }
    let steps = match id {
        "XQ51" => {
            fund(&mut g, 0, "JC125", 2);
            let id = held(&mut g, id, 0);
            let (mut r, mut t) = initial(g);
            apply_game(&mut r, &mut t, 0, Action { region: Some(0), ..command("deploy", &id, None) });
            pick(&mut r, &mut t, "trigger", "accept");
            next_window(&mut r, &mut t, |w| matches!(w, Window::After(0, 0)));
            pass(&mut r, &mut t);
            while r.window == Some(Window::After(0, 0)) { pass(&mut r, &mut t); }
            assert_eq!(r.window, Some(Window::Before(0, 2)));
            t
        }
        "JZ75" => {
            g.regions[0].card = g.make_card("DQJC108", 0);
            g.regions[1].card = g.make_card("DQJC107", 0);
            let mut r; let mut t;
            if branch == "ready" {
                fund(&mut g, 0, "JC125", 1);
                let src = held(&mut g, id, 0);
                (r,t) = initial(g);
                reject(&mut r, &mut t, 0, Action { region: Some(1), ..command("play", &src, None) });
                apply_game(&mut r, &mut t, 0, Action { region: Some(0), ..command("play", &src, None) });
            } else {
                let host = g.regions[0].card.id.clone();
                attach(&mut g, id, &host, 0);
                g.attachments.last_mut().unwrap().card.exhausted = true;
                (r,t) = initial(g);
            }
            next_window(&mut r, &mut t, |w| matches!(w, Window::Before(0, _)));
            assert_eq!(r.window, Some(Window::Before(0, usize::from(branch == "ready"))));
            t
        }
        "WM065" => {
            fund(&mut g, 0, "JZ62", 2);
            let src = field(&mut g, id, 0, 0);
            g.regions[0].cards[0].face_down = true;
            if branch != "empty" { field(&mut g, "JC003", enemy, 0); }
            let mine = match branch { "three-one" => 3, "tie" => 1, _ => 0 };
            for _ in 0..mine { field(&mut g, "JC003", 0, 0); }
            let (mut r, mut t) = initial(g);
            apply_game(&mut r, &mut t, 0, command("reveal", &src, None));
            pick(&mut r, &mut t, "trigger", "accept");
            next_window(&mut r, &mut t, |w| matches!(w, Window::After(0, 0)));
            if branch == "three-one" {
                let p = r.pending.as_ref().unwrap();
                assert_eq!(p.seat, enemy);
                assert_eq!(p.choice.options.len(), 1);
            } else { assert!(r.pending.is_none()); }
            t
        }
        "DQWM005" => {
            g.regions[0].card = g.make_card(id, 0);
            let original = g.regions[0].card.id.clone();
            field(&mut g, "XQ51", 0, 0);
            field(&mut g, "JC002", 0, 0);
            if branch == "win-first" { g.regions[0].influence[0] = 7; }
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
                assert_eq!(r.regions[0].influence, [0,0]);
            }
            t
        }
        _ => panic!("{id}"),
    };
    json!({"name":format!("p3b03-{id}-{branch}-{mode}"),"seed":seed.to_string(),"steps":steps,"syntheticInitialLayout":true})
}

#[test]
fn command_branches() {
    for mode in ["duel", "teams"] {
        for &(id, branches) in CASES {
            for branch in branches { eprintln!("{id} {branch} {mode}"); case(id, branch, mode); }
        }
    }
}
