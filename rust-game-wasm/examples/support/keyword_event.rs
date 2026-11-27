//! Fixed public-card layouts. Every command consumes the preceding Room receipt's restored state.
use super::{
    next20::{choose, deck, field, fund, held, initial, pass, reject, settle, until},
    *,
};

fn result(name: &str, mode: &str, steps: Vec<Value>) -> Value {
    let seed = if mode == "teams" {
        9007199254740993
    } else {
        u64::MAX
    };
    json!({"name":format!("p3-{name}-{mode}"),"seed":seed.to_string(),"steps":steps,"syntheticInitialLayout":true})
}
fn layout(mode: &str) -> Game {
    let seed = if mode == "teams" {
        9007199254740993
    } else {
        u64::MAX
    };
    prepared_game(mode, "1234567890abcdef12345678", seed)
}
fn resolve_without_choice(room: &mut RoomEnvelope, steps: &mut Vec<Value>) {
    while !room.stack.is_empty() {
        assert!(room.pending.is_none());
        attachment_pass_top(room, steps);
    }
    assert!(room.pending.is_none());
}
fn accept(room: &mut RoomEnvelope, steps: &mut Vec<Value>, name: &str) {
    until(room, steps, "trigger");
    assert!(room.pending.as_ref().unwrap().choice.title.contains(name));
    choose(room, steps, vec!["accept".into()]);
}

pub(super) fn record(writer: &mut FixtureWriter) {
    for mode in ["duel", "teams"] {
        for window in [Window::Action(0), Window::Action(1), Window::Prepare] {
            writer.push(reveal(mode, window, if mode == "teams" { 3 } else { 1 }));
        }
        if mode == "teams" {
            writer.push(reveal(mode, Window::Prepare, 1));
            writer.push(reveal(mode, Window::Action(0), 2));
        }
        writer.push(mystic(mode));
        writer.push(host(mode));
        for vacant in [false, true] {
            writer.push(departed(mode, vacant));
        }
        for branch in ["own", "self", "enemy", "empty"] {
            writer.push(entry(mode, branch));
        }
        if mode == "teams" {
            writer.push(entry(mode, "teammate"));
        }
        for friendly in [true, false] {
            writer.push(seal(mode, friendly));
        }
    }
}

fn reveal(mode: &str, window: Window, seat: usize) -> Value {
    let mut g = layout(mode);
    field(&mut g, "CQ30", 0, 1);
    let hidden = field(&mut g, "JC125", seat, 2);
    g.regions[2].cards.last_mut().unwrap().face_down = true;
    let team = g.team(seat);
    let allowed = team == 0 || window == Window::Action(team);
    let name = format!("CQ30-{window:?}-seat{seat}");
    g.window = Some(window);
    g.priority_team = team;
    let (mut room, mut steps) = initial(g);
    let action = Action {
        card_id: Some(hidden.clone()),
        ..Action::new("reveal")
    };
    assert_eq!(
        room.legal_actions(seat).iter().any(|a| a.action == action),
        allowed
    );
    if allowed {
        apply_game(&mut room, &mut steps, seat, action);
        resolve_without_choice(&mut room, &mut steps);
        assert!(room.regions[2]
            .cards
            .iter()
            .any(|c| c.definition == "JC125" && !c.face_down));
    } else {
        reject(&mut room, &mut steps, seat, action);
        assert_eq!(
            steps.last().unwrap()["transition"]["errorMessage"],
            "此暗藏者只能在本队的行动步骤付费翻面"
        );
    }
    result(&name, mode, steps)
}

fn mystic(mode: &str) -> Value {
    let mut g = layout(mode);
    let source = held(&mut g, "BQ090", 0);
    fund(&mut g, 0, "JC125", 2);
    let shown = (0..g.players.len())
        .map(|seat| held(&mut g, if seat == 0 { "CQ30" } else { "JC125" }, seat))
        .collect::<Vec<_>>();
    let (mut room, mut steps) = initial(g);
    apply_game(
        &mut room,
        &mut steps,
        0,
        Action {
            card_id: Some(source),
            ability_id: Some("import20-bq090-hand-contest".into()),
            ..Action::new("activate")
        },
    );
    for _ in &shown {
        until(&mut room, &mut steps, "mystic-commit");
        let seat = room.pending.as_ref().unwrap().seat;
        choose(&mut room, &mut steps, vec![shown[seat].clone()]);
    }
    settle(&mut room, &mut steps);
    assert_eq!(
        room.mystic_history
            .last()
            .unwrap()
            .shown
            .iter()
            .find(|s| s.seat == 0)
            .unwrap()
            .value,
        6
    );
    result("CQ30-mystic", mode, steps)
}

fn host(mode: &str) -> Value {
    let mut g = layout(mode);
    let host = field(&mut g, "JZ60", 0, 0);
    field(&mut g, "JZ64", 0, 1);
    if mode == "teams" {
        field(&mut g, "JZ64", 2, 0);
    }
    deck(&mut g, 0, &["JC125", "JC046"]);
    fund(&mut g, 0, "JC102", 4);
    let bolts = [held(&mut g, "JC102", 0), held(&mut g, "JC102", 0)];
    let (mut room, mut steps) = initial(g);
    let hit = |spell: &str, target: &str| Action {
        card_id: Some(spell.into()),
        target_id: Some(target.into()),
        ..Action::new("play")
    };
    apply_game(&mut room, &mut steps, 0, hit(&bolts[0], &host));
    accept(&mut room, &mut steps, "失控宿主");
    accept(&mut room, &mut steps, "幽灵鲸");
    resolve_without_choice(&mut room, &mut steps);
    assert!(room.players[0]
        .graveyard
        .iter()
        .any(|c| c.definition == "JZ60"));
    assert_eq!(room.players[0].hand.last().unwrap().definition, "JC046");
    let token = room.regions[0]
        .cards
        .iter()
        .find(|c| c.definition == "TK005")
        .unwrap();
    assert_eq!(
        (
            token.owner,
            token.controller,
            &token.generated.as_ref().unwrap().birth_instance
        ),
        (0, 0, &token.id)
    );
    assert_eq!(room.spirit_protected(token), mode == "duel");
    let action = hit(&bolts[1], &token.id);
    apply_game(&mut room, &mut steps, 0, action);
    resolve_without_choice(&mut room, &mut steps);
    assert_eq!(
        room.regions[0]
            .cards
            .iter()
            .any(|c| c.definition == "TK005"),
        mode == "duel"
    );
    assert!(!room.players[0]
        .graveyard
        .iter()
        .any(|c| c.definition == "TK005"));
    result("JZ60-TK005-JZ64", mode, steps)
}

