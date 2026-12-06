use crate::{hunter16_tests::{choose, finish, game}, model::*, unit_support::{field, field_core, fund, held}};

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

#[test]
fn specter_declares_ordered_targets_and_resolves_only_the_available_prefix() {
    for mode in ["duel", "teams"] {
        for (declared, remaining, stop, hits) in [(3, 2, false, [1, 1]), (3, 3, false, [2, 1]),
                                                  (2, 3, false, [1, 1]), (3, 3, true, [1, 0])] {
            let mut g = game(mode);
            let enemy = g.capacity() - 1;
            let a = field(&mut g, "JC125", enemy);
            let b = field(&mut g, "JC125", enemy);
            for id in [&a, &b] { g.board_mut(id).unwrap().permanent_defense_markers = 5; }
            g.players[0].society_zone.secrecy = declared;
            let caster = field(&mut g, "XG11", 0);
            g.enter_triggers(0, "XG11", &caster, true);
            g.drive().unwrap();
            choose(&mut g, &[&a]);
            if stop { choose(&mut g, &[]); } else {
                choose(&mut g, &[&b]);
                if declared == 3 { choose(&mut g, &[&a]); }
            }
            g.players[0].society_zone.secrecy = remaining;
            finish(&mut g);
            assert_eq!([g.board(&a).unwrap().1.damage, g.board(&b).unwrap().1.damage], hits);
        }
    }
}

#[test]
fn release_uses_free_play_when_listing_sealed_spells() {
    for mode in ["duel", "teams"] {
        for id in ["JC049", "JC062", "XQ50"] {
            let mut g = game(mode);
            let keeper = field(&mut g, "JC119", 0);
            if id != "XQ50" {
                fund(&mut g, 0, id, 1);
                g.players[0].assets[0].exhausted = true;
            } else {
                let twilight = g.make_generated(crate::generated::GeneratedKind::Twilight, 0);
                let region = g.regions[0].card.id.clone();
                g.attach_card(twilight, &region);
                let enemy = g.capacity() - 1;
                let host = field(&mut g, "JC125", enemy);
                let gear = g.make_card("BQ022", enemy);
                g.attach_card(gear, &host);
            }
            let spell = g.make_card(id, 0);
            g.seal_card_on_valid_host(spell, 0, &keeper);
            g.remove_dead(&keeper, RemovalCause::Destroy);
            g.drive().unwrap();
            choose(&mut g, &["accept"]);
            finish(&mut g);
            let p = &g.pending.as_ref().unwrap().choice;
            assert_eq!(p.kind, "freeSealedPlay");
            let action = p.options[0].id.clone();
            choose(&mut g, &[&action]);
            if id == "JC062" {
                assert_eq!(g.pending.as_ref().unwrap().choice.kind, "actionDeclaration");
                assert!(g.sealed_cards.iter().any(|s|s.card.definition=="JC062"));
                choose(&mut g, &[]);
            }
            finish(&mut g);
            assert!(g.players[0].graveyard.iter().any(|c| c.definition == id));
            assert!(g.sealed_cards.is_empty());
            if id == "XQ50" {
                assert!(!g.attachments.iter().any(|a| a.card.definition == "TK002"));
                assert!(g.attachments.iter().any(|a| a.card.definition == "BQ022"));
            }
        }
    }
}

#[test]
fn research_station_represses_only_after_sealing() {
    for mode in ["duel", "teams"] {
        for encounter in [true, false] {
            let mut g = game(mode);
            let target = if encounter { field(&mut g, "DQXQZY02", crate::encounter::INDEPENDENT) }
                         else { field(&mut g, "JC125", 0) };
            g.regions[0].influence[g.first_team] = 1;
            let lab = g.make_card("JC009", 0);
            g.attach_card(lab, "society:p0");
            g.drive().unwrap();
            choose(&mut g, &[&target]);
            finish(&mut g);
            assert_eq!(g.sealed_cards.len(), usize::from(!encounter));
            if encounter {
                assert!(g.pending.is_none());
            } else {
                choose(&mut g, &["p0"]);
                let option = g.pending.as_ref().unwrap().choice.options[0].id.clone();
                choose(&mut g, &[&option]);
            }
            assert_eq!(g.regions[0].influence[g.first_team], u32::from(encounter));
        }
    }
}

