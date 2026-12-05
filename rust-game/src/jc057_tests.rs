//! Explicit offline layouts; real view/restore paths. Never online play evidence.
use crate::{catalog, model::*, rules::*, unit_support as u};

fn setup() -> (Game, String, String) {
    let mut g = u::game();
    let source = u::field(&mut g, "JC057", 0);
    let hidden = u::field(&mut g, "JC052", 1);
    g.board_mut(&hidden).unwrap().face_down = true;
    u::act(&mut g,0,Action{card_id:Some(source.clone()),target_id:Some(hidden.clone()),..Action::new("inspect-hidden")});
    (g, source, hidden)
}
#[test]
fn jc057_complete_print_and_closed_definition() {
    let d = catalog::card("JC057");
    assert_eq!((d.name.as_str(), d.cost, d.color.as_str(), d.magic.as_str(), d.defense), ("监控员",2,"灰","",Some(1)));
    assert_eq!(d.subtypes,["人类","工程师"]); assert_eq!(d.loyalty,["灰色"]);
    assert!(!d.unique); assert_eq!(d.permanent_icons,Icons::default());
    assert_eq!((d.temporary_icons.investigation,d.temporary_icons.combat,d.temporary_icons.influence),(1,0,1));
    let original=crate::jc057::definition();
    assert_eq!(original.abilities[0].event,Some(Event::Reveal));
}
#[test]
fn jc057_continuous_inspection_is_controller_private_and_keeps_public_hidden_identity() {
    let (mut g,source,hidden)=setup();
    let owner_card=g.board(&hidden).unwrap().1.clone();
    let before=serde_json::to_string(&g).unwrap();
    let v=g.view(0); assert_eq!(v.private_inspections.len(),1);
    let p=&v.private_inspections[0];assert_eq!(p.source_instance_id,source);assert_eq!(p.region,0);
    assert_eq!(p.cards[0].instance_id,hidden);assert_eq!(p.cards[0].card_id.as_deref(),Some("JC052"));
    assert_eq!(p.cards[0].region,None);assert!(!p.cards[0].face_down);
    let board=v.regions[0].characters.iter().find(|c| c.instance_id==hidden).unwrap();
    assert!(board.face_down);assert!(board.card_id.is_none());assert_eq!(board.name,"暗藏者");
    for seat in 1..4 {assert!(g.view(seat).private_inspections.is_empty());}
    assert!(g.log.iter().all(|l| !l.text.contains("终焉的诗寇蒂")));
    assert_eq!(serde_json::to_string(&g).unwrap(),before);
    assert_eq!(serde_json::to_value(g.board(&hidden).unwrap().1).unwrap(),serde_json::to_value(owner_card).unwrap());
    u::restore(&mut g);
}
#[test]
fn jc057_read_permission_tracks_ready_face_region_and_current_control() {
    let (g,source,hidden)=setup();
    for mutation in 0..5 {
        let mut branch=g.clone();
        match mutation {
            0=>branch.board_mut(&source).unwrap().exhausted=true,
            1=>{branch.hide_in_place_successor(&source);},
            2=>{let c=branch.regions[0].cards.remove(0);branch.regions[1].cards.push(c);},
            3=>{branch.board_mut(&source).unwrap().controller=2;assert!(branch.view(2).private_inspections.is_empty());u::act(&mut branch,2,Action{card_id:Some(source.clone()),target_id:Some(hidden.clone()),..Action::new("inspect-hidden")});assert_eq!(branch.view(2).private_inspections.len(),1);},
            _=>{let c=branch.regions[0].cards.remove(0);branch.players[0].assets.push(c);},
        }
        assert!(branch.view(0).private_inspections.is_empty(),"mutation{mutation}");
        u::restore(&mut branch);
    }
    let mut branch=g.clone();branch.board_mut(&hidden).unwrap().face_down=false;
    assert!(branch.view(0).private_inspections.is_empty());
    let mut branch=g.clone();branch.players[0].eliminated=true;
    assert!(branch.view(0).private_inspections.is_empty());
}
#[test]
fn jc057_repeated_views_and_restore_are_pure_with_multiple_sources_and_hidden_cards() {
    let (mut g,_,_)=setup();u::field(&mut g,"JC057",0);
    let second=u::field(&mut g,"JC125",2);g.board_mut(&second).unwrap().face_down=true;
    let reads=g.jc057_inspection_actions(0);for(a,_)in reads{u::act(&mut g,0,a);}
    assert_eq!(g.view(0).private_inspections.len(),2);
    assert!(g.view(0).private_inspections.iter().all(|p|p.cards.len()==2));
    let before=serde_json::to_string(&g).unwrap();
    for _ in 0..4 {for seat in 0..4 {g.view(seat);}}
    assert_eq!(serde_json::to_string(&g).unwrap(),before);u::restore(&mut g);
}
#[test]
fn jc057_normal_faceup_deploy_does_not_create_a_reveal_inspection() {
    let mut g=u::game();let held=u::held(&mut g,"JC057",0);u::fund(&mut g,0,"JC057",2);
    u::act(&mut g,0,Action{card_id:Some(held),region:Some(0),..Action::new("deploy")});
    u::top(&mut g);
    assert!(g.pending.is_none());assert!(g.regions[0].cards.iter().any(|c|c.definition=="JC057"));
}
fn reveal_trigger(g: &mut Game) -> String {
    let hidden=u::field(g,"JC057",0);g.board_mut(&hidden).unwrap().face_down=true;u::fund(g,0,"JC057",2);
    u::act(g,0,Action{card_id:Some(hidden),..Action::new("reveal")});
    for _ in 0..32 {if g.pending.is_some(){break;}u::pass(g);}
    assert_eq!(g.pending.as_ref().unwrap().choice.kind,"trigger");
    g.regions[0].cards.iter().find(|c|c.definition=="JC057"&&!c.face_down).unwrap().id.clone()
}
fn resolve_inspection(g: &mut Game, target: usize) {
    u::choose(g,vec![player_id(target)]);
    for _ in 0..32 {if g.pending.is_some(){break;}u::pass(g);}
    assert_eq!(g.pending.as_ref().unwrap().choice.kind,"jc057-hand-inspect");
}
#[test]
fn jc057_paid_reveal_can_inspect_each_player_and_empty_hands_privately() {
    for target in 0..4 {for empty in [false,true] {
        let mut g=u::game();if !empty{u::held(&mut g,"JC094",target);u::held(&mut g,"CQ39",target);}
        reveal_trigger(&mut g);resolve_inspection(&mut g,target);
        let preview=&g.view(0).pending_choice.unwrap().preview_cards;
        assert_eq!(preview.len(),if empty{0}else{2});
        for seat in 1..4{assert!(g.view(seat).pending_choice.is_none());}
        for seat in 0..4{assert!(g.view(seat).revealed_hands.is_empty());}
        for seat in 2..4 {if seat!=target{assert!(!serde_json::to_string(&g.view(seat)).unwrap().contains("JC094"));}}
        assert!(!g.log.iter().any(|l|l.text.contains(catalog::card("JC094").name.as_str())));
        let hands=serde_json::to_value(g.players.iter().map(|p|&p.hand).collect::<Vec<_>>()).unwrap();
        u::choose(&mut g,vec![]);
        assert_eq!(serde_json::to_value(g.players.iter().map(|p|&p.hand).collect::<Vec<_>>()).unwrap(),hands);
        assert!(g.pending.is_none());
    }}
}
#[test]
fn jc057_optional_reveal_may_skip_without_refunding_paid_assets() {
    let mut g=u::game();reveal_trigger(&mut g);u::choose(&mut g,vec![]);
    assert!(g.pending.is_none()&&g.stack.is_empty());assert_eq!(g.players[0].assets.iter().filter(|c|c.exhausted).count(),2);
}
#[test]
fn jc057_reveal_inspects_resolution_time_hand_after_its_source_leaves() {
    let mut g=u::game();let source=reveal_trigger(&mut g);u::choose(&mut g,vec!["p1".into()]);
    u::held(&mut g,"JC094",1);g.remove_dead(&source,RemovalCause::Destroy);
    for _ in 0..32{if g.pending.is_some(){break;}u::pass(&mut g);}
    assert_eq!(g.view(0).pending_choice.as_ref().unwrap().preview_cards.len(),1);
    assert!(g.view(0).private_inspections.is_empty());u::choose(&mut g,vec![]);
}
#[test]
fn jc057_private_confirmation_rejects_other_actor_stale_id_and_extra_payload_atomically() {
    let mut g=u::game();u::held(&mut g,"JC094",1);reveal_trigger(&mut g);resolve_inspection(&mut g,1);
    let id=g.pending.as_ref().unwrap().choice.id.clone();
    let action=Action{choice_id:Some(id.clone()),selected:Some(vec![]),..Action::new("choose")};
    u::reject(&mut g,1,action.clone());
    let mut bad=action.clone();bad.choice_id=Some("stale".into());u::reject(&mut g,0,bad);
    let mut bad=action.clone();bad.selected=Some(vec![g.players[1].hand[0].id.clone()]);u::reject(&mut g,0,bad);
    let mut bad=action;bad.region=Some(0);u::reject(&mut g,0,bad);
    u::choose(&mut g,vec![]);
    u::reject(&mut g,0,Action{choice_id:Some(id),selected:Some(vec![]),..Action::new("choose")});
}

