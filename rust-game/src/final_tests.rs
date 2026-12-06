use crate::{catalog, hunter16_tests::{choose, finish, game}, model::*, rules::{self, Event}, unit_support::{field, fund, grave, held}};

fn activate(id: &str, key: &str) -> Action {
    Action { card_id: Some(id.into()), ability_id: Some(key.into()), ..Action::new("activate") }
}

fn play_region(id: &str, region: usize) -> Action {
    Action { card_id: Some(id.into()), region: Some(region), ..Action::new("play") }
}

fn entry(g: &mut Game, id: &str, seat: usize) -> String {
    let source = field(g, id, seat);
    g.enter_triggers(seat, id, &source, false);
    g.drive().unwrap();
    source
}

fn attached(g: &mut Game, id: &str, seat: usize, host: &str) -> String {
    let c = g.make_card(id, seat);
    let id = c.id.clone();
    g.attach_card(c, host);
    id
}

#[test]
fn rat_spy_discards_in_seat_order_and_can_initiate_a_paid_gambit_from_hand() {
    for mode in ["duel", "teams"] {
        let mut g = game(mode);
        let hands: Vec<_> = (0..g.capacity()).map(|seat| held(&mut g, "JC125", seat)).collect();
        entry(&mut g, "TEST015", 0);
        finish(&mut g);
        for (seat, id) in hands.iter().enumerate() {
            assert_eq!(g.pending.as_ref().unwrap().seat, seat);
            choose(&mut g, &[id]);
            assert_eq!(g.players[seat].graveyard.last().unwrap().definition, "JC125");
        }
        assert!(rules::definition("TEST015").traits.cannot_be_equipped);
        let rat = held(&mut g, "TEST015", 0);
        fund(&mut g, 0, "JC125", 2);
        g.apply(0, activate(&rat, "gambit")).unwrap();
        finish(&mut g);
        assert!(g.mystic_contest.is_some());
        assert_eq!(g.resources(0), 0);
        assert_eq!(g.players[0].graveyard.last().unwrap().definition, "TEST015");
    }
}

#[test]
fn formless_star_gains_barrier_and_moon_spirit_and_protects_even_when_exhausted() {
    for mode in ["duel", "teams"] {
        let mut g = game(mode);
        let star = field(&mut g, "TEST033", 0);
        assert!(!g.current_spirit(g.board(&star).unwrap().1));
        g.players[0].society_zone.secrecy = 1;
        assert!(g.current_spirit(g.board(&star).unwrap().1));
        assert!(!g.has_barrier(g.board(&star).unwrap().1));
        attached(&mut g, "JZ21", 0, &star);
        assert!(g.has_barrier(g.board(&star).unwrap().1));
        g.set_exhausted(&star, true);
        fund(&mut g, 0, "JC125", 2);
        g.apply(0, activate(&star, "endure")).unwrap();
        finish(&mut g);
        g.destroy_as(1, &star);
        assert!(g.board(&star).is_some());
        g.turn += 1;
        g.destroy_as(1, &star);
        assert!(g.board(&star).is_none());
    }
}

#[test]
fn administrator_seals_the_declared_corpse_and_counts_only_personal_hosts_when_showing() {
    for mode in ["duel", "teams"] {
        let mut g = game(mode);
        let region = g.regions[0].card.id.clone();
        let host = attached(&mut g, "BQ092", 0, &region);
        let corpse = grave(&mut g, "XQ46", 0);
        let admin = entry(&mut g, "TEST052", 0);
        choose(&mut g, &[&corpse]);
        choose(&mut g, &[&host]);
        finish(&mut g);
        assert!(g.sealed_cards.iter().any(|s| s.host_id == host && s.card.definition == "XQ46"));
        let other = field(&mut g, "JC125", 1);
        for (owner, target) in [(0, &admin), (1, &other)] {
            let c = g.make_card("XQ46", owner);
            g.seal_card_on_valid_host(c, owner, target);
        }
        let rat = held(&mut g, "TEST015", 0);
        fund(&mut g, 0, "JC125", 2);
        for seat in 0..g.capacity() { g.players[seat].deck = vec![g.make_card("JC125", seat)]; }
        g.apply(0, activate(&rat, "gambit")).unwrap();
        finish(&mut g);
        for seat in 0..g.capacity() {
            let id = g.players[seat].hand[0].id.clone();
            choose(&mut g, &[&id]);
        }
        assert!(g.log.iter().any(|l| l.text.contains("无知路人，数值 2")));
    }
}

