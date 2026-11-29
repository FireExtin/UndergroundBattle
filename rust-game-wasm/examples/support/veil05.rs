use super::{
    dreamwalker::{command, pick, see},
    next20::{choose, deck, field, fund, held, initial, pass, reject, settle, until},
    *,
};

const CASES: &[(&str, &[&str])] = &[
    ("CQ34", &["show", "inspect", "sun"]),
    ("JC122", &["hidden", "character", "response"]),
    ("JC123", &["hidden", "character", "response"]),
];

pub(super) fn record(writer: &mut FixtureWriter) {
    for mode in ["duel", "teams"] {
        for &(id, branches) in CASES {
            for &branch in branches {
                writer.push(case(id, branch, mode));
            }
        }
    }
}

fn act(src: &str, key: &str, target: Option<&str>) -> Action {
    Action { ability_id: Some(key.into()), ..command("activate", src, target) }
}

fn hidden(g: &mut Game, def: &str, seat: usize, region: usize) -> String {
    let id = field(g, def, seat, region);
    g.regions[region].cards.last_mut().unwrap().face_down = true;
    id
}

fn inspect(r: &mut RoomEnvelope, t: &mut Vec<Value>, ids: &[String]) {
    until(r, t, "inspect");
    let actor = r.pending.as_ref().unwrap().seat;
    for seat in 0..r.players.len() {
        let prompt = r.game.view(seat).pending_choice;
        if seat == actor {
            assert_eq!(prompt.unwrap().preview_cards.iter().map(|c| &c.instance_id).collect::<Vec<_>>(), ids.iter().collect::<Vec<_>>());
        } else {
            assert!(prompt.is_none());
        }
    }
    choose(r, t, vec![]);
}

fn case(id: &str, branch: &str, mode: &str) -> Value {
    let seed = if mode == "duel" { u64::MAX } else { 9007199254740993 };
    let mut g = prepared_game(mode, "102938475610293847561035", seed);
    let enemy = g.players.len()-1;
    for seat in 0..g.players.len() { deck(&mut g, seat, &["JC125"; 8]); }
    let (mut r, mut t) = match id {
        "CQ34" if branch == "show" => {
            let src = hidden(&mut g, id, 0, 0);
            fund(&mut g, 0, "JC125", 3);
            for seat in 0..g.players.len() { held(&mut g, "JC125", seat); }
            let (mut r, mut t) = initial(g);
            apply_game(&mut r, &mut t, 0, command("reveal", &src, None));
            pick(&mut r, &mut t, "trigger", "accept");
            for _ in 0..r.players.len() {
                until(&mut r, &mut t, "mystic-commit");
                let id = r.pending.as_ref().unwrap().choice.options[0].id.clone();
                choose(&mut r, &mut t, vec![id]);
            }
            let shown = &r.mystic_history.last().unwrap().shown;
            assert_eq!(shown[0].value, 2);
            assert!(shown[1..].iter().all(|s| s.value == 0));
            (r,t)
        }
        "CQ34" => {
            let src = field(&mut g, id, 0, 0);
            g.players[0].society_zone.secrecy = u32::from(branch == "inspect");
            let hand = held(&mut g, "JC122", enemy);
            let top = g.players[enemy].deck[0].id.clone();
            g.window = Some(Window::End);
            let (mut r, mut t) = initial(g);
            if branch == "inspect" {
                pick(&mut r, &mut t, "jc035-preparation-order", &src);
                pick(&mut r, &mut t, "prepare-target", &format!("p{enemy}"));
                inspect(&mut r, &mut t, &[hand]);
                inspect(&mut r, &mut t, &[top]);
            } else {
                while !matches!(r.window,Some(Window::Prepare)) {
                    assert!(r.pending.is_none());
                    pass(&mut r, &mut t);
                }
            }
            (r,t)
        }
        "JC122" | "JC123" => {
            let src = field(&mut g, id, 0, 0);
            fund(&mut g, 0, "JC125", 2);
            let target = if branch == "character" {
                field(&mut g, "JC122", enemy, 1)
            } else { hidden(&mut g, "JC125", enemy, 1) };
            let (mut r, mut t) = initial(g);
            apply_game(&mut r, &mut t, 0, act(&src, "lock", Some(&target)));
            if branch == "response" {
                while r.priority_team != r.team(enemy) { pass(&mut r, &mut t); }
                apply_game(&mut r, &mut t, enemy, command("reveal",&target,None));
                settle(&mut r, &mut t);
                assert!(r.regions[1].cards.iter().all(|c| c.lock_markers == 0));
            } else {
                settle(&mut r, &mut t);
                let c = see(&r, &target).unwrap();
                assert_eq!(c.lock_markers, 1);
                if id=="JC123" { assert_eq!(r.current_icons(c,1).influence, 0); }
                if id=="JC122" && branch=="hidden" {
                    reject(&mut r, &mut t, enemy, command("reveal", &target,None));
                }
            }
            (r,t)
        }
        _ => panic!("{id}"),
    };
    settle(&mut r, &mut t);
    json!({"name":format!("p3b05-{id}-{branch}-{mode}"),"seed":seed.to_string(),"steps":t,"syntheticInitialLayout":true})
}

#[test]
fn batch_cases() {
    for &(id, branches) in CASES {
        for branch in branches { for mode in ["duel", "teams"] { case(id, branch, mode); } }
    }
}
