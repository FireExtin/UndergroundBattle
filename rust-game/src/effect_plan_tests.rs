use super::*;
use serde_json::{json, Value};

fn read(value: Value, handwritten: &[&str]) -> Result<BTreeMap<String, CardPlan>, String> {
    load(
        &[&value.to_string()],
        &BTreeSet::from(["card"]),
        &handwritten
            .iter()
            .map(|id| (id.to_string(), Definition::default()))
            .collect(),
    )
}
fn ability(op: Value) -> Value {
    json!([{"id":"card","abilities":[{"key":"ability","label":"ability","activation":"play","timing":"Fast","ops":[op]}]}])
}
#[test]
fn strict_fields_and_closed_ops() {
    assert!(read(json!([{"id":"card","vanilla":true,"unexpected":0}]), &[]).is_err());
    assert!(read(ability(json!({"op":"teleport"})), &[]).is_err());
    assert!(read(ability(json!({"op":"apply","effects":[{"op":"destroyMatching","filter":{"op":"hidden","extra":0}}]})), &[]).is_err());
}
#[test]
fn providers_and_vanilla() {
    let card = json!({"id":"card","vanilla":true});
    assert!(read(json!([card]), &[]).is_ok());
    assert!(read(json!([card, card]), &[]).is_err());
    assert!(read(json!([card]), &["card"]).is_err());
    assert!(read(json!([{"id":"card"}]), &[]).is_err());
    assert!(read(json!([{"id":"absent","vanilla":true}]), &[]).is_err());
}
#[test]
fn nested_references_require_declared_slots() {
    let movement = json!({"op":"move","entity":{"op":"target","slot":0},"to":{"op":"ownerHand"},"journal":"moved"});
    let mut row = ability(
        json!({"op":"apply","effects":[{"op":"if","condition":{"op":"sourceAlive"},"then":[movement]}]}),
    );
    assert!(read(row.clone(), &[]).is_err());
    row[0]["abilities"][0]["targets"] =
        json!([{"zone":"Board","kind":"Character","relation":"Any"}]);
    assert!(read(row, &[]).is_ok());
}

#[test]
fn attachment_search_needs_a_declared_host_slot() {
    let mut row = ability(json!({"op":"search","spec":{
        "filter":{"op":"kind","value":"attachment"}, "min":1, "max":1,
        "destination":{"op":"attach","target":0}, "choiceMeta":{"kind":"search","title":"host"}
    }}));
    assert!(read(row.clone(), &[]).is_err());
    row[0]["abilities"][0]["targets"] = json!([{"zone":"Board","kind":"Character","relation":"Any"}]);
    assert!(read(row, &[]).is_ok());
}

#[test]
fn duplicate_json_shards_share_the_provider_namespace() {
    let shard = r#"[{"id":"card","vanilla":true}]"#;
    assert!(load(&[shard, shard], &BTreeSet::from(["card"]), &BTreeMap::new()).is_err());
}

#[test]
fn cocoon_seals_only_a_printed_nonhuman_purple_character_up_to_three_then_shuffles() {
    use crate::{model::{ChoiceResolution, FrameChoice}, unit_support as u};
    let mut g = u::game();
    let defs = ["JC103", "XQ41", "JC032", "JZ58", "XQ44", "JC107", "JZ62"];
    g.players[0].deck = defs.iter().map(|id| g.make_card(id, 0)).collect();
    let options = [1, 3, 6].map(|i| g.players[0].deck[i].id.clone());
    u::enter_search(&mut g, "JZ62", "jz62_seal_search");
    let host = g.regions[0]
        .cards
        .iter()
        .find(|c| c.definition == "JZ62")
        .unwrap()
        .id
        .clone();
    let p = g.pending.as_ref().unwrap();
    let ChoiceResolution::Frame { choice: FrameChoice::PlanSearch { reference, .. }, .. } =
        &p.resolution else { panic!("expected cocoon search") };
    let filter = &reference.search().filter;
    assert_eq!(
        p.choice.options.iter().map(|o| &o.id).collect::<Vec<_>>(),
        options.iter().collect::<Vec<_>>()
    );
    assert_eq!(
        (p.choice.min, p.choice.max, p.choice.allow_decline),
        (Some(1), Some(1), Some(false))
    );
    for seat in 1..4 {
        assert!(g.view(seat).pending_choice.is_none());
    }
    let wrong = u::choice_action(&g, vec![g.players[0].deck[0].id.clone()]);
    u::reject(&mut g, 0, wrong);
    let mut expected = g.clone();
    expected.players[0].deck.remove(1);
    expected.shuffle_player(0);
    u::choose(&mut g, vec![options[0].clone()]);
    assert_eq!(g.random, expected.random);
    assert_eq!(json!(g.players[0].deck), json!(expected.players[0].deck));
    assert!(g
        .sealed_cards
        .iter()
        .any(|s| s.host_id == host && s.card.definition == "XQ41"));
    let expensive = g.make_card("CQ30", 0);
    assert!(!filter.matches(&g, g.board(&host).unwrap().1, &expensive, false));
}