#[test]
fn eva_reduces_each_qualifying_attachment_once_for_its_controller() {
    for mode in ["duel", "teams"] {
        let mut g = game(mode);
        field(&mut g, "BQ105", 0);
        for (id, n) in [("BQ092", 1), ("WM063", 1), ("BQ075", 1), ("JC125", 0)] {
            let c = g.make_card(id, 0);
            assert_eq!(g.effective_cost(0, &c), catalog::card(id).cost - n);
            assert_eq!(g.effective_cost(1, &c), catalog::card(id).cost);
        }
        assert!(rules::definition("BQ105").traits.non_asset);
    }
}

#[test]
fn zhang_jiao_recruits_to_the_declared_region_and_contributes_once_across_regions() {
    for mode in ["duel", "teams"] {
        let mut g = game(mode);
        let zhang = field(&mut g, "WM079", 0);
        let recruit = g.make_card("JC125", 0);
        let id = recruit.id.clone();
        g.players[0].deck = vec![recruit];
        g.turn += 1;
        g.jc035_begin_preparation();
        g.drive().unwrap();
        choose(&mut g, &[&zhang]);
        choose(&mut g, &["region:1"]);
        finish(&mut g);
        choose(&mut g, &[&id]);
        assert_eq!(g.regions[1].cards[0].definition, "JC125");
        assert_eq!(g.contest_counts(1, 2)[0], 1);
        let c = g.make_card("JC125", 0);
        g.regions[1].cards.push(c);
        assert_eq!(g.contest_counts(1, 2)[0], 1);
        g.set_exhausted(&zhang, true);
        assert_eq!(g.contest_counts(1, 2)[0], 0);
        assert!(rules::definition("WM079").traits.chaos);
    }
}

#[test]
fn rash_summoning_requires_four_sacrifices_before_searching_the_controllers_deck() {
    for mode in ["duel", "teams"] {
        let mut g = game(mode);
        fund(&mut g, 0, "JC125", 2);
        let spell = held(&mut g, "WM085", 0);
        let mut costs: Vec<_> = (0..3).map(|_| field(&mut g, "JC125", 0)).collect();
        let play = play_region(&spell, 1);
        assert!(g.apply(0, play.clone()).is_err());
        costs.push(field(&mut g, "JC125", 0));
        assert!(g.legal_actions(0).iter().any(|a| a.action.card_id.as_ref() == Some(&spell) && a.action.kind == "play"));
        let summoned = g.make_card("WM031", 0);
        let id = summoned.id.clone();
        g.players[0].deck = vec![summoned, g.make_card("JC125", 0)];
        g.apply(0, play).unwrap();
        assert_eq!(g.pending.as_ref().unwrap().choice.min, Some(4));
        choose(&mut g, &costs.iter().map(String::as_str).collect::<Vec<_>>());
        assert!(costs.iter().all(|id| g.board(id).is_none()));
        finish(&mut g);
        choose(&mut g, &[&id]);
        assert_eq!(g.regions[1].cards.last().unwrap().definition, "WM031");
        assert_eq!(rules::definition("WM085").traits.mystic_bonus, 3);
    }
}

#[test]
fn tsunami_keeps_the_original_region_and_draws_only_above_every_enemy() {
    for mode in ["duel", "teams"] {
        for tied in [false, true] {
            let mut g = game(mode);
            let last = g.capacity()-1;
            g.players[0].society_zone.secrecy = 1;
            g.players[last].society_zone.secrecy = u32::from(tied);
            let region = g.regions[1].card.id.clone();
            attached(&mut g, "XG40", 0, &region);
            g.drive().unwrap();
            finish(&mut g);
            assert!(g.regions[1].destroyed && g.regions[1].card.id == region);
            assert!(g.current_subtypes(&g.regions[1].card).iter().any(|s| s == "水域"));
            assert_eq!(g.players[0].hand.len(), usize::from(!tied));
        }
    }
}

fn society(g: &mut Game, seat: usize, id: &str) -> String {
    let c = g.make_card(id, seat);
    let uid = c.id.clone();
    g.players[seat].society_zone.card = Some(c);
    uid
}

