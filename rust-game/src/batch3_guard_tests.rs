use crate::{catalog,model::*,unit_support::*};
use crate::unit_support::grave;
fn deploy(g:&mut Game,extra:bool)->String{let id=held(g,"BQ029",0);act(g,0,Action{card_id:Some(id.clone()),region:Some(0),option:extra.then(||"pay-extra-1".into()),..Action::new("deploy")});id}
fn pending(g:&mut Game){for _ in 0..64{if g.pending.is_some(){restore(g);return;}if !g.effects.is_empty(){g.drive().unwrap();}else if !g.stack.is_empty(){pass(g);}else{panic!("no pending or execution");}}panic!("pending bounded");}
fn feed(g:&mut Game,blood:&str){pending(g);assert!(matches!(&g.pending.as_ref().unwrap().resolution,ChoiceResolution::Declare{declaration,..} if declaration.ability.key=="batch3-bq029-feed"));choose(g,vec!["accept".into()]);pending(g);assert_eq!(g.pending.as_ref().unwrap().choice.kind,"batch3-blood");choose(g,vec![blood.into()]);}
fn settle(g:&mut Game){for _ in 0..128{if let Some(p)=&g.pending{let ids=match &p.resolution{ChoiceResolution::Batch3EntryOrder{..}=>vec![p.choice.options[0].id.clone()],ChoiceResolution::Frame{choice:FrameChoice::BloodFeed{..},..}=>vec![p.choice.options[0].id.clone()],_=>vec![]};choose(g,ids);}else if !g.stack.is_empty(){pass(g);}else if !g.effects.is_empty(){g.drive().unwrap();}else{restore(g);return;}}panic!("settlement bounded");}
#[test]fn batch3_bq029_real_extra_payment_is_separate_and_enters_with_printed_icons_and_blood(){
    let mut g=game();fund(&mut g,0,"JC029",2);fund(&mut g,0,"JC125",1);let blood=grave(&mut g,"XQ14",0);let old=deploy(&mut g,true);let f=g.stack.last().unwrap().frame.as_ref().unwrap();assert!(matches!(f.already_paid.as_slice(),[PaidCost::Assets(base),PaidCost::BQ029ExtraAssets(extra)] if base.len()==2 && extra.len()==1 && !base.contains(&extra[0])));feed(&mut g,&blood);assert_eq!(g.resources(0),0);let c=&g.regions[0].cards[0];assert_ne!(c.id,old);assert_eq!(g.current_icons(c,0),Icons{combat:2,..Icons::default()});assert_eq!(g.defense(c,0),2);restore(&mut g);
}
#[test]fn batch3_bq029_unaffordable_extra_or_polluted_declaration_rejects_atomically_and_candidates_offer_both_prices(){
    for extra in [false, true] {
        let mut g=game();fund(&mut g,0,"JC029",2);let id=held(&mut g,"BQ029",0);
        let paid=Action{card_id:Some(id.clone()),region:Some(0),option:Some("pay-extra-1".into()),..Action::new("deploy")};
        if extra {fund(&mut g,0,"JC125",1);} else {reject(&mut g,0,paid.clone());}
        reject(&mut g,0,Action{selected:Some(vec!["unrelated".into()]),..paid});
        let entries:Vec<_>=g.legal_actions(0).into_iter().filter(|a|a.action.kind=="deploy"&&a.action.card_id.as_ref()==Some(&id)).collect();
        assert_eq!(entries.len(),1);act(&mut g,0,entries[0].action.clone());choose(&mut g,vec!["region:0".into()]);
        let options=&g.pending.as_ref().unwrap().choice.options;
        assert!(options.iter().any(|o|o.id=="normal"));assert_eq!(options.iter().any(|o|o.id=="pay-extra-1"),extra);
        assert!(g.players[0].assets.iter().all(|c|!c.exhausted));
        choose(&mut g,vec![if extra {"pay-extra-1"} else {"normal"}.into()]);assert_eq!(g.resources(0),0);
    }
}
#[test]fn batch3_bq029_no_extra_or_personal_moon_has_no_entry_feed_and_allied_moon_does_not_substitute(){
    let mut g=game();fund(&mut g,0,"JC029",2);g.players[1].society_zone.secrecy=1;let blood=grave(&mut g,"XQ14",0);deploy(&mut g,false);top(&mut g);assert!(g.pending.is_none());assert!(g.players[0].graveyard.iter().any(|c|c.id==blood));assert!(g.attachments.is_empty());g.players[0].society_zone.secrecy=1;assert!(g.effects.is_empty());restore(&mut g);
}
#[test]fn batch3_bq029_personal_moon_at_entry_and_resolution_qualifies_but_loss_cancels_feed_without_refund(){
    for keep in [false,true]{let mut g=game();fund(&mut g,0,"JC029",2);let blood=grave(&mut g,"XQ14",0);g.players[0].society_zone.secrecy=1;deploy(&mut g,false);pending(&mut g);choose(&mut g,vec!["accept".into()]);if !keep{g.players[0].society_zone.secrecy=0;top(&mut g);assert!(g.pending.is_none());assert!(g.attachments.is_empty());}else{pending(&mut g);choose(&mut g,vec![blood]);assert_eq!(g.attachments.len(),1);}assert_eq!(g.resources(0),0);restore(&mut g);}
}
#[test]fn batch3_bq029_moon_gained_during_paid_deploy_response_is_checked_at_actual_entry(){
    let mut g=game();fund(&mut g,0,"JC029",2);let blood=grave(&mut g,"XQ14",0);deploy(&mut g,false);g.players[0].society_zone.secrecy=1;feed(&mut g,&blood);assert_eq!(g.attachments.len(),1);restore(&mut g);
}
#[test]fn batch3_bq029_paid_extra_survives_moon_loss_and_current_controller_chooses_the_blood(){
    let mut g=game();fund(&mut g,0,"JC029",3);let blood=grave(&mut g,"BQ040",2);deploy(&mut g,true);pending(&mut g);choose(&mut g,vec!["accept".into()]);let id=g.regions[0].cards[0].id.clone();g.board_mut(&id).unwrap().controller=2;pending(&mut g);assert_eq!(g.pending.as_ref().unwrap().seat,2);choose(&mut g,vec![blood]);assert_eq!((g.attachments[0].card.owner,g.attachments[0].card.controller),(2,2));assert_eq!(g.resources(0),0);restore(&mut g);
}
#[test]fn batch3_bq029_nonasset_is_a_personal_sun_condition_and_inactive_or_ally_sun_allows_asset(){
    for personal_sun in [false,true]{let mut g=game();let id=held(&mut g,"BQ029",0);g.players[0].society_zone.exposure=u32::from(personal_sun);g.players[1].society_zone.exposure=1;let a=Action{card_id:Some(id.clone()),..Action::new("asset")};if personal_sun{reject(&mut g,0,a);assert!(!g.legal_actions(0).iter().any(|a|a.action.kind=="asset" && a.action.card_id.as_deref()==Some(&id)));}else{act(&mut g,0,a);assert!(g.players[0].assets.iter().any(|c|c.definition=="BQ029"));}restore(&mut g);}
}
#[test]fn batch3_bq029_extra_is_not_available_on_paid_reveal_and_does_not_follow_a_hidden_new_identity(){
    let mut g=game();fund(&mut g,0,"JC029",3);let blood=grave(&mut g,"XQ14",0);deploy(&mut g,true);feed(&mut g,&blood);let id=g.regions[0].cards[0].id.clone();let hidden=g.hide_in_place_successor(&id).unwrap();fund(&mut g,0,"JC029",2);
    reject(&mut g,0,Action{card_id:Some(hidden.id.clone()),option:Some("pay-extra-1".into()),..Action::new("reveal")});act(&mut g,0,Action{card_id:Some(hidden.id),..Action::new("reveal")});settle(&mut g);assert!(g.attachments.is_empty());assert!(g.players[0].graveyard.iter().any(|c|c.definition=="XQ14"));restore(&mut g);
}
#[test]fn batch3_bq029_printed_raid_combines_with_existing_jc038_grant_and_resolves_real_damage(){
    let mut g=game();field(&mut g,"JC038",0);let enemy=field(&mut g,"JC125",2);let id=field(&mut g,"BQ029",0);let hidden=g.hide_in_place_successor(&id).unwrap();fund(&mut g,0,"JC029",2);act(&mut g,0,Action{card_id:Some(hidden.id),..Action::new("reveal")});pending(&mut g);assert!(g.pending.as_ref().unwrap().choice.title.contains("袭击2"));choose(&mut g,vec![enemy.clone()]);top(&mut g);assert!(g.board(&enemy).is_none());restore(&mut g);
}
#[test]fn batch3_entry_order_bq029_and_bq037_share_limited_blood_according_to_chosen_stack_order(){
    for self_first in [false,true]{let mut g=game();let source=field(&mut g,"BQ037",0);grave(&mut g,"XQ14",0);grave(&mut g,"BQ040",0);fund(&mut g,0,"JC029",2);g.players[0].society_zone.secrecy=1;deploy(&mut g,false);pending(&mut g);assert_eq!(g.pending.as_ref().unwrap().choice.kind,"batch3-entry-order");let suffix=if self_first{"batch3-bq029-feed"}else{"batch3-bq037-feed"};let key=g.pending.as_ref().unwrap().choice.options.iter().find(|o|o.id.ends_with(suffix)).unwrap().id.clone();choose(&mut g,vec![key]);choose(&mut g,vec!["accept".into()]);assert!(matches!(&g.pending.as_ref().unwrap().resolution,ChoiceResolution::Declare{..}));choose(&mut g,vec!["accept".into()]);settle(&mut g);let incoming=g.regions[0].cards.iter().find(|c|c.definition=="BQ029").unwrap().id.clone();assert_eq!(g.attachments.iter().filter(|a|a.host_id==incoming).count(),if self_first{1}else{2});assert_eq!(g.attachments.iter().filter(|a|a.host_id==source).count(),usize::from(self_first));assert!(g.entry_order_groups.is_empty());restore(&mut g);}
}
#[test]fn batch3_entry_order_keeps_existing_jz22_entry_program_in_normal_queue_and_checks_exact_references(){
    let mut g=game();field(&mut g,"BQ037",0);let c=g.make_card("JZ22",0);let id=c.id.clone();g.players[0].graveyard.push(c);g.world_graveyard_entry(0,0,&id).unwrap();g.drive().unwrap();restore(&mut g);let p=g.pending.clone().unwrap();assert_eq!(p.choice.kind,"batch3-entry-order");assert_eq!(p.choice.options.len(),2);