#[test]
fn jc057_declare_each_actor_keeps_optional_skip_and_target_after_restore() {
    for actor in 0..4 { for skip in [false, true] {
        let mut g = u::game(); let team = g.team(actor); g.begin_window(Window::Action(team));
        let source = u::field(&mut g, "JC057", actor);
        g.board_mut(&source).unwrap().face_down = true; u::fund(&mut g, actor, "JC057", 2);
        u::act(&mut g, actor, Action { card_id: Some(source), ..Action::new("reveal") });
        for _ in 0..32 { if g.pending.is_some() { break; } u::pass(&mut g); }
        assert_eq!(g.pending.as_ref().unwrap().seat, actor); u::restore(&mut g);
        let choice_id = g.pending.as_ref().unwrap().choice.id.clone();
        u::reject(&mut g, (actor + 1) % 4, Action { choice_id: Some(choice_id), selected: Some(vec![]), ..Action::new("choose") });
        u::choose(&mut g, if skip { vec![] } else { vec![player_id(actor)] });
        if !skip {
            for _ in 0..32 { if g.pending.is_some() { break; } u::pass(&mut g); }
            assert_eq!(g.pending.as_ref().unwrap().seat, actor); u::choose(&mut g, vec![]);
        }
        assert!(g.pending.is_none()); u::restore(&mut g);
    }}
}

// Compiler-bound offline Room84 witness. Explicit layouts, real commands,
// strict restoration, complete journals and four private views per checkpoint.
#[test]
fn jc057_eliminated_target_before_resolution_does_not_create_private_hand_choice() {
    let mut g=u::game();u::held(&mut g,"JC094",1);reveal_trigger(&mut g);u::choose(&mut g,vec!["p1".into()]);
    g.players[1].eliminated=true;
    for _ in 0..32 {if g.stack.is_empty(){break;}u::pass(&mut g);}
    assert!(g.pending.is_none());
}
