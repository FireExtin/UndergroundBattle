use crate::{model::*, room::RoomEnvelope, unit_support::*};
use crate::jc029_tests::{envelope, pass_top};

#[test]
fn recovery_validation_honest_paid_frame_with_departed_target_restores_and_fizzles() {
    let mut g=game();fund(&mut g,0,"JZ40",4);let id=held(&mut g,"JZ40",0);
    act(&mut g,0,Action{card_id:Some(id),region:Some(0),..Action::new("play")});top(&mut g);
    let source=g.attachments.iter().find(|a|a.card.definition=="JZ40").unwrap().card.id.clone();let target=field(&mut g,"JC125",0);
    act(&mut g,0,Action{card_id:Some(source),ability_id:Some(crate::batch4_skull::KEY.into()),target_id:Some(target.clone()),..Action::new("activate")});
    let rescuer=field(&mut g,"JC075",0);fund(&mut g,0,"JC075",2);
    for _ in 0..4 {if g.priority_team==g.team(0){break;}pass(&mut g);}
    let action=g.legal_actions(0).into_iter().find(|a|a.action.kind=="activate"&&a.action.card_id.as_deref()==Some(&rescuer)&&a.action.target_id.as_deref()==Some(&target)).unwrap().action;
    act(&mut g,0,action);pass_top(&mut g);assert!(g.board(&target).is_none());assert_eq!(g.stack.len(),1);
    RoomEnvelope::from_persisted(&serde_json::to_string(&envelope(&g)).unwrap()).unwrap();
    let before=g.resources(0);pass_top(&mut g);assert!(g.stack.is_empty());assert_eq!(g.resources(0),before);
    assert_eq!(g.players[0].graveyard.iter().filter(|c|c.definition=="JZ40").count(),1);
    RoomEnvelope::from_persisted(&serde_json::to_string(&envelope(&g)).unwrap()).unwrap();restore(&mut g);
}