#[test]
fn a_generated_character_neither_feeds_the_house_nor_survives_riot_police() {
    use crate::generated::GeneratedKind;
    for mode in ["duel", "teams"] {
        for id in ["CQ33", "XQ24"] {
            let mut g = game(mode);
            let src = field(&mut g, id, 0);
            let token = g.make_generated(GeneratedKind::Cultist, 0);
            let token_id = token.id.clone();
            g.regions[0].cards.push(token);
            if id == "CQ33" {
                g.turn += 1;
                g.begin_window(Window::Prepare);
                g.drive().unwrap();
                choose(&mut g, &[&src]);
                finish(&mut g);
                choose(&mut g, &[&token_id]);
            } else {
                g.enter_triggers(0, id, &src, false);
                g.drive().unwrap();
                choose(&mut g, &["accept"]);
                finish(&mut g);
            }
            assert!(g.regions[0].cards.iter().all(|c| !c.is_generated()));
            assert!(g.sealed_cards.is_empty());
            assert!(g.players[0].graveyard.iter().all(|c| !c.is_generated()));
        }
    }
}

#[test]
fn manor_applies_to_vampire_searches_in_the_deck() {
    use crate::{effect_plan::PlanOp, plan_exec::ability_plan};
    for mode in ["duel", "teams"] {
        let mut g = game(mode);
        let seat = g.capacity() - 1;
        let own = g.make_card("JC094", 0);
        let enemy = g.make_card("JC094", seat);
        g.players[0].deck.push(own.clone());
        g.players[seat].deck.push(enemy.clone());
        for manor in [false, true] {
            if manor {
                let estate = g.make_card("XQ15", 0);
                g.attach_card(estate, "society:p0");
            }
            for (id, key) in [("JC032", "top-six-vampire-hidden"), ("JC033", "batch20-jc033-search"), ("CQ08", "next-bg-cq08-prepare")] {
                let source = g.make_card(id, 0);
                let PlanOp::Search { spec } = &ability_plan(id,key).unwrap().ops[0] else { panic!() };
                assert_eq!(spec.filter.matches(&g, &source, &own, false), manor);
                assert!(!spec.filter.matches(&g, &source, &enemy, false));
            }
        }
    }
}

#[test]
fn truce_skips_the_extra_battle_and_its_participant_reward() {
    for mode in ["duel", "teams"] {
        let mut g = game(mode);
        let enemy = g.capacity() - 1;
        let attacker = field(&mut g, "TK006", 0);
        let defender = field(&mut g, "JC125", enemy);
        let combat = g.current_icons(g.board(&attacker).unwrap().1, 0).combat;
        let lady = field(&mut g, "XQ51", 0);
        g.enter_triggers(0, "XQ51", &lady, false);
        g.drive().unwrap();
        choose(&mut g, &["accept"]);
        finish(&mut g);
        let spell = held(&mut g, "XG08", 0);
        fund(&mut g, 0, "XG08", 4);
        g.apply(0, Action {card_id: Some(spell), region: Some(0), ..Action::new("play")}).unwrap();
        finish(&mut g);
        assert!(matches!(g.window, Some(Window::Action(0))));
        assert!(g.extra_battles.is_empty());
        assert!(g.pending.is_none());
        assert_eq!(g.current_icons(g.board(&attacker).unwrap().1, 0).combat, combat);
        assert_eq!(g.board(&defender).unwrap().1.damage, 0);
    }
}

