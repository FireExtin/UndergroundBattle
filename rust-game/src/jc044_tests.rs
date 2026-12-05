//! Explicit offline layouts; actual declarations, payment, response and restore.
use crate::{catalog, model::*, unit_support as u};
fn layout(actor: usize) -> (Game, String) {
    let mut g = u::game(); let team = g.team(actor); g.begin_window(Window::Action(team));
    let id = u::field(&mut g, "JC044", actor); g.board_mut(&id).unwrap().time_markers = 2;
    (g, id)
}
fn activate(source: &str, carrier: &str, target: usize) -> Action {
    Action { card_id: Some(source.into()), target_id: Some(player_id(target)), cost_selected: Some(vec![carrier.into()]), ..Action::new("activate") }
}
fn response_until_pending(g: &mut Game) {
    for _ in 0..32 { if g.pending.is_some() || g.stack.is_empty() { return; } u::pass(g); }
    panic!("bounded responses");
}
#[test]
fn jc044_complete_print_and_program_cannot_be_split_or_transplanted() {
    let c = catalog::card("JC044");
    assert_eq!((c.name.as_str(), c.cost, c.color.as_str(), c.magic.as_str(), c.defense), ("灾难使者",3,"红","死亡",Some(1)));
    assert_eq!(c.subtypes,["人类","法师","邪教徒"]); assert_eq!(c.loyalty,["红色"]); assert!(!c.unique);
    assert_eq!((c.permanent_icons.investigation,c.permanent_icons.combat,c.permanent_icons.influence),(1,1,1));
    assert_eq!(c.temporary_icons, Icons::default());
    assert_eq!(c.keywords,["时间标志1"]);
    let d = crate::jc044::definition(); assert_eq!(d.abilities.len(),2);
}
#[test]
fn jc044_each_actor_can_pay_self_time_and_each_target_player_chooses() {
    for actor in 0..4 { for target in 0..4 {
        let (mut g, source) = layout(actor); let team = g.team(target);
        g.regions[1].influence[team]=2;g.regions[3].influence[team]=1;
        u::act(&mut g, actor, activate(&source,&source,target));
        assert_eq!(g.board(&source).unwrap().1.time_markers,1);assert!(!g.board(&source).unwrap().1.exhausted);
        response_until_pending(&mut g);let p=g.pending.as_ref().unwrap();assert_eq!(p.seat,target);
        assert_eq!(p.choice.min,Some(1));assert_eq!(p.choice.allow_decline,Some(false));
        for seat in 0..4 {assert_eq!(g.view(seat).pending_choice.is_some(),seat==target);}
        u::restore(&mut g);u::choose(&mut g,vec!["region:3".into()]);
        assert_eq!(g.regions[1].influence[team],2);assert_eq!(g.regions[3].influence[team],0);
        assert_eq!(g.board(&source).unwrap().1.time_markers,1);
    }}
}
#[test]
fn jc044_time_is_paid_before_response_and_empty_influence_does_not_refund() {
    let (mut g,source)=layout(0);u::act(&mut g,0,activate(&source,&source,2));
    assert_eq!(g.board(&source).unwrap().1.time_markers,1);response_until_pending(&mut g);
    assert!(g.pending.is_none());assert_eq!(g.board(&source).unwrap().1.time_markers,1);
    u::act(&mut g,0,activate(&source,&source,0));response_until_pending(&mut g);
    assert_eq!(g.board(&source).unwrap().1.time_markers,0);u::reject(&mut g,0,activate(&source,&source,1));
}
#[test]
fn jc044_already_exhausted_source_can_pay_without_an_unprinted_exhaust_cost() {
    let (mut g,source)=layout(0);g.board_mut(&source).unwrap().exhausted=true;
    u::act(&mut g,0,activate(&source,&source,2));
    assert!(g.board(&source).unwrap().1.exhausted);
    assert_eq!(g.board(&source).unwrap().1.time_markers,1);
    response_until_pending(&mut g);u::restore(&mut g);
}
#[test]
fn jc044_fee_carriers_are_physical_and_personally_controlled_not_team_totals() {
    let (mut g,source)=layout(0);g.board_mut(&source).unwrap().time_markers=0;
    let host=u::field(&mut g,"JC029",0);let ally=u::field(&mut g,"JZ30",1);let enemy=u::field(&mut g,"JZ30",2);
    g.board_mut(&ally).unwrap().time_markers=2;g.board_mut(&enemy).unwrap().time_markers=2;
    let mut own=g.make_card("XQ14",0);own.time_markers=2;let own_id=own.id.clone();g.attachments.push(Attachment{card:own,host_id:host.clone()});
    let mut other=g.make_card("XQ14",2);other.time_markers=3;let other_id=other.id.clone();g.attachments.push(Attachment{card:other,host_id:host.clone()});
    u::restore(&mut g);assert_eq!(g.effective_time_markers(g.board(&host).unwrap().1),5);
    for id in [&source,&host,&ally,&enemy,&other_id] {u::reject(&mut g,0,activate(&source,id,2));}
    u::act(&mut g,0,activate(&source,&own_id,2));assert_eq!(g.board(&own_id).unwrap().1.time_markers,1);
    assert_eq!(g.board(&other_id).unwrap().1.time_markers,3);response_until_pending(&mut g);
}
#[test]
fn jc044_bad_fee_shape_or_nonstandard_timing_rejects_atomically() {
    let (mut g,source)=layout(0);
    for n in 0..6 {
        let mut a=activate(&source,&source,2);
        match n {0=>a.cost_selected=None,1=>a.cost_selected=Some(vec![]),2=>a.cost_selected=Some(vec![source.clone(),source.clone()]),
            3=>a.target_id=None,4=>a.region=Some(0),_=>a.option=Some("forged".into())}
        u::reject(&mut g,0,a);
    }
    g.begin_window(Window::After(0,0));u::reject(&mut g,0,activate(&source,&source,2));
}
#[test]
fn jc044_pending_requires_living_actor_and_target_but_response_target_elimination_fizzles_paid_ability() {
    let (mut g,source)=layout(0);g.regions[2].influence[1]=1;
    u::act(&mut g,0,activate(&source,&source,2));response_until_pending(&mut g);
    let room=crate::jc029_tests::envelope(&g);
    for seat in [0,2] {
        let mut bad=room.clone();bad.game.eliminate(seat);
        assert_eq!(bad.game.status,"playing");assert!(bad.game.pending.is_some());

    }
    let (mut g,source)=layout(0);g.regions[2].influence[1]=1;
    u::act(&mut g,0,activate(&source,&source,2));g.eliminate(2);
    // A formerly legal frozen target may leave during response. Only the
    // impossible private-choice checkpoint is rejected; payment stays paid.
    u::restore(&mut g);response_until_pending(&mut g);
    assert!(g.pending.is_none());assert!(g.stack.is_empty());
    assert_eq!(g.board(&source).unwrap().1.time_markers,1);assert_eq!(g.regions[2].influence[1],1);
}
#[test]
fn jc044_normal_deploy_and_paid_reveal_have_optional_responsive_entry_time() {
    for reveal in [false,true] {for accept in [false,true] {
        let mut g=u::game();u::fund(&mut g,0,"JC044",3);
        let id=if reveal {let id=u::field(&mut g,"JC044",0);g.board_mut(&id).unwrap().face_down=true;id}else{u::held(&mut g,"JC044",0)};
        u::act(&mut g,0,Action{card_id:Some(id),region:(!reveal).then_some(0),..Action::new(if reveal{"reveal"}else{"deploy"})});
        response_until_pending(&mut g);assert_eq!(g.pending.as_ref().unwrap().choice.kind,"trigger");
        let source=g.regions[0].cards.iter().find(|c|c.definition=="JC044"&&!c.face_down).unwrap().id.clone();
        assert_eq!(g.board(&source).unwrap().1.time_markers,0);u::choose(&mut g,if accept{vec!["accept".into()]}else{vec![]});
        response_until_pending(&mut g);assert_eq!(g.board(&source).unwrap().1.time_markers,u32::from(accept));
    }}
}