#[test]
fn cocoon_movement_prohibition_ends_when_hidden_and_public_construction_stays_closed() {
    use crate::{catalog, deck, unit_support as u};
    let mut g = u::game();
    let id = u::field(&mut g, "JZ62", 0);
    g.move_on_board_instance(&id, 1);
    assert_eq!(g.board(&id).unwrap().0, 0);
    let hidden = g.hide_in_place_successor(&id).unwrap().id;
    g.move_on_board_instance(&hidden, 1);
    assert_eq!(g.board(&hidden).unwrap().0, 1);
    assert!(catalog::runtime_implemented(catalog::card("JZ62")));
    let draft = deck::DeckDraft {
        id: "cocoon".into(),
        name: "test".into(),
        description: String::new(),
        society_id: None,
        core_card_id: None,
        cards: vec![
            catalog::DeckEntry {
                card_id: "JC125".into(),
                count: 49,
            },
            catalog::DeckEntry {
                card_id: "JZ62".into(),
                count: 1,
            },
        ],
        rules_version: catalog::RULES_VERSION.into(),
        card_pool_version: catalog::POOL_VERSION.into(),
        engine_version: catalog::ENGINE_VERSION.into(),
        updated_at: String::new(),
    };
    assert_eq!(
        deck::validate(draft).unwrap_err(),
        "幻境之茧不能加入当前玩家卡组"
    );
}

#[test]
fn mixed_plan_inserts_a_distinct_ability_at_its_printed_position() {
    let native = BTreeMap::from([("card".to_owned(), crate::rules::definition("CQ16").clone())]);
    let mut row =
        ability(json!({"op":"chooseRegion","choiceMeta":{"kind":"target","title":"region"}}));
    row[0]["insertAt"] = json!(1);
    let parse = |r: &Value| load(&[&r.to_string()], &BTreeSet::from(["card"]), &native);
    let mut d = native["card"].clone();
    parse(&row).unwrap()["card"].add_to(&mut d);
    assert_eq!(
        d.abilities
            .iter()
            .map(|a| a.key.as_str())
            .collect::<Vec<_>>(),
        ["batch20-cq16-lock", "ability", "batch20-cq16-search"]
    );
    row[0]["insertAt"] = json!(3);
    assert!(parse(&row).is_err());
    row[0]["insertAt"] = json!(0);
    row[0]["abilities"][0]["key"] = json!("batch20-cq16-lock");
    assert!(parse(&row).is_err());
}

#[test]
fn preparation_counts_only_the_controllers_face_up_named_characters() {
    use crate::unit_support::{field, game};
    for (controller, hidden, expected) in [(0, false, 3), (0, true, 0), (1, false, 0)] {
        let mut g = game();
        field(&mut g, "CQ08", 0);
        field(&mut g, "CQ08", 0);
        let third = field(&mut g, "CQ08", controller);
        g.board_mut(&third).unwrap().face_down = hidden;
        g.begin_window(crate::model::Window::End);
        g.close_window().unwrap();
        g.drive().unwrap();
        assert_eq!(g.jc035_preparation.unwrap().entries.len(), expected);
    }
}