#[test]
fn police_department_uses_the_declared_city_and_either_payment_for_one_officer() {
    for mode in ["duel", "teams"] {
        for (key, occupied, loses_city) in [("recruit-assets", false, false), ("recruit-honor", false, false), ("recruit-honor", true, false), ("recruit-assets", false, true)] {
            let mut g = game(mode);
            let id = society(&mut g, 0, "MSLC03");
            let s = g.source_snapshot(g.players[0].society_zone.card.as_ref().unwrap(), None);
            g.emit_event(0, s, Event::GameStart);
            g.drive().unwrap();
            finish(&mut g);
            assert_eq!(g.players[0].honor, 1);
            g.players[0].honor += 1;
            fund(&mut g, 0, "JC125", 3);
            g.regions[0].card = g.make_card("DQBQ03", 0);
            let action = Action { region: Some(0), ..activate(&id,key) };
            assert!(g.apply(0, action.clone()).is_err());
            if loses_city { g.regions[0].card.added_subtype = Some("城市".into()); }
            else { g.regions[0].card = g.make_card("DQJC112", 0); }
            field(&mut g, "JC125", 1);
            let hidden = field(&mut g, "JC125", 0);
            g.board_mut(&hidden).unwrap().face_down = true;
            g.apply(0, action).unwrap();
            if occupied { field(&mut g, "JC125", 0); }
            if loses_city { g.regions[0].card.added_subtype = None; }
            finish(&mut g);
            assert_eq!(g.regions[0].cards.iter().filter(|c| c.definition == "TK003" && c.is_generated()).count(), usize::from(!occupied && !loses_city));
            assert_eq!(g.resources(0), if key == "recruit-assets" { 0 } else { 3 });
            assert_eq!(g.players[0].honor, if key == "recruit-assets" { 2 } else { 0 });
        }
    }
}

#[test]
fn militia_search_needs_the_same_city_and_arms_only_its_own_nonmagical_human() {
    for mode in ["duel", "teams"] {
        for (replaced, loses_city) in [(false, false), (true, false), (false, true)] {
            let mut g = game(mode);
            let id = society(&mut g, 0, "MSLC06");
            g.regions[0].card = g.make_card("DQBQ03", 0);
            let recruit = Action { region: Some(0), ..activate(&id, "recruit") };
            let passerby = g.make_card("JC125", 0);
            let uid = passerby.id.clone();
            g.players[0].deck = vec![passerby];
            fund(&mut g, 0, "JC125", 3);
            assert!(g.apply(0, recruit.clone()).is_err());
            if loses_city { g.regions[0].card.added_subtype = Some("城市".into()); }
            else { g.regions[0].card = g.make_card("DQJC112", 0); }
            g.apply(0, recruit).unwrap();
            if loses_city { g.regions[0].card.added_subtype = None; }
            if replaced { g.regions[0].card = g.make_card("DQJC112", 0); }
            finish(&mut g);
            if replaced || loses_city { assert!(g.pending.is_none()); assert_eq!(g.players[0].deck[0].id, uid); }
            else { choose(&mut g, &[&uid]); assert_eq!(g.regions[0].cards.last().unwrap().definition, "JC125"); }
            g.players[0].society_zone.card.as_mut().unwrap().exhausted = false;
            let ally = field(&mut g, "JC125", 1);
            let mage = field(&mut g, "JC070", 0);
            let human = field(&mut g, "JC125", 0);
            let arm = |target: String| Action { target_id: Some(target), ..activate(&id,"arm") };
            assert!(g.apply(0, arm(ally)).is_err());
            assert!(g.apply(0, arm(mage)).is_err());
            g.apply(0, arm(human.clone())).unwrap();
            finish(&mut g);
            choose(&mut g, &[if replaced { "permanent-defense" } else { "permanent-combat" }]);
            g.turn += 1;
            let c = g.board(&human).unwrap().1;
            assert_eq!((c.permanent_combat_markers,c.permanent_defense_markers),(u32::from(!replaced),u32::from(replaced)));
        }
    }
}

