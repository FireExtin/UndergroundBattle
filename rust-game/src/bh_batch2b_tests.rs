use crate::{batch4_markers::MarkerKind, core_zone::CoreZone, model::*, unit_support::*};
use crate::jc029_tests::pass_top;

fn action(kind: &str, card: &str, ability: &str) -> Action {
    Action { card_id: Some(card.into()), ability_id: Some(ability.into()), ..Action::new(kind) }
}

fn play(g: &mut Game, id: &str, host: &str) -> String {
    fund(g, 0, id, crate::catalog::card(id).cost as usize);
    let hand = held(g, id, 0);
    act(g, 0, Action { card_id: Some(hand), target_id: Some(host.into()), ..Action::new("play") });
    pass_top(g);
    g.attachments.last().unwrap().card.id.clone()
}

fn blood(g: &mut Game, host: &str) -> String {
    let c = g.make_card("XQ14", 0);
    let id = c.id.clone();
    g.attach_card(c, host);
    id
}

#[test]
fn bh19_sacrifices_blood_for_discount_and_can_feed_two_vampires() {
    let mut g = game();
    fund(&mut g, 0, "BH19", 1);
    let vampires = [field(&mut g, "JC029", 0), field(&mut g, "JC029", 0)];
    let bloods: Vec<_> = vampires.iter().map(|id| blood(&mut g, id)).collect();
    let hand = held(&mut g, "BH19", 0);
    let deploy = Action { card_id: Some(hand), region: Some(0), ..Action::new("deploy") };
    reject(&mut g, 0, Action { cost_selected: Some(vec![bloods[0].clone(); 2]), ..deploy.clone() });
    act(&mut g, 0, Action { cost_selected: Some(bloods), ..deploy });
    pass_top(&mut g);
    assert_eq!(g.resources(0), 0);
    assert!(g.attachments.is_empty());
    let adele = g.regions[0].cards.iter().find(|c| c.definition == "BH19").unwrap().id.clone();
    g.remove_dead(&adele, RemovalCause::Sacrifice);
    g.drive().unwrap();
    assert_eq!(g.pending.as_ref().unwrap().choice.max, Some(2));
    choose(&mut g, vampires.to_vec());
    pass_top(&mut g);
    for _ in 0..2 {
        let id = g.pending.as_ref().unwrap().choice.options[0].id.clone();
        choose(&mut g, vec![id]);
    }
    assert_eq!(g.attachments.iter().map(|a| &a.host_id).collect::<Vec<_>>(), vampires.iter().collect::<Vec<_>>());
}

#[test]
fn bh20_secret_play_without_moon_and_hide_needs_three_advances() {
    for advances in [2, 3] {
        let mut g = game();
        fund(&mut g, 0, "BH20", 4);
        let host = field(&mut g, "JC125", 0);
        let hand = held(&mut g, "BH20", 0);
        act(&mut g, 0, Action { card_id: Some(hand), target_id: Some("society:p0".into()),
            option: Some("secret-plan".into()), ..Action::new("play") });
        pass_top(&mut g);
        let plan = g.attachments[0].card.id.clone();
        assert!(g.attachments[0].card.face_down);
        for _ in 0..advances {
            act(&mut g, 0, action("activate", &plan, crate::batch4_plans::ADVANCE));
            pass_top(&mut g);
        }
        act(&mut g, 0, action("activate", &plan, "hide"));
        pass_top(&mut g);
        assert!(g.attachments.is_empty());
        if advances == 3 {
            choose(&mut g, vec![host.clone()]);
            assert!(g.regions[0].cards.iter().any(|c| c.face_down));
        } else {
            assert!(g.pending.is_none());
            assert!(!g.board(&host).unwrap().1.face_down);
        }
    }
}

#[test]
fn bh21_death_uses_owners_own_core_zone_and_removes_one_rest() {
    let mut g = game();
    for owner in [0, 2] {
        let card = g.make_core("BQ046", owner);
        g.core_zones.push(CoreZone { owner, definition: "BQ046".into(), rest: 2, card: Some(card) });
    }
    let clock = field(&mut g, "BH21", 0);
    g.remove_dead(&clock, RemovalCause::Sacrifice);
    g.drive().unwrap();
    choose(&mut g, vec!["accept".into()]);
    pass_top(&mut g);
    assert_eq!([g.core_zones[0].rest, g.core_zones[1].rest], [1, 2]);
}

#[test]
fn bh22_secrecy_buffs_and_selected_core_pays_with_a_character() {
    let mut g = game();
    let tiga = field(&mut g, "BH22", 0);
    reject(&mut g, 0, action("activate", &tiga, "barrier"));
    g.add_society_markers(0, 0, 2);
    assert_eq!(g.defense(g.board(&tiga).unwrap().1, 0), 3);
    act(&mut g, 0, action("activate", &tiga, "barrier"));
    pass_top(&mut g);
    assert!(g.has_barrier(g.board(&tiga).unwrap().1));
    assert_eq!(g.defense(g.board(&tiga).unwrap().1, 0), 2);

    let mut g = game();
    let card = g.make_core("BH22", 0);
    g.core_zones.push(CoreZone { owner: 0, definition: "BH22".into(), rest: 0, card: Some(card) });
    let caller = field(&mut g, "BH29", 0);
    let fee = field(&mut g, "JC125", 0);
    g.players[0].honor = 2;
    act(&mut g, 0, action("activate", &caller, "invoke"));
    pass_top(&mut g);
    choose(&mut g, vec![fee.clone()]);
    assert!(g.board(&fee).is_none());
    assert_eq!(g.players[0].society_zone.secrecy, 1);
}

