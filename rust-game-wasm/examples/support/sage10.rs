use super::{
    dreamwalker::attach,
    next20::{deck, field, fund, initial, pass},
    *,
};
use hegemony_server::model::SealedCard;

pub(super) fn record(writer: &mut FixtureWriter) {
    for mode in ["duel", "teams"] {
        writer.push(elimination(mode));
    }
}

#[test]
fn eliminated_hosts_release_other_players_cards() {
    for mode in ["duel", "teams"] {
        elimination(mode);
    }
}

fn elimination(mode: &str) -> Value {
    let seed = if mode == "duel" { u64::MAX } else { 9007199254740993 };
    let mut g = prepared_game(mode, "102938475610293847561040", seed);
    let owner = g.capacity() - 1;
    g.window = Some(Window::Prepare);
    deck(&mut g, 0, &[]);
    fund(&mut g, 0, "JC125", 1);
    let region = g.regions[0].card.id.clone();
    let character = field(&mut g, "JC125", 0, 0);
    attach(&mut g, "JC089", &character, owner);
    let attachment = attach(&mut g, "BQ075", &region, 0);
    for host_id in [attachment, g.players[0].assets[0].id.clone()] {
        let card = g.make_card("WM076", owner);
        g.sealed_cards.push(SealedCard { card, host_id });
    }
    let (mut r, mut t) = initial(g);
    while !r.players[0].eliminated {
        pass(&mut r, &mut t);
    }
    assert_eq!(r.players[owner].hand.iter().filter(|c| c.definition == "WM076").count(), 2);
    assert!(r.players[owner].graveyard.iter().any(|c| c.definition == "JC089"));
    assert!(r.sealed_cards.is_empty());
    json!({"name":format!("p3b10-elimination-{mode}"),"seed":seed.to_string(),"steps":t,
        "syntheticInitialLayout":true,"postInitialStateInjection":false})
}