#[test]
fn vase_collects_a_dead_characters_counters_once_then_pours_the_sacrificed_counters() {
    for mode in ["duel", "teams"] {
        let mut g = game(mode);
        society(&mut g, 0, "MSJC09");
        let a = attached(&mut g, "WM091", 0, "society:p0");
        let b = attached(&mut g, "WM091", 0, "society:p0");
        let target = field(&mut g, "JC125", 1);
        let victim = field(&mut g, "JC125", 0);
        let c = g.board_mut(&victim).unwrap();
        c.time_markers = 3;
        c.permanent_combat_markers = 2;
        g.destroy_as(1, &victim);
        g.drive().unwrap();
        while g.pending.is_some() || !g.stack.is_empty() {
            if let Some(p) = &g.pending { let id = p.choice.options[0].id.clone(); choose(&mut g, &[&id]); } else { finish(&mut g); }
        }
        assert_eq!([&a,&b].iter().map(|i|g.in_play(i).unwrap().1.time_markers).sum::<u32>(),3);
        let full = if g.in_play(&a).unwrap().1.time_markers == 3 { &a } else { &b };
        g.apply(0, Action { target_id: Some(target.clone()), ..activate(full,"pour") }).unwrap();
        assert!(g.in_play(full).is_none());
        finish(&mut g);
        let c = g.board(&target).unwrap().1;
        assert_eq!((c.time_markers,c.permanent_combat_markers),(3,2));
    }
}

#[test]
fn timer_moves_all_live_time_markers_to_a_character_or_attachment_after_a_moon_declaration() {
    for mode in ["duel", "teams"] {
        for attachment in [false, true] {
            let mut g = game(mode);
            society(&mut g, 0, "MSJC09");
            let timer = attached(&mut g, "WM097", 0, "society:p0");
            let region = g.regions[0].card.id.clone();
            let target = if attachment { attached(&mut g, "BQ092", 1, &region) } else { field(&mut g, "JC125", 1) };
            g.apply(0, activate(&timer,"time")).unwrap();
            finish(&mut g);
            g.set_exhausted(&timer,false);
            let action = Action { target_id: Some(target.clone()), ..activate(&timer,"transfer") };
            assert!(g.apply(0,action.clone()).is_err());
            g.players[0].society_zone.secrecy = 1;
            g.apply(0,action).unwrap();
            g.players[0].society_zone.secrecy = 0;
            g.place_board_markers(&timer, crate::batch4_markers::MarkerKind::Time, 2);
            finish(&mut g);
            assert_eq!(g.in_play(&timer).unwrap().1.time_markers,0);
            assert_eq!(g.in_play(&target).unwrap().1.time_markers,3);
        }
    }
}
mod missions {
    use super::*;

    fn core(g: &mut Game, seat: usize, definition: &str, parked: bool) -> String {
        let c = g.make_core(definition, seat);
        let id = c.id.clone();
        let card = if parked { Some(c) } else { g.regions[0].cards.push(c); None };
        g.core_zones.push(crate::core_zone::CoreZone { owner: seat, definition: definition.into(), card, rest: 0 });
        id
    }

    fn scored(g: &mut Game, seat: usize, definition: &str) {
        let c = g.make_card(definition, seat);
        g.players[seat].score_cards.push(c);
    }

    fn task(g: &mut Game, seat: usize, definition: &str) -> usize {
        let c = g.make_card(definition, seat);
        g.place_task_region(c, seat);
        g.drive().unwrap();
        g.regions.len() - 1
    }

    fn accept(g: &mut Game) {
        choose(g, &["accept"]);
        finish(g);
    }

    fn win(g: &mut Game, seat: usize, region: usize) {
        g.place_influence(seat, region, catalog::card(&g.regions[region].card.definition).threshold.unwrap());
        g.drive().unwrap();
        while matches!(g.window, Some(Window::Win(..))) && g.pending.is_none() {
            let next = (0..g.capacity()).find(|s| g.legal_actions(*s).iter().any(|a| a.action.kind == "pass")).unwrap();
            g.apply(next, Action::new("pass")).unwrap();
        }
    }

    fn tokens(g: &Game, seat: usize, definition: &str) -> usize {
        g.regions.iter().flat_map(|r| &r.cards)
            .filter(|c| c.definition == definition && c.is_generated() && c.controller == seat).count()
    }

    #[test]
    fn eisenhardt_stacks_a_task_and_rewards_only_the_player_who_wins_it() {
        for mode in ["duel", "teams"] {
            let mut g = game(mode);
            let card = g.make_card("BQ112", 0);
            let id = card.id.clone();
            g.players[0].deck = vec![g.make_card("JC125", 0), card];
            entry(&mut g, "BQ043", 0);
            accept(&mut g);
            choose(&mut g, &[&id]);
            assert_eq!(g.players[0].deck[0].id, id);
            for winner in [1, 0] {
                let r = task(&mut g, 1, "CQ39");
                win(&mut g, winner, r);
                if winner == 0 { accept(&mut g); }
                assert_eq!(g.players[0].honor, u32::from(winner == 0));
                assert_eq!(g.players[winner].score_cards.last().unwrap().definition, "CQ39");
            }
            assert_eq!(g.players[0].hand[0].definition, "BQ112");
        }
    }

