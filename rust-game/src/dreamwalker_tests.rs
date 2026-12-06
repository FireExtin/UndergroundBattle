use crate::{
    catalog, deck,
    effect_plan::{Effect, GenerateRegion, Region},
    generated::GeneratedKind,
    model::{Action, RemovalCause},
    unit_support::*,
};

#[test]
fn unlimited_touch_depends_on_the_starting_society() {
    let touch = catalog::card("XG32");
    assert_eq!(deck::copy_limit_for_society(touch, Some("MSWM04")), None);
    assert_eq!(deck::copy_limit_for_society(touch, None), Some(3));
    assert_eq!(deck::copy_limit_for_society(touch, Some("MSWM01")), Some(3));
    assert_eq!(deck::copy_limit_for_society(catalog::card("XG33"), Some("MSWM04")), Some(3));
}

#[test]
fn blank_print_survives_host_departure_but_does_not_cancel_a_paid_frame() {
    let mut g = game();
    let george = field(&mut g, "JC108", 0);
    let target = field(&mut g, "JZ31", 2);
    fund(&mut g, 0, "JC125", 1);
    act(
        &mut g,
        0,
        Action {
            card_id: Some(george.clone()),
            ability_id: Some("seal-top".into()),
            target_id: Some(target.clone()),
            ..Action::new("activate")
        },
    );
    let curse = g.make_card("JC101", 2);
    g.attach_card(curse, &george);
    top(&mut g);
    assert!(g.sealed_cards.iter().any(|s| s.host_id == target));

    let curse = g.make_card("JC101", 2);
    g.attach_card(curse, &target);
    g.remove_dead(&target, RemovalCause::Destroy);
    g.drive().unwrap();
    assert!(g.pending.is_none());
    assert!(g.players[2].graveyard.iter().any(|c| c.definition == "JZ31" && !c.text_was_blank));
    restore(&mut g);
}

#[test]
fn generating_twilight_adds_two_types_until_the_last_source_leaves() {
    let mut g = game();
    let george = field(&mut g, "JC108", 0);
    fund(&mut g, 0, "JC125", 1);
    act(
        &mut g,
        0,
        Action {
            card_id: Some(george.clone()),
            ability_id: Some("seal-top".into()),
            target_id: Some(george),
            ..Action::new("activate")
        },
    );
    let frame = g.stack.last().unwrap().frame.clone().unwrap();
    let printed = catalog::card(&g.regions[0].card.definition).subtypes.clone();
    g.plan_effects(
        &frame,
        &[Effect::Generate { token: GeneratedKind::Twilight, region: GenerateRegion::Context(Region::CurrentSource), unless_own_character: false }],
    ).unwrap();
    let first = g.attachments.last().unwrap().card.id.clone();
    let second = g.make_generated(GeneratedKind::Twilight, 2);
    let second_id = second.id.clone();
    let district = g.regions[0].card.id.clone();
    g.attach_card(second, &district);
    let augmented = [printed.as_slice(), &["黄昏".into(), "异界".into()]].concat();
    assert_eq!(g.current_subtypes(&g.regions[0].card), augmented);
    g.remove_dead(&first, RemovalCause::Destroy);
    assert_eq!(g.current_subtypes(&g.regions[0].card), augmented);
    g.remove_dead(&second_id, RemovalCause::Destroy);
    assert_eq!(g.current_subtypes(&g.regions[0].card), printed);
    assert!(g.players.iter().all(|p| p.graveyard.iter().all(|c| c.definition != "TK002")));
}

#[test]
fn a_blank_native_source_stops_granting_its_domain_until_detached() {
    let mut g = game();
    let adviser = field(&mut g, "JC060", 0);
    let other = field(&mut g, "JC125", 0);
    let count = |g: &crate::model::Game| g.current_magic_count(g.board(&other).unwrap().1);
    let before = count(&g);
    let curse = g.make_card("JC101", 2);
    let id = curse.id.clone();
    g.attach_card(curse, &adviser);
    assert_eq!(count(&g) + 1, before);
    g.remove_dead(&id, RemovalCause::Destroy);
    assert_eq!(count(&g), before);
}

