use crate::{effect_plan::GrantedKeyword, model::*, unit_support::*};

fn action(kind: &str, card: &str, ability: &str) -> Action {
    Action { card_id: Some(card.into()), ability_id: Some(ability.into()), ..Action::new(kind) }
}

fn settle(g: &mut Game) {
    for _ in 0..64 {
        if g.pending.is_some() {
            resolve_choice(g);
        } else if g.stack.is_empty() && g.effects.is_empty() {
            return;
        } else {
            pass(g);
        }
    }
    panic!("BH effect did not finish");
}

fn attach(g: &mut Game, card: &str, host: &str) {
    let hand = held(g, card, 0);
    act(g, 0, Action { card_id: Some(hand), target_id: Some(host.into()), ..Action::new("play") });
    crate::jc029_tests::pass_top(g);
}

#[test]
fn bh01_deploy_generates_one_website_with_initiative_icon() {
    let mut g = game();
    fund(&mut g, 0, "BH01", 3);
    let hand = held(&mut g, "BH01", 0);
    act(&mut g, 0, Action { card_id: Some(hand), region: Some(0), ..Action::new("deploy") });
    crate::jc029_tests::pass_top(&mut g);
    choose(&mut g, vec!["accept".into()]);
    settle(&mut g);
    let site = &g.attachments[0];
    assert_eq!(site.card.definition, "TK012");
    assert!(site.card.is_generated());
    assert_eq!(site.host_id, g.regions[0].card.id);
    assert_eq!(g.attachment_current_icons(&site.card, 0).investigation, 1);
    g.first_team = 1;
    assert_eq!(g.attachment_current_icons(&site.card, 0).investigation, 0);
    let id = site.card.id.clone();
    g.remove_dead(&id, RemovalCause::Destroy);
    assert!(g.attachments.is_empty() && g.players[0].graveyard.is_empty());
}

#[test]
fn bh02_only_terminates_at_or_below_discarded_printed_cost() {
    for (fee, terminated) in [("BH03", true), ("BH15", false)] {
        let mut g = game();
        let mage = field(&mut g, "BH02", 0);
        let target = field(&mut g, "JC125", 2);
        fund(&mut g, 0, "BH02", 3);
        fund(&mut g, 2, "BH03", 2);
        let discard = held(&mut g, fee, 0);
        let spell = held(&mut g, "BH03", 2);
        g.begin_window(Window::Action(1));
        act(&mut g, 2, Action { target_id: Some(target), option: Some("combat".into()),
            ..action("play", &spell, "infuse") });
        let target = g.stack[0].id.clone();
        pass(&mut g);
        pass(&mut g);
        act(&mut g, 0, Action { target_id: Some(target.clone()), cost_selected: Some(vec![discard]),
            ..action("activate", &mage, "counter") });
        top(&mut g);
        assert_eq!(!g.stack.iter().any(|s| s.id == target), terminated);
        assert!(g.players[0].graveyard.iter().any(|c| c.definition == fee));
    }
}

#[test]
fn bh03_modes_grant_only_the_declared_stat() {
    for (mode, defense, combat) in [("combat", 0, 2), ("defense", 2, 0)] {
        let mut g = game();
        fund(&mut g, 0, "BH03", 2);
        let card = held(&mut g, "BH03", 0);
        let target = field(&mut g, "JC125", 2);
        let before = g.board(&target).unwrap().1;
        let base_defense = g.defense(before, 0);
        let base_combat = g.current_icons(before, 0).combat;
        act(&mut g, 0, Action { target_id: Some(target.clone()), option: Some(mode.into()),
            ..action("play", &card, "infuse") });
        settle(&mut g);
        let after = g.board(&target).unwrap().1;
        assert_eq!(g.defense(after, 0), base_defense + defense);
        assert_eq!(g.current_icons(after, 0).combat, base_combat + combat);
    }
}

