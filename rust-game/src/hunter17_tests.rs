use crate::{hunter16_tests::{choose, finish, game}, model::*, rules, unit_support::{field, fund, held}};

fn play(card: &str, target: &str) -> Action {
    Action { card_id: Some(card.into()), target_id: Some(target.into()), ..Action::new("play") }
}

#[test]
fn lc10_cannot_heal_twice_with_two_ready_monks() {
    let mut g = game("duel");
    g.begin_window(Window::Action(1));
    let church = g.make_card("LC10", 1);
    let id = church.id.clone();
    g.attach_card(church, &g.regions[0].card.id.clone());
    let first = field(&mut g, "XQ28", 1);
    let second = field(&mut g, "XQ28", 1);
    let heal = Action { card_id: Some(id.clone()), ability_id: Some("heal".into()),
        target_id: Some(second.clone()), ..Action::new("activate") };

    assert!(g.legal_actions(1).iter().any(|entry| entry.action == heal));
    g.apply(1, heal.clone()).unwrap();
    assert!(!g.in_play(&id).unwrap().1.exhausted);
    choose(&mut g, &[&first]);
    finish(&mut g);
    let forecast = &g.pending.as_ref().unwrap().choice;
    g.apply(1, Action { choice_id: Some(forecast.id.clone()), top: Some(vec![forecast.options[0].id.clone()]),
        bottom: Some(vec![]), ..Action::new("choose") }).unwrap();

    assert!(g.in_play(&id).unwrap().1.exhausted);
    assert!(g.board(&first).unwrap().1.exhausted);
    assert!(!g.board(&second).unwrap().1.exhausted);
    assert!(!g.legal_actions(1).iter().any(|entry| entry.action == heal));
    assert_eq!(g.apply(1, heal).unwrap_err(), "来源不可横置支付");
    assert!(g.pending.is_none());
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
        for end in ["inPlay", "blink", "locked"] {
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
            let id = entered.id.clone();
            if end == "locked" {
                field(&mut g, "JC122", 0);
                g.place_board_markers(&id, crate::batch4_markers::MarkerKind::Lock, 1);
            }
            if end == "blink" {
                let next = g.hide_in_place_successor(&id).unwrap();
                g.world_reveal(0, &next.id, false).unwrap();
            }
            g.begin_window(Window::End);
            g.close_window().unwrap();
            let remaining = g.regions[0].cards.iter().find(|c| c.definition == "BQ077").unwrap();
            assert_eq!(remaining.face_down, end == "inPlay");
            assert!(!remaining.hide_at_end);
        }
    }
}

