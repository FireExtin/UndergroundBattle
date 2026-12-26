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
fn bh07_boxer_has_public_glory_and_fast_black_combat_pump() {
    let mut g = game();
    fund(&mut g, 0, "JC014", 1);
    let boxer = field(&mut g, "BH07", 0);
    let c = g.board(&boxer).unwrap().1;
    assert!(g.current_public(c, 0));
    assert!(g.has_combat_glory(c));
    assert!(!g.has_renown(c));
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

fn accept(g: &mut Game) {
    choose(g, vec!["accept".into()]);
    top(g);
}

#[test]
fn bh10_and_bh11_observe_only_personal_glory_once_in_the_winning_region() {
    let mut g = game();
    field(&mut g, "BH10", 0);
    field(&mut g, "BH11", 0);
    field(&mut g, "BH11", 1);
    field(&mut g, "BH10", 2);
    crate::jc029_tests::board(&mut g, "BH07", 0, 1);
    g.begin_window(Window::Before(1, 1));
    for _ in 0..4 { pass(&mut g); }
    accept(&mut g);
    assert_eq!(g.regions[1].influence, [1, 0]);
    for _ in 0..2 {
        assert_eq!(g.pending.as_ref().unwrap().seat, 0);
        accept(&mut g);
    }
    assert!(g.pending.is_none());
    assert_eq!(g.regions[1].influence, [2, 0]);
    assert_eq!(g.regions[0].influence, [0, 0]);
    assert_eq!(g.players[0].hand.len(), 1);
    assert!(g.players[1].hand.is_empty());
}

#[test]
fn bh11_two_mind_assets_grant_white_eyes_to_own_glory_including_self() {
    let mut g = game();
    let psychic = field(&mut g, "BH11", 0);
    let partner = crate::jc029_tests::board(&mut g, "BH10", 0, 1);
    let teammate = field(&mut g, "BH07", 1);
    let renown = field(&mut g, "LC05", 0);
    let eyes = |g: &Game, id: &str| {
        let (r, c) = g.board(id).unwrap();
        g.current_icons(c, r).investigation
    };
    assert_eq!(g.defense(g.board(&psychic).unwrap().1, 0), 2);
    fund(&mut g, 0, "BH11", 1);
    assert_eq!(eyes(&g, &psychic), 0);
    fund(&mut g, 0, "BH11", 1);
    assert_eq!((eyes(&g, &psychic), eyes(&g, &partner)), (1, 1));
    assert_eq!((eyes(&g, &teammate), eyes(&g, &renown)), (0, 0));
    g.first_team = 1;
    assert_eq!(eyes(&g, &partner), 0);
}

#[test]
fn bh16_secrecy_enables_barrier_and_drinking_blood_grants_a_black_eye() {
    for secrecy in [0, 1] {
        let mut g = game();
        g.players[0].society_zone.secrecy = secrecy;
        let blood = grave(&mut g, "XQ14", 0);
        let priest = field(&mut g, "BH16", 0);
        g.enter_triggers(0, "BH16", &priest, false);
        g.drive().unwrap();
        let c = g.board(&priest).unwrap().1;
        assert_eq!(g.has_barrier(c), secrecy == 1);
        assert_eq!(g.current_icons(c, 0).investigation, 0);
        if secrecy == 0 {
            assert!(g.pending.is_none());
            continue;
        }
        accept(&mut g);
        choose(&mut g, vec![blood]);
        assert_eq!(g.attachments[0].host_id, priest);
        g.players[0].society_zone.secrecy = 0;
        g.first_team = 1;
        let c = g.board(&priest).unwrap().1;
        assert!(!g.has_barrier(c));
        assert_eq!(g.current_icons(c, 0).investigation, 1);
    }
}

fn underwater(g: &mut Game, mode: &str) {
    fund(g, 0, "JC056", 2);
    let id = held(g, "BH31", 0);
    act(g, 0, Action { card_id: Some(id), option: Some(mode.into()), ..Action::new("play") });
    top(g);
}

fn park_core(g: &mut Game, owner: usize) {
    let card = g.make_core("BQ046", owner);
    g.core_zones.push(crate::core_zone::CoreZone {
        owner, definition: card.definition.clone(), card: Some(card), rest: 0,
    });
}

#[test]
fn bh31_defense_and_barrier_expire_on_the_selected_core() {
    let mut g = game();
    park_core(&mut g, 0);
    let core = g.take_parked_core(0).unwrap();
    g.regions[0].cards.push(core);
    let defense = |g: &Game| {
        let (r, c) = g.field_core(0).unwrap();
        (g.defense(c, r), g.has_barrier(c))
    };
    let base = defense(&g).0;
    underwater(&mut g, "defense");
    assert_eq!(defense(&g), (base + 1, true));
    g.turn += 1;
    assert_eq!(defense(&g), (base, false));
}

#[test]
fn bh31_locks_enemies_in_all_water_regions_including_hidden_cards() {
    let mut g = game();
    g.regions[1].card = g.make_card("DQJC114", 0);
    g.regions[2].card = g.make_card("DQJC116", 0);
    let dry = field(&mut g, "JC125", 2);
    let ally = crate::jc029_tests::board(&mut g, "JC125", 1, 1);
    let enemy = crate::jc029_tests::board(&mut g, "JC125", 2, 1);
    let hidden = g.make_card("BH31", 3);
    g.place_character(hidden, 3, 2, true, false);
    underwater(&mut g, "lock");
    assert_eq!(g.board(&dry).unwrap().1.lock_markers, 0);
    assert_eq!(g.board(&ally).unwrap().1.lock_markers, 0);
    assert_eq!(g.board(&enemy).unwrap().1.lock_markers, 1);
    assert_eq!(g.regions[2].cards[0].lock_markers, 1);
    assert!(g.regions[2].cards[0].face_down);
    assert_eq!(g.players[0].honor, 2);
}

#[test]
fn bh31_contest_boosts_only_the_casters_agency_card_and_always_gains_honor() {
    for (shown, value) in [("JC056", 5), ("JC125", 0)] {
        let mut g = game();
        for seat in 0..4 {
            held(&mut g, if seat == 0 { shown } else { "JC056" }, seat);
        }
        underwater(&mut g, "contest");
        for _ in 0..4 {
            let id = g.pending.as_ref().unwrap().choice.options[0].id.clone();
            choose(&mut g, vec![id]);
        }
        while g.pending.as_ref().is_some_and(|p| p.choice.kind == "mystic-reward") {
            choose(&mut g, vec![]);
        }
        top(&mut g);
        for card in &g.mystic_history.last().unwrap().shown {
            assert_eq!(card.value, if card.seat == 0 { value } else { 2 });
        }
        assert_eq!(g.players[0].honor, 1);
    }
}

#[test]
fn bh59_deploys_at_the_task_and_the_winner_may_take_their_own_core() {
    let task = catalog::card("BH59");
    assert!(task.unique && task.rule_traits.non_asset && catalog::has_kind(task, "task"));
    assert_eq!(task.required_society.as_deref(), Some("修格斯"));
    assert_eq!(task.threshold, Some(3));
    for take in [false, true] {
        let mut g = game();
        park_core(&mut g, 0);
        park_core(&mut g, 2);
        g.shield_core(2);
        g.players[0].society_zone.card = Some(g.make_card("MSBQ02", 0));
        fund(&mut g, 0, "JC125", 4);
        let id = held(&mut g, "BH59", 0);
        act(&mut g, 0, Action { card_id: Some(id), ..Action::new("play") });
        top(&mut g);
        accept(&mut g);
        let r = g.regions.len() - 1;
        assert_eq!(g.field_core(0).unwrap().0, r);
        assert!(g.parked_core(0).is_none());
        g.place_influence(2, r, 3);
        g.drive().unwrap();
        while matches!(g.window, Some(Window::Win(..))) && g.pending.is_none() { pass(&mut g); }
        accept(&mut g);
        assert_eq!(g.players[2].honor, 2);
        assert_eq!(g.players[2].hand.len(), 1);
        choose(&mut g, if take { vec!["accept".into()] } else { vec![] });
        assert_eq!(g.parked_core(2).is_none(), take);
        let core = g.players[2].hand.iter().find(|c| c.chosen_core);
        assert_eq!(core.map(|c| c.shield), take.then_some(0));
    }
}