#[test]
fn bh26_pays_time_markers_and_ignores_noncharacter_top_card() {
    for (definition, reveal_character) in [("JC125", true), ("BH03", false)] {
        let mut g = game();
        fund(&mut g, 0, "BH26", 1);
        let attachment = play(&mut g, "BH26", "society:p0");
        g.place_markers_as(0, &attachment, MarkerKind::Time, 2);
        let c = g.make_card(definition, 0);
        let top_id = c.id.clone();
        g.players[0].deck.insert(0, c);
        act(&mut g, 0, Action { region: Some(1), cost_selected: Some(vec![format!("{attachment}:0"), format!("{attachment}:1")]),
            ..action("activate", &attachment, "release") });
        pass_top(&mut g);
        assert!(g.attachments[0].card.exhausted);
        assert_eq!(g.attachments[0].card.time_markers, 0);
        if reveal_character {
            choose(&mut g, vec![top_id.clone()]);
            assert!(g.regions[1].cards.iter().any(|c| c.definition == definition && c.hide_at_end));
        } else {
            assert_eq!(g.players[0].deck[0].id, top_id);
            assert!(g.pending.is_none());
        }
    }
}

#[test]
fn bh28_target_can_pay_to_keep_secrecy() {
    for paid in [false, true] {
        let mut g = game();
        fund(&mut g, 2, "BH28", 2);
        g.add_society_markers(2, 0, 1);
        let thief = g.make_card("BH28", 0);
        g.enter_placed_character(thief, 0, 0, false, false);
        g.drive().unwrap();
        choose(&mut g, vec!["p2".into()]);
        pass_top(&mut g);
        assert_eq!(g.pending.as_ref().unwrap().seat, 2);
        choose(&mut g, if paid { vec!["pay".into()] } else { vec![] });
        assert_eq!(g.players[2].society_zone.secrecy, u32::from(paid));
        assert_eq!(g.players[0].society_zone.secrecy, u32::from(!paid));
    }
}

#[test]
fn bh30_enemy_chooses_only_own_character_and_caster_gets_honor() {
    let mut g = game();
    fund(&mut g, 0, "BH30", 1);
    let friend = field(&mut g, "JC125", 0);
    let enemy = field(&mut g, "JC125", 2);
    let hand = held(&mut g, "BH30", 0);
    act(&mut g, 0, Action { target_id: Some("p2".into()), ..action("play", &hand, "resign") });
    pass_top(&mut g);
    let p = g.pending.as_ref().unwrap();
    assert_eq!(p.seat, 2);
    assert_eq!(p.choice.options.len(), 1);
    choose(&mut g, vec![enemy]);
    assert!(g.regions[0].cards.iter().any(|c| c.controller == 2 && c.face_down));
    assert!(!g.board(&friend).unwrap().1.face_down);
    assert_eq!(g.players[0].honor, 1);
}

#[test]
fn bh33_fires_only_above_asset_count_even_if_assets_are_exhausted() {
    let mut g = game();
    let monitor = play(&mut g, "BH33", "society:p0");
    fund(&mut g, 2, "BH28", 1);
    g.players[2].assets[0].exhausted = true;
    let cheap = g.make_card("BH15", 2);
    g.enter_placed_character(cheap, 2, 0, false, false);
    g.drive().unwrap();
    assert!(g.stack.is_empty());
    let costly = g.make_card("BH19", 2);
    let id = costly.id.clone();
    g.enter_placed_character(costly, 2, 0, false, false);
    g.drive().unwrap();
    pass_top(&mut g);
    assert!(g.in_play(&monitor).is_none());
    assert!(g.board(&id).is_none());
}

#[test]
fn bh34_only_targets_enemy_and_control_ends_on_departure() {
    let mut g = game();
    let friendly = field(&mut g, "JC125", 0);
    let host = field(&mut g, "JC125", 2);
    let invalid = held(&mut g, "BH34", 0);
    reject(&mut g, 0, Action { card_id: Some(invalid), target_id: Some(friendly), ..Action::new("play") });
    play(&mut g, "BH34", &host);
    choose(&mut g, vec!["lock".into()]);
    pass_top(&mut g);
    assert_eq!(g.board(&host).unwrap().1.lock_markers, 1);
    let instrument = play(&mut g, "BH34", &host);
    choose(&mut g, vec!["control".into()]);
    pass_top(&mut g);
    assert_eq!(g.board(&host).unwrap().1.controller, 0);
    g.remove_dead(&instrument, RemovalCause::Destroy);
    assert_eq!(g.board(&host).unwrap().1.controller, 2);
}

#[test]
fn bh35_reveal_moves_a_physical_corpse_to_grave_without_spending_deck() {
    let mut g = game();
    fund(&mut g, 0, "BH35", 2);
    let id = field(&mut g, "BH35", 0);
    g.board_mut(&id).unwrap().face_down = true;
    let count = g.players[0].deck.len();
    act(&mut g, 0, Action { card_id: Some(id), ..Action::new("reveal") });
    pass_top(&mut g);
    choose(&mut g, vec!["accept".into()]);
    pass_top(&mut g);
    assert_eq!(g.players[0].deck.len(), count);
    let corpse = &g.players[0].graveyard[0];
    assert_eq!(corpse.definition, "XQ46");
    assert!(!corpse.is_generated());
}