#[test]
fn bh05_two_advances_transform_in_selected_region_and_keep_markers() {
    use crate::batch4_plans::ADVANCE;

    let mut g = game();
    g.add_society_markers(0, 0, 1);
    let before = g.players[0].hand.len();
    fund(&mut g, 0, "BH05", 4);
    let hand = held(&mut g, "BH05", 0);
    act(&mut g, 0, Action {
        card_id: Some(hand), target_id: Some("society:p0".into()),
        option: Some("secret-plan".into()), ..Action::new("play")
    });
    top(&mut g);
    let id = g.attachments[0].card.id.clone();
    assert!(g.attachments[0].card.face_down);
    act(&mut g, 0, action("activate", &id, ADVANCE));
    top(&mut g);
    assert_eq!(g.attachments[0].card.advancement_markers, 1);
    act(&mut g, 0, action("activate", &id, ADVANCE));
    crate::jc029_tests::pass_top(&mut g);
    assert_eq!(g.pending.as_ref().unwrap().choice.min, Some(1));
    choose(&mut g, vec!["region:1".into()]);
    settle(&mut g);
    assert!(g.attachments.is_empty());
    let (r, mentor) = g.board(&id).unwrap();
    assert_eq!((r, mentor.definition.as_str(), mentor.advancement_markers), (1, "ZHBH05", 2));
    assert_eq!(g.current_icons(mentor, 1).investigation, 2);
    assert_eq!(g.players[0].hand.len(), before + 1);
    act(&mut g, 0, action("activate", &id, "advance"));
    settle(&mut g);
    assert_eq!(g.board(&id).unwrap().1.advancement_markers, 3);
    g.remove_dead(&id, RemovalCause::Destroy);
    assert!(g.players[0].graveyard.iter().any(|c| c.definition == "BH05" && c.advancement_markers == 0));
}

#[test]
fn bh06_loots_once_and_grants_cunning_only_to_its_host() {
    let mut g = game();
    fund(&mut g, 0, "BH06", 1);
    let host = field(&mut g, "BH02", 0);
    let unenchanted = field(&mut g, "JC125", 0);
    let fee = held(&mut g, "BH15", 0);
    let deck = g.players[0].deck.len();
    attach(&mut g, "BH06", &host);
    choose(&mut g, vec!["accept".into()]);
    crate::jc029_tests::pass_top(&mut g);
    assert_eq!(g.players[0].deck.len(), deck - 1);
    choose(&mut g, vec![fee]);
    assert_eq!(g.players[0].hand.len(), 1);
    let card = &g.attachments[0].card;
    assert_eq!(card.definition, "BH06");
    assert!(!g.gained_keyword(g.board(&unenchanted).unwrap().1, GrantedKeyword::Cunning));

    g.open_region_contest(0, 0);
    for _ in 0..8 {
        if g.pending.is_some() {
            break;
        }
        pass(&mut g);
    }
    assert_eq!(g.regions[0].influence[0], 1, "printed and granted cunning do not stack");
}

#[test]
fn bh08_tracks_hidden_enemies_but_not_friendly_movement() {
    let mut g = game();
    let tracker = field(&mut g, "BH08", 0);
    let friend = field(&mut g, "JC125", 0);
    let enemy = field(&mut g, "JC125", 2);
    g.board_mut(&enemy).unwrap().face_down = true;
    assert!(g.has_mobility(g.board(&tracker).unwrap().1));
    g.first_team = 1;
    assert!(!g.has_mobility(g.board(&tracker).unwrap().1));
    assert!(g.move_on_board_instance(&friend, 1));
    g.drive().unwrap();
    assert!(g.pending.is_none());
    assert!(g.move_on_board_instance(&enemy, 1));
    g.drive().unwrap();
    choose(&mut g, vec!["accept".into()]);
    settle(&mut g);
    assert_eq!(g.board(&enemy).unwrap().1.lock_markers, 1);
    assert_eq!(g.board(&friend).unwrap().1.lock_markers, 0);
    assert_eq!(g.current_icons(g.board(&tracker).unwrap().1, 0).investigation, 1);
}

