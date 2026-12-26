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

fn deck(g: &mut Game, cards: &[&str]) -> Vec<String> {
    g.players[0].deck = cards.iter().map(|id| g.make_card(id, 0)).collect();
    g.players[0].deck.iter().map(|c| c.id.clone()).collect()
}

fn cast(g: &mut Game, id: &str, target: Option<String>) {
    act(g, 0, Action { card_id: Some(id.into()), target_id: target, ..Action::new("play") });
    top(g);
}

fn activate(g: &mut Game, id: &str, ability: &str) {
    act(g, 0, Action { card_id: Some(id.into()), ability_id: Some(ability.into()), ..Action::new("activate") });
}

fn contests(g: &mut Game) {
    while let Some(p) = g.pending.as_ref() {
        match p.choice.kind.as_str() {
            "mystic-reward" => choose(g, vec![]),
            crate::mystic_contest::COMMIT_KIND => {
                let id = p.choice.options[0].id.clone();
                choose(g, vec![id]);
            }
            _ => break,
        }
    }
}

#[test]
fn bh09_top_four_stays_private_and_mills_remainder_with_or_without_glory() {
    for glory in [false, true] {
        let mut g = game();
        let ids = deck(&mut g, &["JC125", "BH04", "JC073", "BH27", "JC125", "BH24"]);
        if glory { field(&mut g, "BH07", 0); } else { field(&mut g, "BH07", 1); }
        fund(&mut g, 0, "JC014", 2);
        let poet = held(&mut g, "BH09", 0);
        act(&mut g, 0, Action { card_id: Some(poet), region: Some(0), ..Action::new("deploy") });
        top(&mut g);
        accept(&mut g);
        let p = g.pending.as_ref().unwrap();
        assert_eq!((p.seat, p.choice.min, p.choice.max), (0, Some(usize::from(!glory)), Some(if glory { 2 } else { 1 })));
        assert_eq!(p.choice.options.iter().map(|o| &o.id).collect::<Vec<_>>(), vec![&ids[0], &ids[2], &ids[3]]);
        let picked = if glory { vec![ids[0].clone(), ids[3].clone()] } else { vec![ids[2].clone()] };
        choose(&mut g, picked.clone());
        assert_eq!(g.players[0].hand.len(), picked.len());
        assert_eq!(g.players[0].graveyard.len(), 4 - picked.len());
        assert_eq!(g.players[0].deck.iter().map(|c| &c.id).collect::<Vec<_>>(), vec![&ids[4], &ids[5]]);
    }
}

#[test]
fn bh12_draws_without_stack_for_winning_covert_host_and_falls_off_on_reveal() {
    let mut g = game();
    fund(&mut g, 0, "JC014", 1);
    let face_up = field(&mut g, "BH07", 0);
    let hidden = g.make_card("BH27", 0);
    g.place_character(hidden, 0, 0, true, false);
    let host = g.regions[0].cards.iter().find(|c| c.face_down).unwrap().id.clone();
    let staff = held(&mut g, "BH12", 0);
    reject(&mut g, 0, Action { card_id: Some(staff.clone()), target_id: Some(face_up), ..Action::new("play") });
    cast(&mut g, &staff, Some(host.clone()));
    g.begin_window(Window::Before(0, 2));
    for _ in 0..4 { pass(&mut g); }
    assert_eq!(g.players[0].hand.len(), 1);
    assert!(g.stack.is_empty() && g.pending.is_none());
    fund(&mut g, 0, "JC056", 2);
    act(&mut g, 0, Action { card_id: Some(host), ..Action::new("reveal") });
    top(&mut g);
    assert!(g.attachments.is_empty());
    assert!(g.players[0].graveyard.iter().any(|c| c.definition == "BH12"));
}

