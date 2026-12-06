use crate::{model::*, unit_support::*};
fn hidden(g:&mut Game,print:&str,seat:usize)->String { let id=field(g,print,seat);g.board_mut(&id).unwrap().face_down=true;id }
fn file(g:&mut Game)->String { fund(g,0,"JC057",1);held(g,"JC062",0) }
fn play(id:&str,targets:Vec<String>)->Action { Action{card_id:Some(id.into()),selected:Some(targets),..Action::new("play")} }
fn pending(g:&mut Game) { for _ in 0..32 { if g.pending.is_some(){restore(g);return;} pass(g); } panic!("inspection did not pause"); }

#[test]
fn batch3_jc062_faq_zero_target_draw_works_with_or_without_hidden_cards_and_at_fast_timing() {
    for have_hidden in [false,true] {
        let mut g=game();let id=file(&mut g);if have_hidden {hidden(&mut g,"JC029",0);}
        let hand=g.players[0].hand.len();let deck=g.players[0].deck.len();
        g.begin_window(Window::Before(0,1));
        declare_play(&mut g,0,&id,&[]);assert!(g.pending.as_ref().unwrap().choice.options.is_empty());choose(&mut g,vec![]);top(&mut g);
        assert_eq!(g.players[0].hand.len(),hand);assert_eq!(g.players[0].deck.len(),deck-1);
        assert!(g.players[0].assets[0].exhausted && g.pending.is_none());
        assert!(g.players[0].graveyard.iter().any(|c|c.definition=="JC062"));restore(&mut g);
    }
}

#[test]
fn batch3_jc062_one_and_two_targets_are_private_until_confirmation_then_draw_exactly_one() {
    for count in [1,2] {
        let mut g=game();let id=file(&mut g);let targets=vec![hidden(&mut g,"JC125",2),hidden(&mut g,"JC029",3)];
        let selected=targets[..count].to_vec();let hand=g.players[0].hand.len();let deck=g.players[0].deck.len();
        act(&mut g,0,play(&id,selected.clone()));pending(&mut g);
        assert_eq!(g.players[0].hand.len(),hand-1);assert_eq!(g.players[0].deck.len(),deck);
        let p=g.pending.clone().unwrap();let own=g.view(0).pending_choice.unwrap();assert_eq!(own.preview_cards.len(),count);
        for (i,preview) in own.preview_cards.iter().enumerate(){assert_eq!(preview.card_id.as_deref(),Some(if i==0{"JC125"}else{"JC029"}));}
        for seat in 1..4 {let view=g.view(seat);assert!(view.pending_choice.is_none());
            for target in &selected {let c=view.regions[0].characters.iter().find(|c|c.instance_id==*target).unwrap();
                if c.controller!=player_id(seat) {assert!(c.card_id.is_none());} assert!(c.face_down);}
        }

        reject(&mut g,1,Action{choice_id:Some(p.choice.id.clone()),selected:Some(vec![]),..Action::new("choose")});
        reject(&mut g,0,Action{choice_id:Some(p.choice.id.clone()),selected:Some(vec![]),target_id:Some(selected[0].clone()),..Action::new("choose")});
        choose(&mut g,vec![]);assert_eq!(g.players[0].hand.len(),hand);assert_eq!(g.players[0].deck.len(),deck-1);
        assert!(selected.iter().all(|id|g.board(id).unwrap().1.face_down));
        reject(&mut g,0,Action{choice_id:Some(p.choice.id),selected:Some(vec![]),..Action::new("choose")});restore(&mut g);
    }
}

#[test]
fn batch3_jc062_rejects_duplicate_excess_and_nonhidden_targets_before_payment() {
    let mut g=game();let id=file(&mut g);let hidden=hidden(&mut g,"JC125",2);let public=field(&mut g,"JC125",2);
    for targets in [vec![hidden.clone(),hidden.clone()],vec![hidden.clone(),hidden.clone(),public.clone()],vec![public],vec!["unknown".into()]] {
        reject(&mut g,0,play(&id,targets));assert!(!g.players[0].assets[0].exhausted);
    }
    let mut polluted=play(&id,vec![]);polluted.target_id=Some(hidden);reject(&mut g,0,polluted);
}

