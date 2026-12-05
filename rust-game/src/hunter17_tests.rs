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

fn attach(g: &mut Game, id: &str, seat: usize, host: &str) -> String {
    let c = g.make_card(id, seat);
    let instance = c.id.clone();
    g.attach_card(c, host);
    instance
}

#[test]
fn wm018_locks_every_physical_graveyard_but_preserves_hand_triggers() {
    for mode in ["duel", "teams"] {
        let mut g = game(mode);
        for seat in 0..g.capacity() {
            let c = g.make_card("JZ51", seat);
            g.players[seat].graveyard.push(c);
            assert_eq!(g.bq095_self_grave_sources(seat).len(), 1);
        }
        let lock = attach(&mut g, "WM018", 0, "society:p0");
        for seat in 0..g.capacity() {
            assert!(g.bq095_self_grave_sources(seat).is_empty());
            let id = held(&mut g, "XQ10", seat);
            let enemy = if g.team(seat) == 0 { g.capacity()-1 } else { 0 };
            discard_by(&mut g, seat, enemy, &id);
            choose(&mut g, &["accept"]);
            finish(&mut g);
            assert!(g.players[seat].graveyard.iter().any(|c| c.definition == "XQ10"));
        }
        assert!(g.regions[0].cards.is_empty());
        g.remove_dead(&lock, RemovalCause::Destroy);
        assert!(!g.graveyard_locked());
    }
}

#[test]
fn wm020_host_reads_its_own_moon_and_sun_independently() {
    for mode in ["duel", "teams"] {
        let mut g = game(mode);
        let seat = g.capacity()-1;
        let host = field(&mut g, "JC125", seat);
        let before = g.defense(g.board(&host).unwrap().1, 0);
        attach(&mut g, "WM020", 0, &host);
        g.add_society_markers(0, 1, 0);
        for (sun, moon) in [(0,0), (1,0), (0,1)] {
            g.players[seat].society_zone.exposure = sun;
            g.players[seat].society_zone.secrecy = moon;
            let c = g.board(&host).unwrap().1;
            assert_eq!((g.has_mobility(c), g.current_guard(c)), (moon > 0, 2*sun));
            assert_eq!((g.current_permanent_combat(c, 0), g.defense(c, 0)), (2,before+1));
        }
    }
}

#[test]
fn xq08_only_a_destroyed_vampire_can_reward_the_original_region() {
    for mode in ["duel", "teams"] {
        for (victim, protected, take) in [("JC029",false,true),("JC029",false,false),("JC029",true,true),("TK006",false,true)] {
            let mut g = game(mode);
            let enemy = g.capacity()-1;
            let id = field(&mut g, victim, enemy);
            if protected { g.turn_attribute_modifiers.push(TurnAttributeModifier {
                target_instance:id.clone(), expires_turn:g.turn, prevents_destruction:true, ..Default::default()
            }); }
            fund(&mut g, 0, "XQ08", 4);
            let spell = held(&mut g, "XQ08", 0);
            let human = field(&mut g, "JC125", 0);
            assert!(g.apply(0, play(&spell, &human)).is_err());
            g.begin_window(Window::Mobility);
            assert!(g.apply(0, play(&spell, &id)).is_err());
            g.begin_window(Window::Action(0));
            g.apply(0, play(&spell, &id)).unwrap();
            finish(&mut g);
            if victim == "JC029" && !protected { choose(&mut g, if take { &["pay"] } else { &[] }); }
            assert_eq!(g.board(&id).is_some(), protected);
            assert_eq!(g.regions[0].influence[0], u32::from(victim=="JC029" && !protected && take));
        }
    }
}