#[test]
fn bh13_discard_recovers_to_a_valid_friendly_host() {
    let mut g = game();
    let friend = field(&mut g, "JC125", 0);
    let enemy = field(&mut g, "JC125", 2);
    let card = held(&mut g, "BH13", 0);
    let base = g.defense(g.board(&friend).unwrap().1, 0);
    let combat = g.current_icons(g.board(&friend).unwrap().1, 0).combat;
    g.discard_hand_card(0, &card).unwrap();
    g.drive().unwrap();
    let options = &g.pending.as_ref().unwrap().choice.options;
    assert!(options.iter().all(|o| o.id != enemy));
    choose(&mut g, vec![friend.clone()]);
    settle(&mut g);
    assert!(g.players[0].graveyard.is_empty());
    assert_eq!(g.attachments[0].host_id, friend);
    let host = g.board(&friend).unwrap().1;
    assert_eq!(g.defense(host, 0), base + 2);
    assert_eq!(g.current_icons(host, 0).combat, combat + 1);
    assert!(g.has_renown(host));
}

#[test]
fn bh14_sacrifices_current_hunter_and_protects_only_controlled_characters() {
    let mut g = game();
    let host = field(&mut g, "JC125", 0);
    let survivor = field(&mut g, "JC125", 0);
    let enemy = field(&mut g, "JC125", 2);
    fund(&mut g, 0, "BH14", 4);
    attach(&mut g, "BH14", &host);
    let printed_host = g.board(&host).unwrap().1;
    assert!(g.current_subtypes(printed_host).contains(&"猎手".into()));
    assert!(g.has_barrier(printed_host));
    g.first_team = 1;
    assert!(!g.has_barrier(g.board(&host).unwrap().1));
    let id = g.attachments[0].card.id.clone();
    act(&mut g, 0, Action { cost_selected: Some(vec![host.clone()]), ..action("activate", &id, "protect") });
    settle(&mut g);
    assert!(g.board(&host).is_none());
    g.destroy_as(2, &survivor);
    g.destroy_as(0, &enemy);
    g.drive().unwrap();
    assert!(g.board(&survivor).is_some() && g.board(&enemy).is_none());
}

#[test]
fn bh15_advances_through_vampire_and_mage_with_distinct_icons() {
    let mut g = game();
    fund(&mut g, 0, "BH15", 5);
    let apprentice = field(&mut g, "BH15", 0);
    reject(&mut g, 0, action("activate", &apprentice, "mage"));
    let blood = g.make_card("XQ14", 0);
    g.commit_owner_grave(blood, None);
    act(&mut g, 0, action("activate", &apprentice, "vampire"));
    crate::jc029_tests::pass_top(&mut g);
    assert_eq!(g.current_subtypes(g.board(&apprentice).unwrap().1), ["吸血鬼"]);
    let blood = g.pending.as_ref().unwrap().choice.options[0].id.clone();
    choose(&mut g, vec![blood]);
    assert_eq!(g.attachments[0].host_id, apprentice);
    act(&mut g, 0, action("activate", &apprentice, "mage"));
    settle(&mut g);
    let card = g.board(&apprentice).unwrap().1;
    assert_eq!(g.current_subtypes(card), ["吸血鬼", "法师"]);
    assert_eq!(g.current_icons(card, 0).investigation, 2);
    assert_eq!(g.defense(card, 0), 3);
    assert_eq!(g.players[0].hand.len(), 1);
}

#[test]
fn bh17_reveal_adds_two_physical_blood_cards_without_using_deck() {
    let mut g = game();
    fund(&mut g, 0, "BH17", 3);
    let id = field(&mut g, "BH17", 0);
    g.board_mut(&id).unwrap().face_down = true;
    let deck = g.players[0].deck.len();
    act(&mut g, 0, Action { card_id: Some(id), ..Action::new("reveal") });
    crate::jc029_tests::pass_top(&mut g);
    choose(&mut g, vec!["accept".into()]);
    settle(&mut g);
    let grave = &g.players[0].graveyard;
    assert_eq!(grave.len(), 2);
    assert_ne!(grave[0].id, grave[1].id);
    assert!(grave.iter().all(|c| c.definition == "XQ14" && !c.is_generated()));
    assert_eq!(g.players[0].deck.len(), deck);
}
