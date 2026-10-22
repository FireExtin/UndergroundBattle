//! Explicit valid midgame/scoring fixtures, then public Game + Room commands.
//! This is a focused rule/restore counterexample set, not a natural full game.
//! Original seven counterexamples from the independent ecd0 review; integration
//! extends sacrifice completion, rejected choices and departed-history controls.
use hegemony_server::{catalog, model::*, room::{Decision, RoomCommand, RoomEnvelope, SessionAction}};
use hegemony_server::rules::Op;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{collections::VecDeque, panic::{catch_unwind, AssertUnwindSafe}};

fn value<T: serde::Serialize>(x: &T) -> Value { serde_json::to_value(x).unwrap() }
fn bindings() -> Value {
    let files = [
        ("Cargo.lock", include_bytes!("../../Cargo.lock").as_slice()),
        ("rust-game/src/exposure.rs", include_bytes!("../src/exposure.rs").as_slice()),
        ("rust-game/src/next20_red.rs", include_bytes!("../src/next20_red.rs").as_slice()),
        ("rust-game/src/next20_blue_gray.rs", include_bytes!("../src/next20_blue_gray.rs").as_slice()),
        ("rust-game/src/world.rs", include_bytes!("../src/world.rs").as_slice()),
        ("rust-game/src/model.rs", include_bytes!("../src/model.rs").as_slice()),
        ("rust-game/src/room.rs", include_bytes!("../src/room.rs").as_slice()),
        ("rust-game/tests/independent_history_scope.rs", include_bytes!("independent_history_scope.rs").as_slice()),
    ].into_iter().map(|(p,b)|(p.to_string(),format!("{:x}",Sha256::digest(b))))
        .collect::<std::collections::BTreeMap<_,_>>();
    json!({"algorithm":"sha256","files":files})
}

fn layout() -> Game {
    // Match the existing HTTP host's 24-hex room route without changing state in JS.
    let mut g = Game::new("0123456789abcdef01234567".into(), "LOCAL".into(), "teams".into(),
        "P0".into(), "watchers".into(), 9).unwrap();
    for seat in 1..4 { g.join(format!("P{seat}"), "watchers".into()).unwrap(); }
    for p in &mut g.players { p.ready = true; }
    g.apply(0, Action::new("start")).unwrap();
    while let Some(p) = g.pending.clone() {
        g.apply(p.seat, Action { choice_id: Some(p.choice.id), selected: Some(vec![]),
            ..Action::new("choose") }).unwrap();
    }
    for p in &mut g.players {
        p.hand.clear(); p.assets.clear(); p.graveyard.clear();
        p.society_zone.exposure = 0; p.society_zone.secrecy = 0;
    }
    for r in &mut g.regions { r.cards.clear(); r.influence = [0, 0]; }
    g.attachments.clear(); g.effects = VecDeque::new(); g.stack.clear(); g.pending = None;
    g.jc035_preparation = None; g.window = Some(Window::Action(0));
    g.first_team = 0; g.active_team = 0; g.priority_team = 0;
    g.passed.clear(); g.team_passed = [false, false];
    g
}