#[test]
fn payment_may_be_declined_after_a_response_for_each_printed_trigger() {
    for mode in ["duel", "teams"] {
        let enemy = if mode == "duel" { 1 } else { 2 };
        for card in ["JC061", "XQ34", "JZ23", "XG27", "BQ044"] {
            let mut g = game(mode);
            let victim = field(&mut g, "JC125", enemy);
            let mut declaration = "accept".to_owned();
            match card {
                "JC061" => {
                    g.board_mut(&victim).unwrap().face_down = true;
                    let source = field(&mut g, card, 0);
                    g.enter_triggers(0, card, &source, false);
                    declaration = victim.clone();
                }
                "XQ34" => {
                    let id = held(&mut g, card, 0);
                    g.discard_hand_card(0, &id).unwrap();
                }
                "JZ23" => {
                    field(&mut g, card, 0);
                    let ally = field(&mut g, "JZ23", 0);
                    g.enter_triggers(0, "JZ23", &ally, true);
                    declaration = format!("p{enemy}");
                }
                "XG27" => {
                    let ghost = g.make_card(card, 0);
                    g.players[0].graveyard.push(ghost);
                    g.remove_dead(&victim, RemovalCause::Destroy);
                }
                _ => {
                    field(&mut g, card, 0);
                    let ally = field(&mut g, "JC125", 0);
                    g.remove_dead(&ally, RemovalCause::Sacrifice);
                    g.players[0].society_zone.loss_control = 2;
                }
            }
            g.drive().unwrap();
            choose(&mut g, &[&declaration]);
            assert_eq!(g.resources(0), 0);
            fund(&mut g, 0, "JC125", 3);
            finish(&mut g);
            let choice = &g.pending.as_ref().unwrap().choice;
            assert_eq!(choice.kind, "payment", "{card}");
            if card == "BQ044" {
                assert_eq!(choice.options.iter().map(|o| o.id.as_str()).collect::<Vec<_>>(), ["1", "2", "3"]);
            }
            choose(&mut g, &[]);
            assert_eq!(g.resources(0), 3);
            assert!(g.pending.is_none());
            assert!(g.players[0].hand.is_empty());
            if card == "XG27" { assert!(g.players[0].graveyard.iter().any(|c| c.definition == card)); }
            else { assert!(g.board(&victim).is_some()); }
        }
    }
}

#[test]
fn construct_counts_granted_black_icons_regardless_of_initiative() {
    use crate::effect_plan::PlanFilter;
    for mode in ["duel", "teams"] {
        let mut g = game(mode);
        let enemy = g.capacity() - 1;
        let construct = field(&mut g, "CQ36", 0);
        let other = field(&mut g, "JC029", enemy);
        let less = |g: &Game| PlanFilter::FewerPermanentCombat {}.matches(g,
            g.board(&construct).unwrap().1, g.board(&other).unwrap().1, false);
        assert!(less(&g));
        g.first_team = g.team(enemy);
        assert!(less(&g));
        g.first_team = 0;
        let gear = g.make_card("BQ022", enemy);
        g.attach_card(gear, &other);
        assert!(!less(&g));
    }
}

#[test]
fn intelligence_center_exhausts_the_hidden_successor_during_a_blink() {
    for mode in ["duel", "teams"] {
        let mut g = game(mode);
        let center = g.make_card("WM044", 0);
        g.attach_card(center, "society:p0");
        let original = field(&mut g, "JC125", 1);
        let hidden = g.hide_in_place_successor_in_batch(&original, None, true).unwrap();
        g.world_reveal(1, &hidden.id, false).unwrap();
        let shown = g.regions[0].cards.iter().find(|c| c.definition == "JC125").unwrap();
        assert!(shown.exhausted && !shown.face_down);
        assert_ne!(shown.id, original);
    }
}

#[test]
fn ordinary_societies_can_rescue_but_receive_no_campaign_honor() {
    for mode in ["duel", "teams"] {
        for rescue in [true, false] {
            let mut g = game(mode);
            let own = field(&mut g, "JC125", 0);
            let spell = held(&mut g, "LC29", 0);
            fund(&mut g, 0, "JC125", 3);
            g.apply(0, Action {card_id: Some(spell), option: Some(if rescue {"rescue"} else {"honor"}.into()),
                target_id: rescue.then(|| own.clone()), ..Action::new("play")}).unwrap();
            finish(&mut g);
            assert_eq!(g.players[0].honor, 0);
            assert_eq!(g.board(&own).is_none(), rescue);
        }
    }
}