#[test]
fn spirit_shields_damage_by_region_and_secrecy_barrier_follows_its_controller() {
    use crate::unit_support as u;
    let mut g = u::game();
    let id = u::field(&mut g, "CQ30", 1);
    let c = g.board(&id).unwrap().1.clone();
    assert!(g.current_non_asset(&c, 1));
    assert!(g.spirit_protected(&c));
    u::field(&mut g, "CQ30", 2);
    assert!(!g.spirit_protected(&c));
    g.players[0].society_zone.secrecy = 1;
    assert!(g.targetable(2, &c));
    g.players[1].society_zone.secrecy = 1;
    assert!(!g.targetable(2, &c));
    assert!(g.targetable(0, &c));
}

#[test]
fn deck_admission_distinguishes_supported_player_cards_and_generated_tokens() {
    use crate::{catalog, deck};
    let mut draft = deck::preset("hunters").unwrap();
    for id in ["CQ30", "JZ60", "JZ64"] {
        draft.cards.push(catalog::DeckEntry { card_id: id.into(), count: 1 });
    }
    assert!(deck::validate(draft.clone()).is_ok());
    assert!(catalog::card("TK005").supported);
    draft.cards.push(catalog::DeckEntry { card_id: "TK005".into(), count: 1 });
    assert!(deck::validate(draft).is_err());
}

#[test]
fn two_whales_observe_each_sealed_card_for_its_controller() {
    use crate::unit_support as u;
    let mut g = u::game();
    let host = u::field(&mut g, "JC125", 2);
    for seat in [0, 0, 1, 2] {
        u::field(&mut g, "JZ64", seat);
    }
    for _ in 0..2 {
        let card = g.make_card("CQ30", 0);
        g.seal_card_on_valid_host(card, 2, &host);
    }
    g.drive().unwrap();
    for _ in 0..2 {
        u::restore(&mut g);
        let p = g.pending.as_ref().unwrap();
        assert_eq!((p.seat, p.choice.kind.as_str(), p.choice.options.len()), (0, "batch3-entry-order", 2));
        let last = p.choice.options.last().unwrap().id.clone();
        u::choose(&mut g, vec![last]);
        for _ in 0..2 {
            let p = g.pending.as_ref().unwrap();
            assert_eq!((p.seat, p.choice.kind.as_str()), (0, "trigger"));
            u::choose(&mut g, vec!["accept".into()]);
        }
    }
    while !g.stack.is_empty() { u::top(&mut g); }
    assert_eq!(g.players[0].hand.len(), 4);
    assert!(g.players[1..].iter().all(|p| p.hand.is_empty()));
}

#[test]
fn regional_investigation_prohibition_and_mystic_contest_load() {
    let mut row = ability(json!({"op":"mysticContest"}));
    row[0]["continuous"] = json!([{"forbid":"investigation"}]);
    let mut d = Definition::default();
    read(row, &[]).unwrap()["card"].add_to(&mut d);
    assert!(matches!(d.modifiers[..], [crate::rules::StaticModifier::Prohibit(Prohibition::Investigation { source_ready: false })]));
}


#[test]
fn dreamwalker_plan_loader_checks_new_references_and_grant_fields() {
    assert!(read(ability(json!({"op":"seal","from":"deckTop","host":{"op":"target","slot":0}})), &[]).is_err());
    assert!(read(ability(json!({"op":"apply","effects":[{"op":"generate","token":"TK005","region":{"target":0}}]})), &[]).is_err());
    assert!(read(json!([{"id":"card","grants":[{"op":"hostSubtypes","values":["梦境"],"extra":1}]}]), &[]).is_err());
}

#[test]
#[cfg(not(feature = "society-fixtures"))]
fn private_dream_societies_apply_their_printed_construction_conditions() {
    use crate::{catalog::{catalog, DeckEntry}, society};
    let catalog = catalog();
    for id in ["DQBQ06","WM076","WM084","CQ33","DQBQ04","WM090","JC111","JZ65","ZHJZ65","JZ66","LC17","TEST043","DQWM005","JZ75","XQ51","WM065","WM067","WM069"] {
        let c = crate::catalog::card(id);
        assert!(crate::catalog::runtime_implemented(c));
        assert!(!c.supported);
    }
    for (id, hand, legal, illegal) in [
        ("MSBQ04", 6, vec!["JC125", "JC003"], vec!["JC003", "JZ62"]),
        ("MSJC17", 6, vec!["JZ62", "JC125", "JC111"], vec!["JC003"]),
        ("MSWM04", 2, vec!["JZ62"], vec!["JC125"]),
    ] {
        let s = society::definition(id).unwrap();
        assert_eq!(s.starting_hand,hand);
        assert!(!s.card.supported);
        assert!(!catalog.cards.iter().any(|c|c.id==id));
        for (ids, expected) in [(legal,true),(illegal,false)] {
            let entries = ids.iter().map(|i|DeckEntry{card_id:i.to_string(),count:1}).collect::<Vec<_>>();
            assert_eq!(society::validate_construction(s,&entries,&catalog.cards).is_ok(),expected);
        }
    }
}