fn field(g: &mut Game, definition: &str, seat: usize, region: usize) -> String {
    let c = g.make_card(definition, seat); let id = c.id.clone();
    g.regions[region].cards.push(c); id
}
fn held(g: &mut Game, definition: &str) -> String {
    let c = g.make_card(definition, 0); let id = c.id.clone(); g.players[0].hand.push(c); id
}
fn fund(g: &mut Game, definition: &str, n: usize) {
    for _ in 0..n { let c = g.make_card(definition, 0); g.players[0].assets.push(c); }
}
fn attached(g: &mut Game, host: &str, wounds: u32) -> String {
    let mut c = g.make_card("BQ026", 0); c.wounds = wounds; let id = c.id.clone();
    g.attachments.push(Attachment { card: c, host_id: host.into() }); id
}
fn card<'a>(g: &'a Game, id: &str) -> &'a Card {
    g.regions.iter().flat_map(|r| r.cards.iter()).chain(g.attachments.iter().map(|a| &a.card))
        .find(|c| c.id == id).expect("original instance still in play")
}
// Explicit legal post-departure layout: the historical instance left play and
// the same printed card returned as a fresh UID. This is a restore control,
// not a claim that these fixture edits are themselves player commands.
fn departed_history(t: &Trace, id: &str) -> Value {
    let mut room=t.room.clone();
    let r=room.game.regions.iter().position(|r|r.cards.iter().any(|c|c.id==id)).unwrap();
    let pos=room.game.regions[r].cards.iter().position(|c|c.id==id).unwrap();
    let departed=room.game.regions[r].cards.remove(pos);
    let grave=room.game.make_card(&departed.definition,departed.owner);
    room.game.players[departed.owner].graveyard.push(grave);
    let replacement=room.game.make_card(&departed.definition,departed.owner);
    assert_ne!(replacement.id,id);
    room.game.regions[r].cards.push(replacement);
    let restored=RoomEnvelope::from_persisted(&serde_json::to_string(&room).unwrap()).unwrap();
    assert_eq!(value(&restored),value(&room));
    let game=Game::from_persisted(&serde_json::to_string(&room.game).unwrap()).unwrap();
    assert_eq!(value(&game),value(&room.game));
    json!({"state":serde_json::to_string(&room).unwrap(),"views":(0..4).map(|s|restored.view(s,0)).collect::<Vec<_>>(),
        "scope":"explicit valid departed-history restore control with same-print new UID"})
}