#[test]
fn a_lost_declared_raid_target_cancels_the_specters_ability() {
    for mode in ["duel", "teams"] {
        let mut g = game(mode);
        let enemy = g.capacity() - 1;
        let first = field(&mut g, "JC125", enemy);
        let second = field(&mut g, "JC125", enemy);
        let specter = field(&mut g, "XG11", 0);
        g.players[0].society_zone.secrecy = 2;
        g.enter_triggers(0, "XG11", &specter, true);
        g.drive().unwrap();
        choose(&mut g, &[&first]);
        choose(&mut g, &[&second]);
        g.return_hand(&second);
        finish(&mut g);
        assert_eq!(g.board(&first).unwrap().1.damage, 0);
    }
}

#[test]
fn martial_law_limits_random_entry_for_deployment_reveal_and_graveyard() {
    for mode in ["duel", "teams"] {
        for all_blocked in [false, true] {
            for entry in ["deploy", "reveal", "graveyard"] {
                let mut g = game(mode);
                let open = g.regions.len() - 1;
                for region in 0..(if all_blocked && entry != "deploy" { open + 1 } else { open }) {
                    let law = g.make_card("JC064", 0);
                    let host = g.regions[region].card.id.clone();
                    g.attach_card(law, &host);
                }
                match entry {
                    "deploy" => {
                        fund(&mut g, 0, "CQ27", 5);
                        let card = held(&mut g, "CQ27", 0);
                        let deploy = Action { card_id: Some(card), ..Action::new("deploy") };
                        let mut paid = g.clone();
                        paid.apply(0, deploy.clone()).unwrap();
                        if all_blocked {
                            for state in [&mut g, &mut paid] {
                                let law = state.make_card("JC064", 0);
                                let host = state.regions[open].card.id.clone();
                                state.attach_card(law, &host);
                            }
                            assert!(g.apply(0, deploy).is_err());
                        }
                        g = paid;
                        finish(&mut g);
                    }
                    "reveal" => {
                        let card = field(&mut g, "CQ27", 0);
                        g.board_mut(&card).unwrap().face_down = true;
                        g.world_reveal(0, &card, false).unwrap();
                    }
                    _ => {
                        let card = g.make_card("CQ27", 0);
                        let id = card.id.clone();
                        g.players[0].graveyard.push(card);
                        g.world_graveyard_entry(0, 0, &id).unwrap();
                        if all_blocked { assert!(g.players[0].graveyard.iter().any(|c| c.id == id)); }
                    }
                }
                g.drive().unwrap();
                let actual = g.regions.iter().position(|r| r.cards.iter().any(|c| c.definition == "CQ27" && !c.face_down));
                assert_eq!(actual, (!all_blocked).then_some(open), "{mode} {entry}");
            }
        }
    }
}

#[test]
fn the_king_sacrifices_characters_before_listing_surviving_attachments() {
    for mode in ["duel", "teams"] {
        let mut g = game(mode);
        let enemy = g.capacity() - 1;
        let host = field(&mut g, "JC125", enemy);
        let other = field(&mut g, "JC125", enemy);
        let gear = g.make_card("JC073", enemy);
        g.attach_card(gear, &host);
        let remaining = g.make_card("JC073", enemy);
        let remaining_id = remaining.id.clone();
        g.attach_card(remaining, &other);
        let king = field(&mut g, "LC04", 0);
        g.enter_triggers(0, "LC04", &king, false);
        g.drive().unwrap();
        finish(&mut g);
        choose(&mut g, &[&king]);
        choose(&mut g, &[&host]);
        let p = g.pending.as_ref().unwrap();
        assert_eq!(p.seat, enemy);
        assert_eq!(p.choice.options.iter().map(|o| &o.id).collect::<Vec<_>>(), [&remaining_id]);
        choose(&mut g, &[&remaining_id]);
        assert_eq!(g.players[enemy].graveyard.iter().filter(|c| c.definition == "JC073").count(), 2);
    }
}