fn departed(mode: &str, vacant: bool) -> Value {
    let mut g = layout(mode);
    let host = field(&mut g, "JZ60", 0, 0);
    let original = g.regions[0].card.id.clone();
    let enemy = g.players.len() / 2;
    if vacant {
        g.world.clear();
    }
    // The combat allocation kills the host while scoring is already in the queue.
    g.effects.push_back(Effect::Damage {
        seat: enemy,
        region: 0,
        amount: 1,
        wound_sources: vec![],
    });
    g.effects.push_back(Effect::Score {
        seat: enemy,
        region: 0,
    });
    let (mut room, mut steps) = initial(g);
    pass(&mut room, &mut steps);
    let choice = room.pending.as_ref().unwrap();
    assert_eq!(choice.choice.kind, "damage");
    let action = Action {
        choice_id: Some(choice.choice.id.clone()),
        allocations: Some(BTreeMap::from([(host, 1)])),
        ..Action::new("choose")
    };
    apply_game(&mut room, &mut steps, enemy, action);
    accept(&mut room, &mut steps, "失控宿主");
    assert_eq!(room.regions[0].vacant, vacant);
    if !vacant {
        assert_ne!(room.regions[0].card.id, original);
    }
    settle(&mut room, &mut steps);
    assert!(room
        .regions
        .iter()
        .all(|r| r.cards.iter().all(|c| c.definition != "TK005")));
    result(
        if vacant {
            "JZ60-vacant"
        } else {
            "JZ60-replaced"
        },
        mode,
        steps,
    )
}

fn entry(mode: &str, branch: &str) -> Value {
    let mut g = layout(mode);
    let seat = match branch {
        "teammate" => 1,
        "enemy" => g.players.len() / 2,
        _ => 0,
    };
    if branch != "self" {
        field(&mut g, "JZ64", 0, 1);
    }
    let card = if branch == "self" { "JZ64" } else { "CQ30" };
    let id = held(&mut g, card, seat);
    fund(&mut g, seat, "JZ60", 5);
    deck(
        &mut g,
        0,
        if branch == "empty" {
            &[]
        } else {
            &["JC125", "JC046"]
        },
    );
    let team = g.team(seat);
    g.window = Some(Window::Action(team));
    g.active_team = team;
    g.priority_team = team;
    let (mut room, mut steps) = initial(g);
    apply_game(
        &mut room,
        &mut steps,
        seat,
        Action {
            card_id: Some(id),
            region: Some(2),
            ..Action::new("deploy")
        },
    );
    if matches!(branch, "own" | "empty") {
        accept(&mut room, &mut steps, "幽灵鲸");
    }
    resolve_without_choice(&mut room, &mut steps);
    assert_eq!(
        room.players[0]
            .hand
            .iter()
            .map(|c| c.definition.as_str())
            .collect::<Vec<_>>(),
        if branch == "own" {
            vec!["JC046"]
        } else {
            vec![]
        }
    );
    assert!(!room.players[0].eliminated);
    result(&format!("JZ64-entry-{branch}"), mode, steps)
}

fn seal(mode: &str, friendly: bool) -> Value {
    let mut g = layout(mode);
    let seat = if friendly { 0 } else { g.players.len() / 2 };
    let team = g.team(seat);
    g.window = Some(Window::Action(team));
    g.active_team = team;
    g.priority_team = team;
    field(&mut g, "JZ64", 0, 1);
    let source = field(&mut g, "XQ40", seat, 2);
    let card = held(&mut g, "JZ64", seat);
    fund(&mut g, seat, "XQ40", 2);
    deck(&mut g, seat, &["JC125", "JC102", "JC046"]);
    let (mut room, mut steps) = initial(g);
    apply_game(
        &mut room,
        &mut steps,
        seat,
        Action {
            card_id: Some(source.clone()),
            ability_id: Some("draw-hand-seal".into()),
            target_id: Some(source),
            ..Action::new("activate")
        },
    );
    until(&mut room, &mut steps, "handSeal");
    choose(&mut room, &mut steps, vec![card]);
    if friendly {
        accept(&mut room, &mut steps, "幽灵鲸");
    }
    resolve_without_choice(&mut room, &mut steps);
    assert_eq!(room.sealed_cards.last().unwrap().card.definition, "JZ64");
    assert_eq!(room.players[seat].deck.len(), if friendly { 1 } else { 2 });
    assert_eq!(
        room.players[seat]
            .hand
            .iter()
            .map(|c| c.definition.as_str())
            .collect::<Vec<_>>(),
        if friendly {
            vec!["JC125", "JC046"]
        } else {
            vec!["JC125"]
        }
    );
    result(
        if friendly {
            "JZ64-seal-own"
        } else {
            "JZ64-seal-enemy"
        },
        mode,
        steps,
    )
}