reject(&mut g,0,Action{choice_id:Some(p.choice.id),selected:Some(vec![p.choice.options[0].id.clone()]),region:Some(4),..Action::new("choose")});
    let key=p.choice.options.iter().find(|o|o.label.starts_with(&catalog::card("JZ22").name)).unwrap().id.clone();choose(&mut g,vec![key]);choose(&mut g,vec!["accept".into()]);choose(&mut g,vec![]);top(&mut g);assert_eq!(g.regions[0].influence[0],1);assert!(g.entry_order_groups.is_empty());restore(&mut g);
}
#[test]
fn used_flame_trigger_leaves_the_entering_mages_own_trigger_available() {
    let mut g = game();
    let mage = field(&mut g, "XQ05", 0);
    g.enter_triggers(0, "XQ05", &mage, false);
    g.drive().unwrap();
    choose(&mut g, vec![mage.clone()]);
    top(&mut g);
    let student = field(&mut g, "WM001", 0);
    g.enter_triggers(0, "WM001", &student, false);
    g.drive().unwrap();
    assert!(matches!(&g.pending.as_ref().unwrap().resolution,
        ChoiceResolution::Declare { declaration, .. } if declaration.ability.key == "study"));
    choose(&mut g, vec![]);
    assert!(g.entry_order_groups.is_empty());
}

