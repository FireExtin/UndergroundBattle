use crate::{catalog::card, generated::GeneratedKind, model::*, rules, unit_support::{field, fund, held}};

fn game(mode: &str) -> Game {
    let mut g = Game::new("hunter".into(), "LOCAL".into(), mode.into(), "P0".into(), "hunters".into(), 8).unwrap();
    for s in 1..g.capacity() { g.join(format!("P{s}"), "hunters".into()).unwrap(); }
    for p in &mut g.players { p.ready = true; }
    g.apply(0, Action::new("start")).unwrap();
    while g.pending.is_some() { choose(&mut g, &[]); }
    for p in &mut g.players { p.hand.clear(); p.assets.clear(); }
    g.first_team = 0;
    g.begin_window(Window::Action(0));
    g
}

fn choose(g: &mut Game, ids: &[&str]) {
    let p = g.pending.as_ref().unwrap();
    g.apply(p.seat, Action { choice_id: Some(p.choice.id.clone()),
        selected: Some(ids.iter().map(|id| id.to_string()).collect()), ..Action::new("choose") }).unwrap();
}

fn finish(g: &mut Game) {
    while g.pending.is_none() && !g.stack.is_empty() {
        let seat = (0..g.capacity()).find(|s| g.legal_actions(*s).iter().any(|a| a.action.kind == "pass")).unwrap();
        g.apply(seat, Action::new("pass")).unwrap();
    }
}

fn activate(id: &str, key: &str, target: Option<&str>) -> Action {
    Action { card_id: Some(id.into()), ability_id: Some(key.into()), target_id: target.map(str::to_owned), ..Action::new("activate") }
}

#[test]
fn lc03_grants_mobility_to_another_raptor_regardless_of_controller() {
    for mode in ["duel", "teams"] {
        let mut g = game(mode);
        let source = field(&mut g, "LC03", 0);
        let other = field(&mut g, "JC125", 0);
        let raptor = field(&mut g, "LC30", 1);
        assert!(rules::definition("LC03").traits.retreat);
        for id in [&other, &source] { assert!(g.apply(0, activate(&source, "raven", Some(id))).is_err()); }
        g.apply(0, activate(&source, "raven", Some(&raptor))).unwrap();
        finish(&mut g);
        assert!(g.has_mobility(g.board(&raptor).unwrap().1));
        g.turn += 1;
        assert!(!g.has_mobility(g.board(&raptor).unwrap().1));
    }
}

#[test]
fn tk006_has_its_printed_attributes_and_disappears_on_departure() {
    for mode in ["duel", "teams"] {
        let mut g = game(mode);
        let seat = g.capacity() - 1;
        let token = g.make_generated(GeneratedKind::FairyFighter, seat);
        let id = token.id.clone();
        g.regions[1].cards.push(token);
        let (r, c) = g.board(&id).unwrap();
        assert_eq!((c.controller, g.current_guard(c), g.defense(c, r), g.current_permanent_combat(c, r)), (seat, 1, 1, 1));
        assert_eq!(card(&c.definition).magic, "星辰");
        g.return_hand(&id);
        assert!(g.board(&id).is_none() && g.players[seat].hand.is_empty());
    }
}

#[test]
fn wm011_step_credit_outlives_its_response_stack() {
    for mode in ["duel", "teams"] {
        let mut g = game(mode);
        let source = field(&mut g, "WM011", 0);
        g.enter_triggers(0, "WM011", &source, false);
        assert!(g.board(&source).unwrap().1.exhausted);
        g.set_exhausted(&source, false);
        let passerby = held(&mut g, "JC125", 0);
        g.apply(0, Action { card_id: Some(passerby), region: Some(0), ..Action::new("deploy") }).unwrap();
        g.apply(0, activate(&source, "fund", None)).unwrap();
        assert_eq!(g.stack.len(), 1);
        finish(&mut g);
        assert_eq!(g.resources(0), 1);
        g.begin_window(Window::Mobility);
        assert_eq!(g.resources(0), 0);
    }
}