#[test]
fn hand_activation_checks_the_actual_hand_cost_timing_and_payload() {
    let mut g = game();
    let src = held(&mut g, "JC110", 0);
    let host = field(&mut g, "JC125", 2);
    let action = Action {
        card_id: Some(src),
        ability_id: Some("seal-from-hand".into()),
        target_id: Some(host.clone()),
        ..Action::new("activate")
    };
    reject(&mut g, 0, action.clone());
    fund(&mut g, 0, "JC125", 4);
    reject(&mut g, 2, action.clone());
    reject(&mut g, 0, Action { region: Some(0), ..action.clone() });
    let ordinary = field(&mut g, "JC110", 0);
    reject(&mut g, 0, Action { card_id: Some(ordinary), ..action.clone() });
    g.begin_window(crate::model::Window::End);
    reject(&mut g, 0, action.clone());
    g.begin_window(crate::model::Window::Action(0));
    act(&mut g, 0, action);
    top(&mut g);
    assert_eq!(g.sealed_cards[0].host_id, host);
}

#[test]
fn jc110_seals_on_an_encounter_and_returns_to_its_owner_when_the_host_leaves() {
    for controller in [None, Some(1)] {
        let mut g = game();
        let host = field(&mut g, "DQXQZY02", crate::encounter::INDEPENDENT);
        if let Some(seat) = controller {
            g.add_control(&host, seat, crate::model::ControlLifetime::TurnEnd { turn: g.turn }, Default::default());
        }
        let card = held(&mut g, "JC110", 2);
        fund(&mut g, 2, "JC125", 4);
        g.begin_window(crate::model::Window::Action(1));
        act(&mut g, 2, Action { card_id: Some(card), target_id: Some(host.clone()),
            ability_id: Some("seal-from-hand".into()), ..Action::new("activate") });
        crate::jc029_tests::pass_top(&mut g);
        let sealed = &g.sealed_cards[0];
        assert_eq!((&sealed.host_id, sealed.card.owner, sealed.card.definition.as_str()), (&host, 2, "JC110"));
        assert_eq!(g.pending.as_ref().unwrap().seat, 2);
        choose(&mut g, vec![]);
        g.return_hand(&host);
        assert!(g.sealed_cards.is_empty());
        assert_eq!(g.players[2].hand.iter().filter(|c| c.definition == "JC110").count(), 1);
        assert_eq!(g.world.iter().filter(|c| c.definition == "DQXQZY02").count(), 1);
    }
}

#[test]
fn radio_grants_rumor_to_the_owners_cards_of_each_printed_subtype() {
    use crate::effect_plan::GrantedKeyword::Rumor;
    let mut g = game();
    let radio = g.make_card("WM095", 0);
    g.attach_card(radio, "society:p0");
    for id in ["XQ45", "JZ58", "JC099"] {
        let mut c = g.make_card(id, 0);
        c.controller = 2;
        g.players[2].hand.push(c.clone());
        assert!(g.gained_keyword(&c, Rumor));
        let teammates = g.make_card(id, 1);
        assert!(!g.gained_keyword(&teammates, Rumor));
    }
    let unrelated = g.make_card("JC125", 0);
    assert!(!g.gained_keyword(&unrelated, Rumor));
}

#[test]
fn blank_industry_observer_resumes_only_on_the_next_attachment_after_unbinding() {
    use crate::model::{Effect, Game};
    let mut g = game();
    let observer = field(&mut g, "BQ080", 0);
    let curse = g.make_card("JC101", 2);
    let curse_id = curse.id.clone();
    g.attach_card(curse, &observer);
    let enter = |g: &mut Game| {
        let industry = g.make_card("BQ094", 0);
        let site = g.regions[0].card.id.clone();
        g.attach_card(industry, &site);
        g.effects.iter().any(|e| {
            matches!(e, Effect::Declare { declaration }
            if declaration.source.card.id == observer)
        })
    };
    assert!(!enter(&mut g));
    g.remove_dead(&curse_id, RemovalCause::Destroy);
    assert!(enter(&mut g));
}

