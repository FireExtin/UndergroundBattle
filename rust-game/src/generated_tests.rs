use crate::{generated::*,model::*,unit_support::*};
#[test]fn generated_identity_is_explicit_and_does_not_delete_a_physical_card(){let mut g=game();let c=g.make_card("JC125",0);assert!(c.generated.is_none());assert!(!g.generated_disappears(&c));let id=c.id.clone();g.regions[0].cards.push(c);g.return_hand(&id);assert!(g.players[0].hand.iter().any(|c|c.definition=="JC125"));let c=g.make_card("TK010",0);assert!(c.generated.is_none());assert!(!g.generated_disappears(&c),"unmarked card cannot be deleted just by printed identity");restore(&mut g);}
#[test]fn generated_token_disappears_on_hide_while_physical_character_stays_hidden(){
    let mut g=game();
    let tok=g.make_generated(GeneratedKind::Tentacle,0);
    let tid=tok.id.clone();
    let birth=tok.generated.clone();
    g.regions[0].cards.push(tok);
    assert!(!g.hide_in_place(&tid));
    assert!(g.regions[0].cards.is_empty());
    assert!(!g.batch3_physical_cards().any(|c|c.generated==birth));
    restore(&mut g);
}
#[test]fn london_world_hide_removes_nightmare_token_and_keeps_physical_character_hidden(){
    let mut g=game();
    let phys=field(&mut g,"JC125",0);
    let nm=g.make_generated(GeneratedKind::Nightmare,0);
    let nm_birth=nm.generated.clone();
    g.regions[0].cards.push(nm);
    g.world_hide(None,true);
    assert_eq!(g.regions[0].cards.len(),1);
    let c=&g.regions[0].cards[0];
    assert_eq!(c.definition,"JC125");
    assert!(c.face_down);
    assert_ne!(c.id,phys);
    assert!(!g.batch3_physical_cards().any(|c|c.generated==nm_birth));
    assert!(!g.legal_actions(0).iter().any(|a|a.action.kind=="reveal"&&a.action.card_id.as_deref()!=Some(&c.id)));
    restore(&mut g);
}
#[test]fn wm004_paid_discard_triggers_wm095_rumor_with_host_decline_and_self_bounce_controls(){
    // 1) Paid discard of WM095 with another legal host: seals WM095 on host, bounces WM004, original WM095 stays attached.
    let mut g=game();
    let radio_board=g.make_card("WM095",0);
    g.attach_card(radio_board,"society:p0");
    let phase=field(&mut g,"WM004",0);
    let host=field(&mut g,"JC125",0);
    let radio_hand=held(&mut g,"WM095",0);
    let bounce_key=g.legal_actions(0).into_iter().find(|a|a.action.kind=="activate"&&a.action.card_id.as_deref()==Some(&phase)&&a.action.cost_selected.as_deref()==Some(std::slice::from_ref(&radio_hand))).expect("WM004 paid discard bounce legal").action;
    act(&mut g,0,bounce_key);
    let p=g.pending.as_ref().expect("paid discard of WM095 should pause for rumor choice");
    assert_eq!(p.choice.kind,"rumor");
    assert!(p.choice.options.iter().any(|o|o.id==host));
    restore(&mut g);
    choose(&mut g,vec![host.clone()]);
    assert!(g.sealed_cards.iter().any(|s|s.host_id==host&&s.card.definition=="WM095"));
    assert!(g.players[0].graveyard.is_empty());
    top(&mut g);
    assert!(g.board(&phase).is_none());
    assert!(g.players[0].hand.iter().any(|c|c.definition=="WM004"));
    assert!(g.sealed_cards.iter().any(|s|s.host_id==host&&s.card.definition=="WM095"));
    assert!(g.attachments.iter().any(|a|a.card.definition=="WM095"));

    // 2) Choosing WM004 itself as rumor host: seals first, then WM004 bounces and releases sealed WM095 to hand.
    let mut g=game();
    let phase=field(&mut g,"WM004",0);
    let radio_hand=held(&mut g,"WM095",0);
    let bounce=g.legal_actions(0).into_iter().find(|a|a.action.kind=="activate"&&a.action.card_id.as_deref()==Some(&phase)&&a.action.cost_selected.as_deref()==Some(std::slice::from_ref(&radio_hand))).unwrap().action;
    act(&mut g,0,bounce);
    assert_eq!(g.pending.as_ref().unwrap().choice.kind,"rumor");
    choose(&mut g,vec![phase.clone()]);
    assert!(g.sealed_cards.iter().any(|s|s.host_id==phase&&s.card.definition=="WM095"));
    top(&mut g);
    assert!(g.sealed_cards.is_empty());
    assert!(g.players[0].hand.iter().any(|c|c.definition=="WM004"));
    assert!(g.players[0].hand.iter().any(|c|c.definition=="WM095"));

    // 3) Declining rumor puts paid-discarded WM095 in graveyard.
    let mut g=game();
    let phase=field(&mut g,"WM004",0);
    let radio_hand=held(&mut g,"WM095",0);
    let bounce=g.legal_actions(0).into_iter().find(|a|a.action.kind=="activate"&&a.action.card_id.as_deref()==Some(&phase)&&a.action.cost_selected.as_deref()==Some(std::slice::from_ref(&radio_hand))).unwrap().action;
    act(&mut g,0,bounce);
    assert_eq!(g.pending.as_ref().unwrap().choice.kind,"rumor");
    choose(&mut g,vec![]);
    assert!(g.players[0].graveyard.iter().any(|c|c.definition=="WM095"));
    top(&mut g);
    assert!(g.players[0].hand.iter().any(|c|c.definition=="WM004"));

    // 4) No legal character host on board: paid discard goes straight to graveyard without pending choice.
    let mut g=game();
    let radio_hand=held(&mut g,"WM095",0);
    g.discard_hand_card(0,&radio_hand).unwrap();
    g.drive().unwrap();
    assert!(g.pending.is_none());
    assert!(g.players[0].graveyard.iter().any(|c|c.definition=="WM095"));
}

