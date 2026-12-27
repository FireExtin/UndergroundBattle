use crate::{batch4_markers::MarkerKind, jc029_tests::pass_top, model::*, rules::Event, unit_support::*};

fn top(g: &mut Game, ids: &[&str]) {
    for id in ids.iter().rev() {
        let c = g.make_card(id, 0);
        g.players[0].deck.insert(0, c);
    }
}

fn attach(g: &mut Game, definition: &str, host: &str) -> String {
    let c = g.make_card(definition, 0);
    let id = c.id.clone();
    g.attach_card(c, host);
    g.drive().unwrap();
    id
}

#[test]
fn bh38_selects_a_kind_again_for_each_revealed_card() {
    let mut g = game();
    top(&mut g, &["JC125", "BQ091", "BH37"]);
    fund(&mut g, 0, "BH38", 3);
    let hand = held(&mut g, "BH38", 0);
    act(&mut g, 0, Action { card_id: Some(hand), ..Action::new("play") });
    pass_top(&mut g);
    for kind in ["character", "spell", "spell"] { choose(&mut g, vec![kind.into()]); }
    assert_eq!(g.players[0].hand.iter().map(|c| c.definition.as_str()).collect::<Vec<_>>(), ["JC125", "BH37"]);
    assert!(g.players[0].graveyard.iter().any(|c| c.definition == "BQ091"));
}

#[test]
fn bh39_triggers_on_deck_to_grave_and_counts_secrecy_as_temporary_icons() {
    let mut g = game();
    let region = g.regions[0].card.id.clone();
    attach(&mut g, "BQ091", &region);
    let source = field(&mut g, "BH39", 0);
    g.add_society_markers(0, 0, 2);
    assert_eq!(g.character_icon_parts(g.board(&source).unwrap().1, 0).1.investigation, 2);
    top(&mut g, &["BH39"]);
    g.mill_cards_with_cause(0, 1, None).unwrap();
    g.drive().unwrap();
    choose(&mut g, vec!["region:0".into()]);
    pass_top(&mut g);
    assert_eq!(g.regions[0].influence[0], 1);
}

#[test]
fn bh43_converts_white_investigation_for_friendly_black_characters_and_cannot_be_locked() {
    let mut g = game();
    let leader = field(&mut g, "BH43", 0);
    let ally = field(&mut g, "BH39", 0);
    let enemy = field(&mut g, "BH43", 2);
    g.add_society_markers(0, 0, 2);
    let (black, white, _) = g.character_icon_parts(g.board(&ally).unwrap().1, 0);
    assert_eq!((black.investigation, white.investigation), (2, 0));
    assert_eq!(g.character_icon_parts(g.board(&enemy).unwrap().1, 0).1.investigation, 3);
    assert!(g.place_markers_as(2, &leader, MarkerKind::Lock, 1).is_none());
}

#[test]
fn bh44_only_plays_from_grave_and_protects_its_character_host() {
    let mut g = game();
    fund(&mut g, 0, "BH44", 2);
    let host = field(&mut g, "JC125", 0);
    let id = held(&mut g, "BH44", 0);
    let play = Action { card_id: Some(id.clone()), target_id: Some(host.clone()), ..Action::new("play") };
    reject(&mut g, 0, play.clone());
    let card = g.remove_hand(0, &id).unwrap();
    g.commit_owner_grave(card, None);
    let before = g.defense(g.board(&host).unwrap().1, 0);
    act(&mut g, 0, play);
    pass_top(&mut g);
    let enemy = g.make_card("BH40", 2);
    let attached = g.board(&host).unwrap().1;
    assert_eq!(g.defense(attached, 0), before + 1);
    assert!(!g.host_domain_targetable(&g.source_snapshot(&enemy, None), attached));
}

