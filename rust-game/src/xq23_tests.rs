//! XQ23 full printed action, actual response windows and restore rejection.
use crate::{catalog, model::*, rules::*, unit_support as u};
fn active(actor: usize) -> (Game, String, String) {
    let mut g=u::game();g.first_team=g.team(actor);g.begin_window(Window::Action(g.team(actor)));
    let source=u::field(&mut g,"XQ23",actor);u::fund(&mut g,actor,"JC060",3);
    let target=g.players[actor].assets.last().unwrap().id.clone();(g,source,target)
}
fn action(source: &str, target: &str) -> Action {
    Action {card_id:Some(source.into()),target_id:Some(target.into()),ability_id:Some("xq23-return-asset-become-asset".into()),..Action::new("activate")}
}

#[test]
fn xq23_whole_print_and_definition_cannot_be_weakened_or_transplanted() {
    let c=catalog::card("XQ23");assert_eq!(c.cost,1);assert_eq!(c.loyalty,vec!["灰色"]);assert_eq!(c.color,"灰");
    assert_eq!(c.subtypes,vec!["人类","文员"]);assert_eq!(c.defense,Some(1));assert_eq!(c.permanent_icons.influence,1);
    assert_eq!(c.magic_icon,MagicIcon::None);assert!(!c.unique);
    let d=definition("XQ23");assert!(d.traits.public&&d.traits.retreat);assert_eq!(d.abilities.len(),1);
}

