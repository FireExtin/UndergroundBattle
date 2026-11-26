use hegemony_server::rules::definitions;

#[test]
fn printed_registry_contract() {
    use std::collections::BTreeSet;
    let raw: serde_json::Value = serde_json::from_str(include_str!("../data/cards.json")).unwrap();
    let printed = raw["cards"].as_array().unwrap();
    let ids: BTreeSet<_> = printed.iter().map(|c| c["id"].as_str().unwrap()).collect();
    assert_eq!(ids.len(), printed.len(), "duplicate printed ID");
    let catalog = hegemony_server::catalog::catalog();
    assert_eq!(raw["rulesVersion"], catalog.rules_version);
    assert_eq!(raw["cardPoolVersion"], catalog.card_pool_version);
    let printed_engine = raw["engineVersion"].as_str().unwrap();
    let expected_engine = if cfg!(feature = "society-fixtures") {
        format!("{printed_engine}-fixture")
    } else {
        printed_engine.to_owned()
    };
    assert_eq!(catalog.engine_version, expected_engine);
    let expected: BTreeSet<_> = ids
        .iter()
        .copied()
        .chain(catalog.societies.iter().map(|s| s.card.id.as_str()))
        .chain(std::iter::once("JC028:blood-form"))
        .collect();
    // The fixture catalog publishes its own societies. These production
    // handlers also remain compiled into the fixture kernel.
    #[cfg(feature = "society-fixtures")]
    let expected = expected
        .into_iter()
        .chain([
            "MSBQ01", "MSBQ02", "MSBQ03", "MSCQ02", "MSJC12", "MSJC13", "MSJC14", "MSJC16",
            "MSJZ03", "MSJZ04", "MSWM01", "MSWM02", "MSWM03",
        ])
        .collect::<BTreeSet<_>>();
    assert_eq!(
        definitions()
            .keys()
            .map(String::as_str)
            .collect::<BTreeSet<_>>(),
        expected
    );
    for (id, definition) in definitions() {
        let mut keys = BTreeSet::new();
        for ability in &definition.abilities {
            assert!(
                keys.insert(&ability.key),
                "{id} duplicate ability {}",
                ability.key
            );
            let mut modes = BTreeSet::new();
            for mode in &ability.modes {
                assert!(modes.insert(&mode.key), "{id} duplicate mode {}", mode.key);
            }
        }
    }
    for entry in catalog
        .decks
        .iter()
        .flat_map(|deck| &deck.cards)
        .chain(&catalog.world)
    {
        assert!(
            ids.contains(entry.card_id.as_str()),
            "missing printed card {}",
            entry.card_id
        );
    }
}