    #[test]
    fn contact_places_a_task_and_sacrifices_only_when_its_own_core_enters_it() {
        for mode in ["duel", "teams"] {
            let mut g = game(mode);
            society(&mut g, 0, "MSBQ02");
            let own = core(&mut g, 0, "BQ046", false);
            let other = core(&mut g, 1, "BQ046", false);
            let card = g.make_card("CQ39", 0);
            let id = card.id.clone();
            g.players[0].deck = vec![card];
            let contact = attached(&mut g, "BQ066", 0, "society:p0");
            g.drive().unwrap();
            accept(&mut g);
            choose(&mut g, &[&id]);
            let r = g.regions.len() - 1;
            assert_eq!(g.regions[r].card.definition, "CQ39");
            assert!(g.move_on_board_instance(&other, r));
            assert!(g.move_on_board_instance(&own, 1));
            g.drive().unwrap();
            assert!(g.in_play(&contact).is_some());
            assert!(g.move_on_board_instance(&own, r));
            g.drive().unwrap();
            finish(&mut g);
            assert!(g.in_play(&contact).is_none());
            assert_eq!(g.regions[r].influence, [1, 0]);
        }
    }

    #[test]
    fn pedro_replaces_only_the_original_parked_instance_and_can_pay_for_a_core_invocation() {
        for mode in ["duel", "teams"] {
            for departed in [false, true] {
                let mut g = game(mode);
                let old = core(&mut g, 0, "BQ045", true);
                g.core_zones[0].rest = 2;
                let pedro = entry(&mut g, "BQ107", 0);
                choose(&mut g, &["accept"]);
                if departed {
                    let original = g.core_zones[0].card.take().unwrap();
                    g.place_character(original, 0, 0, false, false);
                }
                finish(&mut g);
                if departed {
                    assert!(g.parked_core(0).is_none());
                    assert_eq!(g.core_zones[0].definition, "BQ045");
                    continue;
                }
                let choices = &g.pending.as_ref().unwrap().choice.options;
                assert_eq!(choices.iter().map(|o| o.id.as_str()).collect::<std::collections::BTreeSet<_>>(),
                    ["BQ043", "BQ044", "BQ046"].into_iter().collect());
                choose(&mut g, &["BQ043"]);
                assert_eq!(g.core_zones[0].rest, 2);
                assert_ne!(g.parked_core(0).unwrap().id, old);
                assert!(g.players[0].graveyard.is_empty());
                let twin = field(&mut g, "BQ043", 0);
                assert!(!g.selected_core_card(g.board(&twin).unwrap().1));
                g.players[0].honor = 1;
                scored(&mut g, 0, "BQ115");
                task(&mut g, 0, "BQ115");
                accept(&mut g);
                assert_eq!(tokens(&g, 0, "TK010"), 1);
                let first = g.pending.as_ref().unwrap().choice.options.iter().find(|o| o.label.contains("水没镇区")).unwrap().id.clone();
                choose(&mut g, &[&first]);
                choose(&mut g, &[]);
                accept(&mut g);
                choose(&mut g, &["accept"]);
                assert_eq!(g.players[0].honor, 0);
                assert_eq!(g.players[0].hand.len(), 1);
                g.return_hand(&pedro);
                entry(&mut g, "BQ107", 0);
                accept(&mut g);
                choose(&mut g, &["BQ045"]);
                assert_ne!(g.parked_core(0).unwrap().id, old);
                assert_eq!(g.core_zones[0].rest, 2);
            }
        }
    }

