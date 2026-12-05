//! Explicit primitive layouts plus real paid actions and strict Game/Room restore.
use crate::{catalog, jc054, model::*, room::RoomEnvelope as Room, rules::*, unit_support as u};
use crate::room::{RoomCommand, SessionAction};

const SCENARIOS: &[&str] = &["paid-deploy", "natural-end", "mandatory-end", "mandatory-order", "controlled-conceal", "source-replaced", "paid-response-reveal", "pause-mandatory-order"];

struct Trace { name: &'static str, room: Room,}
impl Trace {
    fn new(name: &'static str, mut g: Game) -> Self {
        let index=SCENARIOS.iter().position(|n| *n==name).unwrap();
        g.room_id=format!("5400000000000000000000{index:02}");
        let room=crate::jc029_tests::envelope(&g);
        Self { name, room,}
    }
    fn command(&mut self, seat: usize, action: SessionAction, rejected: bool) {
        let state=serde_json::to_string(&self.room).unwrap();
        let command=RoomCommand { command_id:format!("jc054-{}-{}",self.name,self.room.revision), expected_version:self.room.revision, action };
        let expected=self.room.transition(seat,Some(command.clone()),0).unwrap();
        assert_eq!(expected.error_code.is_some(),rejected,"{} {:?}: {:?}",self.name,command.action,expected.error_message);
        if rejected { assert_eq!(expected.state,state); }
        else { assert_eq!(serde_json::to_string(&self.room.replay_events(&expected.journal).unwrap()).unwrap(),expected.state); }
        self.room=Room::from_persisted(&expected.state).unwrap();
        restore_both(&self.room.game);

    }
    fn action(&mut self, seat: usize, action: Action) {
        if let Some(w)=self.room.pacing.window.clone() {
            let intent_id=format!("jc054-intent-{}",self.room.revision);
            self.command(seat,SessionAction::BeginResponse { window_id:w.id.clone(),intent_id:intent_id.clone() },false);
            self.command(seat,SessionAction::SubmitResponse { window_id:w.id,intent_id,action },false);
        } else { self.command(seat,SessionAction::Game { action },false); }
    }
}

fn restore_both(g: &Game) {
    let state = serde_json::to_string(g).unwrap();
    let copy = Game::from_persisted(&state).unwrap();
    assert_eq!(serde_json::to_string(&copy).unwrap(), state);
    let room = crate::jc029_tests::envelope(g);
    let state = serde_json::to_string(&room).unwrap();
    assert_eq!(serde_json::to_string(&Room::from_persisted(&state).unwrap()).unwrap(), state);
}
fn top(g: &mut Game) {
    let id = g.stack.last().unwrap().id.clone();
    for _ in 0..64 {
        if !g.stack.iter().any(|s| s.id == id) { return; }
        assert!(g.pending.is_none()); u::pass(g);
    }
    panic!("one responsive frame did not resolve");
}
fn burst() -> (Game, String) {
    let mut g = u::game();
    let worm = u::field(&mut g, "JC054", 0);
    let hidden = g.hide_in_place_successor(&worm).unwrap();
    g.drive().unwrap();
    assert_eq!(g.stack[0].frame.as_ref().unwrap().ability_key, jc054::BURST);
    restore_both(&g);
    (g, hidden.id)
}

#[test]
fn jc054_complete_print_and_closed_definitions() {
    let c = catalog::card("JC054");
    assert_eq!((c.cost, c.defense, c.unique), (4, Some(1), false));
    assert_eq!(c.subtypes, ["蠕虫"]);
    assert!(c.loyalty.is_empty());
    assert_eq!((c.permanent_icons.combat, c.temporary_icons.combat), (1, 1));
    let d = jc054::definition();
    assert_eq!(d.abilities.len(), 2);
    assert_eq!((d.abilities[0].event, d.abilities[1].event), (Some(Event::Hide), Some(Event::EndStep)));

}

#[test]
fn jc054_real_paid_deploy_secret_deploy_and_reveal_do_not_emit_conceal() {
    let mut g = u::game();
    u::fund(&mut g, 0, "JC125", 4);
    let held = u::held(&mut g, "JC054", 0);
    u::act(&mut g, 0, Action { card_id: Some(held), region: Some(0), ..Action::new("deploy") });
    top(&mut g);
    assert!(g.effects.is_empty() && g.stack.is_empty());
    let mut h = u::game();
    u::fund(&mut h, 0, "JC125", 5);
    let held = u::held(&mut h, "JC054", 0);
    u::act(&mut h, 0, Action { card_id: Some(held), region: Some(0), ..Action::new("conceal") });
    let hidden = h.regions[0].cards[0].id.clone();
    assert!(h.effects.is_empty() && h.stack.is_empty());
    u::act(&mut h, 0, Action { card_id: Some(hidden), ..Action::new("reveal") });
    top(&mut h);
    assert!(h.effects.is_empty() && h.stack.is_empty());
    assert!(!h.regions[0].cards[0].face_down);
    restore_both(&h);
}

fn paid_stack(reveal: bool, marked: bool) -> Game {
    let mut g=u::game();u::fund(&mut g,0,"JC125",4);
    let id=if reveal {u::field(&mut g,"JC054",0)} else {u::held(&mut g,"JC054",0)};
    let c=if reveal {g.board_mut(&id).unwrap()} else {g.players[0].hand.iter_mut().find(|c|c.id==id).unwrap()};
    c.face_down=reveal;
    // Explicit primitive attributes exercise fresh's actual normalization; they
    // do not invent a rule for obtaining these marks during natural gameplay.
    if marked {c.exhausted=true;c.damage=1;c.wounds=2;c.shield=3;}
    u::act(&mut g,0,Action {card_id:Some(id),region:if reveal {None} else {Some(0)},..Action::new(if reveal {"reveal"} else {"deploy"})});
    g
}



#[test]
fn jc054_p2_paid_deploy_and_reveal_preserve_all_actual_fresh_fields() {
    for reveal in [false,true] {for marked in [false,true] {
        let g=paid_stack(reveal,marked);let item=g.stack.last().unwrap();let source=&item.frame.as_ref().unwrap().source.card;
        let mut expected=source.clone();expected.id=item.card.as_ref().unwrap().id.clone();
        expected.time_markers=0;expected.lock_markers=0;expected.face_down=false;
        assert_eq!(serde_json::to_value(item.card.as_ref().unwrap()).unwrap(),serde_json::to_value(expected).unwrap());
        restore_both(&g);
    }}
}



#[test]
fn jc054_p2_successor_can_move_change_mutable_fields_and_legally_leave() {
    let (mut g,hidden)=burst();g.move_on_board_instance(&hidden,1);
    g.add_control(&hidden,2,ControlLifetime::TurnEnd {turn:g.turn},SubtypeChange::None);
    let c=g.board_mut(&hidden).unwrap();c.exhausted=true;c.damage=2;c.wounds=3;c.shield=4;
    restore_both(&g);
    let (mut g,hidden)=burst();u::fund(&mut g,0,"JC125",4);
    let mut trace=Trace::new("paid-response-reveal",g);
    trace.action(0,Action {card_id:Some(hidden.clone()),..Action::new("reveal")});
    assert!(trace.room.game.board(&hidden).is_none());restore_both(&trace.room.game);
}

#[test]
fn jc054_end_and_burst_are_mandatory_separate_responsive_frames_with_simultaneous_damage() {
    let mut g = u::game();
    let worm = u::field(&mut g, "JC054", 0);
    g.board_mut(&worm).unwrap().exhausted = true;
    let ally = u::field(&mut g, "JC125", 1);
    let enemy = u::field(&mut g, "JC125", 2);
    let hidden = u::field(&mut g, "JC125", 3);
    g.board_mut(&hidden).unwrap().face_down = true;
    g.begin_window(Window::End); g.drive().unwrap();
    assert!(g.pending.is_none());
    assert_eq!(g.stack.len(), 1);
    assert_eq!(g.stack[0].frame.as_ref().unwrap().ability_key, jc054::END);
    restore_both(&g);
    top(&mut g);
    assert!(g.board(&worm).is_none());
    let successor = g.regions[0].cards.iter().find(|c| c.definition == "JC054").unwrap();
    assert!(successor.face_down && successor.exhausted);
    assert_eq!(g.stack.len(), 1);
    assert!(g.board(&ally).is_some() && g.board(&enemy).is_some());
    top(&mut g);
    assert!(g.board(&ally).is_none() && g.board(&enemy).is_none());
    assert!(g.board(&hidden).is_some());
    restore_both(&g);
}

#[test]
fn jc054_end_follows_original_uid_when_source_moves_and_its_burst_uses_the_new_region() {
    let mut g = u::game();
    let worm = u::field(&mut g, "JC054", 0);
    let original = u::field(&mut g, "JC125", 1);
    let destination = u::field(&mut g, "JC125", 3);
    g.move_on_board_instance(&destination, 1);
    g.begin_window(Window::End); g.drive().unwrap();
    g.move_on_board_instance(&worm, 1);
    top(&mut g);
    assert_eq!(g.stack[0].frame.as_ref().unwrap().source.region, Some(1));
    top(&mut g);
    assert!(g.board(&original).is_some() && g.board(&destination).is_none());
    restore_both(&g);
}

#[test]
fn jc054_original_region_replacement_does_not_retarget_burst() {
    let mut g = u::game();
    let victim = u::field(&mut g, "JC125", 1);
    let worm = u::field(&mut g, "JC054", 0);
    g.hide_in_place(&worm); g.drive().unwrap();
    g.regions[0].card = g.make_card("DQJC116", 0);
    top(&mut g);
    assert!(g.board(&victim).is_some());
    restore_both(&g);
}

#[test]
fn jc054_conceal_reveal_primitive_combination_hits_the_new_face_up_worm_not_a_legal_blink_action() {
    let mut g = u::game();
    let worm = u::field(&mut g, "JC054", 0);
    let hidden = g.hide_in_place_successor(&worm).unwrap();
    // No admitted card has Blink. Exercise shared identity transitions directly.
    let (_, hidden) = g.remove_board(&hidden.id).unwrap();
    let mut revealed = g.fresh(hidden); revealed.face_down = false;
    let fresh = revealed.id.clone();g.regions[0].cards.push(revealed);
    g.drive().unwrap();top(&mut g);
    assert!(g.board(&fresh).is_none());
    assert!(g.players[0].graveyard.iter().any(|c| c.definition == "JC054"));
    restore_both(&g);
}

#[test]
fn jc054_hidden_end_and_later_reveal_do_not_reobserve_this_end_step() {
    let mut g = u::game();u::fund(&mut g, 0, "JC125", 4);
    let worm = u::field(&mut g, "JC054", 0);g.board_mut(&worm).unwrap().face_down = true;
    g.begin_window(Window::End);g.drive().unwrap();assert!(g.stack.is_empty());
    u::act(&mut g, 0, Action { card_id: Some(worm), ..Action::new("reveal") });top(&mut g);
    g.begin_window(Window::End);g.drive().unwrap();assert!(g.stack.is_empty());
    restore_both(&g);
}

#[test]
fn jc054_multiple_mandatory_triggers_choose_order_and_first_team_enters_stack_first() {
    let mut g = u::game();g.first_team = 1;
    let a = u::field(&mut g, "JC054", 0);let b = u::field(&mut g, "JC054", 0);
    let c = u::field(&mut g, "JC054", 2);let d = u::field(&mut g, "JC054", 2);
    g.begin_window(Window::End);g.drive().unwrap();
    let p = g.pending.as_ref().unwrap().clone();assert_eq!(p.seat, 2);
    assert_eq!(p.choice.min, Some(1));assert_eq!(p.choice.allow_decline, Some(false));
    u::reject(&mut g, 2, Action { choice_id: Some(p.choice.id), selected: Some(vec![]), ..Action::new("choose") });
    u::choose(&mut g, vec![d]);assert_eq!(g.pending.as_ref().unwrap().seat, 0);
    assert_eq!(g.stack.iter().map(|s| s.controller).collect::<Vec<_>>(), [2, 2]);
    u::choose(&mut g, vec![b]);
    assert_eq!(g.stack.iter().map(|s| s.controller).collect::<Vec<_>>(), [2, 2, 0, 0]);
    assert_eq!(g.stack[1].frame.as_ref().unwrap().source.card.id, c);
    assert_eq!(g.stack[3].frame.as_ref().unwrap().source.card.id, a);
    restore_both(&g);
}

#[test]
fn jc054_world_conceal_batch_keeps_mandatory_order_and_hidden_identity_reset() {
    let mut g = u::game();
    u::field(&mut g, "JC054", 0);u::field(&mut g, "JC054", 0);
    g.world_hide(None, true);g.drive().unwrap();
    assert!(matches!(g.pending.as_ref().unwrap().resolution, ChoiceResolution::JC054TriggerOrder { .. }));
    assert!(g.regions[0].cards.iter().all(|c| c.face_down));
    restore_both(&g);
}

#[test]
fn jc054_conceal_removes_attachments_markers_and_control_but_keeps_orientation_and_trigger_actor() {
    let mut g = u::game();let worm = u::field(&mut g, "JC054", 2);
    g.add_control(&worm, 0, ControlLifetime::TurnEnd { turn: g.turn }, SubtypeChange::None);
    let attachment = g.make_card("JC073", 0);
    g.attachments.push(Attachment { card: attachment, host_id: worm.clone() });
    let source = g.board_mut(&worm).unwrap();source.exhausted = true;source.lock_markers = 3;source.time_markers = 2;source.shield = 2;
    g.begin_window(Window::End);g.drive().unwrap();top(&mut g);
    let successor = g.regions[0].cards.iter().find(|c| c.definition == "JC054").unwrap();
    assert_eq!((successor.owner, successor.controller), (2, 2));assert!(successor.face_down && successor.exhausted);
    assert_eq!((successor.lock_markers, successor.time_markers, successor.shield), (0, 0, 0));
    assert!(g.attachments.is_empty() && g.control_baselines.is_empty() && g.control_effects.is_empty());
    assert!(g.players[0].graveyard.iter().any(|c| c.definition == "JC073"));
    assert_eq!(g.stack.last().unwrap().controller, 0);
    restore_both(&g);top(&mut g);
}

#[test]
fn jc054_end_does_not_follow_a_replacement_with_the_same_printed_name() {
    let mut g=u::game();let old=u::field(&mut g,"JC054",0);
    g.begin_window(Window::End);g.drive().unwrap();
    let (_, c)=g.leave_board(&old).unwrap();let fresh=g.fresh(c);let id=fresh.id.clone();g.regions[0].cards.push(fresh);
    top(&mut g);assert!(!g.board(&id).unwrap().1.face_down);assert!(g.stack.is_empty());restore_both(&g);
}

#[test]
fn jc054_reconcealing_an_already_hidden_card_has_no_printed_trigger() {
    let mut g=u::game();let worm=u::field(&mut g,"JC054",0);
    g.board_mut(&worm).unwrap().face_down=true;g.hide_in_place(&worm);g.drive().unwrap();
    assert!(g.stack.is_empty() && g.effects.is_empty());restore_both(&g);
}

#[test]
fn jc054_burst_uses_shared_prevention_ignores_targeting_barriers_and_does_not_damage_other_regions() {
    let mut g=u::game();let worm=u::field(&mut g,"JC054",0);
    let protected=u::field(&mut g,"JC125",2);
    g.turn_attribute_modifiers.push(TurnAttributeModifier { target_instance:protected.clone(),defense_bonus:0,kill_bonus:0,
        grants_retreat:false,printed_defense_override:None,ordinary_icons:Icons::default(),grants_renown:false,grants_barrier: false, prevents_damage:true,expires_turn:g.turn, ..Default::default() });
    let barrier=u::field(&mut g,"JC125",2);let net=g.make_card("JC073",2);
    g.attachments.push(Attachment { card:net,host_id:barrier.clone() });
    assert!(!g.targetable(0,g.board(&barrier).unwrap().1));
    let remote=u::field(&mut g,"JC125",3);g.move_on_board_instance(&remote,1);
    g.hide_in_place(&worm);g.drive().unwrap();top(&mut g);
    assert_eq!(g.board(&protected).unwrap().1.damage,0);assert!(g.board(&barrier).is_none());
    assert_eq!(g.board(&remote).unwrap().1.damage,0);restore_both(&g);
}

#[test]
fn jc054_end_is_independent_of_later_control_changes_but_conceal_observes_the_current_controller() {
    let mut g=u::game();let worm=u::field(&mut g,"JC054",0);
    g.begin_window(Window::End);g.drive().unwrap();assert_eq!(g.stack[0].controller,0);
    g.add_control(&worm,2,ControlLifetime::TurnEnd { turn:g.turn },SubtypeChange::None);
    top(&mut g);assert_eq!(g.stack.last().unwrap().controller,2);
    let hidden=g.regions[0].cards.iter().find(|c|c.definition=="JC054").unwrap();assert_eq!(hidden.controller,0);
    restore_both(&g);top(&mut g);
}

#[test]
fn jc054_granted_renown_keeps_its_frozen_public_source_after_the_grant_expires() {
    let mut g=u::game();let worm=u::field(&mut g,"JC054",0);
    g.turn_attribute_modifiers.push(TurnAttributeModifier { target_instance:worm,defense_bonus:0,kill_bonus:0,
        grants_retreat:false,printed_defense_override:None,ordinary_icons:Icons::default(),grants_renown:true,grants_barrier: false, prevents_damage:false,expires_turn:g.turn, ..Default::default() });
    g.begin_window(Window::After(0,2));g.complete_influence_contest(0);g.drive().unwrap();
    g.turn_attribute_modifiers.clear();g.drive().unwrap();
    let option=g.pending.as_ref().unwrap().choice.options[0].id.clone();u::choose(&mut g,vec![option]);
    top(&mut g);assert_eq!(g.regions[0].influence[0],1);restore_both(&g);
}

#[test]
fn jc054_observes_the_next_end_after_real_cleanup_and_turn_advance() {
    let (mut g,_)=burst();g.begin_window(Window::End);top(&mut g);
    let turn=g.turn;
    for _ in 0..16 {if g.turn>turn {break;}u::pass(&mut g);}
    assert_eq!(g.turn,turn+1);assert_eq!(g.jc054_end_step_turn,None);
    u::fund(&mut g,0,"JC125",4);
    for _ in 0..4 {if g.can_fast(0) {break;}u::pass(&mut g);}
    let hidden=g.regions[0].cards.iter().find(|c|c.definition=="JC054").unwrap().id.clone();
    u::act(&mut g,0,Action {card_id:Some(hidden),..Action::new("reveal")});top(&mut g);
    g.begin_window(Window::End);g.drive().unwrap();assert_eq!(g.stack.last().unwrap().frame.as_ref().unwrap().ability_key,jc054::END);
    restore_both(&g);
}