#[test]
#[cfg(not(feature = "society-fixtures"))]
fn clan_opens_and_replaces_from_bottom_before_shuffling_set_aside_cards() {
    use crate::{deck, model::{Action, Game}, room::RoomEnvelope};
    for (mode, seed) in [("duel", u64::MAX), ("teams", 9_007_199_254_740_993)] {
        let start = |society: &str| {
            let mut game = Game::new("12345678901234567890".into(), "CLAN".into(), mode.into(), "A".into(), "hunters".into(), seed).unwrap();
            for s in 1..game.capacity() { game.join(s.to_string(), "hunters".into()).unwrap(); }
            let mut decks = vec![deck::preset("hunters").unwrap(); game.capacity()];
            decks[0].society_id = Some(society.into());
            decks[0].cards = [("JC125",38), ("JZ62",3), ("WM065",3), ("WM067",3), ("WM069",3)]
                .into_iter().map(|(id,count)| crate::catalog::DeckEntry { card_id: id.into(), count }).collect();
            game.start_validated_decks(decks).unwrap();
            game.drive().unwrap();
            game
        };
        let top = start("MSBQ04");
        let mut bottom = start("MSJC17");
        let names = |cards: &[crate::model::Card]| cards.iter().map(|c|c.definition.clone()).collect::<Vec<_>>();
        assert_eq!(names(&bottom.players[0].hand), names(&top.players[0].deck).into_iter().rev().take(6).collect::<Vec<_>>());
        let replacement = names(&bottom.players[0].deck).into_iter().rev().take(2).collect::<Vec<_>>();
        let ids = bottom.players[0].hand.iter().take(2).map(|c|c.id.clone()).collect();
        let state = serde_json::to_string(&RoomEnvelope::from_game(bottom)).unwrap();
        bottom = RoomEnvelope::from_persisted(&state).unwrap().game;
        bottom.apply(0, Action { choice_id: Some(bottom.pending.as_ref().unwrap().choice.id.clone()), selected: Some(ids), ..Action::new("choose") }).unwrap();
        assert_eq!(names(&bottom.players[0].hand[4..]), replacement);
        assert_eq!(bottom.players[0].hand.len()+bottom.players[0].deck.len(),50);
    }
}


#[test]
fn own_deck_search_prohibition_compiles_as_a_continuous_rule() {
    let plans = read(json!([{"id":"card","continuous":[{"forbid":"searchOwnDeck"}]}]), &[]).unwrap();
    let mut definition = Definition::default();
    plans["card"].add_to(&mut definition);
    assert!(matches!(definition.modifiers.as_slice(), [crate::rules::StaticModifier::Prohibit(Prohibition::SearchOwnDeck {})]));
}

#[test]
fn scored_task_counts_one_attachment_for_the_scoring_seat() {
    let mut game = crate::unit_support::game();
    let mut task = game.make_card("CQ39", 3);
    task.controller = 0;
    let source = game.source_snapshot(&task, None);
    game.players[0].score_cards.push(task);
    let filter = json!({"op":"all","items":[{"op":"kind","value":"attachment"},
        {"op":"subtype","value":"互联网"},{"op":"subtype","value":"媒体"}]});
    for (seat, count, expected) in [(0, 1, true), (0, 2, false), (1, 1, false), (3, 1, false)] {
        let condition = serde_json::from_value(json!({"op":"controlAtLeast","count":count,"filter":filter})).unwrap();
        assert_eq!(game.plan_condition(&condition, seat, &source, None), expected);
    }
    assert!(game.in_play(&source.card.id).is_none());
}