#[test]
fn granted_spirit_and_conversion_include_inactive_white_stars_until_turn_end() {
    use crate::effect_plan::Entity;
    let mut g = game();
    let id = field(&mut g, "LC22", 2);
    let source = g.source_snapshot(g.board(&id).unwrap().1, Some(0));
    let ability = &crate::rules::definition("JC108").abilities[0];
    let frame = g.make_frame(2, source, ability, vec![], vec![], None);
    g.plan_effects(&frame, &[Effect::UntilTurnEnd { white_investigation: 0, prevent_damage: false, renown: false, blank_text: false, lose_icons: false,
        entity: crate::effect_plan::TurnRecipients::One(Entity::Source {}), black_combat: 0, white_combat: 0, death: None, protect_if_attached: false, prevent_destruction: false, spirit: true, mobility: false, influence_to_combat: true, barrier: false,
        defense: 0, icons: None,
    }]).unwrap();
    let c = g.board(&id).unwrap().1;
    assert!(g.current_spirit(c));
    let stars = catalog::card("LC22").temporary_icons.influence;
    assert!(stars > 0);
    assert_eq!(g.current_icons(c, 0).combat, catalog::card("LC22").permanent_icons.combat + stars);
    g.turn += 1;
    assert!(!g.current_spirit(g.board(&id).unwrap().1));
}

#[test]
fn rasputin_substitutes_domains_only_for_the_players_character_play() {
    let mut g = game();
    let monk = field(&mut g, "CQ29", 0);
    fund(&mut g, 0, "JC042", 3);
    fund(&mut g, 1, "JC042", 3);
    assert!(g.meets_loyalty(0, "WM003", true));
    assert!(!g.loyalty(0, "WM003"));
    assert!(!g.meets_loyalty(1, "WM003", true));
    assert!(!g.has_renown(g.board(&monk).unwrap().1));
    g.players[0].society_zone.secrecy = 1;
    assert!(g.has_renown(g.board(&monk).unwrap().1));
}

#[test]
fn behemoth_cast_keeps_its_response_window_and_prohibits_termination() {
    let mut g = game();
    fund(&mut g, 0, "JZ62", 6);
    let id = held(&mut g, "BQ099", 0);
    act(&mut g, 0, Action { card_id: Some(id), ..Action::new("deploy") });
    assert!(!crate::plan_continuous::can_terminate(g.stack.last().unwrap()));
    assert!(g.legal_actions(2).iter().any(|a| a.action.kind == "pass")
        || g.legal_actions(0).iter().any(|a| a.action.kind == "pass"));
}

#[test]
fn both_riot_constructs_are_unique_and_require_the_veil_society() {
    for id in ["CQ36", "LC18"] {
        let print = catalog::card(id);
        assert_eq!(crate::deck::copy_limit(print), Some(1));
        assert_eq!(print.unique, id == "LC18");
        assert_eq!(print.society, "帷幕守望");
        assert_eq!(print.color, "中立");
        assert!(crate::effect_plan::plans()[id].grants.iter().any(|g|
            matches!(g, crate::effect_plan::Grant::RequiresSociety { faction } if faction == &print.society)));
    }
}

#[test]
fn veil_societies_use_their_printed_deck_exceptions() {
    let cards = &catalog::catalog().cards;
    for (id, allowed) in [
        ("JC125", [true, true, true]), ("WM004", [true, true, true]),
        ("JZ27", [true, false, false]), ("JC049", [true, false, false]),
        ("JC092", [true, false, false]), ("JC104", [true, true, false]),
        ("JC111", [false, true, false]),
    ] {
        let entry = catalog::DeckEntry { card_id: id.into(), count: 1 };
        for (society, allowed) in ["MSCQ01", "MSJC10", "MSLC01"].into_iter().zip(allowed) {
            let def = crate::society::definition(society).unwrap();
            assert_eq!((def.starting_hand, def.card.supported), (6,true));
            assert_eq!(crate::society::validate_construction(def, std::slice::from_ref(&entry), cards).is_ok(), allowed, "{society} {id}");
        }
    }
}
