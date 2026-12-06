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
        for (key, invalidated) in [("recruit-assets", false), ("recruit-honor", false), ("recruit-honor", true)] {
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
            g.regions[0].card = g.make_card("DQJC112", 0);
            field(&mut g, "JC125", 1);
            let hidden = field(&mut g, "JC125", 0);
            g.board_mut(&hidden).unwrap().face_down = true;
            g.apply(0, action).unwrap();
            if invalidated { field(&mut g, "JC125", 0); }
            finish(&mut g);
            assert_eq!(g.regions[0].cards.iter().filter(|c| c.definition == "TK003" && c.is_generated()).count(), usize::from(!invalidated));
            assert_eq!(g.resources(0), if key == "recruit-assets" { 0 } else { 3 });
            assert_eq!(g.players[0].honor, if key == "recruit-assets" { 2 } else { 0 });
        }
    }
}

#[test]
fn militia_search_needs_the_same_city_and_arms_only_its_own_nonmagical_human() {
    for mode in ["duel", "teams"] {
        for replaced in [false, true] {
            let mut g = game(mode);
            let id = society(&mut g, 0, "MSLC06");
            g.regions[0].card = g.make_card("DQJC112", 0);
            let passerby = g.make_card("JC125", 0);
            let uid = passerby.id.clone();
            g.players[0].deck = vec![passerby];
            fund(&mut g, 0, "JC125", 3);
            g.apply(0, Action { region: Some(0), ..activate(&id, "recruit") }).unwrap();
            if replaced { g.regions[0].card = g.make_card("DQJC112", 0); }
            finish(&mut g);
            if replaced { assert!(g.pending.is_none()); assert_eq!(g.players[0].deck[0].id, uid); }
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