#[test]
fn bh23_declares_distinct_modes_and_spends_exactly_four_time_across_cards() {
    let mut g = game();
    let hugo = field(&mut g, "BH23", 0);
    g.enter_triggers(0, "BH23", &hugo, false);
    assert_eq!(g.board(&hugo).unwrap().1.time_markers, 2);
    g.players[0].society_zone.secrecy = 1;
    let second = crate::jc029_tests::board(&mut g, "BH23", 0, 1);
    g.enter_triggers(0, "BH23", &second, false);
    assert_eq!(g.board(&second).unwrap().1.time_markers, 4);
    // Use a second carrier supplied by normal marker placement rather than a second unique character.
    g.remove_dead(&second, RemovalCause::Sacrifice);
    g.drive().unwrap();
    let carrier = field(&mut g, "BH27", 0);
    g.place_board_markers(&carrier, crate::batch4_markers::MarkerKind::Time, 2);
    let enemy = field(&mut g, "BH27", 2);
    let mut action = Action { card_id: Some(hugo.clone()), ability_id: Some("time-modes".into()),
        selected: Some(vec!["top".into(), "top".into()]), ..Action::new("activate") };
    reject(&mut g, 0, action.clone());
    action.selected = Some(vec!["top".into()]);
    action.cost_selected = Some(vec![format!("{hugo}:0")]);
    reject(&mut g, 0, action);
    activate(&mut g, &hugo, "time-modes");
    assert_eq!(g.pending.as_ref().unwrap().choice.max, Some(2));
    choose(&mut g, vec!["damage".into(), "top".into()]);
    let p = g.pending.as_ref().unwrap();
    assert_eq!((p.choice.min, p.choice.max), (Some(4), Some(4)));
    let payment = p.choice.options.iter().map(|o| o.id.clone()).collect();
    choose(&mut g, payment);
    assert_eq!(g.board(&carrier).unwrap().1.time_markers, 0);
    top(&mut g);
    assert_eq!(g.players[0].deck[0].definition, "BH23");
    assert!(g.board(&hugo).is_none());
    assert_eq!(g.board(&enemy).unwrap().1.damage, 1);
}

#[test]
fn bh24_marks_on_either_outcome_and_destroys_only_on_its_own_win() {
    for win in [false, true] {
        let mut g = game();
        fund(&mut g, 0, "JC042", 2);
        let host = field(&mut g, "BH27", 2);
        for seat in 0..4 {
            held(&mut g, if seat == 0 && win { "BH24" } else if seat >= 2 { "JC056" } else { "JC125" }, seat);
        }
        let spell = held(&mut g, "BH24", 0);
        act(&mut g, 0, Action { card_id: Some(spell), selected: Some(vec![host.clone(), "region:0".into()]), ..Action::new("play") });
        top(&mut g);
        contests(&mut g);
        top(&mut g);
        assert_eq!(g.regions[0].destroyed, win);
        assert_eq!(g.board(&host).unwrap().1.time_markers, 2);
        let shown = g.mystic_history.last().unwrap().shown.iter().find(|c| c.seat == 0).unwrap();
        assert_eq!(shown.value, if win { 5 } else { 0 });
    }
}

#[test]
fn bh27_spends_one_loss_control_wounds_and_draw_is_optional() {
    for draw in [false, true] {
        let mut g = game();
        let sergeant = field(&mut g, "BH27", 0);
        g.players[0].society_zone.loss_control = 2;
        g.effect(Effect::NextTurn).unwrap();
        g.drive().unwrap();
        choose(&mut g, vec![sergeant.clone()]);
        top(&mut g);
        assert_eq!(g.board(&sergeant).unwrap().1.wounds, 1);
        assert_eq!(g.players[0].society_zone.loss_control, 1);
        choose(&mut g, if draw { vec!["draw".into()] } else { vec![] });
        assert_eq!(g.players[0].hand.len(), usize::from(draw));
    }
}

#[test]
fn bh29_observes_own_real_enemy_locks_and_pays_honor_to_invoke_core() {
    let mut g = game();
    g.players[0].society_zone.secrecy = 1;
    let team = field(&mut g, "BH29", 0);
    g.enter_triggers(0, "BH29", &team, false);
    assert_eq!(g.board(&team).unwrap().1.shield, 1);
    let enemy = crate::jc029_tests::board(&mut g, "BH27", 2, 1);
    let ally = field(&mut g, "BH27", 1);
    let lock = crate::batch4_markers::MarkerKind::Lock;
    g.place_markers_as(1, &enemy, lock, 1);
    g.place_markers_as(0, &ally, lock, 1);
    g.place_markers_as(0, &enemy, lock, 0);
    g.drive().unwrap();
    assert!(g.pending.is_none());
    g.place_markers_as(0, &enemy, lock, 2);
    g.drive().unwrap();
    accept(&mut g);
    assert!(g.pending.is_none());
    assert_eq!(g.regions[0].influence[0], 1);
    assert_eq!(g.regions[1].influence[0], 0);
    assert_eq!(g.players[0].honor, 1);
    park_core(&mut g, 0);
    let action = Action { card_id: Some(team.clone()), ability_id: Some("invoke".into()), ..Action::new("activate") };
    reject(&mut g, 0, action.clone());
    g.players[0].honor += 1;
    act(&mut g, 0, action);
    top(&mut g);
    assert_eq!(g.players[0].honor, 0);
    assert_eq!(g.pending.as_ref().unwrap().choice.kind, "investigation");
}

