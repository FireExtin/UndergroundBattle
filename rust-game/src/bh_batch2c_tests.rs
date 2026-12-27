use crate::{jc029_tests::pass_top, model::*, unit_support::*};

fn play(g: &mut Game, definition: &str, target: Option<usize>) {
    fund(g, 0, definition, crate::catalog::card(definition).cost as usize);
    let id = held(g, definition, 0);
    act(g, 0, Action { card_id: Some(id), region: target, ..Action::new("play") });
}

fn reveal(g: &mut Game, definition: &str) -> String {
    let id = field(g, definition, 0);
    g.board_mut(&id).unwrap().face_down = true;
    g.world_reveal(0, &id, false).unwrap();
    g.drive().unwrap();
    g.regions[0].cards.iter().find(|c| c.definition == definition).unwrap().id.clone()
}

#[test]
fn bh37_redraws_entire_hand_plus_one_with_secrecy() {
    for secrecy in [0, 1] {
        let mut g = game();
        g.add_society_markers(0, 0, secrecy);
        held(&mut g, "JC125", 0);
        held(&mut g, "JC125", 0);
        play(&mut g, "BH37", None);
        pass_top(&mut g);
        assert_eq!(g.players[0].hand.len(), 2 + secrecy as usize);
        assert_eq!(g.players[0].graveyard.iter().filter(|c| c.definition == "JC125").count(), 2);
    }
}

#[test]
fn bh40_reveal_places_own_undead_hidden() {
    let mut g = game();
    let undead = g.make_card("JC085", 0);
    let id = undead.id.clone();
    g.players[0].graveyard.push(undead);
    reveal(&mut g, "BH40");
    choose(&mut g, vec![id]);
    pass_top(&mut g);
    assert!(g.regions[0].cards.iter().any(|c| c.definition == "JC085" && c.face_down));
    assert!(g.players[0].graveyard.is_empty());
}

#[test]
fn bh42_buffs_industry_and_retreat_depends_on_secrecy() {
    let mut g = game();
    let id = field(&mut g, "BH42", 0);
    let region = g.regions[0].card.id.clone();
    let industry = g.make_card("BQ091", 0);
    let id_industry = industry.id.clone();
    g.attach_card(industry, &region);
    let c = g.board(&id_industry).unwrap().1;
    assert_eq!(crate::catalog::card(&c.definition).subtitle.as_deref(), Some("圣甲虫产业"));
    let icons = g.attachment_current_icons(c, 0);
    assert!(icons.investigation > 0 && icons.influence > 0);
    assert!(!g.has_retreat(g.board(&id).unwrap().1));
    g.add_society_markers(0, 0, 1);
    assert!(g.has_retreat(g.board(&id).unwrap().1));
}

#[test]
fn bh45_entry_starts_mystic_contest() {
    let mut g = game();
    for seat in 0..4 { held(&mut g, "JC125", seat); }
    play(&mut g, "BH45", Some(0));
    pass_top(&mut g);
    assert!(g.mystic_contest.is_some());
}

#[test]
fn bh47_discount_is_live_for_play_and_paid_reveal() {
    let mut g = game();
    let c = g.make_card("BH50", 0);
    let play = g.effective_cost(0, &c);
    let paid_reveal = g.paid_reveal_cost(0, &c);
    field(&mut g, "BH47", 0);
    assert_eq!(g.effective_cost(0, &c), play - 1);
    assert_eq!(g.paid_reveal_cost(0, &c), paid_reveal - 1);
}

#[test]
fn bh48_skips_one_extra_draw_across_players() {
    let mut g = game();
    reveal(&mut g, "BH48");
    pass_top(&mut g);
    g.draw(2, 2).unwrap();
    assert!(g.players[2].hand.is_empty());
    g.draw(1, 1).unwrap();
    assert_eq!(g.players[1].hand.len(), 1);
}

#[test]
fn bh50_reveals_and_seals_its_top_card_for_an_investigation_icon() {
    let mut g = game();
    let c = g.make_card("BH50", 0);
    let id = c.id.clone();
    g.enter_placed_character(c, 0, 0, false, false);
    g.drive().unwrap();
    pass_top(&mut g);
    let before = g.current_icons(g.board(&id).unwrap().1, 0);
    choose(&mut g, vec![id.clone()]);
    assert_eq!(g.sealed_cards[0].host_id, id);
    assert_eq!(g.current_icons(g.board(&id).unwrap().1, 0).investigation, before.investigation + 1);
}

#[test]
fn bh52_reveals_two_wolves_and_counts_only_local_friendly_wolves() {
    let mut g = game();
    let id = reveal(&mut g, "BH52");
    pass_top(&mut g);
    assert_eq!(g.regions[0].cards.iter().filter(|c| c.definition == "TK013" && c.is_generated()).count(), 2);
    let leader = g.board(&id).unwrap().1;
    assert_eq!(g.defense(leader, 0), 3);
    assert_eq!(g.current_icons(leader, 0).influence, 2);
    let wolf = g.regions[0].cards.iter().find(|c| c.definition == "TK013").unwrap().id.clone();
    assert!(g.move_on_board_instance(&wolf, 1));
    assert_eq!(g.defense(g.board(&id).unwrap().1, 0), 2);
}

#[test]
fn bh53_resolves_immediately_and_bars_paid_and_free_reveal() {
    let mut g = game();
    let hidden = field(&mut g, "JC125", 0);
    g.board_mut(&hidden).unwrap().face_down = true;
    play(&mut g, "BH53", None);
    assert!(g.stack.is_empty());
    assert!(g.board(&hidden).unwrap().1.exhausted);
    reject(&mut g, 0, Action { card_id: Some(hidden.clone()), ..Action::new("reveal") });
    g.world_reveal(0, &hidden, false).unwrap();
    assert!(g.board(&hidden).unwrap().1.face_down);
}

#[test]
fn bh58_task_entry_moves_the_original_hidden_instance() {
    let mut g = game();
    let hidden = field(&mut g, "JC125", 0);
    g.board_mut(&hidden).unwrap().face_down = true;
    play(&mut g, "BH58", None);
    pass_top(&mut g);
    choose(&mut g, vec![hidden.clone()]);
    pass_top(&mut g);
    let (region, c) = g.board(&hidden).unwrap();
    assert!(c.face_down);
    assert_eq!(g.regions[region].card.definition, "BH58");
}

#[test]
fn bh40_gambit_exhausts_a_character_instead_of_sacrificing_it() {
    let mut g = game();
    let animal = field(&mut g, "JC125", 0);
    let id = held(&mut g, "BH40", 0);
    act(&mut g, 0, Action { card_id: Some(id), ability_id: Some("gambit".into()),
        cost_selected: Some(vec![animal.clone()]), ..Action::new("activate") });
    assert!(g.board(&animal).unwrap().1.exhausted);
    assert!(g.players[0].graveyard.iter().any(|c| c.definition == "BH40"));
}