#[test]
fn insignias_determine_the_cult_and_dreamwalker_discounts() {
    use crate::catalog::card;
    for mode in ["duel", "teams"] {
        for (source, matching, other, discount) in [("WM038", "JC045", "BQ040", 2), ("JC103", "JC107", "BQ096", 1)] {
            let mut g = game(mode);
            let action = if source == "WM038" {
                let host = field(&mut g, "JC125", 0);
                let tattoo = g.make_card(source, 0);
                let id = tattoo.id.clone();
                g.attach_card(tattoo, &host);
                g.drive().unwrap();
                choose(&mut g, &[]);
                Action { card_id: Some(id), ability_id: Some("wm038-sacrifice-cultist-blood-discount".into()),
                    cost_selected: Some(vec![host]), ..Action::new("activate") }
            } else {
                Action { card_id: Some(field(&mut g, source, 0)), ..Action::new("activate") }
            };
            g.apply(0, action).unwrap();
            finish(&mut g);
            for (id, reduction) in [(matching, discount), (other, 0)] {
                let c = g.make_card(id, 0);
                assert_eq!(g.effective_cost(0, &c), card(id).cost.saturating_sub(reduction));
            }
        }
    }
}

#[test]
fn the_bouncer_sacrifices_itself_and_shape_transfer_chooses_a_live_host() {
    for mode in ["duel", "teams"] {
        let mut g = game(mode);
        let enemy = g.capacity() - 1;
        let original = field(&mut g, "JC029", 0);
        let shape = g.make_card("XG12", 0);
        let attachment = shape.id.clone();
        g.attach_card(shape, &original);
        let bouncer = field(&mut g, "XG26", 0);
        fund(&mut g, 0, "JC125", 3);
        g.apply(0, Action { card_id: Some(bouncer.clone()), ability_id: Some("batch3-xg26-barrier".into()),
            target_id: Some(attachment.clone()), ..Action::new("activate") }).unwrap();
        assert!(g.board(&bouncer).is_none());
        finish(&mut g);
        assert!(!g.targetable(enemy, g.in_play(&attachment).unwrap().1));
        g.apply(0, Action { card_id: Some(attachment.clone()), ability_id: Some(crate::batch4_shape::KEY.into()),
            ..Action::new("activate") }).unwrap();
        let new = field(&mut g, "JC029", enemy);
        finish(&mut g);
        choose(&mut g, &[&new]);
        assert_eq!(g.attachments.iter().find(|a| a.card.id == attachment).unwrap().host_id, new);
    }
}

#[test]
fn moon_and_graveyard_thresholds_grant_the_printed_icons() {
    for mode in ["duel", "teams"] {
        let mut g = game(mode);
        g.first_team = 1;
        field(&mut g, "WM030", 0);
        let cultist = field(&mut g, "JC042", 0);
        let angel = field(&mut g, "CQ26", 0);
        for (moons, count) in [(1, 6), (2, 7)] {
            g.players[0].society_zone.secrecy = moons;
            while g.players[0].graveyard.len() < count {
                let c = g.make_card("JC125", 0);
                g.players[0].graveyard.push(c);
            }
            assert_eq!(g.wm030_cultist_icons(g.board(&cultist).unwrap().1, 0).investigation, u32::from(moons == 2));
            let printed = crate::catalog::card("CQ26").permanent_icons;
            let live = g.current_icons(g.board(&angel).unwrap().1, 0);
            assert_eq!((live.investigation, live.combat), (printed.investigation + u32::from(count == 7), printed.combat + u32::from(count == 7)));
        }
        let horror = field(&mut g, "CQ12", 0);
        let icons = |g: &Game| g.current_icons(g.board(&horror).unwrap().1, 0).investigation;
        assert_eq!(icons(&g), 1);
        g.first_team = 0;
        assert_eq!(icons(&g), 2);
    }
}

