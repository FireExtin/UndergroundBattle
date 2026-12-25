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

#[test]
fn emblem_taps_for_discount_before_deploying_and_holds_sacrifice_until_decisive() {
    let mut g = game();
    g.players[0].deck_snapshot = Some(deck::preset("veil-sanctuary").unwrap());
    let emblem = g.make_card("JC012", 0);
    let emblem_id = emblem.id.clone();
    g.attachments.push(crate::model::Attachment {
        card: emblem,
        host_id: "society:p0".into(),
    });
    let guard = held(&mut g, "JC003", 0);
    fund(&mut g, 0, "JC001", 3);
    g.players[0].asset_used = true;
    // With 3 assets and ready JC012, tap JC012 discount BEFORE deploying JC003.
    let first = bot::action(&g, 0).unwrap();
    assert_eq!(
        (first.kind.as_str(), first.card_id.as_ref(), first.ability_id.as_deref()),
        ("activate", Some(&emblem_id), Some("discount"))
    );
    g.apply(0, first).unwrap();
    // Resolve stack by passing priority.
    while !g.stack.is_empty() {
        let s = (0..4)
            .find(|&seat| g.can_fast(seat) && !g.passed.contains(&seat))
            .unwrap();
        g.apply(s, Action::new("pass")).unwrap();
    }
    let second = bot::action(&g, 0).unwrap();
    assert_eq!(
        (second.kind.as_str(), second.card_id.as_ref()),
        ("deploy", Some(&guard))
    );
    g.apply(0, second).unwrap();
    assert_eq!(
        g.players[0].assets.iter().filter(|a| !a.exhausted).count(),
        1
    );

    // Do not sacrifice JC012 just to exhaust a minor non-decisive enemy.
    let mut g2 = game();
    g2.players[0].deck_snapshot = Some(deck::preset("veil-sanctuary").unwrap());
    let emblem2 = g2.make_card("JC012", 0);
    g2.attachments.push(crate::model::Attachment {
        card: emblem2,
        host_id: "society:p0".into(),
    });
    fund(&mut g2, 0, "JC001", 2);
    anchored(&mut g2, 0, "JC084", 2);
    g2.begin_window(Window::Before(0, 2));
    assert_eq!(bot::action(&g2, 0).unwrap().kind, "pass");
}

#[test]
fn teams_redirects_from_teammate_locked_region_to_threatened_teammate() {
    let mut g = game();
    for i in 0..2 {
        g.regions[i].card = g.make_card("DQJC112", 0);
    }
    // Region 0: teammate (seat 1) already locks claim at threshold with no enemy combat threat.
    anchored(&mut g, 0, "JC044", 1);
    anchored(&mut g, 0, "JC045", 1);
    g.regions[0].influence[0] = g.view(0).regions[0].threshold;
    // Region 1: teammate (seat 1) is threatened by stronger enemy combat.
    anchored(&mut g, 1, "JC007", 1);
    anchored(&mut g, 1, "JC032", 2);
    let reinforcement = held(&mut g, "JC016", 0);
    fund(&mut g, 0, "JC014", 3);
    g.players[0].asset_used = true;
    let a = bot::action(&g, 0).unwrap();
    assert_eq!(
        (a.kind.as_str(), a.card_id.as_ref(), a.region),
        ("deploy", Some(&reinforcement), Some(1))
    );
}

#[test]
fn respects_hand_limit_for_draw_and_reserves_mana_for_fast_response() {
    // At hand limit, avoid paying resources to activate pure draw.
    let mut g = game();
    for _ in 0..7 {
        held(&mut g, "JC001", 0);
    }
    let drawer = g.make_card("JC053", 0);
    g.attachments.push(crate::model::Attachment {
        card: drawer,
        host_id: "society:p0".into(),
    });
    fund(&mut g, 0, "JC042", 2);
    g.players[0].asset_used = true;
    g.begin_window(Window::End);
    assert_eq!(bot::action(&g, 0).unwrap().kind, "pass");

    // With 3+ assets, a friendly body, and an affordable fast shield + enemy threat, avoid burning last resource on conceal.
    let mut g2 = game();
    g2.players[0].deck_snapshot = Some(deck::preset("veil-sanctuary").unwrap());
    anchored(&mut g2, 0, "JC007", 0);
    held(&mut g2, "JC078", 0);
    held(&mut g2, "JC070", 0);
    fund(&mut g2, 0, "JC070", 3);
    g2.players[0].assets[0].exhausted = true;
    g2.players[0].assets[1].exhausted = true;
    g2.players[0].asset_used = true;
    anchored(&mut g2, 0, "JC032", 2);
    // Only 1 resource left: JC078 (cost 1 fast shield) should reserve it instead of concealing JC070 (cost 1).
    let a = bot::action(&g2, 0).unwrap();
    assert_ne!(a.kind.as_str(), "conceal");
}

