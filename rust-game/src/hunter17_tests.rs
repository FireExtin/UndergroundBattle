use crate::{hunter16_tests::{choose, finish, game}, model::*, rules, unit_support::{field, fund, held}};

fn play(card: &str, target: &str) -> Action {
    Action { card_id: Some(card.into()), target_id: Some(target.into()), ..Action::new("play") }
}

#[test]
fn bq058_entry_reveals_a_task_from_the_controllers_deck_then_shuffles() {
    for mode in ["duel", "teams"] {
        let mut g = game(mode);
        let seat = g.capacity() - 1;
        let task = g.make_card("CQ39", seat);
        let id = task.id.clone();
        g.players[seat].deck = vec![g.make_card("JC125", seat), task, g.make_card("DQJC115", seat)];
        fund(&mut g, seat, "BQ058", 4);
        let source = held(&mut g, "BQ058", seat);
        g.begin_window(Window::Action(g.team(seat)));
        g.apply(seat, Action { card_id: Some(source), region: Some(2), ..Action::new("deploy") }).unwrap();
        finish(&mut g);
        choose(&mut g, &["accept"]);
        finish(&mut g);
        let pending = g.pending.as_ref().unwrap();
        assert_eq!(pending.seat, seat);
        assert_eq!(pending.choice.options.iter().map(|o| &o.id).collect::<Vec<_>>(), [&id]);
        assert!(g.view(0).pending_choice.is_none());
        let rng = g.random;
        choose(&mut g, &[&id]);
        assert_eq!(g.players[seat].hand[0].definition, "CQ39");
        assert_ne!(rng, g.random);
        assert!(g.log.iter().any(|l| l.text.contains("展示超元域")));
    }
}

#[test]
fn xg09_fast_action_destroys_mages_and_nonhumans_only() {
    for mode in ["duel", "teams"] {
        for victim in ["TK006", "JC011"] {
            let mut g = game(mode);
            let enemy = g.capacity() - 1;
            let human = field(&mut g, "JC125", enemy);
            let target = field(&mut g, victim, enemy);
            let spell = held(&mut g, "XG09", 0);
            fund(&mut g, 0, "XG09", 3);
            assert!(g.apply(0, play(&spell, &human)).is_err());
            g.apply(0, play(&spell, &target)).unwrap();
            finish(&mut g);
            assert!(g.board(&target).is_none());
        }
    }
}

fn discard_by(g: &mut Game, seat: usize, actor: usize, id: &str) {
    let cause = g.make_card("JC128", actor);
    let frame = g.make_frame(actor, g.source_snapshot(&cause, None),
        &rules::definition("JC128").abilities[0], vec![], vec![], None);
    g.discard_effect_cards(seat, &[id.into()], &frame, false).unwrap();
    g.drive().unwrap();
}

#[test]
fn xq10_hand_trigger_returns_only_the_enemy_discarded_instance_to_region_one() {
    for mode in ["duel", "teams"] {
        for moved in [false, true] {
            let mut g = game(mode);
            let enemy = g.capacity() - 1;
            let own = held(&mut g, "XQ10", 0);
            g.discard_hand_card(0, &own).unwrap();
            assert!(g.pending.is_none());
            let forced = held(&mut g, "XQ10", 0);
            discard_by(&mut g, 0, enemy, &forced);
            choose(&mut g, &["accept"]);
            if moved {
                let i = g.players[0].graveyard.len()-1;
                let removed = g.take_grave_observed(0, i);
                g.players[0].hand.push(removed);
            }
            finish(&mut g);
            assert_eq!(g.regions[0].cards.iter().filter(|c| !c.face_down && c.definition == "XQ10").count(), usize::from(!moved));
            assert!(rules::definition("XQ10").traits.retreat);
        }
    }
}

#[test]
fn xq09_waives_loyalty_and_tracks_only_the_revealed_incarnation() {
    for mode in ["duel", "teams"] {
        for blink in [false, true] {
            let mut g = game(mode);
            let hidden = field(&mut g, "BQ077", 0);
            g.board_mut(&hidden).unwrap().face_down = true;
            fund(&mut g, 0, "XQ09", 4);
            assert!(!g.loyalty(0, "BQ077"));
            let spell = held(&mut g, "XQ09", 0);
            g.apply(0, play(&spell, &hidden)).unwrap();
            finish(&mut g);
            let entered = g.regions[0].cards.iter().find(|c| c.definition == "BQ077").unwrap();
            assert!(!entered.face_down);
            if blink {
                let id = entered.id.clone();
                let next = g.hide_in_place_successor(&id).unwrap();
                g.world_reveal(0, &next.id, false).unwrap();
            }
            g.begin_window(Window::End);
            g.close_window().unwrap();
            assert_eq!(g.regions[0].cards.iter().find(|c| c.definition == "BQ077").unwrap().face_down, !blink);
        }
    }
}

#[test]
fn wm015_counts_same_color_swords_only_in_region_contests_without_personal_exposure() {
    for mode in ["duel", "teams"] {
        let mut g = game(mode);
        let id = field(&mut g, "WM015", 0);
        g.turn_attribute_modifiers.push(TurnAttributeModifier {
            target_instance: id.clone(), expires_turn: g.turn, white_combat: 2, ..Default::default()
        });
        assert_eq!(g.icons(g.board(&id).unwrap().1, 0).investigation, 0);
        g.begin_window(Window::Before(0, 0));
        for first in [0, 1] {
            g.first_team = first;
            for exposure in [0, 1] {
                g.players[0].society_zone.exposure = exposure;
                let n = if exposure > 0 { 0 } else if first == 0 { 3 } else { 1 };
                assert_eq!(g.contest_counts(0, 0)[0], n);
                assert_eq!(g.contest_counts(0, 2)[0], n);
                assert_eq!(g.investigation_icons(g.board(&id).unwrap().1, 0), 0);
            }
        }
    }
}