#[test]
fn secrecy_enables_hecates_shield_and_the_secret_plan() {
    for mode in ["duel", "teams"] {
        for moons in [0, 1] {
            let mut g = game(mode);
            g.players[0].society_zone.secrecy = moons;
            let hecate = field(&mut g, "BQ045", 0);
            g.enter_triggers(0, "BQ045", &hecate, false);
            g.drive().unwrap();
            finish(&mut g);
            assert_eq!(g.board(&hecate).unwrap().1.shield, moons);
            fund(&mut g, 0, "BQ065", 1);
            let plan = held(&mut g, "BQ065", 0);
            let played = g.apply(0, Action { card_id: Some(plan), target_id: Some("society:p0".into()),
                option: Some("secret-plan".into()), ..Action::new("play") });
            assert_eq!(played.is_ok(), moons > 0);
        }
    }
}

#[test]
fn the_analyzer_requires_an_exposure_and_blood_spawn_is_conditionally_nonasset() {
    for mode in ["duel", "teams"] {
        for exposure in [0, 1] {
            let mut g = game(mode);
            g.players[0].society_zone.exposure = exposure;
            let spell = held(&mut g, "XG34", 0);
            assert_eq!(g.clone().apply(0, Action { card_id: Some(spell), ..Action::new("asset") }).is_ok(), exposure == 0);
            let analyst = field(&mut g, "WM039", 0);
            fund(&mut g, 0, "JC125", 1);
            let before = g.current_icons(g.board(&analyst).unwrap().1, 0).investigation;
            g.apply(0, Action { card_id: Some(analyst.clone()), ability_id: Some("wm039-analysis".into()),
                ..Action::new("activate") }).unwrap();
            finish(&mut g);
            assert_eq!(g.current_icons(g.board(&analyst).unwrap().1, 0).investigation, before + exposure);
        }
    }
}

#[test]
fn blood_path_and_black_market_grant_permanent_swords() {
    for mode in ["duel", "teams"] {
        let mut g = game(mode);
        let vampire = field(&mut g, "JC031", 0);
        let path = g.make_card("XQ13", 0);
        g.attach_card(path, "society:p0");
        let market = g.make_card("WM063", 0);
        let id = market.id.clone();
        g.attach_card(market, "society:p0");
        fund(&mut g, 0, "JC125", 1);
        let gear = held(&mut g, "JC073", 0);
        let black = |g: &Game| g.current_permanent_combat(g.board(&vampire).unwrap().1, 0);
        assert_eq!(black(&g), 2);
        g.apply(0, Action { card_id: Some(id), ability_id: Some(crate::wm063::MARK.into()),
            cost_selected: Some(vec![gear]), target_id: Some(vampire.clone()), ..Action::new("activate") }).unwrap();
        finish(&mut g);
        assert_eq!(black(&g), 3);
    }
}

#[test]
fn only_the_controllers_shown_card_gains_both_contest_bonuses() {
    for mode in ["duel", "teams"] {
        let mut g = game(mode);
        field_core(&mut g, "BQ046", 0);
        g.core_zones.push(crate::core_zone::CoreZone { owner: 0, definition: "BQ046".into(), card: None, rest: 0 });
        field(&mut g, "BQ055", 0);
        let shown: Vec<_> = (0..g.capacity()).map(|seat| held(&mut g, if seat == 0 { "BQ047" } else { "JC125" }, seat)).collect();
        fund(&mut g, 0, "BQ047", 3);
        assert!(g.loyalty(0, "LC04"));
        let invitation = held(&mut g, "BQ090", 0);
        g.apply(0, Action { card_id: Some(invitation), ability_id: Some(crate::import20_contest::HAND.into()),
            ..Action::new("activate") }).unwrap();
        finish(&mut g);
        for _ in 0..g.capacity() {
            let seat = g.pending.as_ref().unwrap().seat;
            choose(&mut g, &[&shown[seat]]);
        }
        for card in &g.mystic_history.last().unwrap().shown {
            assert_eq!(card.value, if card.seat == 0 { 4 + 3 + 3 } else { 0 });
        }
    }
}

