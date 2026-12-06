use crate::{catalog::card, generated::GeneratedKind, model::*, rules, unit_support::{field, fund, held}};

pub(super) fn game(mode: &str) -> Game {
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

pub(super) fn choose(g: &mut Game, ids: &[&str]) {
    let p = g.pending.as_ref().unwrap();
    g.apply(p.seat, Action { choice_id: Some(p.choice.id.clone()),
        selected: Some(ids.iter().map(|id| id.to_string()).collect()), ..Action::new("choose") }).unwrap();
}

pub(super) fn finish(g: &mut Game) {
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
fn wm011_response_credit_expires_when_the_responded_item_leaves() {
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
        assert_eq!(g.resources(0), 1);
        finish(&mut g);
        assert_eq!(g.resources(0), 0);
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
            if pay {
                let marks: Vec<_> = g.pending.as_ref().unwrap().choice.options.iter().map(|o| o.id.clone()).collect();
                choose(&mut g, &marks.iter().map(String::as_str).collect::<Vec<_>>());
            }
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
        let marks: Vec<_> = g.pending.as_ref().unwrap().choice.options.iter().map(|o| o.id.clone()).collect();
        choose(&mut g, &[&marks[0], &marks[2]]);
        assert_eq!((g.regions[0].influence[1], g.regions[1].influence[1]), (0, 1));
        let traits = &rules::definition("JZ69").traits;
        assert!(traits.public && traits.non_asset);
    }
}

#[test]
fn encounter_domains_and_contests_follow_the_controlling_team() {
    for mode in ["duel", "teams"] {
        let mut g = game(mode);
        let enemy = g.capacity() - 1;
        let own = field(&mut g, "JC110", 0);
        let opposing = field(&mut g, "JC110", enemy);
        let ghost = field(&mut g, "DQXQZY03", crate::encounter::INDEPENDENT);
        let rite = held(&mut g, "JC106", 0);
        fund(&mut g, 0, "JC110", 2);
        g.apply(0, Action { card_id: Some(rite), target_id: Some(ghost.clone()), ..Action::new("play") }).unwrap();
        finish(&mut g);
        let protected = |g: &Game, id: &str| g.spirit_protected(g.board(id).unwrap().1);
        g.place_influence(0, 0, 1);
        let has_influence = |g: &Game, friendly| g.icon_condition(g.board(&ghost).unwrap().1, 0,
            &rules::IconCondition::RegionInfluence { friendly, minimum: 1 });
        assert!(g.current_spirit(g.board(&ghost).unwrap().1));
        assert!(!has_influence(&g, true) && !has_influence(&g, false));
        assert!(!protected(&g, &own) && !protected(&g, &opposing) && !protected(&g, &ghost));
        assert_eq!(g.contest_counts(0, 1), [0, 0]);
        assert_eq!(g.current_icons(g.board(&ghost).unwrap().1, 0).investigation, 0);

        g.add_control(&ghost, 0, ControlLifetime::TurnEnd { turn: g.turn }, SubtypeChange::None);
        assert!(has_influence(&g, true) && !has_influence(&g, false));
        assert!(protected(&g, &own) && protected(&g, &ghost) && !protected(&g, &opposing));
        assert_eq!(g.contest_counts(0, 1), [2, 0]);
        assert_eq!(g.current_icons(g.board(&ghost).unwrap().1, 0).investigation, 1);
        g.add_control(&ghost, enemy, ControlLifetime::TurnEnd { turn: g.turn }, SubtypeChange::None);
        assert!(!has_influence(&g, true) && has_influence(&g, false));
        assert!(protected(&g, &opposing) && !protected(&g, &own));
        assert_eq!(g.contest_counts(0, 1), [0, 2]);
    }
}

#[test]
fn encounter_only_triggers_enemy_effects_under_opposing_control() {
    for controlled in [false, true] {
        let mut g = game("teams");
        let ghost = field(&mut g, "DQXQZY03", crate::encounter::INDEPENDENT);
        if controlled {
            g.add_control(&ghost, 2, ControlLifetime::TurnEnd { turn: g.turn }, SubtypeChange::None);
        }
        let ren = field(&mut g, "CQ18", 0);
        field(&mut g, "XG16", 0);
        field(&mut g, "WM041", 0);
        let wraith = g.make_card("XG27", 0);
        g.players[0].graveyard.push(wraith);
        g.board_mut(&ghost).unwrap().time_markers = 1;
        let c = g.board(&ghost).unwrap().1;
        assert_eq!(g.defense(c, 0), 2 - u32::from(controlled));
        assert_eq!(g.wm041_renown_denied(c), controlled);
        g.enter_triggers(0, "CQ18", &ren, false);
        g.drive().unwrap();
        choose(&mut g, &["accept"]);
        finish(&mut g);
        assert_eq!(g.board(&ghost).unwrap().1.lock_markers, u32::from(controlled));
        g.board_mut(&ghost).unwrap().lock_markers = 1;
        g.destroy_as(0, &ghost);
        for observer in ["CQ18", "XG27"] {
            assert_eq!(g.effects.iter().any(|e| matches!(e, Effect::Declare { declaration }
                if declaration.source.card.definition == observer)), controlled);
        }
    }
}

#[test]
fn encounter_death_returns_only_cards_in_a_players_graveyard() {
    let mut g = game("duel");
    let ghost = field(&mut g, "DQXQZY03", crate::encounter::INDEPENDENT);
    let mist = g.make_card("XQ30", 0);
    let mist_id = mist.id.clone();
    g.attach_card(mist, "society:p0");
    let cross = g.make_card("LC09", 0);
    g.attach_card(cross, &ghost);
    let sage = field(&mut g, "LC12", 1);
    g.destroy_as(0, &sage);
    g.destroy_as(0, &ghost);
    g.drive().unwrap();
    choose(&mut g, &["accept"]);
    finish(&mut g);
    choose(&mut g, &["sacrifice"]);
    assert!(g.players[0].graveyard.iter().any(|c| c.definition == "LC09"));
    fund(&mut g, 0, "JC125", 4);
    g.apply(0, activate(&mist_id, "return", None)).unwrap();
    finish(&mut g);
    assert!(g.players[1].hand.iter().any(|c| c.definition == "LC12"));
    assert_eq!(g.world.iter().filter(|c| c.definition == "DQXQZY03").count(), 1);
}

#[test]
fn encounter_deal_use_terror_and_departure() {
    for mode in ["duel", "teams"] {
        for (definition, cost) in [("DQXQZY02", 2), ("DQXQZY03", 3)] {
            let mut g = game(mode);
            let enemy = g.capacity()-1;
            let independent = crate::encounter::INDEPENDENT;
            let encounter = g.make_card(definition, independent);
            g.place_encounters(vec![encounter], Some(0));
            let last = g.regions.len()-1;
            let region = if cost == 3 { last } else {
                g.regions.iter().rposition(|r| g.current_subtypes(&r.card).iter().any(|s| s == "城市")).unwrap_or(0)
            };
            let id = g.regions[region].cards.last().unwrap().id.clone();
            g.view(0);
            assert!(!g.is_enemy(enemy, g.board(&id).unwrap().1));
            assert_eq!(g.contest_counts(region, 1), [0,0]);
            assert!(g.apply(0, activate(&id, "use", None)).is_err());
            fund(&mut g, 0, "JC125", 2);
            g.regions[0].influence[0] = 1;
            g.regions[1].influence[0] = cost-1;
            assert!(g.legal_actions(0).iter().any(|a| a.action.card_id.as_ref() == Some(&id) && a.action.ability_id.as_deref() == Some("use")));
            g.apply(0, activate(&id, "use", None)).unwrap();
            let marks: Vec<_> = g.pending.as_ref().unwrap().choice.options.iter().map(|o| o.id.clone()).collect();
            choose(&mut g, &marks.iter().map(String::as_str).collect::<Vec<_>>());
            finish(&mut g);
            assert_eq!(g.board(&id).unwrap().1.controller, 0);
            let victim = g.make_card("JC125", enemy);
            let victim_id = victim.id.clone();
            g.regions[region].cards.push(victim);
            g.before_combat_terror(region);
            g.drive().unwrap();
            choose(&mut g, &[&victim_id]);
            finish(&mut g);
            let dest = (region+1)%g.regions.len();
            choose(&mut g, &[&format!("region:{dest}")]);
            assert_eq!(g.board(&victim_id).unwrap().0, dest);
            if cost == 3 {
                choose(&mut g, &["accept"]);
                finish(&mut g);
                choose(&mut g, &[&player_id(enemy)]);
            }
            g.hide_in_place(&id);
            assert!(g.board(&id).is_none());
            assert!(g.world.iter().any(|c| c.definition == definition && c.controller == independent));
        }
    }
}

#[test]
fn jz70_searches_one_zone_and_counts_only_tattoos_on_francisco() {
    for mode in ["duel", "teams"] {
        for (zone, hit) in [("graveyard", true), ("deck", true), ("deck", false)] {
            let mut g = game(mode);
            let enemy = g.capacity()-1;
            let francisco = field(&mut g, "JZ70", 0);
            let host = field(&mut g, "JC125", enemy);
            let opposing = g.make_card("JZ39", enemy);
            g.attach_card(opposing, &francisco);
            let c = g.board(&francisco).unwrap().1;
            assert_eq!(g.current_icons(c, 0).investigation, card("JZ70").permanent_icons.investigation+1);
            assert_eq!(g.defense(c, 0), card("JZ70").defense.unwrap()+1);
            fund(&mut g, 0, "JC125", 1);
            g.players[0].deck.retain(|c| !card(&c.definition).subtypes.iter().any(|s| s == "纹身"));
            let tattoo = g.make_card("JZ39", 0);
            let tattoo_id = tattoo.id.clone();
            if hit {
                if zone == "graveyard" { g.players[0].graveyard.push(tattoo); } else { g.players[0].deck.push(tattoo); }
            }
            g.apply(0, activate(&francisco, "tattoo", Some(&host))).unwrap();
            finish(&mut g);
            let random = g.random;
            choose(&mut g, &[zone]);
            assert_eq!(g.pending.as_ref().unwrap().choice.min, Some(usize::from(hit)));
            choose(&mut g, &if hit { vec![tattoo_id.as_str()] } else { vec![] });
            assert_eq!(g.random == random, zone == "graveyard");
            assert_eq!(g.attachments.iter().any(|a| a.host_id == host && a.card.controller == 0), hit);
        }
    }
}

#[test]
fn tattoos_grant_current_host_attributes_and_sacrifice_only_personal_characters() {
    for mode in ["duel", "teams"] {
        for (definition, already, sacrifice_host) in [("JZ76", false, true), ("JZ76", true, false), ("JZ21", false, true), ("JZ21", false, false)] {
            let mut g = game(mode);
            let host = field(&mut g, "JC125", 0);
            let tattoo = g.make_card(definition, 0);
            let tattoo_id = tattoo.id.clone();
            g.attach_card(tattoo, &host);
            let wing = definition == "JZ21";
            let c = g.board(&host).unwrap().1;
            assert!(g.current_subtypes(c).contains(&(if wing { "仙灵" } else { "罪犯" }).into()));
            if wing {
                assert!(g.has_barrier(c));
                g.first_team = 1;
                assert!(!g.has_barrier(g.board(&host).unwrap().1));
            } else { assert_eq!(g.current_guard(c), 1); }
            let alternative = if wing { "TK006" } else { "JC084" };
            let victim = if sacrifice_host { host.clone() } else {
                let c = g.make_card(alternative, 0);
                let id = c.id.clone();
                g.regions[1].cards.push(c);
                id
            };
            let action = activate(&tattoo_id, "sacrifice", wing.then_some(&host));
            if mode == "teams" {
                let ally = field(&mut g, alternative, 1);
                assert!(g.apply(0, Action { cost_selected: Some(vec![ally]), ..action.clone() }).is_err());
            }
            let r = g.board(&victim).unwrap().0;
            g.regions[r].influence[0] = u32::from(already);
            let result = g.apply(0, Action { cost_selected: Some(vec![victim.clone()]), ..action });
            assert!(result.is_ok(), "{definition} {mode} {sacrifice_host} {result:?}");
            finish(&mut g);
            assert!(g.board(&victim).is_none());
            if wing && !sacrifice_host { assert_eq!(g.board(&host).unwrap().1.permanent_combat_markers, 1); }
            if !wing { assert_eq!(g.regions[r].influence[0], 1); }
        }
    }
}

#[test]
fn wm013_tracks_personal_first_paid_raptor_and_moves_two_characters_together() {
    for mode in ["duel", "teams"] {
        let mut g = game(mode);
        let car = field(&mut g, "WM013", 0);
        let c = g.make_card("LC03", 0);
        let base = card("LC03").cost;
        assert_eq!(g.paid_reveal_cost(0, &c), base.saturating_sub(2));
        let other = g.capacity()-1;
        g.record_play_cost(other, &c, false);
        assert_eq!(g.effective_cost(0, &c), base.saturating_sub(2));
        g.record_play_cost(0, &c, true);
        assert_eq!(g.effective_cost(0, &c), base);
        let rider = field(&mut g, "JC125", 0);
        if mode == "teams" {
            let ally = field(&mut g, "JC125", 1);
            assert!(g.apply(0, activate(&car, "drive", Some(&ally))).is_err());
        }
        g.apply(0, activate(&car, "drive", Some(&rider))).unwrap();
        finish(&mut g);
        assert!(!g.pending.as_ref().unwrap().choice.options.iter().any(|o| o.id == "region:0"));
        choose(&mut g, &["region:1"]);
        assert_eq!(g.board(&car).unwrap().0, 1);
        assert_eq!(g.board(&rider).unwrap().0, 1);
    }
}

#[test]
fn encounter_world_fills_district_slots_and_recycles_public_departures() {
    for mode in ["duel", "teams"] {
        let mut g = Game::new("encounters".into(), "LOCAL".into(), mode.into(), "P0".into(), "hunters".into(), 5).unwrap();
        for s in 1..g.capacity() { g.join(format!("P{s}"), "hunters".into()).unwrap(); }
        for s in 0..g.capacity() { g.apply(s, Action::new("ready")).unwrap(); }
        g.apply(0, Action { option: Some("encounters".into()), ..Action::new("start") }).unwrap();
        while g.pending.is_some() { choose(&mut g, &[]); }
        assert!(g.regions.iter().all(|r| card(&r.card.definition).kind == "region"));
        for definition in ["DQXQZY02", "DQXQZY03"] {
            assert_eq!(g.world.iter().chain(g.regions.iter().flat_map(|r| &r.cards)).filter(|c| c.definition == definition).count(), 1);
            let r = g.regions.iter().position(|r| r.cards.iter().any(|c| c.definition == definition));
            if let Some(r) = r {
                let id = g.regions[r].cards.iter().find(|c| c.definition == definition).unwrap().id.clone();
                if definition == "DQXQZY02" { g.return_hand(&id); } else { g.remove_dead(&id, RemovalCause::Destroy); }
                assert!(g.world.iter().any(|c| c.definition == definition));
            }
        }
    }
}

fn society_game(mode: &str, society: &str) -> Game {
    use crate::{catalog::{catalog, DeckEntry}, deck};
    let mut draft = deck::preset("hunters").unwrap();
    draft.society_id = Some(society.into());
    draft.cards = match society {
        "MSJZ01" => ["LC30","JZ09","JZ10","LC02","LC03"].into_iter().map(|id| DeckEntry { card_id:id.into(), count:3 })
            .chain([DeckEntry { card_id:"JC125".into(), count:35 }]).collect(),
        "MSLC02" => vec![DeckEntry { card_id:"JC125".into(), count:50 }],
        _ => {
            let mut pool = vec![DeckEntry { card_id: "CQ27".into(), count: 1 }];
            let mut seen = std::collections::BTreeSet::new();
            for c in catalog().cards.iter().filter(|c| c.color == "绿" && deck::is_player_card(c) && c.required_society.is_none()) {
                if seen.insert(&c.name) {
                    pool.push(DeckEntry { card_id: c.id.clone(), count: c.deck_copy_limit.unwrap_or(3).min(3) });
                }
                if pool.iter().map(|e|e.count).sum::<usize>() >= 50 { break; }
            }
            pool
        }
    };
    let mut bad = draft.clone();
    match society {
        "MSJZ01" => { bad.cards[0].count -= 1; bad.cards.last_mut().unwrap().count += 1; }
        "MSLC02" => bad.cards.push(DeckEntry { card_id: "CQ27".into(), count: 1 }),
        _ => bad.cards.push(DeckEntry { card_id: "JC125".into(), count: 1 }),
    }
    assert!(deck::validate(bad).is_err());
    let mut g = Game::new_with_deck("hunter".into(), "LOCAL".into(), mode.into(), "P0".into(), draft, 8).unwrap();
    for s in 1..g.capacity() { g.join(format!("P{s}"), "hunters".into()).unwrap(); }
    for s in 0..g.capacity() { g.apply(s, Action::new("ready")).unwrap(); }
    g.apply(0, Action::new("start")).unwrap();
    assert_eq!(g.players[0].hand.len(), 6);
    while g.pending.is_some() { choose(&mut g, &[]); }
    g.first_team = 0;
    g.begin_window(Window::Action(0));
    g
}

#[test]
fn msjz01_personal_asset_search_and_next_faceup_equipment_host() {
    for mode in ["duel", "teams"] {
        for raptor in [true, false] {
            let mut g = society_game(mode, "MSJZ01");
            let id = g.players[0].society_zone.card.as_ref().unwrap().id.clone();
            fund(&mut g, 0, "JC125", 3);
            let asset = g.players[0].assets.last().unwrap().id.clone();
            g.apply(0, Action { cost_selected: Some(vec![asset]), ..activate(&id, "supply", None) }).unwrap();
            finish(&mut g);
            let hit = g.pending.as_ref().unwrap().choice.options[0].id.clone();
            let n = g.players[0].hand.len();
            choose(&mut g, &[&hit]);
            assert_eq!(g.players[0].hand.len(), n+1);
            assert_eq!(g.players[0].assets.len(), 2);
            g.players[0].society_zone.card.as_mut().unwrap().exhausted = false;
            g.begin_window(Window::Action(0));
            g.apply(0, activate(&id, "equip", None)).unwrap();
            finish(&mut g);
            let host = field(&mut g, if raptor { "LC03" } else { "JC125" }, 0);
            let reveal = field(&mut g, "JC125", 0);
            g.board_mut(&reveal).unwrap().face_down = true;
            fund(&mut g, 0, "JC125", 3);
            g.begin_window(Window::Action(0));
            g.apply(0, Action { card_id:Some(reveal), ..Action::new("reveal") }).unwrap();
            finish(&mut g);
            assert_eq!(g.modifiers.last().unwrap().uses, 1);
            g.begin_window(Window::Action(0));
            let equipment = held(&mut g, "XQ47", 0);
            let before = g.resources(0);
            g.apply(0, Action { card_id:Some(equipment), target_id:Some(host), ..Action::new("play") }).unwrap();
            assert_eq!(before-g.resources(0), u32::from(!raptor));
            assert_eq!(g.modifiers.last().unwrap().uses, 0);
        }
    }
}

#[test]
fn msjz02_team_initiative_personal_fairies_and_transform_keeps_entity() {
    for mode in ["duel", "teams"] {
        for initiative in [false, true] {
            let mut g = society_game(mode, "MSJZ02");
            let id = g.players[0].society_zone.card.as_ref().unwrap().id.clone();
            for _ in 0..3 { field(&mut g, "TK006", 0); }
            if mode == "teams" { field(&mut g, "TK006", 1); }
            g.first_team = usize::from(!initiative);
            fund(&mut g, 0, "JC125", 3);
            g.apply(0, Action { region: Some(1), ..activate(&id, "fighter", None) }).unwrap();
            finish(&mut g);
            let fighters = g.regions[1].cards.iter().filter(|c| c.definition == "TK006" && c.controller == 0 && c.is_generated()).count();
            assert_eq!(fighters, usize::from(initiative));
            let society = g.players[0].society_zone.card.as_ref().unwrap();
            assert_eq!(society.id, id);
            assert_eq!(society.definition, if initiative { "ZHMSJZ02" } else { "MSJZ02" });
            assert!(society.exhausted);
        }
    }
}

#[test]
fn mslc02_extra_personal_side_story_and_region_win_offer_payment_at_resolution() {
    for mode in ["duel", "teams"] {
        let mut g = society_game(mode, "MSLC02");
        let other = if mode == "teams" { 1 } else { g.capacity()-1 };
        g.take_side_story(0, "A".into()).unwrap();
        g.take_side_story(0, "B".into()).unwrap();
        assert!(g.take_side_story(0, "C".into()).is_err());
        assert_eq!(g.society_views(other)[0].extra_side_story.as_deref(), Some("B"));
        g.take_side_story(other, "C".into()).unwrap();
        assert!(g.take_side_story(other, "D".into()).is_err());
        g.complete_side_story(other, "C").unwrap();
        assert!(g.pending.is_none());
        fund(&mut g, 0, "JC125", 2);
        for (story, pay) in [(Some("A"),false),(Some("B"),true),(None,true)] {
            if let Some(story) = story { g.complete_side_story(0, story).unwrap(); }
            else { g.effect(Effect::Score { seat: 0, region: 0 }).unwrap(); g.drive().unwrap(); }
            let n = g.players[0].hand.len();
            while let Some(ChoiceResolution::Declare { declaration, .. }) = g.pending.as_ref().map(|p| &p.resolution) {
                let reward = declaration.source.card.definition == "MSLC02";
                choose(&mut g, if reward { &["accept"] } else { &[] });
                finish(&mut g);
            }
            assert_eq!(g.pending.as_ref().unwrap().choice.kind, "payAssets");
            choose(&mut g, &if pay { vec!["pay"] } else { vec![] });
            assert_eq!(g.players[0].hand.len(), n + usize::from(pay));
        }
    }
}

#[test]
fn terror_uses_live_icons_and_the_ghost_observes_another_terror() {
    for mode in ["duel", "teams"] {
        let mut g = game(mode);
        let last = g.capacity()-1;
        let mut sources = Vec::new();
        for def in ["DQXQZY02", "DQXQZY03"] {
            let c = g.make_card(def, crate::encounter::INDEPENDENT);
            let id = c.id.clone();
            g.regions[0].cards.push(c);
            g.add_control(&id, 0, ControlLifetime::SourceLeaves { source_instance: id.clone() }, SubtypeChange::None);
            sources.push(id);
        }
        let mut target = g.make_card("LC01", last);
        target.exhausted = true;
        let id = target.id.clone();
        g.regions[0].cards.push(target);
        let filter = crate::effect_plan::PlanFilter::IconsAtMost { value: 2 };
        let matches = |g: &Game| filter.matches(g, g.board(&sources[0]).unwrap().1, g.board(&id).unwrap().1, false);
        assert!(matches(&g));
        g.first_team = 1;
        assert!(!matches(&g));
        g.first_team = 0;
        g.regions[1].influence[1] = 2;
        g.before_combat_terror(0);
        g.drive().unwrap();
        choose(&mut g, &[&id]);
        choose(&mut g, &[]);
        finish(&mut g);
        choose(&mut g, &["region:1"]);
        choose(&mut g, &["accept"]);
        finish(&mut g);
        choose(&mut g, &[&player_id(last)]);
        let marks: Vec<_> = g.pending.as_ref().unwrap().choice.options.iter().map(|o| o.id.clone()).collect();
        choose(&mut g, &marks.iter().map(String::as_str).collect::<Vec<_>>());
        assert_eq!(g.regions[1].influence[1], 0);
        g.add_control(&sources[1], last, ControlLifetime::SourceLeaves { source_instance: sources[1].clone() }, SubtypeChange::None);
        g.before_combat_terror(0);
        g.drive().unwrap();
        assert_eq!(g.pending.as_ref().unwrap().seat, 0);
        choose(&mut g, &[&sources[1]]);
        assert_eq!(g.pending.as_ref().unwrap().seat, last);
        choose(&mut g, &[&sources[0]]);
        assert_eq!(g.stack.last().unwrap().controller, last);
    }
}
