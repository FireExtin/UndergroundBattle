use super::*;
use crate::{
    bot, deck,
    encounter::INDEPENDENT,
    model::{ChoiceContext, Effect, Game, Window},
    unit_support::{field, fund, game, held},
};

fn anchored(g: &mut Game, r: usize, id: &str, seat: usize) {
    let c = g.make_card(id, seat);
    g.regions[r].cards.push(c);
}

#[test]
fn identical_observations_give_the_same_hidden_removal_and_repression() {
    fn decide(hidden: &str, unknown: &str) -> Vec<String> {
        let mut g = game();
        g.players[0].deck_snapshot = Some(deck::preset("bg-suppression").unwrap());
        let spell = held(&mut g, "JC065", 0);
        fund(&mut g, 0, "JC056", 2);
        fund(&mut g, 2, "JC044", 1);
        g.begin_window(Window::Action(1));
        let id = held(&mut g, hidden, 2);
        g.apply(
            2,
            Action {
                card_id: Some(id),
                region: Some(0),
                ..Action::new("conceal")
            },
        )
        .unwrap();
        held(&mut g, unknown, 2);
        let unseen = g.make_card(unknown, 2);
        g.players[2].deck.insert(0, unseen);
        g.regions[0].influence[1] = 2;
        g.begin_window(Window::Before(0, 2));
        let a = bot::action(&g, 0).unwrap();
        assert_eq!(a.card_id, Some(spell));
        g.apply(0, a).unwrap();
        let mut picks = vec![];
        for _ in 0..3 {
            let choice = bot::action(&g, 0).unwrap();
            picks.extend(choice.selected.clone().unwrap());
            g.apply(0, choice).unwrap();
        }
        assert_eq!(&picks[..2], ["region:0", "p2"]);
        assert!(matches!(picks[2].as_str(), "p2" | "p3"));
        picks
    }
    assert_eq!(decide("JC042", "JC052"), decide("JC052", "JC042"));
}

#[test]
fn mobility_moves_to_finish_a_claim_and_stays_to_secure_the_origin() {
    for destined in [0, 1] {
        let mut g = game();
        let mover = field(&mut g, "JC061", 0);
        for i in 0..2 {
            g.regions[i].card = g.make_card("DQJC112", 0);
        }
        let scored = g.make_card("DQJC112", 0);
        g.players[0].score_cards.push(scored);
        let scored = g.make_card("DQJC113", 0);
        g.players[0].score_cards.push(scored);
        g.regions[destined].influence[0] = 3;
        g.begin_window(Window::Action(1));
        g.close_window().unwrap();
        g.drive().unwrap();
        assert!(
            matches!(g.view(0).choice_context,Some(ChoiceContext::Move{instance_id}) if instance_id==mover)
        );
        assert!(g.view(1).choice_context.is_none());
        let a = bot::action(&g, 0).unwrap();
        let expected: Vec<String> = if destined == 1 {
            vec!["region:1".into()]
        } else {
            vec![]
        };
        assert_eq!(a.selected.as_ref().unwrap(), &expected);
        g.apply(0, a).unwrap();
    }
}

#[test]
fn combat_funds_guard_then_finishes_a_vulnerable_investigator() {
    let mut g = game();
    g.players[2].society_zone.secrecy = 1;
    let guard = field(&mut g, "XG26", 2);
    let weak = field(&mut g, "JC058", 2);
    field(&mut g, "JC032", 2);
    g.effect(Effect::Damage {
        seat: 0,
        region: 0,
        amount: 2,
        wound_sources: vec![],
    })
    .unwrap();
    let a = bot::action(&g, 0).unwrap();
    let paid = a.allocations.as_ref().unwrap();
    assert_eq!((paid.get(&guard), paid.get(&weak)), (Some(&1), Some(&1)));
    g.apply(0, a).unwrap();
}

#[test]
fn protect_only_when_the_public_battle_can_kill_the_target() {
    let mut g = game();
    let subject = field(&mut g, "JC044", 0);
    let shield = held(&mut g, "JC078", 0);
    fund(&mut g, 0, "JC078", 3);
    g.begin_window(Window::Before(0, 1));
    assert_eq!(bot::action(&g, 0).unwrap().kind, "pass");
    anchored(&mut g, 0, "JC032", 2);
    anchored(&mut g, 0, "JC086", 2);
    let a = bot::action(&g, 0).unwrap();
    assert_eq!((a.card_id, a.target_id), (Some(shield), Some(subject)));
}

#[test]
fn sacrifice_deck_spends_a_recurring_body_and_keeps_its_death_engine() {
    let mut g = game();
    g.players[0].deck_snapshot = Some(deck::preset("rb-sacrifice").unwrap());
    let walker = field(&mut g, "JC085", 0);
    field(&mut g, "JC045", 0);
    let spell = held(&mut g, "JC049", 0);
    fund(&mut g, 0, "JC042", 2);
    g.begin_window(Window::End);
    let a = bot::action(&g, 0).unwrap();
    assert_eq!(
        (a.card_id.as_ref(), a.cost_selected.as_deref()),
        (Some(&spell), Some([walker].as_slice()))
    );
    g.apply(0, a).unwrap();
}

#[test]
fn independent_encounter_does_not_consume_combat_damage_or_influence() {
    let mut g = game();
    field(&mut g, "JC044", 0);
    let score = |g: &Game| Policy::new(&g.view(0)).base[0];
    let initial = score(&g);
    field(&mut g, "DQXQZY03", INDEPENDENT);
    assert_eq!(score(&g), initial);
    field(&mut g, "JC086", 2);
    assert!(score(&g) < initial);
}

#[test]
fn builds_the_loyalty_source_that_unlocks_the_remaining_hand() {
    let mut g = game();
    let asset = held(&mut g, "JC062", 0);
    held(&mut g, "JC058", 0);
    held(&mut g, "JC042", 0);
    let a = bot::action(&g, 0).unwrap();
    assert_eq!(
        (a.kind.as_str(), a.card_id.as_ref()),
        ("asset", Some(&asset))
    );
}

#[test]
fn spirits_save_reversal_for_a_region_with_enemy_influence() {
    let mut g = game();
    g.players[0].deck_snapshot = Some(deck::preset("wp-spirit-renown").unwrap());
    let reversal = held(&mut g, "WM072", 0);
    fund(&mut g, 0, "JC099", 3);
    assert_eq!(bot::action(&g, 0).unwrap().kind, "pass");
    g.regions[1].influence[1] = 2;
    let a = bot::action(&g, 0).unwrap();
    assert_eq!((a.card_id, a.region), (Some(reversal), Some(1)));
}