#[test]
fn xq23_all_four_seats_pay_and_exhaust_before_response_then_return_asset_and_reset_original() {
    for actor in 0..4 {
        let (mut g,source,target)=active(actor);
        let ordinary_asset_already_used=actor%2==1;
        g.players[actor].asset_used=ordinary_asset_already_used;
        {let c=g.board_mut(&source).unwrap();c.time_markers=2;c.lock_markers=1;c.wounds=0;c.shield=2;}
        u::act(&mut g,actor,action(&source,&target));assert!(g.board(&source).unwrap().1.exhausted);
        assert_eq!(u::resources(&g,actor),1);assert!(g.players[actor].assets.iter().any(|c|c.id==target));
        let f=g.stack.last().unwrap().frame.as_ref().unwrap();assert_eq!(f.ability_key,"xq23-return-asset-become-asset");assert_eq!(f.already_paid.len(),2);
        assert!(!f.source.card.exhausted);assert_eq!(f.source.card.id,source);assert!(g.pending.is_none());
        u::top(&mut g);assert!(g.board(&source).is_none());assert!(g.players[actor].assets.iter().all(|c|c.id!=target));
        let clerk=g.players[actor].assets.iter().find(|c|c.definition=="XQ23").unwrap();
        assert_ne!(clerk.id,source);assert!(clerk.exhausted);assert_eq!(clerk.controller,actor);assert_eq!(clerk.owner,actor);
        assert_eq!((clerk.time_markers,clerk.lock_markers,clerk.damage,clerk.wounds,clerk.shield),(0,0,0,0,0));
        assert!(g.players[actor].hand.iter().any(|c|c.definition=="JC060"&&c.id!=target&&!c.exhausted));
        assert_eq!(u::resources(&g,actor),0);assert!(g.pending.is_none());
        assert_eq!(g.players[actor].asset_used,ordinary_asset_already_used,"Card conversion preserves the ordinary establishment quota");
        let asset_id=clerk.id.clone();
        for viewer in 0..4 {
            let v=g.view(viewer);
            let shown=v.assets.iter().find(|c|c.instance_id==asset_id).unwrap();
            assert_eq!(shown.kind,"asset");assert!(shown.exhausted);assert!(shown.card_id.is_none());
            assert!(shown.text.is_none()&&shown.icons.is_none()&&shown.defense.is_none());
        }
    }
}
#[test]
fn xq23_can_return_an_exhausted_asset_including_one_just_used_for_payment() {
    let (mut g,s,_)=active(0);let target=g.players[0].assets[0].id.clone();
    u::act(&mut g,0,action(&s,&target));assert!(g.players[0].assets[0].exhausted);
    u::top(&mut g);assert!(g.players[0].hand.iter().any(|c|c.definition=="JC060"));
    assert_eq!(g.players[0].assets.iter().filter(|c|c.exhausted).count(),2);assert_eq!(u::resources(&g,0),1);
    let (mut g,s,t)=active(0);g.players[0].assets.last_mut().unwrap().exhausted=true;
    u::act(&mut g,0,action(&s,&t));u::top(&mut g);assert!(g.players[0].hand.iter().any(|c|c.definition=="JC060"));
}
#[test]
fn xq23_return_uses_asset_owner_and_source_becomes_frozen_actor_asset() {
    let (mut g,s,t)=active(0);g.players[0].assets.last_mut().unwrap().owner=3;g.board_mut(&s).unwrap().owner=2;
    u::act(&mut g,0,action(&s,&t));u::top(&mut g);
    assert!(g.players[3].hand.iter().any(|c|c.definition=="JC060"));assert!(g.players[0].hand.is_empty());
    let c=g.players[0].assets.iter().find(|c|c.definition=="XQ23").unwrap();assert_eq!((c.owner,c.controller,c.exhausted),(2,0,true));
}
#[test]
fn xq23_rejects_foreign_assets_nonassets_unpaid_or_exhausted_sources_atomically() {
    let (g,s,t)=active(0);
    for seat in 1..4 {
        let mut next=g.clone();u::fund(&mut next,seat,"JC125",1);let foreign=next.players[seat].assets[0].id.clone();
        u::reject(&mut next,0,action(&s,&foreign));
    }
    for id in [s.clone(),g.regions[0].card.id.clone(),"missing".into()] {u::reject(&mut g.clone(),0,action(&s,&id));}
    let mut next=g.clone();let hand=u::held(&mut next,"JC060",0);u::reject(&mut next,0,action(&s,&hand));
    let mut next=g.clone();next.board_mut(&s).unwrap().exhausted=true;u::reject(&mut next,0,action(&s,&t));
    let mut next=g.clone();next.players[0].assets.truncate(1);let own=next.players[0].assets[0].id.clone();u::reject(&mut next,0,action(&s,&own));
    let mut next=g.clone();let mut a=action(&s,&t);a.kind="play".into();u::reject(&mut next,0,a);
}
#[test]
fn xq23_target_returned_by_second_real_fast_action_fizzles_first_without_refund() {
    let (mut g,s,t)=active(0);u::fund(&mut g,0,"JC060",2);let response=u::field(&mut g,"XQ23",0);
    u::act(&mut g,0,action(&s,&t));u::pass(&mut g);u::act(&mut g,0,action(&response,&t));
    u::top(&mut g);assert!(g.players[0].assets.iter().all(|c|c.id!=t));u::top(&mut g);
    assert!(g.board(&s).unwrap().1.exhausted);assert_eq!(u::resources(&g,0),1);assert_eq!(g.players[0].hand.len(),1);
    assert!(g.board(&response).is_none());assert_eq!(g.players[0].assets.iter().filter(|c|c.definition=="XQ23").count(),1);
}
#[test]
fn xq23_source_returned_by_real_response_does_not_resurrect_or_move_same_name_replacement() {
    let (mut g,s,t)=active(0);let replacement=u::field(&mut g,"XQ23",0);
    u::field(&mut g,"JC060",0); // The real adviser grants Mind, making the real JC006 target legal.
    let response=u::held(&mut g,"JC006",1);u::fund(&mut g,1,"JC006",8);
    u::act(&mut g,0,action(&s,&t));u::act(&mut g,1,Action {card_id:Some(response),target_id:Some(s.clone()),..Action::new("play")});
    u::top(&mut g);assert!(g.board(&s).is_none());u::top(&mut g);
    assert!(g.board(&replacement).is_some());assert!(!g.board(&replacement).unwrap().1.exhausted);
    assert!(g.players[0].assets.iter().all(|c|c.definition!="XQ23"));
    assert!(g.players[0].hand.iter().any(|c|c.definition=="XQ23"));assert!(g.players[0].hand.iter().any(|c|c.definition=="JC060"));
}
#[test]
fn xq23_normal_paid_deploy_and_public_conceal_rejection_roundtrip() {
    let mut g=u::game();u::fund(&mut g,0,"JC060",1);let id=u::held(&mut g,"XQ23",0);
    u::reject(&mut g,0,Action {card_id:Some(id.clone()),region:Some(0),..Action::new("conceal")});
    u::act(&mut g,0,Action {card_id:Some(id),region:Some(0),..Action::new("deploy")});u::top(&mut g);
    let c=g.regions[0].cards.iter().find(|c|c.definition=="XQ23").unwrap();assert!(!c.exhausted&&!c.face_down);assert!(g.pending.is_none());
}
#[test]
fn xq23_printed_retreat_uses_shared_region_return_without_death() {
    let (mut g,s,_)=active(0);let grave=g.players[0].graveyard.len();
    g.effect(Effect::Bottom{seat:0,region:0}).unwrap();u::restore(&mut g);
    assert!(g.board(&s).is_none());assert!(g.players[0].hand.iter().any(|c|c.definition=="XQ23"&&c.id!=s));
    assert_eq!(g.players[0].graveyard.len(),grave);
}
#[test]
fn xq23_rejects_unprinted_action_payload_fields_before_payment() {
    let (g,s,t)=active(0);
    for n in 0..6 {let mut a=action(&s,&t);match n {
        0=>a.region=Some(0),1=>a.option=Some("extra".into()),2=>a.cost_selected=Some(vec![]),
        3=>a.selected=Some(vec![]),4=>a.choice_id=Some("extra".into()),_=>a.allocations=Some(std::collections::BTreeMap::new())
    };u::reject(&mut g.clone(),0,a);}
}
#[test]
fn xq23_restore_after_target_control_transfer_keeps_uid_and_fizzles_without_refund() {
    let(mut g,source,target)=active(0);u::act(&mut g,0,action(&source,&target));
    // Explicit response-time control/zone fixture; no claim that a standard
    // JC129 spell may be cast during a response window.
    let index=g.players[0].assets.iter().position(|c|c.id==target).unwrap();
    let mut asset=g.players[0].assets.remove(index);asset.controller=2;g.players[2].assets.push(asset);
    u::restore(&mut g);crate::jc029_tests::checkpoint(&g);
    let summary=&g.view(0).stack[0].target_summaries[0];
    assert_eq!(summary.instance_id,target);assert_eq!(summary.controller.as_deref(),Some("p2"));assert!(!summary.valid);
    assert_eq!(g.stack[0].frame.as_ref().unwrap().targets[0].public.controller.as_deref(),Some("p0"));
    u::top(&mut g);assert!(g.board(&source).unwrap().1.exhausted);
    assert!(g.players[2].assets.iter().any(|c|c.id==target&&c.controller==2));
    assert!(g.players[0].hand.is_empty());assert!(g.players[0].assets.iter().all(|c|c.exhausted));
}
#[test]
fn xq23_restore_after_source_control_change_retains_the_paid_actor_asset_destination() {
    let(mut g,source,target)=active(0);u::act(&mut g,0,action(&source,&target));
    g.add_control(&source,2,ControlLifetime::TurnEnd{turn:g.turn},SubtypeChange::None);
    assert_eq!(g.board(&source).unwrap().1.controller,2);
    u::restore(&mut g);crate::jc029_tests::checkpoint(&g);u::top(&mut g);
    assert!(g.board(&source).is_none());
    assert!(g.players[0].assets.iter().any(|c|c.definition=="XQ23"&&c.controller==0&&c.owner==0&&c.exhausted));
    assert!(g.players[0].hand.iter().any(|c|c.definition=="JC060"));
}
#[test]
fn xq23_real_borrowed_assets_follow_owner_elimination_across_seats_and_preserve_team_score() {
    // Start from the same explicit initial sequence as the independently run
    // pre-fix Native probe. All subsequent changes use ordinary Room commands.
    let(mut g,_,_)=active(0);g.room_id=format!("{:024x}",880031);
    for p in &mut g.players {p.hand.clear();p.assets.clear();p.graveyard.clear();p.score_cards.clear();}
    for r in &mut g.regions {r.cards.clear();r.influence=[0;2];}
    let mut sources=vec![];
    for owner in [2,3,0] {let c=g.make_card("XQ23",owner);sources.push(c.id.clone());g.regions[0].cards.push(c);}
    u::fund(&mut g,0,"JC104",6);u::fund(&mut g,0,"JC060",5);
    let spells=[u::held(&mut g,"JC129",0),u::held(&mut g,"JC129",0)];
    u::fund(&mut g,3,"JC060",1);
    let score=g.make_card("DQJC107",2);g.players[2].score_cards.push(score);
    let score=g.make_card("DQJC115",3);g.players[3].score_cards.push(score);g.players[2].deck.clear();
    let mut trace=Trace::new("owner-p2",&g);
    assert_eq!(trace.room.game.versions.engine,catalog::ENGINE_VERSION);
    let mut converted=vec![];
    for(index,owner)in[2,3].into_iter().enumerate() {
        trace.game(0,Action{card_id:Some(spells[index].clone()),target_id:Some(sources[index].clone()),..Action::new("play")},true);trace.responses();
        let source=trace.room.game.board(&sources[index]).unwrap().1;
        assert_eq!((source.owner,source.controller),(owner,0));
        let target=trace.room.game.players[0].assets.iter().find(|c|c.definition=="JC060"&&c.owner==0).unwrap().id.clone();
        trace.game(0,action(&sources[index],&target),true);trace.responses();
        let asset=trace.room.game.players[0].assets.iter().find(|c|c.definition=="XQ23"&&c.owner==owner).unwrap();
        assert_eq!(asset.controller,0);assert!(asset.exhausted);converted.push(asset.id.clone());
    }
    let before=serde_json::to_string(&trace.room).unwrap();
    assert_eq!(crate::room::RoomEnvelope::from_persisted(&before).unwrap().game.versions.engine,catalog::ENGINE_VERSION);
    assert_eq!(trace.room.game.players[0].assets.len(),11);
    let live_owned_before=trace.room.game.players.iter().flat_map(|p|&p.assets).filter(|c|c.owner!=2).map(|c|c.id.clone()).collect::<std::collections::BTreeSet<_>>();
    for _ in 0..600 {if trace.room.game.players[2].eliminated {break;}assert!(trace.room.game.pending.is_none());trace.pass_current();}
    assert!(trace.room.game.players[2].eliminated);assert!(!trace.room.game.players[3].eliminated);
    assert_eq!(trace.room.game.status,"playing");
    assert!(trace.room.game.players.iter().flat_map(|p|&p.assets).all(|c|c.owner!=2));
    assert!(trace.room.game.players[0].assets.iter().all(|c|c.id!=converted[0]));
    assert!(trace.room.game.players[0].assets.iter().any(|c|c.id==converted[1]&&c.owner==3&&c.controller==0));
    assert_eq!(trace.room.game.players.iter().flat_map(|p|&p.assets).map(|c|c.id.clone()).collect::<std::collections::BTreeSet<_>>(),live_owned_before);
    assert_eq!(trace.room.game.players[0].assets.len(),10);
    assert_eq!(trace.room.game.players[0].assets.iter().filter(|c|!c.exhausted).count(),10);
    assert_eq!((trace.room.view(0,0).players[2].score,trace.room.view(0,0).players[3].score),(4,2));
    for _ in 0..16 {
        if trace.room.game.legal_actions(0).iter().any(|a|a.action.kind=="activate"&&a.action.card_id.as_deref()==Some(sources[2].as_str())&&a.action.target_id.as_deref()==Some(converted[1].as_str())) {break;}
        trace.pass_current();
    }
    assert!(trace.room.game.legal_actions(0).iter().all(|a|a.action.target_id.as_deref()!=Some(converted[0].as_str())));
    trace.game(0,action(&sources[2],&converted[0]),false);
    trace.game(0,action(&sources[2],&converted[1]),true);trace.responses();
    assert!(trace.room.game.players[2].hand.is_empty());
    assert!(trace.room.game.players[3].hand.iter().any(|c|c.definition=="XQ23"));
    assert_eq!((trace.room.view(0,0).players[2].score,trace.room.view(0,0).players[3].score),(4,2));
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
    fn game(&mut self,seat:usize,a:Action,accepted:bool){self.command(seat,crate::room::SessionAction::Game{action:a},accepted);}
    fn pass_current(&mut self) {
        use crate::room::*;
        if let Some(window)=self.room.pacing.window.clone() {
            let seat=*window.members.iter().find(|(_,d)|matches!(d,Decision::Undecided{..})).unwrap().0;
            self.command(seat,SessionAction::PassResponse{window_id:window.id},true);
        } else {
            let seat=(0..4).find(|s|self.room.game.legal_actions(*s).iter().any(|a|a.action.kind=="pass")).unwrap();
            self.game(seat,Action::new("pass"),true);
        }
    }
    fn responses(&mut self) {
        use crate::room::*;
        for _ in 0..32 {let Some(w)=self.room.pacing.window.clone()else{return};
            let seat=*w.members.iter().find(|(_,d)|matches!(d,Decision::Undecided{..})).unwrap().0;
            self.command(seat,SessionAction::PassResponse{window_id:w.id},true);
        }
        panic!("bounded Room responses");
    }
}