#[test]
fn wm019_compares_personal_swords_twice_and_keeps_the_declared_target() {
    for mode in ["duel", "teams"] {
        for (lead, gain, use_target) in [(true,false,false),(false,true,true),(false,false,true),(false,false,false)] {
            let mut g = game(mode);
            let enemy = g.capacity()-1;
            let own = field(&mut g, "TK006", 0);
            if !lead { field(&mut g, "TK006", enemy); }
            if mode == "teams" { field(&mut g, "TK006", 1); }
            let src = attach(&mut g, "WM019", 0, "society:p0");
            fund(&mut g, 0, "JC125", 2);
            g.turn += 1;
            g.begin_window(Window::Prepare);
            g.drive().unwrap();
            choose(&mut g, &[&src]);
            if !lead {
                assert!(g.pending.as_ref().unwrap().choice.options.iter().any(|o| o.id == own));
                if use_target { choose(&mut g, &[&own]); } else { choose(&mut g, &[]); }
            }
            if gain { field(&mut g, "TK006", 0); }
            if lead { field(&mut g, "TK006", enemy); }
            finish(&mut g);
            if !lead && !gain && use_target { choose(&mut g, &["pay"]); }
            assert_eq!(g.players[0].hand.len(), usize::from(gain));
            assert_eq!(g.board(&own).unwrap().1.permanent_combat_markers, u32::from(!lead && !gain && use_target));
        }
    }
}

#[test]
fn xg08_runs_the_region_battle_before_rewarding_an_actual_participant() {
    for mode in ["duel","teams"] {
        for exposed in [false,true] {
            let mut g = game(mode);
            let enemy = g.capacity()-1;
            let own = field(&mut g, "TK006", 0);
            field(&mut g, "TK006", enemy);
            let tapped = field(&mut g,"TK006",0);
            g.set_exhausted(&tapped,true);
            let spell = held(&mut g,"XG08",0);
            fund(&mut g,0,"XG08",4);
            g.apply(0,Action {card_id:Some(spell),region:Some(0),..Action::new("play")}).unwrap();
            finish(&mut g);
            assert_eq!(g.window, Some(Window::Before(0,1)));
            g.close_window().unwrap();
            assert_eq!(g.window, Some(Window::After(0,1)));
            g.players[0].society_zone.exposure=u32::from(exposed);
            let late=field(&mut g,"TK006",0);
            g.close_window().unwrap();
            g.drive().unwrap();
            assert_eq!(g.window, Some(Window::Action(0)));
            if !exposed {
                let options=&g.pending.as_ref().unwrap().choice.options;
                assert_eq!(options.iter().map(|o|&o.id).collect::<Vec<_>>(),[&own]);
                choose(&mut g,&[&own]);
                finish(&mut g);
            }
            assert_eq!(g.combat_icons(g.board(&own).unwrap().1,0), if exposed {1} else {2});
            assert_eq!(g.combat_icons(g.board(&late).unwrap().1,0),1);
        }
    }
}

#[test]
fn wm017_announces_a_personal_nontarget_shooter_and_recounts_its_swords() {
    for mode in ["duel","teams"] {
        for moved in [false,true] {
            let mut g=game(mode);
            let enemy=g.capacity()-1;
            let shooter=field(&mut g,"TK006",0);
            let victim=field(&mut g,"CQ10",enemy);
            let spell=held(&mut g,"WM017",0);
            fund(&mut g,0,"WM017",5);
            let shot=|s:&str,v:&str| Action{selected:Some(vec![s.into()]),..play(&spell,v)};
            assert!(g.apply(0,shot(&victim,&shooter)).is_err());
            assert!(g.apply(0,shot(&shooter,&shooter)).is_err());
            assert!(g.legal_actions(0).iter().any(|l|l.action==shot(&shooter,&victim)));
            g.apply(0,shot(&shooter,&victim)).unwrap();
            let item=g.stack.last().unwrap();
            assert!(item.label.contains(&shooter));
            assert_eq!(item.frame.as_ref().unwrap().targets.len(),1);
            g.turn_attribute_modifiers.push(TurnAttributeModifier{target_instance:shooter.clone(),expires_turn:g.turn,white_combat:1,..Default::default()});
            if moved { g.move_on_board_instance(&shooter,1); }
            finish(&mut g);
            assert_eq!(g.board(&victim).unwrap().1.damage,if moved {0} else {2});
            assert!(rules::definition("WM017").traits.rumor);
        }
    }
}