#[test]
fn bh32_secret_plan_sacrifices_before_stack_and_uses_prior_advancement() {
    let mut g = game();
    g.players[0].society_zone.secrecy = 1;
    fund(&mut g, 0, "JC056", 4);
    let plan = held(&mut g, "BH32", 0);
    act(&mut g, 0, Action { card_id: Some(plan), option: Some("secret-plan".into()),
        target_id: Some("society:p0".into()), ..Action::new("play") });
    top(&mut g);
    let plan = g.attachments[0].card.id.clone();
    assert!(g.attachments[0].card.face_down);
    for _ in 0..2 {
        activate(&mut g, &plan, crate::batch4_plans::ADVANCE);
        top(&mut g);
    }
    let ids = deck(&mut g, &["BH23", "BH27", "BH07", "BH24"]);
    act(&mut g, 0, Action { card_id: Some(plan), ability_id: Some("genesis".into()), region: Some(1), ..Action::new("activate") });
    assert!(g.attachments.is_empty());
    assert_eq!(g.players[0].graveyard.last().unwrap().definition, "BH32");
    top(&mut g);
    let p = g.pending.as_ref().unwrap();
    assert_eq!(p.choice.options.iter().map(|o| &o.id).collect::<Vec<_>>(), vec![&ids[1]]);
    choose(&mut g, vec![ids[1].clone()]);
    assert!(g.regions[1].cards.iter().any(|c| c.definition == "BH27"));
    assert_eq!(g.players[0].deck.iter().map(|c| &c.id).collect::<Vec<_>>(), vec![&ids[2], &ids[3], &ids[0]]);
}

#[test]
fn bh36_wards_controlled_attachments_assets_and_stack_and_pays_gambit_cost() {
    let mut g = game();
    let ward = field(&mut g, "BH36", 0);
    fund(&mut g, 0, "JC042", 4);
    fund(&mut g, 2, "JC001", 2);
    let host = field(&mut g, "BH27", 0);
    let attach = held(&mut g, "BH25", 0);
    act(&mut g, 0, Action { card_id: Some(attach), target_id: Some(host), ..Action::new("play") });
    let item = g.stack.last().unwrap().id.clone();
    assert!(!g.can_terminate(g.stack.last().unwrap()));
    let counter = held(&mut g, "BH04", 2);
    pass(&mut g);
    pass(&mut g);
    act(&mut g, 2, Action { card_id: Some(counter), target_id: Some(item), ..Action::new("play") });
    top(&mut g);
    assert_eq!(g.pending.as_ref().unwrap().choice.kind, "investigation");
    resolve_choice(&mut g);
    top(&mut g);
    let attachment = g.attachments[0].card.id.clone();
    assert!(!g.targetable(2, &g.attachments[0].card));
    assert!(!g.targetable(2, &g.players[0].assets[0]));
    assert!(g.targetable(2, g.board(&ward).unwrap().1));
    let gambit = held(&mut g, "BH36", 0);
    activate(&mut g, &gambit, "gambit");
    choose(&mut g, vec![attachment.clone()]);
    assert!(g.attachments[0].card.exhausted);
    assert!(g.players[0].graveyard.iter().any(|c| c.definition == "BH36"));
    assert!(!g.can_terminate(g.stack.last().unwrap()));
    g.remove_dead(&ward, RemovalCause::Sacrifice);
    assert!(g.can_terminate(g.stack.last().unwrap()));
}

#[test]
fn bh41_upkeep_counts_only_character_departures_and_empty_grave_sacrifices() {
    for payment in [None, Some("BH04"), Some("BH27")] {
        let mut g = game();
        let ghoul = field(&mut g, "BH41", 0);
        let payment = payment.map(|id| (id, grave(&mut g, id, 0)));
        g.effect(Effect::NextTurn).unwrap();
        g.drive().unwrap();
        choose(&mut g, vec![ghoul.clone()]);
        top(&mut g);
        if let Some((id, instance)) = payment {
            choose(&mut g, vec![instance]);
            assert_eq!(g.players[0].deck.last().unwrap().definition, id);
            g.begin_window(Window::End);
            g.drive().unwrap();
            top(&mut g);
            assert_eq!(g.players[0].hand.len(), usize::from(id == "BH27"));
        } else {
            assert!(g.board(&ghoul).is_none());
        }
    }
}