#[test]
fn bh49_splits_three_revealed_cards_across_the_three_zones() {
    let mut g = game();
    let host = field(&mut g, "JC125", 0);
    let elder = field(&mut g, "BH49", 0);
    top(&mut g, &["JC125", "BQ091", "BH37"]);
    g.remove_dead(&elder, RemovalCause::Sacrifice);
    g.drive().unwrap();
    choose(&mut g, vec![host.clone()]);
    pass_top(&mut g);
    let option = g.pending.as_ref().unwrap().choice.options[0].id.clone();
    choose(&mut g, vec![option]);
    let option = g.pending.as_ref().unwrap().choice.options[0].id.clone();
    choose(&mut g, vec![option]);
    assert_eq!(g.players[0].hand[0].definition, "JC125");
    assert_eq!(g.sealed_cards[0].host_id, host);
    assert_eq!(g.sealed_cards[0].card.definition, "BQ091");
    assert!(g.players[0].graveyard.iter().any(|c| c.definition == "BH37"));
}

#[test]
fn bh54_hand_activation_pays_and_blinks_when_secrecy_is_live() {
    let mut g = game();
    let host = field(&mut g, "JC125", 0);
    let salvation = held(&mut g, "BH54", 0);
    fund(&mut g, 0, "JC125", 2);
    g.add_society_markers(0, 0, 1);
    act(&mut g, 0, Action { card_id: Some(salvation), target_id: Some(host.clone()),
        ability_id: Some("blink".into()), ..Action::new("activate") });
    pass_top(&mut g);
    assert!(g.board(&host).is_none());
    assert!(g.regions[0].cards.iter().any(|c| c.definition == "JC125" && !c.face_down));
    assert_eq!(g.resources(0), 0);
}

#[test]
fn bh55_renown_places_the_top_card_as_an_exhausted_asset() {
    let mut g = game();
    let source = field(&mut g, "BH42", 0);
    let region = g.regions[0].card.id.clone();
    attach(&mut g, "BH55", "society:p0");
    top(&mut g, &["JC125"]);
    let source = g.source_snapshot(g.board(&source).unwrap().1, Some(0));
    let ability = crate::renown::renown_ability(&region);
    let frame = g.make_frame(0, source, &ability, vec![], vec![], None);
    g.resolve_frame(frame).unwrap();
    g.drive().unwrap();
    choose(&mut g, vec!["accept".into()]);
    pass_top(&mut g);
    assert_eq!(g.players[0].assets[0].definition, "JC125");
    assert!(g.players[0].assets[0].exhausted && !g.players[0].assets[0].face_down);
}

#[test]
fn bh56_consumes_time_then_places_the_first_facility_and_refills() {
    let mut g = game();
    let tracker = attach(&mut g, "BH56", "society:p0");
    top(&mut g, &["JC125", "BQ091", "BH37"]);
    for remaining in [1, 0] {
        let src = g.source_snapshot(g.in_play(&tracker).unwrap().1, None);
        g.emit_event(0, src, Event::EndStep);
        g.drive().unwrap();
        pass_top(&mut g);
        assert_eq!(g.in_play(&tracker).unwrap().1.time_markers, remaining);
    }
    let src = g.source_snapshot(g.in_play(&tracker).unwrap().1, None);
    g.emit_event(0, src, Event::EndStep);
    g.drive().unwrap();
    pass_top(&mut g);
    let region = g.regions[0].card.id.clone();
    choose(&mut g, vec![region]);
    assert_eq!(g.in_play(&tracker).unwrap().1.time_markers, 2);
    assert!(g.attachments.iter().any(|a| a.card.definition == "BQ091"));
    assert_eq!(g.players[0].deck[0].definition, "BH37");
}

#[test]
fn bh57_selected_subtype_lets_the_other_side_pay_to_draw() {
    let mut g = game();
    let rival = attach(&mut g, "BH57", "society:p0");
    pass_top(&mut g);
    choose(&mut g, vec!["人类".into()]);
    assert_eq!(g.pending.as_ref().unwrap().seat, 2);
    choose(&mut g, vec!["法师".into()]);
    assert_eq!(g.in_play(&rival).unwrap().1.rival_subtypes, ["人类", "法师"]);
    fund(&mut g, 2, "JC125", 1);
    let entrant = g.make_card("BH39", 0);
    g.enter_placed_character(entrant, 0, 0, false, false);
    g.drive().unwrap();
    while g.pending.is_none() && !g.stack.is_empty() { pass_top(&mut g); }
    assert_eq!(g.pending.as_ref().unwrap().seat, 2);
    choose(&mut g, vec!["pay".into()]);
    assert_eq!(g.players[2].hand.len(), 1);
}