#[test]fn batch3_blood_actual_entry_notifies_existing_bq030_observer_once_per_attachment(){
    let mut g=game();field(&mut g,"BQ037",0);field(&mut g,"BQ030",0);let a=grave(&mut g,"XQ14",0);let b=grave(&mut g,"BQ040",0);g.players[0].deck=(0..5).map(|_|g.make_card("JC125",0)).collect();let id=field(&mut g,"JC029",0);g.enter_triggers(0,"JC029",&id,false);pending(&mut g);choose(&mut g,vec!["accept".into()]);pending(&mut g);choose(&mut g,vec![a]);choose(&mut g,vec![b]);let before=g.players[0].hand.len();
    for _ in 0..64{if let Some(p)=g.pending.clone(){assert!(matches!(&p.resolution,ChoiceResolution::Declare{declaration,..} if declaration.source.card.definition=="BQ030"));choose(&mut g,vec![p.choice.options[0].id.clone()]);}else if !g.stack.is_empty(){pass(&mut g);}else if !g.effects.is_empty(){g.drive().unwrap();}else{break;}}assert_eq!(g.players[0].hand.len(),before+2);restore(&mut g);
}
#[test]fn batch3_entry_order_shared_producer_two_entries_in_one_queue_keeps_observer_references_distinct(){
    let mut g=game();field(&mut g,"BQ037",0);
    for _ in 0..2{let id=grave(&mut g,"JZ22",0);g.world_graveyard_entry(0,0,&id).unwrap();}
    assert_eq!(g.entry_order_groups.len(),2);let all=g.entry_order_groups.iter().flat_map(|g|g.remaining.iter()).collect::<std::collections::BTreeSet<_>>();assert_eq!(all.len(),4);restore(&mut g);settle(&mut g);assert!(g.entry_order_groups.is_empty());restore(&mut g);
}
#[test]fn batch3_real_extra_paid_guard_public_reward_and_two_warrants_consume_once_through_restored_responses(){
    let mut g=game();field(&mut g,"WM041",0);let host=field(&mut g,"JC029",0);fund(&mut g,0,"JC029",5);let blood=grave(&mut g,"XQ14",0);g.players[0].deck=(0..5).map(|_|g.make_card("JC125",0)).collect();
    for name in ["赤鳞近卫","吸血蝙蝠群"]{let mut c=g.make_card("XQ26",2);c.named_character=Some(name.into());g.attachments.push(Attachment{card:c,host_id:"society:p2".into()});}
    let bat=held(&mut g,"BQ026",0);deploy(&mut g,true);
    for _ in 0..96{if let Some(p)=g.pending.clone(){let ids=match &p.resolution{ChoiceResolution::Declare{declaration:d,..} if d.source.card.definition=="BQ029"=>vec!["accept".into()],ChoiceResolution::Batch3EntryOrder{..}=>vec![p.choice.options[0].id.clone()],_=>panic!("unexpected first guard choice")};choose(&mut g,ids);}else if !g.stack.is_empty(){pass(&mut g);}else if !g.effects.is_empty(){g.drive().unwrap();}else{break;}}
    assert_eq!(g.resources(0),2);assert_eq!(g.players[0].hand.len(),1);assert_eq!(g.players[0].society_zone.exposure,0);assert_eq!(g.players[0].graveyard.iter().filter(|c|c.definition=="BQ029").count(),1);assert!(g.players[0].graveyard.iter().any(|c|c.id==blood));
    act(&mut g,0,Action{card_id:Some(bat),region:Some(0),..Action::new("deploy")});
    for _ in 0..96{if let Some(p)=g.pending.clone(){let ids=match &p.resolution{ChoiceResolution::Declare{declaration:d,..} if d.source.card.definition=="BQ026"=>vec![host.clone()],ChoiceResolution::Batch3EntryOrder{..}=>vec![p.choice.options[0].id.clone()],_=>panic!("unexpected public bat choice")};choose(&mut g,ids);}else if !g.stack.is_empty(){pass(&mut g);}else if !g.effects.is_empty(){g.drive().unwrap();}else{break;}}
    assert_eq!(g.resources(0),1);assert_eq!(g.players[0].society_zone.exposure,1);assert_eq!(g.players[0].hand.len(),1);assert_eq!(g.players[0].graveyard.iter().filter(|c|c.definition=="BQ026").count(),1);assert_eq!(g.players[2].graveyard.iter().filter(|c|c.definition=="XQ26").count(),2);assert!(g.attachments.is_empty());restore(&mut g);
}
