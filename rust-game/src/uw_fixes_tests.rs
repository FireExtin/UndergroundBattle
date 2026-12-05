use crate::{hunter16_tests::{choose, game}, model::*, unit_support::{field, fund, held}};

#[test]
fn conceal_uses_the_printed_sun_condition() {
    for mode in ["duel", "teams"] {
        let mut g = game(mode);
        fund(&mut g, 0, "JC125", 1);
        for (id, conditional_public) in [("WM003", true), ("WM023", true), ("BQ078", true),
                                          ("XG16", false), ("XG18", false)] {
            let instance = held(&mut g, id, 0);
            let conceal = Action { card_id: Some(instance), region: Some(0), ..Action::new("conceal") };
            for exposure in [0, 1] {
                g.players[0].society_zone.exposure = exposure;
                assert_eq!(g.clone().apply(0, conceal.clone()).is_ok(), exposure == 0 || !conditional_public, "{id}");
            }
        }
    }
}

#[test]
fn knuckles_recycle_to_the_controller_of_the_equipment() {
    for mode in ["duel", "teams"] {
        let mut g = game(mode);
        let owner = g.capacity() - 1;
        let host = field(&mut g, "JC125", owner);
        let mut knuckles = g.make_card("BQ022", owner);
        knuckles.controller = 0;
        g.attach_card(knuckles, &host);
        g.return_hand(&host);
        let returned = g.players[0].hand.iter().find(|c| c.definition == "BQ022").unwrap();
        assert_eq!((returned.owner, returned.controller), (owner, 0));
    }
}

#[test]
fn raid_grants_follow_the_throne_emblem_across_card_colors() {
    for mode in ["duel", "teams"] {
        let mut g = game(mode);
        let ally = usize::from(mode == "teams");
        field(&mut g, "JC038", ally);
        let king = field(&mut g, "LC04", 0);
        let source = g.source_snapshot(g.board(&king).unwrap().1, Some(0));
        assert!(g.emit_jc038_raid(&source));
    }
}

#[test]
fn winter_court_and_titania_offer_both_orders() {
    for mode in ["duel", "teams"] {
        for winter_first in [true, false] {
            let mut g = game(mode);
            let winter = g.make_card("ZHMSJZ02", 0);
            let court = winter.id.clone();
            g.players[0].society_zone.card = Some(winter);
            let queen = field(&mut g, "JZ16", 0);
            g.turn += 1;
            g.begin_window(Window::Prepare);
            g.drive().unwrap();
            let options = &g.pending.as_ref().unwrap().choice.options;
            assert!(options.iter().any(|o| o.id == court) && options.iter().any(|o| o.id == queen));
            let order = if winter_first { [&court, &queen] } else { [&queen, &court] };
            for id in order { choose(&mut g, &[id]); }
            assert_eq!(g.stack.len(), 2);
        }
    }
}
