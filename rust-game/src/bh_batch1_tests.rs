use crate::{catalog, model::*, unit_support::*};

fn top(g: &mut Game) {
    for _ in 0..32 {
        if g.pending.is_some() || g.stack.is_empty() {
            return;
        }
        crate::jc029_tests::pass_top(g);
    }
    panic!("stack did not settle");
}

#[test]
fn bh04_terminates_stack_attachment_and_forecasts_two() {
    assert_current_serial_catalog();
    let d = catalog::card("BH04");
    assert!(d.supported && d.cost == 2 && d.color == "黄" && d.magic == "星辰");
    let mut g = game();
    fund(&mut g, 0, "JC001", 2);
    fund(&mut g, 2, "JC073", 4);
    let host = field(&mut g, "JC125", 2);
    let att = held(&mut g, "JC073", 2);
    let counter = held(&mut g, "BH04", 0);
    g.begin_window(Window::Action(1));
    act(
        &mut g,
        2,
        Action {
            card_id: Some(att),
            target_id: Some(host.clone()),
            ..Action::new("play")
        },
    );
    let stack_att = g.stack.last().unwrap().id.clone();
    // Pass priority from team 1 (seats 2 & 3) so team 0 (seat 0) can respond with BH04.
    pass(&mut g);
    pass(&mut g);
    act(
        &mut g,
        0,
        Action {
            card_id: Some(counter),
            ability_id: Some("counter".into()),
            target_id: Some(stack_att),
            ..Action::new("play")
        },
    );
    top(&mut g);
    let p = g.pending.clone().expect("BH04 forecast 2 pending");
    assert_eq!(p.choice.kind, "investigation");
    let ids: Vec<String> = p.choice.options.iter().map(|o| o.id.clone()).collect();
    assert_eq!(ids.len(), 2);
    act(
        &mut g,
        0,
        Action {
            choice_id: Some(p.choice.id),
            top: Some(ids),
            bottom: Some(vec![]),
            ..Action::new("choose")
        },
    );
    top(&mut g);
    assert!(g.attachments.is_empty(), "terminated attachment must not attach");
    assert!(g.players[2].graveyard.iter().any(|c| c.definition == "JC073"));
    restore(&mut g);
}

#[test]
fn bh07_boxer_has_public_renown_and_fast_black_combat_pump() {
    let mut g = game();
    fund(&mut g, 0, "JC014", 1);
    let boxer = field(&mut g, "BH07", 0);
    let c = g.board(&boxer).unwrap().1;
    assert!(g.current_public(c, 0));
    assert!(g.has_renown(c));
    assert_eq!(g.current_icons(c, 0).combat, 1);
    act(
        &mut g,
        0,
        Action {
            card_id: Some(boxer.clone()),
            ability_id: Some("pump".into()),
            ..Action::new("activate")
        },
    );
    top(&mut g);
    assert_eq!(g.current_icons(g.board(&boxer).unwrap().1, 0).combat, 2);
    restore(&mut g);
}

#[test]
fn bh18_mutated_alligator_turtle_icons_cannot_be_equipped_and_blood_lurk() {
    let mut g = game();
    let turtle = field(&mut g, "BH18", 0);
    let base = g.current_icons(g.board(&turtle).unwrap().1, 0);
    assert_eq!((base.investigation, base.combat, base.influence), (0, 2, 0));
    // Add a friendly vampire in same region -> gains +1 permanent inv and +1 permanent inf.
    field(&mut g, "JC029", 0);
    let boosted = g.current_icons(g.board(&turtle).unwrap().1, 0);
    assert_eq!((boosted.investigation, boosted.combat, boosted.influence), (1, 2, 1));
    // Cannot be equipped by equipment attachment (JC073).
    fund(&mut g, 0, "JC073", 2);
    let equip = held(&mut g, "JC073", 0);
    reject(
        &mut g,
        0,
        Action {
            card_id: Some(equip),
            target_id: Some(turtle.clone()),
            ..Action::new("play")
        },
    );
    // Discard a card named 鲜血 (XQ14) to lurk (hideUntilPrepare).
    let blood = held(&mut g, "XQ14", 0);
    act(
        &mut g,
        0,
        Action {
            card_id: Some(turtle.clone()),
            ability_id: Some("lurk".into()),
            cost_selected: Some(vec![blood]),
            ..Action::new("activate")
        },
    );
    top(&mut g);
    assert!(g.regions[0].cards.iter().any(|c| c.definition == "BH18" && c.face_down && c.reveal_at_prepare));
    restore(&mut g);
}

#[test]
fn bh25_fated_danger_rejects_core_host_wounds_host_and_draws_on_destroyed_region() {
    let mut g = game();
    fund(&mut g, 0, "JC042", 2);
    let core = crate::unit_support::field_core(&mut g, "BQ046", 2);
    let normal = field(&mut g, "JC125", 2);
    let danger = held(&mut g, "BH25", 0);
    // Reject attaching to core character.
    reject(
        &mut g,
        0,
        Action {
            card_id: Some(danger.clone()),
            target_id: Some(core),
            ..Action::new("play")
        },
    );
    // Attach to non-core character cleanly.
    act(
        &mut g,
        0,
        Action {
            card_id: Some(danger),
            target_id: Some(normal.clone()),
            ..Action::new("play")
        },
    );
    top(&mut g);
    assert_eq!(g.attachments.len(), 1);
    g.regions[0].destroyed = true;
    let hand_before = g.players[0].hand.len();
    g.effect(Effect::NextTurn).unwrap();
    g.drive().unwrap();
    while let Some(p) = g.pending.clone() {
        let opt = p.choice.options[0].id.clone();
        choose(&mut g, vec![opt]);
    }
    top(&mut g);
    assert!(g.board(&normal).is_none());
    assert_eq!(g.players[0].hand.len(), hand_before + 1);
    restore(&mut g);
}

#[test]
fn bh46_thought_jellyfish_spirit_reveal_seals_deck_top_and_gambits() {
    let mut g = game();
    let jelly = field(&mut g, "BH46", 0);
    assert!(g.current_spirit(g.board(&jelly).unwrap().1));
    assert!(g.hide_in_place(&jelly));
    let hidden = g.regions[0].cards.iter().find(|c| c.definition == "BH46" && c.face_down).unwrap().id.clone();
    fund(&mut g, 0, "JC098", 4);
    let deck_before = g.players[0].deck.len();
    act(
        &mut g,
        0,
        Action {
            card_id: Some(hidden),
            ..Action::new("reveal")
        },
    );
    top(&mut g);
    // Optional reveal trigger -> accept.
    if let Some(p) = &g.pending {
        let opt = p.choice.options[0].id.clone();
        choose(&mut g, vec![opt]);
        top(&mut g);
    }
    assert_eq!(g.players[0].deck.len(), deck_before - 1);
    assert_eq!(g.sealed_cards.len(), 1);
    // Hand mystic gambit 2.
    let in_hand = held(&mut g, "BH46", 0);
    assert!(g.legal_actions(0).iter().any(|a| a.action.kind == "activate"
        && a.action.card_id.as_deref() == Some(&in_hand)
        && a.action.ability_id.as_deref() == Some("gambit")));
    restore(&mut g);
}