#[test]
fn bh51_star_bonus_and_exact_win_count_seal_to_own_society_and_preserve_deck_suffix() {
    for win in [false, true] {
        let mut g = game();
        fund(&mut g, 0, "BH51", 3);
        for seat in 0..4 {
            held(&mut g, if seat == 0 && win { "BH51" } else if seat >= 2 { "JC056" } else { "JC125" }, seat);
        }
        deck(&mut g, &["BH23", "BH24", "BH27", "BH29", "BH32", "BH36", "BH41", "JC125", "BH07"]);
        let flame = held(&mut g, "BH51", 0);
        reject(&mut g, 0, Action { card_id: Some(flame.clone()), target_id: Some("society:p1".into()), ..Action::new("play") });
        cast(&mut g, &flame, Some("society:p0".into()));
        contests(&mut g);
        let n = if win { 2 } else { 1 };
        let p = g.pending.as_ref().unwrap();
        assert_eq!((p.choice.min, p.choice.max, p.choice.options.len()), (Some(n), Some(n), 7));
        let picked = p.choice.options.iter().take(n).map(|o| o.id.clone()).collect();
        let suffix: Vec<_> = g.players[0].deck.iter().skip(7).map(|c| c.id.clone()).collect();
        choose(&mut g, picked);
        assert_eq!(g.sealed_cards.len(), n);
        assert!(g.sealed_cards.iter().all(|s| s.host_id == "society:p0"));
        assert!(g.players[0].deck.iter().map(|c| &c.id).take(suffix.len()).eq(suffix.iter()));
    }
}

#[test]
fn bh23_can_sacrifice_assets_and_destroy_the_region_in_the_same_activation() {
    let mut g = game();
    g.players[0].society_zone.secrecy = 1;
    let hugo = field(&mut g, "BH23", 0);
    g.enter_triggers(0, "BH23", &hugo, false);
    fund(&mut g, 0, "JC042", 1);
    fund(&mut g, 2, "JC056", 1);
    let cost = (0..4).map(|i| format!("{hugo}:{i}")).collect();
    act(&mut g, 0, Action { card_id: Some(hugo), ability_id: Some("time-modes".into()),
        selected: Some(vec!["destroy".into(), "sacrifice".into()]), cost_selected: Some(cost), ..Action::new("activate") });
    top(&mut g);
    while let Some(p) = &g.pending {
        let id = p.choice.options[0].id.clone();
        choose(&mut g, vec![id]);
    }
    assert!(g.players.iter().all(|p| p.assets.is_empty()));
    assert_eq!(g.players[0].graveyard[0].definition, "JC042");
    assert_eq!(g.players[2].graveyard[0].definition, "JC056");
    assert!(g.regions[0].destroyed);
}

#[test]
fn bh24_winning_contest_still_destroys_the_declared_region_when_marker_target_leaves() {
    let mut g = game();
    fund(&mut g, 0, "JC042", 2);
    let target = field(&mut g, "BH27", 2);
    for seat in 0..4 {
        held(&mut g, if seat == 0 { "BH23" } else { "JC125" }, seat);
    }
    let spell = held(&mut g, "BH24", 0);
    g.players[0].society_zone.exposure = 1;
    reject(&mut g, 0, Action { card_id: Some(spell.clone()), ..Action::new("asset") });
    act(&mut g, 0, Action { card_id: Some(spell), selected: Some(vec![target.clone(), "region:1".into()]),
        ..Action::new("play") });
    g.remove_dead(&target, RemovalCause::Sacrifice);
    top(&mut g);
    contests(&mut g);
    assert!(g.regions[1].destroyed);
    assert!(!g.regions[0].destroyed);
}

#[test]
fn bh41_end_step_also_draws_for_a_local_controlled_scarab_attachment() {
    for mine in [false, true] {
        let mut g = game();
        field(&mut g, "BH41", 0);
        let scarab = g.make_card("BQ091", if mine { 0 } else { 1 });
        let host = g.regions[0].card.id.clone();
        g.attach_card(scarab, &host);
        g.begin_window(Window::End);
        g.drive().unwrap();
        top(&mut g);
        assert_eq!(g.players[0].hand.len(), usize::from(mine));
    }
}

#[test]
fn bh24_places_time_on_a_secret_plan_without_revealing_it() {
    let mut g = game();
    g.players[2].society_zone.secrecy = 1;
    fund(&mut g, 2, "JC056", 1);
    let plan = held(&mut g, "BH32", 2);
    g.begin_window(Window::Action(1));
    act(&mut g, 2, Action { card_id: Some(plan), option: Some("secret-plan".into()),
        target_id: Some("society:p2".into()), ..Action::new("play") });
    top(&mut g);
    g.begin_window(Window::Action(0));
    fund(&mut g, 0, "JC042", 2);
    for seat in 0..4 {
        held(&mut g, if seat >= 2 { "JC056" } else { "JC125" }, seat);
    }
    let spell = held(&mut g, "BH24", 0);
    let plan = g.attachments[0].card.id.clone();
    act(&mut g, 0, Action { card_id: Some(spell),
        selected: Some(vec![plan, "region:0".into()]), ..Action::new("play") });
    top(&mut g);
    contests(&mut g);
    assert!(g.attachments[0].card.face_down);
    assert_eq!(g.attachments[0].card.time_markers, 2);
    assert!(!g.regions[0].destroyed);
}
