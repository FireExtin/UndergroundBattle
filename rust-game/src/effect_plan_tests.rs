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
    use crate::{catalog, model::{ChoiceResolution, FrameChoice}, unit_support as u};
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
    // A cost-four clone checks the comparison independently of catalog composition.
    let mut expensive = catalog::card("XQ41").clone();
    expensive.cost = 4;
    assert!(!filter.matches(&expensive, false, false));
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
    draft.cards.push(catalog::DeckEntry { card_id: "CQ30".into(), count: 1 });
    assert!(deck::validate(draft.clone()).is_ok());
    assert!(catalog::card("TK005").supported);
    draft.cards.push(catalog::DeckEntry { card_id: "TK005".into(), count: 1 });
    assert!(deck::validate(draft).is_err());
}