    #[test]
    fn basic_test_uses_each_declared_mode_and_draws_even_with_no_field_core() {
        for mode in ["duel", "teams"] {
            let mut g = game(mode);
            let r = task(&mut g, 1, "CQ39");
            fund(&mut g, 0, "JC125", 4);
            for (key, region) in [("defense", None), ("influence", Some(r)), ("move", Some(1)), ("defense", None)] {
                let id = held(&mut g, "BQ109", 0);
                let a = Action { card_id: Some(id), option: Some(key.into()), region, ..Action::new("play") };
                if key == "influence" {
                    assert!(g.apply(0, Action { region: Some(0), ..a.clone() }).is_err());
                }
                let cost = g.resources(0);
                if key == "move" {
                    let c = core(&mut g, 0, "BQ043", false);
                    g.set_exhausted(&c, true);
                }
                g.apply(0, a).unwrap();
                finish(&mut g);
                assert_eq!(g.resources(0), cost - 1);
            }
            assert_eq!(g.players[0].hand.len(), 2);
            assert_eq!(g.regions[r].influence, [1, 0]);
            let (r, c) = g.field_core(0).unwrap();
            assert_eq!(r, 1);
            assert!(!c.exhausted);
            let defense = g.defense(c, r);
            g.turn += 1;
            assert_eq!(g.defense(g.field_core(0).unwrap().1, r) + 1, defense);
            assert_eq!(g.players[0].graveyard.iter().filter(|c| c.definition == "BQ109").count(), 4);
        }
    }

    #[test]
    fn tomb_rewards_the_winner_and_shields_the_core_whether_deployment_is_accepted_or_declined() {
        for mode in ["duel", "teams"] {
            for deploy in [false, true] {
                let mut g = game(mode);
                let visitor = core(&mut g, 1, "BQ044", false);
                core(&mut g, 0, "BQ046", true);
                society(&mut g, 1, "MSBQ02");
                fund(&mut g, 1, "JC125", 1);
                let held = held(&mut g, "BQ112", 1);
                g.begin_window(Window::Action(g.team(1)));
                g.apply(1, Action { card_id: Some(held), ..Action::new("play") }).unwrap();
                finish(&mut g);
                let r = g.regions.len() - 1;
                assert_eq!(g.pending.as_ref().unwrap().seat, 1);
                accept(&mut g);
                assert_eq!(g.players[1].hand.len(), 1);
                choose(&mut g, &[&visitor]);
                assert_eq!(g.board(&visitor).unwrap().0, r);
                assert!(g.move_on_board_instance(&visitor, 1));
                win(&mut g, 0, r);
                accept(&mut g);
                choose(&mut g, if deploy { &["accept"] } else { &[] });
                assert_eq!(g.players[0].honor, 2);
                let shield = if deploy {
                    let (r, c) = g.field_core(0).unwrap();
                    assert_eq!(r, 0);
                    c.shield
                } else { g.parked_core(0).unwrap().shield };
                assert_eq!(shield, 1);
            }
        }
    }

    #[test]
    fn cicada_house_modifies_its_scorers_shown_value_and_offers_one_core_invocation_on_victory() {
        for mode in ["duel", "teams"] {
            let mut g = game(mode);
            let c = core(&mut g, 0, "BQ043", false);
            scored(&mut g, 0, "BQ113");
            for seat in 0..g.capacity() { g.players[seat].deck = vec![g.make_card("JC125", seat)]; }
            let r = task(&mut g, 0, "BQ113");
            accept(&mut g);
            for _ in 0..g.capacity() {
                let p = g.pending.as_ref().unwrap();
                let card = p.choice.options[0].id.clone();
                choose(&mut g, &[&card]);
            }
            while g.pending.as_ref().is_some_and(|p| p.choice.kind == "mystic-reward") { choose(&mut g, &[]); }
            while let Some(p) = &g.pending {
                match p.choice.kind.as_str() {
                    "moveCore" => choose(&mut g, &[&c]),
                    "trigger" => accept(&mut g),
                    k => panic!("unexpected choice {k}"),
                }
                finish(&mut g);
            }
            let outcome = g.mystic_history.last().unwrap();
            assert_eq!(outcome.winner_team, Some(g.team(0)));
            assert!(outcome.shown.iter().all(|s| s.value == i64::from(s.seat == 0)));
            assert_eq!(g.board(&c).unwrap().0, r);
            assert_eq!(tokens(&g, 0, "TK010"), 1);
        }
    }