#[test]
fn wm012_barrier_uses_own_other_characters_at_resolution() {
    for mode in ["duel", "teams"] {
        for exposure in [0, 1] {
            let mut g = game(mode);
            g.players[0].society_zone.exposure = exposure;
            let singer = field(&mut g, "WM012", 0);
            let fairy = field(&mut g, "TK006", 0);
            let hunter = field(&mut g, "LC03", 0);
            let other = field(&mut g, "TK006", 1);
            g.enter_triggers(0, "WM012", &singer, false);
            g.drive().unwrap();
            if exposure == 0 { choose(&mut g, &["accept"]); finish(&mut g); }
            let late = field(&mut g, "TK006", 0);
            for id in [&singer, &other, &late] { assert!(!g.has_barrier(g.board(id).unwrap().1)); }
            for id in [&fairy, &hunter] { assert_eq!(g.has_barrier(g.board(id).unwrap().1), exposure == 0); }
            assert!(g.text_rules(g.board(&singer).unwrap().1).traits.rumor);
        }
    }
}

#[test]
fn jc128_selected_enemy_may_pay_across_regions_or_sacrifice_only_their_character() {
    for mode in ["duel", "teams"] {
        for (markers, pay, character) in [(3, true, true), (3, false, true), (2, false, true), (3, false, false)] {
            let mut g = game(mode);
            let enemy = g.capacity()-1;
            let victim = character.then(|| field(&mut g, "JC125", enemy));
            if mode == "teams" { field(&mut g, "JC125", 2); }
            g.regions[0].influence[1] = 1;
            g.regions[1].influence[1] = markers-1;
            fund(&mut g, 0, "JC056", 3);
            let spell = held(&mut g, "JC128", 0);
            g.apply(0, Action { card_id: Some(spell), target_id: Some(player_id(enemy)), ..Action::new("play") }).unwrap();
            finish(&mut g);
            assert_eq!(g.pending.as_ref().unwrap().seat, enemy);
            assert_eq!(g.pending.as_ref().unwrap().choice.options.len(), if markers >= 3 { 2 } else { 1 });
            choose(&mut g, &[if pay { "0" } else { "1" }]);
            if pay { choose(&mut g, &["0:0", "1:0", "1:1"]); }
            else if let Some(id) = &victim {
                assert_eq!(g.pending.as_ref().unwrap().choice.options.len(), 1);
                choose(&mut g, &[id]);
            }
            assert_eq!(g.regions[0].influence[1] + g.regions[1].influence[1], if pay { 0 } else { markers });
            assert_eq!(victim.is_some_and(|id| g.board(&id).is_some()), pay && character);
        }
    }
}

#[test]
fn jc134_sacrifices_personal_assets_in_seat_order_including_exhausted_assets() {
    for mode in ["duel", "teams"] {
        let mut g = game(mode);
        fund(&mut g, 0, "JC125", 3);
        let last = g.capacity()-1;
        fund(&mut g, last, "JC125", 1);
        let spell = held(&mut g, "JC134", 0);
        g.apply(0, Action { card_id: Some(spell), ..Action::new("play") }).unwrap();
        finish(&mut g);
        for s in [0, last] {
            let id = g.players[s].assets[0].id.clone();
            assert_eq!(g.pending.as_ref().unwrap().seat, s);
            assert_eq!(g.players[s].assets[0].exhausted, s == 0);
            choose(&mut g, &[&id]);
            assert!(g.players[s].graveyard.iter().any(|c| c.definition == "JC125"));
        }
        assert!(g.pending.is_none());
    }
}

#[test]
fn jz69_counts_local_humans_of_both_teams_and_the_chosen_seat_removes_influence() {
    for mode in ["duel", "teams"] {
        let mut g = game(mode);
        let last = g.capacity()-1;
        let crowd = field(&mut g, "JZ69", 0);
        field(&mut g, "JC125", last);
        field(&mut g, "TK006", 0);
        let away = g.make_card("JC125", 0);
        g.regions[1].cards.push(away);
        g.regions[0].influence[1] = 1;
        g.regions[1].influence[1] = 2;
        g.enter_triggers(0, "JZ69", &crowd, false);
        g.drive().unwrap();
        choose(&mut g, &["accept"]);
        finish(&mut g);
        choose(&mut g, &[&player_id(last)]);
        assert_eq!(g.pending.as_ref().unwrap().seat, last);
        assert_eq!(g.pending.as_ref().unwrap().choice.min, Some(2));
        choose(&mut g, &["0:0", "1:1"]);
        assert_eq!((g.regions[0].influence[1], g.regions[1].influence[1]), (0, 1));
        let traits = &rules::definition("JZ69").traits;
        assert!(traits.public && traits.non_asset);
    }
}