struct Trace { room: RoomEnvelope, initial: Value, steps: Vec<Value>, name: &'static str }
impl Trace {
    fn new(g: Game, name: &'static str) -> Self {
        let g = Game::from_persisted(&serde_json::to_string(&g).unwrap()).unwrap();
        let room = RoomEnvelope::from_game(g);
        let mut trace = Self { initial: value(&room), room, steps: vec![], name };
        trace.checkpoint(); trace.save(None); trace
    }
    fn checkpoint(&mut self) {
        let encoded = serde_json::to_string(&self.room).unwrap();
        let before = value(&self.room);
        let restored = RoomEnvelope::from_persisted(&encoded).unwrap();
        assert_eq!(before, value(&restored));
        let game = Game::from_persisted(&serde_json::to_string(&self.room.game).unwrap()).unwrap();
        assert_eq!(value(&game), value(&self.room.game));
        for s in 0..4 { assert_eq!(value(&self.room.view(s, 0)), value(&restored.view(s, 0))); }
        assert_eq!(before, value(&self.room), "four views must be read-only");
        self.room = restored;
    }
    fn command(&mut self, seat: usize, action: SessionAction) {
        self.checkpoint();
        let prior = self.room.clone();
        let command = RoomCommand { command_id: format!("{}-{}", self.name, self.steps.len()),
            expected_version: prior.revision, action };
        let out = prior.transition(seat, Some(command.clone()), 0).unwrap();
        assert_eq!(out.outcome, "accepted", "{:?}", out.error_message);
        assert!(out.changed);
        let next = RoomEnvelope::from_persisted(&out.state).unwrap();
        assert_eq!(value(&prior.replay_events(&out.journal).unwrap()), value(&next));
        self.steps.push(json!({"seat":seat,"command":command,"expected":out,
            "views":(0..4).map(|s| next.view(s,0)).collect::<Vec<_>>()}));
        self.room = next; self.checkpoint(); self.save(None);
    }
    fn action(&mut self, seat: usize, action: Action) {
        if action.kind != "pass" {
            if let Some(w) = self.room.pacing.window.clone() {
                let intent_id = format!("intent-{}", self.steps.len());
                self.command(seat, SessionAction::BeginResponse { window_id:w.id.clone(), intent_id:intent_id.clone() });
                let mut expected = self.room.game.clone(); expected.apply(seat, action.clone()).unwrap();
                self.command(seat, SessionAction::SubmitResponse { window_id:w.id, intent_id, action });
                assert_eq!(value(&expected), value(&self.room.game));
                return;
            }
        }
        let mut expected = self.room.game.clone(); expected.apply(seat, action.clone()).unwrap();
        let request = if action.kind == "pass" {
            self.room.pacing.window.as_ref().map(|w| SessionAction::PassResponse {window_id:w.id.clone()})
                .unwrap_or(SessionAction::Game {action:action.clone()})
        } else { SessionAction::Game { action } };
        self.command(seat, request);
        assert_eq!(value(&expected), value(&self.room.game));
    }
    fn pass(&mut self) {
        let seat = if let Some(w) = &self.room.pacing.window {
            *w.members.iter().find(|(_,d)| matches!(d,Decision::Undecided{..})).unwrap().0
        } else {
            (0..4).find(|s| self.room.game.legal_actions(*s).iter().any(|a|a.action.kind=="pass")).unwrap()
        };
        self.action(seat, Action::new("pass"));
    }
    fn choose(&mut self, selected: Vec<String>) {
        let p = self.room.game.pending.clone().unwrap();
        self.action(p.seat, Action {choice_id:Some(p.choice.id),selected:Some(selected),..Action::new("choose")});
    }
    fn reject(&mut self, seat: usize, action: Action) {
        self.checkpoint();
        let before = value(&self.room);
        let mut game = self.room.game.clone();
        assert!(game.apply(seat, action.clone()).is_err());
        assert_eq!(value(&game), value(&self.room.game));
        let command = RoomCommand { command_id: format!("{}-reject-{}", self.name, self.steps.len()),
            expected_version: self.room.revision, action: SessionAction::Game { action } };
        let out = self.room.transition(seat, Some(command.clone()), 0).unwrap();
        assert_eq!(out.outcome, "rejected"); assert!(!out.changed); assert!(out.journal.is_empty());
        assert_eq!(value(&RoomEnvelope::from_persisted(&out.state).unwrap()), before);
        self.steps.push(json!({"seat":seat,"command":command,"expected":out,
            "views":(0..4).map(|s| self.room.view(s,0)).collect::<Vec<_>>()}));
        assert_eq!(value(&self.room), before); self.save(None);
    }
    fn reject_selected(&mut self, selected: String) {
        let p = self.room.game.pending.clone().unwrap();
        self.reject(p.seat, Action { choice_id: Some(p.choice.id), selected: Some(vec![selected]),
            ..Action::new("choose") });
    }
    fn top(&mut self) {
        let n = self.room.game.stack.len(); assert!(n>0);
        for _ in 0..24 { if self.room.game.stack.len()<n { return; } self.pass(); }
        panic!("bounded stack resolution");
    }
    fn until(&mut self, predicate: impl Fn(&Pending)->bool) {
        for _ in 0..80 {
            if let Some(p)=self.room.game.pending.clone() {
                if predicate(&p) { return; }
                if p.choice.options.iter().any(|o|o.id=="accept") { self.choose(vec!["accept".into()]); }
                else if p.choice.min==Some(0) { self.choose(vec![]); }
                else { panic!("unexpected pending {}",p.choice.title); }
            } else { self.pass(); }
        }
        panic!("bounded pending progression");
    }
    fn save(&self, observation: Option<Value>) {
        if let Ok(dir)=std::env::var("INDEPENDENT_HISTORY_OUT") {
            let initial_state=serde_json::to_string(&self.initial).unwrap();
            let initial=RoomEnvelope::from_persisted(&initial_state).unwrap();
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(format!("{dir}/{}.json",self.name),serde_json::to_vec_pretty(&json!({
                "sourceCommit":std::env::var("HISTORY_SOURCE_COMMIT").ok(),
                "catalog":catalog::catalog(),"sourceBindings":bindings(),
                "method":"Explicit midgame fixture, public Game/Room commands, both restores, journal and four views; not full-game/browser",
                "initialState":initial_state,"initialViews":(0..4).map(|s|initial.view(s,0)).collect::<Vec<_>>(),
                "initial":self.initial,"steps":self.steps,"final":self.room,"observation":observation
            })).unwrap()).unwrap();
        }
    }
}

fn wm040_case(on_host: bool) {
    let mut g=layout(); field(&mut g,"JC059",0,0);
    let doctor=field(&mut g,"WM040",0,0); let host=field(&mut g,"JC029",0,0);
    let bat=if on_host { attached(&mut g,&host,1) } else {
        let id=field(&mut g,"BQ026",0,0);
        g.regions[0].cards.iter_mut().find(|c|c.id==id).unwrap().wounds=1; id
    };
    let enemy=field(&mut g,"JZ28",2,0); let remote=field(&mut g,"JZ28",0,1);
    for r in &mut g.regions { for c in &mut r.cards {
        if c.id==enemy || c.id==remote { c.wounds=1; }
    }}
    fund(&mut g,"JC047",1);
    let name=if on_host {"wm040-attached"}else{"wm040-board-control"};
    let mut t=Trace::new(g,name);
    let view=t.room.game.view(0);
    let projected=if on_host { &view.attachments.iter().find(|a|a.card.instance_id==bat).unwrap().card }
        else { view.regions[0].characters.iter().find(|c|c.instance_id==bat).unwrap() };
    assert_eq!(projected.defense,Some(1),"JC059 keeps a bat with one wound alive");
    assert_eq!(card(&t.room.game,&bat).damage,0);
    t.action(0,Action{card_id:Some(doctor.clone()),ability_id:Some("wm040-heal".into()),..Action::new("activate")});
    assert!(card(&t.room.game,&doctor).exhausted);
    assert_eq!(t.room.game.players[0].assets.iter().filter(|c|!c.exhausted).count(),0);
    t.top();
    let remaining=card(&t.room.game,&bat).wounds;
    assert_eq!(t.room.game.players[0].society_zone.exposure,1);
    t.save(Some(json!({"attached":on_host,"originalBat":bat,"remainingWounds":remaining,
        "expectedWounds":0,"paidAssets":1,"doctorExhausted":true,"exposureAdded":1})));
    println!("{name}: paid=1, exhausted=true, exposure=1, original bat wounds={remaining}, expected=0");
    assert_eq!(remaining,0,"WM040 must heal all controlled characters in the region, including attached BQ026");
    assert_eq!(card(&t.room.game,&enemy).wounds,1,"enemy character is not healed");
    assert_eq!(card(&t.room.game,&remote).wounds,1,"controlled character outside the original region is not healed");
}
#[test] fn wm040_board_control_heals_with_real_payment() { wm040_case(false); }
#[test] fn wm040_attached_character_heals_with_real_payment() { wm040_case(true); }

#[test]
fn jz34_sacrifice_choice_includes_attached_character() {
    let mut g=layout(); let host=field(&mut g,"JC029",0,0); let bat=attached(&mut g,&host,0);
    let enemy=field(&mut g,"JC029",2,0); let remote=field(&mut g,"JC029",0,1);
    let hidden=field(&mut g,"JC029",0,0);
    g.regions[0].cards.iter_mut().find(|c|c.id==hidden).unwrap().face_down=true;
    assert_eq!(catalog::card("JC047").color,"红"); fund(&mut g,"JC047",6);
    let priest=held(&mut g,"JZ34"); let mut t=Trace::new(g,"jz34-attached-choice");
    t.action(0,Action{card_id:Some(priest.clone()),region:Some(0),..Action::new("deploy")});
    t.until(|p| matches!(&p.resolution,ChoiceResolution::Frame{choice:FrameChoice::JZ34Sacrifice,..}));
    let ids=t.room.game.pending.as_ref().unwrap().choice.options.iter().map(|o|o.id.clone()).collect::<Vec<_>>();
    assert!(ids.contains(&host));
    t.save(Some(json!({"originalBat":bat,"host":host,"actualOptionIds":ids,"expectedBatIncluded":true})));
    println!("jz34: bat={bat}, host={host}, options={ids:?}");
    assert!(ids.contains(&bat),"JZ34 must offer the controlled attached BQ026 as another character");
    for id in [enemy, remote, hidden, priest] { assert!(!ids.contains(&id)); t.reject_selected(id); }
    let p=t.room.game.pending.clone().unwrap();
    let old=Action{choice_id:Some(p.choice.id),selected:Some(vec![bat.clone()]),..Action::new("choose")};
    t.choose(vec![bat.clone()]);
    assert!(t.room.game.attachments.iter().all(|a|a.card.id!=bat));
    assert!(t.room.game.players[0].graveyard.iter().any(|c|c.definition=="BQ026"));
    assert_eq!(card(&t.room.game,&host).definition,"JC029");
    assert!(t.room.game.regions[0].destroyed);
    t.reject(0,old);
    t.save(Some(json!({"originalBat":bat,"host":host,"batSacrificed":true,"hostPreserved":true,"regionDestroyed":true})));
}

#[test]
fn moscow_scoring_choice_includes_attached_character() {
    let mut g=layout();
    if g.regions[0].card.definition!="DQJC111" {
        if let Some(i)=g.world.iter().position(|c|c.definition=="DQJC111") {
            std::mem::swap(&mut g.world[i],&mut g.regions[0].card);
        } else {
            let i=g.regions.iter().position(|r|r.card.definition=="DQJC111").unwrap();
            g.regions.swap(0,i);
        }
    }
    let host=field(&mut g,"JC029",0,1); let bat=attached(&mut g,&host,0);
    field(&mut g,"JC059",0,1);
    let enemy=field(&mut g,"JC029",2,1); let hidden=field(&mut g,"JC029",0,1);
    g.regions[1].cards.iter_mut().find(|c|c.id==hidden).unwrap().face_down=true;
    // Legitimate threshold/award checkpoint; the win window, return/score and
    // printed region trigger below execute through ordinary public commands.
    g.regions[0].influence[0]=catalog::card("DQJC111").threshold.unwrap();
    g.effects.push_back(Effect::Award{seat:0,region:0,region_instance:g.regions[0].card.id.clone()});
    let mut t=Trace::new(g,"moscow-attached-choice");
    t.until(|p|p.seat==0 && matches!(&p.resolution,ChoiceResolution::Frame{choice:FrameChoice::SacrificeDraw{seat:0},..}));
    assert!(t.room.game.players[0].score_cards.iter().any(|c|c.definition=="DQJC111"));
    let ids=t.room.game.pending.as_ref().unwrap().choice.options.iter().map(|o|o.id.clone()).collect::<Vec<_>>();
    assert!(ids.contains(&host));
    t.save(Some(json!({"originalBat":bat,"host":host,"actualOptionIds":ids,"expectedBatIncluded":true})));
    println!("moscow: bat={bat}, host={host}, options={ids:?}");
    assert!(ids.contains(&bat),"Moscow must offer the controlled attached BQ026 as a character");
    for id in [enemy,hidden] { assert!(!ids.contains(&id)); t.reject_selected(id); }
    let before=t.room.game.players[0].hand.len();
    let defense=t.room.game.view(0).attachments.iter().find(|a|a.card.instance_id==bat).unwrap().card.defense.unwrap();
    assert_eq!(defense,2,"current defense includes the live bonus, not just printed defense");
    let p=t.room.game.pending.clone().unwrap();
    let old=Action{choice_id:Some(p.choice.id),selected:Some(vec![bat.clone()]),..Action::new("choose")};
    t.choose(vec![bat.clone()]);
    assert!(t.room.game.attachments.iter().all(|a|a.card.id!=bat));
    assert!(t.room.game.players[0].graveyard.iter().any(|c|c.definition=="BQ026"));
    assert_eq!(card(&t.room.game,&host).definition,"JC029");
    assert_eq!(t.room.game.players[0].hand.len(),before+defense as usize);
    t.reject(0,old);
    t.save(Some(json!({"originalBat":bat,"host":host,"batSacrificed":true,"hostPreserved":true,"drawn":defense})));
}

#[test]
fn jc055_unknown_historical_payment_carrier_returns_error_without_panic() {
    let mut g=layout(); let source=field(&mut g,"JC055",0,0); let carrier=field(&mut g,"JC029",0,0);
    g.regions[0].cards.iter_mut().find(|c|c.id==carrier).unwrap().time_markers=1;
    let mut t=Trace::new(g,"jc055-unknown-payment-carrier");
    t.action(0,Action{card_id:Some(source),..Action::new("activate")});
    t.choose(vec![format!("{carrier}/time/0")]);
    let departed=departed_history(&t,&carrier);
    let mut bad=t.room.clone();
    if let PaidCost::JC055Time(receipts)=&mut bad.game.stack.last_mut().unwrap().frame.as_mut().unwrap().already_paid[0] {
        assert_eq!(receipts.len(),1); assert_eq!(receipts[0].carrier.id,carrier);
        receipts[0].carrier.definition="NOT_IN_FIXED_CATALOG".into();
    } else {panic!("real time-payment receipt expected");}
    let game_state=serde_json::to_string(&bad.game).unwrap();
    let room_state=serde_json::to_string(&bad).unwrap();
    let game=catch_unwind(AssertUnwindSafe(||Game::from_persisted(&game_state)));
    let room=catch_unwind(AssertUnwindSafe(||RoomEnvelope::from_persisted(&room_state)));
    let game_panicked=game.is_err(); let room_panicked=room.is_err();
    t.save(Some(json!({"mutation":"one receipt carrier definition only","mutatedState":serde_json::to_string(&bad).unwrap(),"departedHistoryControl":departed,
        "gamePanicked":game_panicked,"roomPanicked":room_panicked,"expected":"deterministic Err in both entries"})));
    println!("jc055: game_panicked={game_panicked}, room_panicked={room_panicked}");
    assert!(!game_panicked && !room_panicked,"malformed historical receipt must return Err rather than unwind");
    assert!(game.unwrap().is_err() && room.unwrap().is_err());
}

#[test]
fn jz23_unknown_historical_reveal_returns_error_without_panic() {
    let mut g=layout(); field(&mut g,"JZ23",0,0); fund(&mut g,"JC029",8);
    let hidden=field(&mut g,"JC029",0,0);
    g.regions[0].cards.iter_mut().find(|c|c.id==hidden).unwrap().face_down=true;
    let mut t=Trace::new(g,"jz23-unknown-reveal");
    t.action(0,Action{card_id:Some(hidden),..Action::new("reveal")});
    t.until(|p|p.choice.kind=="trigger");
    t.choose(vec!["p2".into()]);
    let departed_id=t.room.game.regions[0].cards.iter().find(|c|c.definition=="JC029").unwrap().id.clone();
    let departed=departed_history(&t,&departed_id);
    let mut bad=t.room.clone();
    if let Op::JZ23RevealReward{observation:Some(o)} =
        &mut bad.game.stack.last_mut().unwrap().frame.as_mut().unwrap().steps[0].op {
        assert_eq!(o.revealed.card.definition,"JC029");
        o.revealed.card.definition="NOT_IN_FIXED_CATALOG".into();
    } else {panic!("real vampire-reveal observation expected");}
    let game_state=serde_json::to_string(&bad.game).unwrap();
    let room_state=serde_json::to_string(&bad).unwrap();
    let game=catch_unwind(AssertUnwindSafe(||Game::from_persisted(&game_state)));
    let room=catch_unwind(AssertUnwindSafe(||RoomEnvelope::from_persisted(&room_state)));
    let game_panicked=game.is_err(); let room_panicked=room.is_err();
    t.save(Some(json!({"mutation":"one historical revealed card definition only","mutatedState":serde_json::to_string(&bad).unwrap(),"departedHistoryControl":departed,
        "gamePanicked":game_panicked,"roomPanicked":room_panicked,"expected":"deterministic Err in both entries"})));
    println!("jz23: game_panicked={game_panicked}, room_panicked={room_panicked}");
    assert!(!game_panicked && !room_panicked,"malformed historical reveal must return Err rather than unwind");
    assert!(game.unwrap().is_err() && room.unwrap().is_err());
}

#[test]
fn jz26_actual_trigger_while_composing_invalidates_old_intent_and_preserves_privacy() {
    let mut g=layout();
    let doctor=field(&mut g,"WM040",0,0); let monitor=field(&mut g,"JC057",2,0);
    let trap=field(&mut g,"JZ26",0,0);
    g.regions[0].cards.iter_mut().find(|c|c.id==trap).unwrap().face_down=true;
    fund(&mut g,"JC029",2); fund(&mut g,"JC047",1);
    let blue=g.make_card("JC057",2); g.players[2].assets.push(blue);
    let response=g.make_card("JC062",2); let response_id=response.id.clone(); g.players[2].hand.push(response);
    let mut t=Trace::new(g,"jz26-composing-actual-trigger");
    t.action(0,Action{card_id:Some(doctor),ability_id:Some("wm040-heal".into()),..Action::new("activate")});
    for _ in 0..4 {
        if t.room.pacing.window.as_ref().is_some_and(|w|w.members.contains_key(&2)) {break;}
        t.pass();
    }
    let old=t.room.pacing.window.clone().unwrap();
    assert!(t.room.view(2,0).response_window.as_ref().unwrap().can_begin);
    t.command(2,SessionAction::BeginResponse{window_id:old.id.clone(),intent_id:"original-composing".into()});
    assert!(matches!(t.room.pacing.window.as_ref().unwrap().members.get(&2),Some(Decision::Composing{..})));
    let inspection=Action{card_id:Some(monitor.clone()),target_id:Some(trap),..Action::new("inspect-hidden")};
    let mut expected=t.room.game.clone(); expected.apply(2,inspection.clone()).unwrap();
    t.command(2,SessionAction::Game{action:inspection});
    assert_eq!(value(&t.room.game),value(&expected));
    assert!(t.room.pacing.window.is_none(),"real trigger choice suspends the response window");
    assert!(matches!(&t.room.game.pending.as_ref().unwrap().resolution,
        ChoiceResolution::Declare{declaration,..} if declaration.source.card.definition=="JZ26"));
    for s in 0..4 {
        let v=t.room.game.view(s);
        assert_eq!(!v.private_inspections.is_empty(),s==2,"only the actual inspector receives the private print");
    }
    let reject_old=|t:&Trace,suffix:&str| {
        let before=value(&t.room); let out=t.room.transition(2,Some(RoomCommand{
            command_id:format!("old-response-{suffix}"),expected_version:t.room.revision,
            action:SessionAction::SubmitResponse{window_id:old.id.clone(),intent_id:"original-composing".into(),
                action:Action{card_id:Some(response_id.clone()),..Action::new("play")}}
        }),0).unwrap();
        assert_eq!(out.outcome,"rejected"); assert!(!out.changed); assert!(out.journal.is_empty());
        assert_eq!(serde_json::from_str::<Value>(&out.state).unwrap(),before);
        assert_eq!(value(&t.room),before); value(&out)
    };
    let during_choice=reject_old(&t,"during-choice");
    t.choose(vec!["accept".into()]);
    assert_eq!(t.room.game.stack.len(),2);
    assert_ne!(t.room.pacing.window.as_ref().unwrap().id,old.id);
    let after_trigger=reject_old(&t,"after-trigger");
    for s in 0..4 {
        let v=t.room.game.view(s); let top=v.stack.last().unwrap();
        assert!(top.card_id.is_none() && top.ability_id.is_none());
        assert!(!top.label.contains("袖中毒物"));
    }
    t.top(); t.top();
    assert!(t.room.game.stack.is_empty()); assert!(t.room.game.pending.is_none());
    assert!(t.room.game.players[2].hand.iter().any(|c|c.id==response_id));
    assert!(!t.room.game.players[2].assets[0].exhausted,"rejected old response did not pay");
    assert_eq!(t.room.game.players[0].society_zone.exposure,1,"original paid effect resolved once");
    assert!(!t.room.game.regions[0].cards.iter().any(|c|c.id==monitor),"actual trap resolved");
    t.save(Some(json!({"oldWindow":old.id,"rejectedDuringChoice":during_choice,
        "rejectedAfterNewTrigger":after_trigger,"originalEffectResolutions":1,
        "privateFrontOnlyForInspector":true,"completed":true})));
}