#[test]
fn wm015_counts_same_color_swords_only_in_region_contests_without_personal_exposure() {
    for mode in ["duel", "teams"] {
        let mut g = game(mode);
        let id = field(&mut g, "WM015", 0);
        g.turn_attribute_modifiers.push(TurnAttributeModifier {
            target_instance: id.clone(), expires_turn: g.turn, white_combat: 2,
            ordinary_icons: Icons { combat: 1, ..Default::default() }, ..Default::default()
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
            let grave = &g.players[seat].graveyard[0];
            let slot = rules::target(rules::Zone::Graveyard, rules::EntityKind::Character, rules::Relation::Any, rules::Range::Anywhere);
            assert!(!g.valid_binding(seat, &g.source_snapshot(grave, None), &slot, &grave.id));
            let id = held(&mut g, "XQ10", seat);
            let enemy = if g.team(seat) == 0 { g.capacity()-1 } else { 0 };
            discard_by(&mut g, seat, enemy, &id);
            choose(&mut g, &["accept"]);
            finish(&mut g);
            assert!(g.players[seat].graveyard.iter().any(|c| c.definition == "XQ10"));
        }
        assert!(g.regions[0].cards.is_empty());
        let task = g.make_card("CQ39", 0);
        let task_id = task.id.clone();
        g.players[0].graveyard.push(task);
        let recover = held(&mut g, "BQ061", 0);
        fund(&mut g, 0, "BQ061", 4);
        g.begin_window(Window::Action(0));
        g.apply(0, Action { card_id: Some(recover), ..Action::new("play") }).unwrap();
        finish(&mut g);
        choose(&mut g, &[&task_id]);
        assert!(g.players[0].hand.iter().any(|c| c.definition == "CQ39"));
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
        for (lead, gain, use_target, lost_target) in [
            (true,false,false,false), (false,true,true,false), (false,false,true,false),
            (false,false,false,false), (false,true,true,true),
        ] {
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
            if lost_target { g.return_hand(&own); field(&mut g, "TK006", 0); }
            if gain { field(&mut g, "TK006", 0); }
            if lead { field(&mut g, "TK006", enemy); }
            let hand_before = g.players[0].hand.len();
            finish(&mut g);
            if !lead && !gain && use_target { choose(&mut g, &["pay"]); }
            assert_eq!(g.players[0].hand.len(), hand_before + usize::from(gain && !lost_target));
            if !lost_target {
                assert_eq!(g.board(&own).unwrap().1.permanent_combat_markers, u32::from(!lead && !gain && use_target));
            }
        }
    }
}

#[test]
fn xg08_runs_the_region_battle_before_rewarding_an_actual_participant() {
    for mode in ["duel","teams"] {
        for exposed in [false,true] {
            let mut g = game(mode);
            let enemy = g.capacity()-1;
            g.players[enemy].society_zone.card = Some(g.make_card(crate::msbq01::ID, enemy));
            let own = field(&mut g, "TK006", 0);
            field(&mut g, "TK006", enemy);
            field(&mut g, "JC125", 0);
            let tapped = field(&mut g,"TK006",0);
            g.set_exhausted(&tapped,true);
            let spell = held(&mut g,"XG08",0);
            fund(&mut g,0,"XG08",4);
            g.apply(0,Action {card_id:Some(spell),region:Some(0),..Action::new("play")}).unwrap();
            finish(&mut g);
            assert_eq!(g.window, Some(Window::Before(0,1)));
            g = Game::from_persisted(&serde_json::to_string(&g).unwrap()).unwrap();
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
fn xg08_resumes_its_extra_battle_after_saving_with_msbq01_in_play() {
    use crate::unit_support::{pass, restore};

    let mut g = crate::unit_support::game();
    g.players[1].society_zone.card = Some(g.make_card(crate::msbq01::ID, 1));
    let fighter = field(&mut g, "TK006", 0);
    let spell = held(&mut g, "XG08", 0);
    fund(&mut g, 0, "XG08", 2);
    g.apply(0, Action { card_id: Some(spell), region: Some(0), ..Action::new("play") }).unwrap();
    finish(&mut g);
    assert_eq!(g.window, Some(Window::Before(0, 1)));
    restore(&mut g);
    assert!(g.players[0].graveyard.is_empty());

    for _ in 0..2 * g.capacity() { pass(&mut g); }
    choose(&mut g, &[&fighter]);
    finish(&mut g);
    assert_eq!(g.window, Some(Window::Action(0)));
    assert_eq!(g.combat_icons(g.board(&fighter).unwrap().1, 0), 2);
    assert_eq!(g.players[0].graveyard.iter().map(|c| c.definition.as_str()).collect::<Vec<_>>(), ["XG08"]);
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
            let a=g.legal_actions(0).into_iter().find(|l|l.action.kind=="play"&&l.action.card_id.as_ref()==Some(&spell)).unwrap().action;
            g.apply(0,a).unwrap();choose(&mut g,&[&shooter]);choose(&mut g,&[&victim]);
            let item=g.stack.last().unwrap();
            assert!(item.label.contains(&shooter));
            assert_eq!(item.frame.as_ref().unwrap().targets.len(),1);
            g.turn_attribute_modifiers.push(TurnAttributeModifier{target_instance:shooter.clone(),expires_turn:g.turn,white_combat:1,
                ordinary_icons: Icons { combat: 1, ..Default::default() }, ..Default::default()});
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
        let mut g = game(mode);
        let owner = g.capacity()-1;
        let blade = field(&mut g, "XG07", owner);
        g.add_control(&blade, 0, ControlLifetime::TurnEnd { turn: g.turn }, SubtypeChange::None);
        g.add_society_markers(0, 0, 1);
        g.enter_triggers(0, "XG07", &blade, false);
        let victim = field(&mut g, "TK006", owner);
        let deaths = [&blade, &victim].into_iter().map(|id| {
            let (r, c) = g.board(id).unwrap();
            (id.clone(), RemovalCause::Destroy, g.source_snapshot(c, Some(r)))
        }).collect();
        g.remove_death_batch(deaths);
        g.drive().unwrap();
        while let Some(pending) = &g.pending {
            let choice = pending.choice.options[0].id.clone();
            choose(&mut g, &[&choice]);
            finish(&mut g);
        }
        assert_eq!(g.players[0].hand.len(), 1);
        assert!(g.players[0].deck.iter().chain(&g.players[0].hand).any(|c| c.definition == "XG07" && c.owner == owner));
        assert!(!g.players[owner].graveyard.iter().any(|c| c.definition == "XG07"));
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

#[test]
fn winter_court_waits_for_each_sacrifice_before_turning_the_same_society() {
    for mode in ["duel","teams"] {
        for survivor in [None,Some(1)] {
            let mut g=game(mode);
            let winter=g.make_card("ZHMSJZ02",0);
            let society=winter.id.clone();
            g.players[0].society_zone.card=Some(winter);
            let seats=g.capacity();
            let ids:Vec<_>=(0..seats).map(|s|field(&mut g,"JC125",s)).collect();
            if let Some(s)=survivor {field(&mut g,"TK006",s);}
            g.turn+=1;
            g.begin_window(Window::Prepare);
            g.drive().unwrap();
            assert_eq!(g.pending.as_ref().unwrap().choice.min,Some(1));
            choose(&mut g,&[&society]);
            finish(&mut g);
            for (s,id) in ids.iter().enumerate() {
                assert_eq!(g.pending.as_ref().unwrap().seat,s);
                choose(&mut g,&[id]);
                assert!(g.players[s].graveyard.iter().any(|c|c.definition=="JC125"));
            }
            let face=g.players[0].society_zone.card.as_ref().unwrap();
            assert_eq!(face.id,society);
            assert_eq!(face.definition,if survivor.is_some() {"ZHMSJZ02"} else {"MSJZ02"});
        }
    }
}

#[test]
fn jz68_the_enemy_that_inspected_or_destroyed_the_hidden_card_chooses() {
    for mode in ["duel","teams"] {
        for destroy in [false,true] {
            let mut g=game(mode);
            let by=g.capacity()-1;
            let trap=held(&mut g,"JZ68",0);
            fund(&mut g,0,"JZ68",3);
            assert!(g.apply(0,Action {card_id:Some(trap.clone()),..Action::new("asset")}).is_err());
            assert!(g.apply(0,Action {card_id:Some(trap.clone()),region:Some(0),..Action::new("deploy")}).is_err());
            g.apply(0,Action {card_id:Some(trap),region:Some(0),..Action::new("conceal")}).unwrap();
            finish(&mut g);
            let hidden=g.regions[0].cards.iter().find(|c|c.face_down).unwrap().id.clone();
            let recipient=field(&mut g,"CQ10",by);
            let other=g.make_card("CQ10",by);
            g.regions[1].cards.push(other);
            if mode=="teams" {field(&mut g,"JC125",by-1);}
            g.observe_hidden_inspection(0,&hidden);
            g.drive().unwrap();
            assert!(g.pending.is_none());
            if destroy {g.destroy_as(by,&hidden);} else {g.observe_hidden_inspection(by,&hidden);}
            g.drive().unwrap();
            choose(&mut g,&["accept"]);
            finish(&mut g);
            let pending=g.pending.as_ref().unwrap();
            assert_eq!(pending.seat,by);
            assert_eq!(pending.choice.options.iter().map(|o|&o.id).collect::<Vec<_>>(),[&recipient]);
            choose(&mut g,&[&recipient]);
            assert_eq!(g.board(&recipient).unwrap().1.wounds,1);
            assert_eq!(g.board(&hidden).is_none(),destroy);
        }
    }
}

#[test]
fn xq11_uses_current_local_defense_and_must_actually_exhaust() {
    for mode in ["duel","teams"] {
        for outcome in ["exhaust","decline","alreadyTapped","defenseFalls"] {
            let mut g=game(mode);
            let enemy=g.capacity()-1;
            let victim=g.make_card("JC125",enemy);
            let id=victim.id.clone();
            g.regions[1].cards.push(victim);
            g.turn_attribute_modifiers.push(TurnAttributeModifier {
                target_instance:id.clone(), expires_turn:g.turn,defense_bonus:2,..Default::default()
            });
            field(&mut g,"CQ10",enemy);
            let hunter=field(&mut g,"XQ11",0);
            assert!(g.move_on_board_instance(&hunter,1));
            g.drive().unwrap();
            assert_eq!(g.pending.as_ref().unwrap().choice.options.iter().map(|o|&o.id).collect::<Vec<_>>(),[&id]);
            choose(&mut g,&[&id]);
            if outcome=="alreadyTapped" {g.set_exhausted(&hunter,true);}
            if outcome=="defenseFalls" {g.place_board_markers(&id,crate::batch4_markers::MarkerKind::Wound,1);}
            finish(&mut g);
            match outcome {
                "exhaust" => choose(&mut g,&["exhaust"]),
                "decline" => choose(&mut g,&[]),
                _ => assert!(g.pending.is_none()),
            }
            let c=g.board(&hunter).unwrap().1;
            assert_eq!(c.exhausted,matches!(outcome,"exhaust"|"alreadyTapped"));
            assert_eq!(g.board(&id).is_none(),outcome=="exhaust");
            assert!(g.has_retreat(c));
            assert_eq!(g.effective_kill(c),1);
            assert!(crate::catalog::card("XQ11").magic.is_empty());
        }
    }
}

#[test]
fn wm014_scores_and_society_are_live_and_only_one_team_damage_can_be_replaced() {
    for mode in ["duel","teams"] {
        for outcome in ["replace","decline","lostTarget"] {
            let mut g=game(mode);
            let enemy=g.capacity()-1;
            let unit=field(&mut g,"WM014",0);
            let traits=|g:&Game| {let c=g.board(&unit).unwrap().1;(g.defense(c,0),g.effective_kill(c),g.has_retreat(c))};
            assert_eq!(traits(&g),(1,0,false));
            let region=g.make_card("DQJC115",enemy);
            g.players[enemy].score_cards.push(region);
            assert_eq!(traits(&g),(2,1,true));
            let region=g.make_card("DQJC115",0);
            g.players[if mode=="teams" {1} else {0}].score_cards.push(region);
            assert_eq!(traits(&g),(1,0,false));
            g.players[0].society_zone.card=Some(g.make_card("MSJC11",0));
            assert_eq!(traits(&g),(2,1,true));
            assert_eq!(g.card_view(g.board(&unit).unwrap().1, 0, Some(0), None).current_retreat, Some(true));
            if mode=="teams" {field(&mut g,"WM014",1);}
            let hidden=field(&mut g,"JC125",enemy);
            g.board_mut(&hidden).unwrap().face_down=true;
            field(&mut g,"CQ10",enemy);
            g.begin_window(Window::Before(0,1));
            let [first, second] = g.contest_counts(0, 1);
            g.close_window().unwrap();
            g.drive().unwrap();
            if outcome=="decline" {
                choose(&mut g,&[]);
                if mode=="teams" {assert_eq!(g.pending.as_ref().unwrap().seat,1);choose(&mut g,&[]);}
            } else {
                choose(&mut g,&[&hidden]);
                if outcome=="lostTarget" {g.return_hand(&hidden);}
                finish(&mut g);
            }
            if outcome=="replace" {
                assert!(g.pending.is_none() && g.board(&hidden).is_none());
            } else {
                if mode=="teams" {choose(&mut g,&["p0"]);}
                let reward=&g.pending.as_ref().unwrap().choice;
                assert_eq!((&*reward.kind,reward.amount),("damage",Some(first - second + 1)));
            }
        }
    }
}
