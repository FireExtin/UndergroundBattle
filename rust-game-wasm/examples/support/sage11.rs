use super::{
    dreamwalker::{command, pick},
    dreamwalker02::deploy,
    next20::{choose, deck, field, fund, held, initial, pass},
    *,
};

pub(super) fn record(writer: &mut FixtureWriter) {
    for mode in ["duel", "teams"] {
        writer.push(borrowed_asset(mode));
    }
    writer.push(terminal_stack());
}

fn borrowed_asset(mode: &str) -> Value {
    let seed = if mode == "duel" { u64::MAX } else { 9007199254740993 };
    let mut g = prepared_game(mode, "102938475610293847561041", seed);
    let owner = g.capacity() / 2;
    g.window = Some(Window::Action(1));
    g.first_team = 1;
    g.active_team = 1;
    g.priority_team = 1;
    deck(&mut g, 0, &[]);
    fund(&mut g, owner, "JC125", 2);
    fund(&mut g, 0, "JC125", 1);
    let spy = held(&mut g, "WM076", owner);
    let fate = held(&mut g, "WM084", 0);
    let (mut r, mut t) = initial(g);
    apply_game(&mut r, &mut t, owner, deploy(&spy, Some(0)));
    pick(&mut r, &mut t, "trigger", "p0");
    while !r.stack.is_empty() { pass(&mut r, &mut t); }
    while !r.legal_actions(0).iter().any(|a| a.action.card_id.as_ref() == Some(&fate) && a.action.kind == "play") {
        pass(&mut r, &mut t);
    }
    apply_game(&mut r, &mut t, 0, command("play", &fate, None));
    pick(&mut r, &mut t, "seatModes", "1");
    let mut asset = None;
    while !r.players[0].eliminated {
        if let Some(card) = r.players[0].assets.iter().find(|c| c.owner == owner) {
            asset = Some((card.id.clone(), card.exhausted));
        }
        if let Some(p) = &r.pending {
            let selected = p.choice.options.first().map(|o| o.id.clone()).into_iter().collect();
            choose(&mut r, &mut t, selected);
        } else {
            pass(&mut r, &mut t);
        }
    }
    let (id, exhausted) = asset.unwrap();
    let returned = r.players[owner].assets.iter().find(|c| c.id == id).unwrap();
    assert_eq!((&returned.definition, returned.controller, returned.exhausted), (&"WM076".to_string(), owner, exhausted));
    json!({"name":format!("p3b11-wm084-elimination-{mode}"),"seed":seed.to_string(),"steps":t,"syntheticInitialLayout":true,"postInitialStateInjection":false})
}

fn terminal_stack() -> Value {
    let mut g = prepared_game("duel", "102938475610293847561042", u64::MAX);
    g.window = Some(Window::Action(1));
    g.active_team = 1;
    g.priority_team = 1;
    g.players[0].society_zone.secrecy = 1;
    deck(&mut g, 0, &[]);
    fund(&mut g, 1, "JC002", 5);
    let construct = held(&mut g, "LC18", 1);
    let mutant = field(&mut g, "WM067", 0, 0);
    let host = field(&mut g, "LC24", 1, 0);
    let (mut r, mut t) = initial(g);
    apply_game(&mut r, &mut t, 1, deploy(&construct, Some(0)));
    super::dreamwalker02::priority(&mut r, &mut t, 0);
    apply_game(&mut r, &mut t, 0, Action {
        ability_id: Some("seal".into()), ..command("activate", &mutant, Some(&host))
    });
    pick(&mut r, &mut t, "hostReadiness", "exhaust");
    assert!(r.players[0].eliminated);
    assert_eq!(r.status, "finished");
    let card = r.stack[0].card.as_ref().unwrap();
    assert_eq!((card.definition.as_str(), card.owner), ("LC18", 1));
    json!({"name":"p3b11-lc18-terminal-stack-duel","seed":u64::MAX.to_string(),"steps":t,"syntheticInitialLayout":true,"postInitialStateInjection":false})
}

#[test]
fn owner_keeps_cards_after_elimination() {
    borrowed_asset("duel");
    borrowed_asset("teams");
    terminal_stack();
}
