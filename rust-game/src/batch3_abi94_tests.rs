use crate::{model::*,room::*,unit_support::*};
pub(crate) fn step(room:&mut RoomEnvelope,seat:usize,action:SessionAction,){
    let command=RoomCommand{command_id:format!("batch3-abi94-{}",room.revision),expected_version:room.revision,action};
    let expected=room.transition(seat,Some(command.clone()),0).unwrap();assert_eq!(expected.error_code,None,"{:?}",expected.error_message);
    assert_eq!(serde_json::to_string(&room.replay_events(&expected.journal).unwrap()).unwrap(),expected.state);
    *room=RoomEnvelope::from_persisted(&expected.state).unwrap();

}
#[test]fn batch3_abi94_room_native_smoke(){
    let mut g=game();g.seed=u64::MAX-132;g.random=g.seed;
    let old=field(&mut g,"JZ26",0);let hidden=g.hide_in_place_successor(&old).unwrap().id;let monitor=field(&mut g,"JC057",2);fund(&mut g,0,"JC029",2);field(&mut g,"JC125",2);field(&mut g,"JC125",3);
    let mut room=crate::jc029_tests::envelope(&g);
    for _ in 0..2{step(&mut room,2,SessionAction::Game{action:Action{card_id:Some(monitor.clone()),target_id:Some(hidden.clone()),..Action::new("inspect-hidden")}});}
    for _ in 0..48{
        if let Some(p)=room.game.pending.clone(){step(&mut room,p.seat,SessionAction::Game{action:Action{choice_id:Some(p.choice.id),selected:Some(vec!["accept".into()]),..Action::new("choose")}});}
        else if let Some(w)=room.pacing.window.clone(){let seat=*w.members.iter().find(|(_,d)|matches!(d,Decision::Undecided{..})).unwrap().0;step(&mut room,seat,SessionAction::PassResponse{window_id:w.id});}
        else{break;}
    }
    assert!(room.game.pending.is_none() && room.game.stack.is_empty() && room.game.effects.is_empty());
    assert_eq!(room.game.players[2].graveyard.len()+room.game.players[3].graveyard.len(),2);assert!(room.game.board(&hidden).is_some());
}