    #[test]
    fn tundra_grants_black_icons_and_defense_only_to_the_personal_core_in_play() {
        for mode in ["duel", "teams"] {
            let mut g = game(mode);
            let c = core(&mut g, 0, "BQ046", false);
            let other = core(&mut g, 1, "BQ046", false);
            let r = task(&mut g, 0, "BQ114");
            accept(&mut g);
            assert_eq!(g.players[0].honor, 1);
            choose(&mut g, &[]);
            assert_eq!(g.board(&c).unwrap().0, 0);
            win(&mut g, 0, r);
            let base = catalog::card("BQ046").permanent_icons;
            for n in [0, 2] {
                g.players[0].society_zone.loss_control = n;
                let actual = g.board(&c).unwrap().1;
                let printed = g.board(&other).unwrap().1;
                assert_eq!(g.character_icon_parts(actual, 0).0, base.add(Icons { combat: n, investigation: 1, influence: 1 }));
                assert_eq!(g.character_icon_parts(printed, 0).0, base);
                assert_eq!(g.defense(actual, 0), g.defense(printed, 0) + 1);
            }
        }
    }

    #[test]
    fn submerged_district_invokes_on_arrival_and_optional_draw_belongs_to_its_scorer() {
        for mode in ["duel", "teams"] {
            let mut g = game(mode);
            let c = core(&mut g, 0, "BQ043", false);
            scored(&mut g, 0, "BQ115");
            scored(&mut g, 1, "BQ115");
            let r = task(&mut g, 0, "BQ115");
            accept(&mut g);
            choose(&mut g, &[&c]);
            assert_eq!(g.board(&c).unwrap().0, r);
            assert_eq!(tokens(&g, 0, "TK010"), 1);
            assert_eq!(g.pending.as_ref().unwrap().seat, 0);
            accept(&mut g);
            assert_eq!(g.players[0].hand.len(), 1);
            assert!(g.players[1].hand.is_empty());
        }
    }

    #[test]
    fn settlement_discounts_paid_core_deploy_and_reveal_and_preserves_the_entry_trigger() {
        for mode in ["duel", "teams"] {
            for reveal in [false, true] {
                let mut g = game(mode);
                let id = core(&mut g, 0, "BQ043", !reveal);
                let r = task(&mut g, 0, "BQ116");
                accept(&mut g);
                if reveal { choose(&mut g, &[]); }
                assert_eq!(tokens(&g, 0, "TK010"), 1);
                win(&mut g, 0, r);
                if reveal {
                    choose(&mut g, &[]);
                    g.board_mut(&id).unwrap().face_down = true;
                }
                fund(&mut g, 0, "JC056", 2);
                let card = g.make_card("BQ117", 0);
                g.players[0].deck = vec![card];
                let a = Action { card_id: Some(id), region: (!reveal).then_some(0),
                    ..Action::new(if reveal { "reveal" } else { "deploy" }) };
                g.apply(0, a).unwrap();
                assert_eq!(g.resources(0), 0);
                assert!(g.field_core(0).is_some());
                assert_eq!(g.pending.as_ref().unwrap().choice.kind, "trigger");
                choose(&mut g, &["accept"]);
                assert!(!g.stack.is_empty());
                finish(&mut g);
                let target = g.pending.as_ref().unwrap().choice.options[0].id.clone();
                choose(&mut g, &[&target]);
                assert_eq!(g.players[0].deck[0].definition, "BQ117");
            }
        }
    }

    #[test]
    fn runaway_town_can_exhaust_zero_or_multiple_own_research_and_counts_only_own_undead() {
        for mode in ["duel", "teams"] {
            for count in [0, 2] {
                let mut g = game(mode);
                let host = g.regions[0].card.id.clone();
                let a = attached(&mut g, "BQ075", 0, &host);
                let b = attached(&mut g, "BQ076", 0, &host);
                attached(&mut g, "BQ075", 1, &host);
                let spent = attached(&mut g, "BQ075", 0, &host);
                g.set_exhausted(&spent, true);
                let r = task(&mut g, 0, "BQ117");
                choose(&mut g, &["region:1"]);
                finish(&mut g);
                assert_eq!(g.pending.as_ref().unwrap().choice.options.len(), 2);
                let research = [a.as_str(), b.as_str()];
                choose(&mut g, &research[..count]);
                assert_eq!(tokens(&g, 0, "TK001"), count);
                assert_eq!(g.in_play(&a).unwrap().1.exhausted, count != 0);
                let enemy = g.make_generated(crate::generated::GeneratedKind::Walker, 1);
                g.regions[1].cards.push(enemy);
                win(&mut g, 0, r);
                choose(&mut g, &["region:1"]);
                finish(&mut g);
                assert_eq!(g.regions[1].influence[0], count as u32);
            }
        }
    }
}