#[test]
fn batch3_jc062_real_response_reveal_invalidates_whole_two_target_effect_without_refund_or_draw() {
    let mut g=game();let id=file(&mut g);let a=hidden(&mut g,"JC125",2);let b=hidden(&mut g,"JC029",3);
    let deck=g.players[0].deck.len();act(&mut g,0,play(&id,vec![a.clone(),b.clone()]));
    for _ in 0..4 {if g.can_fast(2){break;} pass(&mut g);}
    act(&mut g,2,Action{card_id:Some(a.clone()),..Action::new("reveal")});top(&mut g);top(&mut g);
    assert_eq!(g.players[0].deck.len(),deck);assert!(g.players[0].hand.is_empty() && g.pending.is_none());
    assert!(g.players[0].assets[0].exhausted);assert!(g.board(&a).is_none());assert!(g.board(&b).unwrap().1.face_down);restore(&mut g);
}

#[test]
fn batch3_jc062_missing_target_is_not_replaced_by_same_print_and_actor_stays_frozen() {
    let mut g=game();let id=file(&mut g);let a=hidden(&mut g,"JC125",2);let deck=g.players[0].deck.len();
    act(&mut g,0,play(&id,vec![a.clone()]));g.remove_board(&a);let replacement=hidden(&mut g,"JC125",2);top(&mut g);
    assert!(g.pending.is_none());assert_eq!(g.players[0].deck.len(),deck);assert!(g.board(&replacement).unwrap().1.face_down);restore(&mut g);
}

#[test]
fn batch3_jc062_one_declaration_selects_zero_to_two_other_players_hidden_cards_before_payment() {
    for n in 0..=2 {
        let mut g = game();
        let id = file(&mut g);
        let own = hidden(&mut g, "JC125", 0);
        let others: Vec<_> = (1..4).map(|s| hidden(&mut g, "JC029", s)).collect();
        let actions: Vec<_> = g.legal_actions(0).into_iter()
            .filter(|a| a.action.kind == "play" && a.action.card_id.as_ref() == Some(&id)).collect();
        assert_eq!(actions.len(), 1);
        assert_eq!(actions[0].label, "调查档案");
        act(&mut g, 0, actions[0].action.clone());
        restore(&mut g);
        let p = g.view(0).pending_choice.unwrap();
        assert_eq!((p.min, p.max), (Some(0), Some(2)));
        assert_eq!(p.options.iter().map(|o| &o.id).collect::<Vec<_>>(), others.iter().collect::<Vec<_>>());
        assert!(p.options.iter().all(|o| o.card.as_ref().unwrap().card_id.is_none()));
        assert!(g.stack.is_empty() && !g.players[0].assets[0].exhausted);
        for ids in [vec![own], vec![others[0].clone(); 2], others.clone()] {
            reject(&mut g, 0, Action { choice_id: Some(p.id.clone()), selected: Some(ids), ..Action::new("choose") });
        }
        choose(&mut g, others[..n].to_vec());
        assert!(g.players[0].assets[0].exhausted);
        assert_eq!(g.stack.last().unwrap().frame.as_ref().unwrap().targets.iter()
            .map(|t| &t.id).collect::<Vec<_>>(), others[..n].iter().collect::<Vec<_>>());
    }
}

#[test]
fn jc062_response_waits_for_the_responders_choice_before_paying_and_opening_priority() {
    use crate::{abi112_review_play_tests::Trace, room::SessionAction};
    let mut g = game();
    let lower = file(&mut g);
    fund(&mut g, 2, "JC057", 1);
    let upper = held(&mut g, "JC062", 2);
    let target = hidden(&mut g, "JC029", 0);
    let mut t = Trace::new(g, "jc062-response-declaration".into(), 6250);
    t.action(0, play(&lower, vec![]));
    while !t.room.pacing.window.as_ref().unwrap().members.contains_key(&2) { t.pass(); }
    let window = t.room.pacing.window.as_ref().unwrap().id.clone();
    t.step(2, SessionAction::BeginResponse { window_id: window.clone(), intent_id: "file".into() });
    let entry = t.room.game.legal_actions(2).into_iter().find(|l| l.action.kind == "play" && l.action.card_id.as_ref() == Some(&upper)).unwrap();
    t.step(2, SessionAction::SubmitResponse { window_id: window, intent_id: "file".into(), action: entry.action });
    assert_eq!(t.room.game.stack.len(), 1);
    assert_eq!(t.room.game.resources(2), 1);
    assert!(t.room.pacing.window.is_none() && t.room.game.view(0).pending_choice.is_none());
    t.choose(vec![target.clone()]);
    assert_eq!(t.room.game.stack.len(), 2);
    assert_eq!(t.room.game.resources(2), 0);
    let effect = t.room.game.stack.last().unwrap();
    assert_eq!(effect.frame.as_ref().unwrap().targets[0].id, target);
    assert_eq!(t.room.pacing.window.as_ref().unwrap().stack_top_id, effect.id);
}