#[test]
fn four_emblem_presets_complete_legal_duel_and_team_games() {
    let play_all = |mode: &str, presets: &[&str], seed: u64| {
        let mut g = Game::new_with_deck(
            format!("emblem-{mode}-{seed}"),
            "LOCAL".into(),
            mode.into(),
            "P0".into(),
            deck::preset(presets[0]).unwrap(),
            seed,
        )
        .unwrap();
        for (i, id) in presets.iter().enumerate().skip(1) {
            g.join_with_deck(format!("P{i}"), deck::preset(id).unwrap())
                .unwrap();
        }
        for seat in 0..g.capacity() {
            g.apply(seat, Action::new("ready")).unwrap();
        }
        g.apply(0, Action::new("start")).unwrap();
        for _ in 0..4000 {
            if g.status == "finished" {
                break;
            }
            let seat = g.pending.as_ref().map_or_else(
                || {
                    (0..g.capacity())
                        .find(|&s| g.can_fast(s) && !g.passed.contains(&s))
                        .unwrap()
                },
                |p| p.seat,
            );
            let a = bot::action(&g, seat).unwrap();
            g.apply(seat, a).unwrap();
        }
        assert_eq!(g.status, "finished", "{mode} {presets:?} did not finish");
        assert!(g.winner_team.is_some());
    };
    play_all("duel", &["veil-sanctuary", "hunters-return"], 42);
    play_all("duel", &["mist-court", "clock-watch"], 43);
    play_all(
        "teams",
        &["veil-sanctuary", "hunters-return", "mist-court", "clock-watch"],
        44,
    );
}

#[test]
fn master_bot_respects_hidden_information_and_matchmaking_difficulty() {
    let req: crate::matchmaking::MatchRequest = serde_json::from_value(serde_json::json!({
        "name": "棋手",
        "mode": "duel",
        "deck": "veil-sanctuary",
        "botDeck": "clock-watch",
        "botDifficulty": "master",
        "allowBots": true,
        "botAfterSeconds": 0,
    }))
    .unwrap();
    let room = crate::matchmaking::open(
        "master-test".into(),
        "MSTR".into(),
        "duel".into(),
        vec![req.entrant(77).unwrap()],
        77,
    )
    .unwrap();
    assert_eq!(room.players[1].bot_difficulty, bot::Difficulty::Master);
    assert_eq!(
        room.game.view(0).players[1].bot_difficulty,
        Some(bot::Difficulty::Master)
    );
    // Determinize scrubs hidden enemy hands/decks/face-down identities without panicking.
    let mut g_a = room.game.clone();
    let mut g_b = room.game.clone();
    g_b.players[0].hand.reverse();
    g_b.players[0].deck.reverse();
    let mut rng_a = bot::Rng(12345);
    let mut rng_b = bot::Rng(12345);
    let sim_a = bot::master::determinize(&g_a, 1, &mut rng_a);
    let sim_b = bot::master::determinize(&g_b, 1, &mut rng_b);
    assert!(sim_a.log.is_empty() && sim_b.log.is_empty());
    assert_eq!(sim_a.players[0].hand.len(), g_a.players[0].hand.len());
    // Embedded trained Master NN weights load cleanly and score views in [-1, 1].
    let model = bot::nn::embedded().expect("embedded master weights");
    let feat = bot::nn::extract_state(&g_a.view(1));
    let val = model.value(&feat);
    assert!(val.is_finite() && (-1.0..=1.0).contains(&val));
    // Master seat produces legal actions through mulligan and Turn 1 action phase.
    let mut master_acted = false;
    for _ in 0..20 {
        let acted = (0..2).find_map(|s| {
            let act = bot::action(&g_a, s)?;
            let kind = act.kind.clone();
            g_a.apply(s, act).unwrap();
            Some((s, kind))
        });
        match acted {
            Some((1, ref k)) if k != "mulligan" => {
                master_acted = true;
                break;
            }
            Some(_) => {}
            None => break,
        }
    }
    assert!(master_acted);
}