#[test]
fn sisters_declare_a_destination_and_the_pale_serpent_can_decline() {
    for mode in ["duel", "teams"] {
        let mut g = game(mode);
        let source = field(&mut g, "CQ08", 0);
        field(&mut g, "CQ08", 0);
        field(&mut g, "CQ08", 0);
        let serpent = field(&mut g, "BQ087", 0);
        let corpse = g.make_card("JC125", 0);
        g.players[0].graveyard.push(corpse);
        let vampire = g.make_card("JZ28", 0);
        let id = vampire.id.clone();
        g.players[0].deck = vec![vampire];
        g.turn += 1;
        g.begin_window(Window::Prepare);
        g.drive().unwrap();
        choose(&mut g, &[&source]);
        choose(&mut g, &["region:1"]);
        let options = &g.pending.as_ref().unwrap().choice.options;
        assert_eq!(options.iter().map(|o| &o.id).collect::<Vec<_>>(), [&serpent]);
        choose(&mut g, &[]);
        finish(&mut g);
        choose(&mut g, &[&id]);
        assert!(g.regions[1].cards.iter().any(|c| c.definition == "JZ28" && !c.face_down));
        assert_eq!(g.players[0].graveyard.len(), 1);
    }
}

#[test]
fn verdandis_departure_spares_hidden_cards_and_destroys_other_disasters() {
    for mode in ["duel", "teams"] {
        let mut g = game(mode);
        let enemy = g.capacity() - 1;
        let verdandi = field(&mut g, "CQ13", 0);
        let disaster = field(&mut g, "CQ12", enemy);
        let hidden = field(&mut g, "JC125", enemy);
        g.board_mut(&hidden).unwrap().face_down = true;
        g.return_hand(&verdandi);
        g.drive().unwrap();
        finish(&mut g);
        assert!(g.board(&disaster).is_none());
        assert!(g.board(&hidden).unwrap().1.face_down);
    }
}

#[test]
fn exorcist_and_timbabadi_declare_targets_before_sacrifice_and_allow_responses() {
    for mode in ["duel", "teams"] {
        for (card, key) in [("JC015", "exorcise"), ("JC094", "jc094-local-sacrifice-destroy")] {
            let mut g = game(mode);
            let enemy = g.capacity() - 1;
            let caster = field(&mut g, card, 0);
            let target = field(&mut g, "JC096", if card == "JC015" { enemy } else { 0 });
            let cost = if card == "JC094" { Some(vec![target.clone()]) } else { None };
            g.apply(0, Action { card_id: Some(caster.clone()), ability_id: Some(key.into()),
                cost_selected: cost, target_id: Some(target.clone()), ..Action::new("activate") }).unwrap();
            assert_eq!(g.stack.last().unwrap().frame.as_ref().unwrap().targets[0].id, target);
            if card == "JC015" {
                assert!(g.board(&caster).is_none());
                g.hide_in_place(&target);
            } else {
                assert!(g.board(&target).is_none());
            }
            finish(&mut g);
            assert!(g.players[0].graveyard.iter().any(|c| c.definition == if card == "JC015" { card } else { "JC096" }));
        }
    }
}

#[test]
fn the_keeper_waives_an_optional_cost_and_retains_the_spells_target() {
    for mode in ["duel", "teams"] {
        let mut g = game(mode);
        let enemy = g.capacity() - 1;
        let target = field(&mut g, "JC125", enemy);
        let keeper = field(&mut g, "JC119", 0);
        fund(&mut g, 0, "CQ03", 1);
        g.players[0].assets[0].exhausted = true;
        let spell = g.make_card("CQ03", 0);
        g.seal_card_on_valid_host(spell, 0, &keeper);
        g.remove_dead(&keeper, RemovalCause::Destroy);
        g.drive().unwrap();
        choose(&mut g, &["accept"]);
        finish(&mut g);
        let action = g.pending.as_ref().unwrap().choice.options[0].id.clone();
        choose(&mut g, &[&action]);
        finish(&mut g);
        choose(&mut g, &["region:1"]);
        assert_eq!(g.board(&target).unwrap().0, 1);
        assert!(g.board(&target).unwrap().1.exhausted);
    }
}
