//! Read-only response source projection. All layouts are explicit native
//! fixtures followed by real Room commands; no natural online play is claimed.
use crate::{model::*,room::*,unit_support as u};
use std::collections::BTreeSet;

fn layout() -> (RoomEnvelope,String,String,String) {
    let mut g=u::game();g.room_id="820000000000000000000000".into();
    let worm=u::field(&mut g,"JC054",0);
    for seat in [2,3] {u::field(&mut g,"JC125",seat);}
    let enemy=u::field(&mut g,"JC125",2);g.board_mut(&enemy).unwrap().face_down=true;
    let hidden=g.hide_in_place_successor(&worm).unwrap().id;g.drive().unwrap();
    for seat in [0,1,2] {u::fund(&mut g,seat,"JC091",4);u::held(&mut g,"JC091",seat);}
    let spell=g.players[0].hand[0].id.clone();
    (crate::jc029_tests::envelope(&g),hidden,spell,enemy)
}
fn encode(room:&RoomEnvelope)->String {serde_json::to_string(room).unwrap()}
fn restore(room:&RoomEnvelope) {let raw=encode(room);assert_eq!(encode(&RoomEnvelope::from_persisted(&raw).unwrap()),raw);}
fn sources(room:&RoomEnvelope,seat:usize,now:u64)->Vec<ResponseSourceHint> {room.view(seat,now).response_window.unwrap().preview_sources}
fn step(room:&mut RoomEnvelope,seat:usize,action:SessionAction)->RoomTransition {
    let result=room.transition(seat,Some(RoomCommand {command_id:format!("preview-test-{}",room.revision),expected_version:room.revision,action}),0).unwrap();
    assert!(result.error_code.is_none(),"{:?}",result.error_message);
    *room=RoomEnvelope::from_persisted(&result.state).unwrap();result
}

#[test]
fn response_preview_is_pure_deduplicated_engine_sources_without_private_targets() {
    let (room,hidden,spell,enemy)=layout();let before=encode(&room);
    for _ in 0..3 {for seat in 0..4 {
        let view=room.view(seat,0);let response=view.response_window.as_ref().unwrap();
        assert!(view.legal_actions.iter().all(|a|a.action.kind=="pass"));assert!(response.my_intent_id.is_none());
        let hints=&response.preview_sources;
        assert_eq!(hints.len(),hints.iter().map(|h|(h.kind.clone(),h.card_id.clone(),h.ability_id.clone())).collect::<BTreeSet<_>>().len());
        for hint in hints {
            let value=serde_json::to_value(hint).unwrap();
            assert!(value.as_object().unwrap().keys().all(|k|matches!(k.as_str(),"kind"|"cardId"|"abilityId")));
            assert_ne!(hint.card_id.as_deref(),Some(enemy.as_str()));
            assert!(room.game.legal_actions(seat).iter().any(|a|a.action.kind==hint.kind&&a.action.card_id==hint.card_id&&a.action.ability_id==hint.ability_id));
        }
        if seat==0 {
            assert!(hints.iter().any(|h|h.kind=="reveal"&&h.card_id.as_ref()==Some(&hidden)));
            assert!(hints.iter().any(|h|h.kind=="play"&&h.card_id.as_ref()==Some(&spell)));
            assert!(room.game.legal_actions(0).iter().filter(|a|a.action.card_id.as_ref()==Some(&spell)).count()>1);
        } else {assert!(!hints.iter().any(|h|h.card_id.as_ref()==Some(&hidden)||h.card_id.as_ref()==Some(&spell)));}
        if seat>=2 {assert!(hints.is_empty());}
    }}
    assert_eq!(encode(&room),before,"view must not allocate IDs, change deadlines, exhaust assets or create intents");restore(&room);
}

#[test]
fn response_preview_respects_pause_composing_pass_and_expiry_without_driving_time() {
    let (mut room,_,_,_)=layout();let original=encode(&room);
    assert!(sources(&room,0,INTENT_DURATION_MS).is_empty());assert_eq!(encode(&room),original);
    let expired=room.transition(0,None,INTENT_DURATION_MS).unwrap();assert!(expired.changed);assert!(matches!(expired.journal.as_slice(),[SessionEvent::Tick {..}]));
    step(&mut room,0,SessionAction::PauseRoom);assert!(sources(&room,0,0).is_empty());
    step(&mut room,0,SessionAction::ResumeRoom);assert!(!sources(&room,0,0).is_empty());
    let window=room.pacing.window.as_ref().unwrap().id.clone();
    step(&mut room,0,SessionAction::BeginResponse {window_id:window.clone(),intent_id:"real-intent".into()});
    assert!(sources(&room,0,0).is_empty());assert!(room.view(0,0).legal_actions.iter().any(|a|a.action.kind=="play"));
    step(&mut room,1,SessionAction::PassResponse {window_id:window.clone()});assert!(sources(&room,1,0).is_empty());
    step(&mut room,0,SessionAction::CancelAndPass {window_id:window,intent_id:"real-intent".into()});assert!(sources(&room,0,0).is_empty());restore(&room);
}

#[test]
fn response_preview_does_not_relax_quote_or_submit_guards_or_pay_costs() {
    let (mut room,hidden,_,_)=layout();let window=room.pacing.window.as_ref().unwrap().id.clone();let before=encode(&room);
    assert!(room.quote(0,QuoteRequest {window_id:window.clone(),intent_id:"not-started".into(),draft:None}).is_err());
    let action=Action {card_id:Some(hidden),..Action::new("reveal")};
    let rejected=room.transition(0,Some(RoomCommand {command_id:"cannot-submit-preview".into(),expected_version:room.revision,
        action:SessionAction::SubmitResponse {window_id:window.clone(),intent_id:"not-started".into(),action:action.clone()}}),0).unwrap();
    assert_eq!(rejected.error_code.as_deref(),Some("window_expired"));assert!(!rejected.changed&&rejected.journal.is_empty());assert_eq!(rejected.state,before);
    assert!(room.game.players[0].assets.iter().all(|c|!c.exhausted));
    step(&mut room,0,SessionAction::BeginResponse {window_id:window.clone(),intent_id:"real-intent".into()});
    let quoted=encode(&room);assert!(room.quote(0,QuoteRequest {window_id:window.clone(),intent_id:"real-intent".into(),draft:Some(action.clone())}).unwrap().ready);
    assert_eq!(encode(&room),quoted);
    step(&mut room,0,SessionAction::SubmitResponse {window_id:window,intent_id:"real-intent".into(),action});
    assert_eq!(room.game.players[0].assets.iter().filter(|c|c.exhausted).count(),4);restore(&room);
}