#[test]fn generated_tentacle_payment_does_not_make_core_zone_an_ordinary_target(){let mut g=game();fund(&mut g,0,"JC069",2);let source=field(&mut g,"BQ045",0);let token=field(&mut g,"TK010",0);g.players[2].society_zone.card=Some(g.make_card("MSBQ02",2));let c=g.make_core("BQ046",2);let id=c.id.clone();g.core_zones.push(crate::core_zone::CoreZone{owner:2,definition:"BQ046".into(),rest:0,card:Some(c)});restore(&mut g);assert!(g.in_play(&id).is_none());let src=g.source_snapshot(g.board(&source).unwrap().1,Some(0));let spec=crate::rules::target(crate::rules::Zone::Board,crate::rules::EntityKind::Character,crate::rules::Relation::Any,crate::rules::Range::Anywhere);let bound=BoundTarget{id:id.clone(),public:g.public_target(0,&src,&spec,&id),spec,region_instance:None};assert!(!g.valid_bound_target(0,&src,&bound));reject(&mut g,0,Action{card_id:Some(source),ability_id:Some(crate::bq045::HUNT.into()),cost_selected:Some(vec![token.clone()]),target_id:Some(id),..Action::new("activate")});assert_eq!(g.resources(0),2);assert!(!g.board(&token).unwrap().1.exhausted);}
#[test]fn generated_won_region_return_vanishes_with_or_without_retreat(){for kind in [GeneratedKind::Cultist,GeneratedKind::Tentacle,GeneratedKind::Police,GeneratedKind::Walker,GeneratedKind::PendulumPriest,GeneratedKind::Nightmare]{for retreat in [false,true]{let mut g=game();let physical=field(&mut g,"JC125",0);let c=g.make_generated(kind,0);let birth=c.generated.clone();let id=c.id.clone();g.regions[0].cards.push(c);if retreat{g.turn_attribute_modifiers.push(TurnAttributeModifier{target_instance:id.clone(),defense_bonus:0,kill_bonus:0,grants_retreat:true,printed_defense_override:None,ordinary_icons:Icons::default(),grants_renown:false,grants_barrier:false,prevents_damage:false,expires_turn:g.turn, ..Default::default()});}g.prepare_region_return(0).unwrap();let b=g.region_return.as_mut().unwrap();for seat in 0..4{b.orders[seat]=Some(b.bottom[seat].clone());}g.commit_region_return(0).unwrap();assert!(!g.batch3_physical_cards().any(|c|c.generated==birth),"generated won-region departure must not enter a physical destination; retreat={retreat}");assert!(g.players[0].deck.iter().any(|c|c.definition=="JC125"));assert!(g.board(&physical).is_none());restore(&mut g);let r=crate::jc029_tests::envelope(&g);crate::room::RoomEnvelope::from_persisted(&serde_json::to_string(&r).unwrap()).unwrap();}}}