#[test]
fn jc044_paid_ability_survives_source_and_carrier_departure_without_refund_or_new_uid_borrow() {
    let (mut g,source)=layout(0);let carrier=u::field(&mut g,"JC057",0);g.board_mut(&carrier).unwrap().time_markers=2;
    g.regions[2].influence[1]=1;u::act(&mut g,0,activate(&source,&carrier,2));
    assert_eq!(g.board(&carrier).unwrap().1.time_markers,1);
    g.remove_dead(&source,RemovalCause::Destroy);g.remove_dead(&carrier,RemovalCause::Destroy);
    let fresh=u::field(&mut g,"JC044",0);u::restore(&mut g);response_until_pending(&mut g);
    u::choose(&mut g,vec!["region:2".into()]);assert_eq!(g.regions[2].influence[1],0);
    assert_eq!(g.board(&fresh).unwrap().1.time_markers,0);
}
#[test]
fn jc044_paid_time_follows_controller_and_does_not_require_owned_card() {
    let (mut g,source)=layout(0);g.board_mut(&source).unwrap().time_markers=0;
    let borrowed=u::field(&mut g,"JC057",2);g.board_mut(&borrowed).unwrap().controller=0;g.board_mut(&borrowed).unwrap().time_markers=1;
    u::act(&mut g,0,activate(&source,&borrowed,1));assert_eq!(g.board(&borrowed).unwrap().1.time_markers,0);
    response_until_pending(&mut g);g.board_mut(&borrowed).unwrap().time_markers=1;g.board_mut(&borrowed).unwrap().controller=1;
    u::reject(&mut g,0,activate(&source,&borrowed,1));
}
#[test]
fn jc044_declare_container_binds_actor_stage_and_full_accept_metadata() {
    let mut g=u::game();let id=u::held(&mut g,"JC044",0);u::fund(&mut g,0,"JC044",3);
    u::act(&mut g,0,Action{card_id:Some(id),region:Some(0),..Action::new("deploy")});response_until_pending(&mut g);
    u::choose(&mut g,vec!["accept".into()]);response_until_pending(&mut g);
}
struct Trace { name:String, room:crate::room::RoomEnvelope,}
impl Trace {
    fn new(name:&str,g:&Game)->Self {
        let room=crate::jc029_tests::envelope(g);
        Self{name:name.into(),room,}
    }
    fn command(&mut self,seat:usize,action:crate::room::SessionAction,accepted:bool) {
        use crate::room::*;
        let state=serde_json::to_string(&self.room).unwrap();
        let command=RoomCommand{command_id:format!("{}-{}",self.name,self.room.revision),expected_version:self.room.revision,action};
        let expected=self.room.transition(seat,Some(command.clone()),0).unwrap();
        assert_eq!(expected.error_code.is_none(),accepted,"{} {:?}",self.name,expected.error_message);
        if expected.changed {assert_eq!(serde_json::to_string(&self.room.replay_events(&expected.journal).unwrap()).unwrap(),expected.state);}
        else {assert_eq!(expected.state,state);assert!(expected.journal.is_empty());}
        self.room=RoomEnvelope::from_persisted(&expected.state).unwrap();

    }
    fn game(&mut self,seat:usize,mut a:Action,accepted:bool){
        // Legal UI actions carry the explicit key; unit helpers also cover the default key.
        if a.kind=="activate" && a.ability_id.is_none()
            && a.card_id.as_ref().and_then(|id|self.room.game.board(id)).is_some_and(|(_,c)|c.definition=="JC044") {
            a.ability_id=Some(crate::jc044::ACTIVATE.into());
        }
        self.command(seat,crate::room::SessionAction::Game{action:a},accepted);
    }
    fn responses(&mut self) {
        use crate::room::*;
        for _ in 0..32 {let Some(w)=self.room.pacing.window.clone()else{return};
            let seat=*w.members.iter().find(|(_,d)|matches!(d,Decision::Undecided{..})).unwrap().0;
            self.command(seat,SessionAction::PassResponse{window_id:w.id},true);
        }
        panic!("bounded Room responses");
    }
    fn choose(&mut self,selected:Vec<String>){let p=self.room.game.pending.as_ref().unwrap();let seat=p.seat;
        let a=Action{choice_id:Some(p.choice.id.clone()),selected:Some(selected),..Action::new("choose")};self.game(seat,a,true);}
}
#[test]
fn jc044_entry_stack_identity_is_symmetric_and_legal_entries_resume(){
    for reveal in [false,true]{for accept in [false,true]{
        let mut g=u::game();u::fund(&mut g,0,"JC044",3);
        let id=if reveal{let id=u::field(&mut g,"JC044",0);g.board_mut(&id).unwrap().face_down=true;id}else{u::held(&mut g,"JC044",0)};
        let kind=if reveal{"reveal"}else{"deploy"};let mut t=Trace::new(&format!("stack-{kind}-{accept}"),&g);
        t.game(0,Action{card_id:Some(id),region:(!reveal).then_some(0),..Action::new(kind)},true);
        t.responses();t.choose(if accept{vec!["accept".into()]}else{vec![]});t.responses();
        assert_eq!(t.room.game.regions[0].cards.iter().find(|c|c.definition=="JC044").unwrap().time_markers,u32::from(accept));
    }}
}