#[test]
fn xg07_entry_time_death_destination_and_local_enemy_draw() {
    for mode in ["duel","teams"] {
        for (moon, accept) in [(false,false),(true,false),(true,true)] {
            let mut g=game(mode);
            let enemy=g.capacity()-1;
            g.add_society_markers(0,0,u32::from(moon));
            let blade=field(&mut g,"XG07",0);
            g.enter_triggers(0,"XG07",&blade,false);
            assert_eq!(g.board(&blade).unwrap().1.time_markers,u32::from(moon));
            let victim=field(&mut g,"TK006",enemy);
            g.remove_dead(&victim,RemovalCause::Destroy);
            g.drive().unwrap();
            choose(&mut g,&["accept"]);
            finish(&mut g);
            assert_eq!(g.players[0].hand.len(),1);
            g.remove_dead(&blade,RemovalCause::Destroy);
            g.drive().unwrap();
            if moon {
                assert!(!g.players[0].graveyard.iter().any(|c|c.definition=="XG07"));
                if accept {choose(&mut g,&["accept"]);} else {choose(&mut g,&[]);}
                finish(&mut g);
            }
            assert_eq!(g.players[0].deck[0].definition=="XG07",accept);
            assert_eq!(g.players[0].graveyard.iter().any(|c|c.definition=="XG07"),!accept);
        }
    }
}

#[test]
fn xg09_sets_aside_the_named_card_then_reveals_it_on_top() {
    for mode in ["duel","teams"] {
        let mut g=game(mode);
        let blade=g.make_card("XG07",0);
        let id=blade.id.clone();
        g.players[0].deck.push(blade);
        let shown=g.make_card("XG09",0);
        g.emit_event(0,g.source_snapshot(&shown,None),rules::Event::ShownAfter);
        g.drive().unwrap();
        choose(&mut g,&["accept"]);
        finish(&mut g);
        let rng=g.random;
        choose(&mut g,&[&id]);
        assert_ne!(g.random,rng);
        assert_eq!(g.players[0].deck[0].definition,"XG07");
        assert!(g.log.iter().any(|l|l.text.contains("展示余弦切")));
    }
}

#[test]
fn wm016_tracks_a_fairy_with_a_white_eye_and_removes_zero_to_two_moons() {
    for mode in ["duel","teams"] {
        for n in [0,1,2] {
            let mut g=game(mode);
            let enemy=g.capacity()-1;
            let fairy=field(&mut g,"TK006",0);
            let shown=g.make_card("WM016",0);
            g.emit_event(0,g.source_snapshot(&shown,None),rules::Event::ShownAfter);
            g.drive().unwrap();
            choose(&mut g,&[&fairy]);
            finish(&mut g);
            for team in [0,1] {
                g.first_team=team;
                assert_eq!(g.icons(g.board(&fairy).unwrap().1,0).investigation,u32::from(team==0));
            }
            g.first_team=0;
            g.add_society_markers(enemy,0,3);
            let spell=held(&mut g,"WM016",0);
            fund(&mut g,0,"WM016",3);
            g.apply(0,play(&spell,&format!("society:p{enemy}"))).unwrap();
            finish(&mut g);
            if n==0 {choose(&mut g,&[]);}else{choose(&mut g,&[&n.to_string()]);}
            assert_eq!(g.players[enemy].society_zone.secrecy,3-n);
            assert!(!g.gained_keyword(&shown,crate::effect_plan::GrantedKeyword::Rumor));
            g.add_society_markers(0,0,1);
            assert!(g.gained_keyword(&shown,crate::effect_plan::GrantedKeyword::Rumor));
        }
    }
}
