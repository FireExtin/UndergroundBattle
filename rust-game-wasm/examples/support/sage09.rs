use super::{
    dreamwalker::{command, next_window, pick, see},
    dreamwalker02::{deploy, priority},
    next20::{choose, deck, field, fund, grave, held, initial, pass, reject, settle, until},
    veil07::finish,
    *,
};

type Tape = (RoomEnvelope, Vec<Value>);

const CASES: &[(&str, &[&str])] = &[
    ("BQ075", &["seven", "six", "firstEnemy", "enemy", "own", "decline"]),
    ("JC081", &["attach", "duplicate", "free", "loyalty"]),
    ("JC079", &["score", "decline", "other"]),
    ("JC124", &["self", "twice", "gone"]),
    ("CQ20", &["eye", "blade", "star", "foreign"]),
    ("BQ072", &["industry", "research", "black", "miss", "noWin"]),
    ("CQ22", &["own", "enemy", "collect"]),
    ("BQ071", &["owner", "self", "otherSeat", "blink"]),
    ("JC133", &["human", "chaos", "graveGone"]),
    ("WM087", &["enemy", "earlier", "own", "combat", "sacrifice"]),
    ("JC072", &["win", "exhausted", "noIcon", "lose"]),
    ("BQ074", &["oldHand", "newHand", "game", "exposed"]),
];

pub(super) fn record(writer: &mut FixtureWriter) {
    for &(id, branches) in CASES {
        for branch in branches {
            for mode in ["duel", "teams"] {
                writer.push(case(id, branch, mode));
            }
        }
    }
}

#[test]
fn actual_room_commands() {
    for &(id, branches) in CASES {
        for branch in branches {
            for mode in ["duel", "teams"] {
                eprintln!("{id} {branch} {mode}");
                case(id, branch, mode);
            }
        }
    }
}

fn case(id: &str, branch: &str, mode: &str) -> Value {
    let seed = if mode == "duel" { u64::MAX } else { 9007199254740993 };
    let mut g = prepared_game(mode, "102938475610293847561039", seed);
    for seat in 0..g.players.len() {
        deck(&mut g, seat, &["JC125"; 10]);
    }
    let (_, steps) = match id {
        "BQ075" => laboratory(g, branch),
        "JC081" => angel(g, branch),
        "JC079" => child(g, branch),
        "JC124" => alchemist(g, branch),
        "CQ20" => lady(g, branch),
        "BQ072" => doctor(g, branch),
        "CQ22" => book(g, branch),
        "BQ071" => rescue(g, branch),
        "JC133" => animate(g, branch),
        "WM087" => lamb(g, branch),
        "JC072" => scholar(g, branch),
        "BQ074" => study(g, branch),
        _ => panic!("unknown scenario {id}"),
    };
    json!({"name":format!("p3b09-{id}-{branch}-{mode}"),"seed":seed.to_string(),"steps":steps,
        "syntheticInitialLayout":true,"postInitialStateInjection":false,"effectCards":[id]})
}

fn act(source: &str, key: &str, target: Option<&str>) -> Action {
    Action { ability_id: Some(key.into()), ..command("activate", source, target) }
}

fn district(card: &str, region: usize) -> Action {
    Action { region: Some(region), ..command("play", card, None) }
}

fn rescue(mut g: Game, b: &str) -> Tape {
    let enemy = g.capacity() - 1;
    let source = field(&mut g, "BQ071", 0, 0);
    let victim = field(&mut g, "JC125", enemy, 1);
    if b != "otherSeat" { g.regions[1].cards[0].controller = 0; }
    let kill = held(&mut g, "JC091", enemy);
    let blink = held(&mut g, "JZ05", 0);
    fund(&mut g, enemy, "JC091", 5);
    fund(&mut g, 0, "JZ05", 3);
    let (mut r, mut t) = initial(g);
    if b == "otherSeat" {
        reject(&mut r, &mut t, 0, act(&source, "rescue", Some(&victim)));
    } else {
        apply_game(&mut r, &mut t, 0, act(&source, "rescue", Some(if b == "self" { &source } else { &victim })));
        settle(&mut r, &mut t);
        if b == "self" { assert!(r.players[0].graveyard.iter().any(|c| c.definition == "BQ071")); }
        else {
            let target = if b == "blink" {
                priority(&mut r, &mut t, 0);
                apply_game(&mut r, &mut t, 0, command("play", &blink, Some(&victim)));
                finish(&mut r, &mut t, true, None);
                r.regions[1].cards[0].id.clone()
            } else { victim };
            priority(&mut r, &mut t, enemy);
            apply_game(&mut r, &mut t, enemy, command("play", &kill, Some(&target)));
            settle(&mut r, &mut t);
            if b == "blink" { assert!(r.regions[1].cards.is_empty()); }
            else { let c = &r.regions[1].cards[0]; assert!(c.controller == enemy && c.exhausted && c.id != target); }
        }
    }
    (r, t)
}

fn animate(mut g: Game, b: &str) -> Tape {
    let source = held(&mut g, "JC133", 0);
    let id = if b == "chaos" { "WM031" } else { "JC125" };
    if b == "chaos" { g.players[0].society_zone.exposure = 1; }
    let corpse = grave(&mut g, id, 0);
    let enemy = g.capacity() - 1;
    let other = held(&mut g, "XQ49", enemy);
    fund(&mut g, enemy, "XQ49", 4);
    fund(&mut g, 0, "JC091", 12);
    let (mut r, mut t) = initial(g);
    let action = |s: &str| Action { selected: Some(vec!["region:1".into(), corpse.clone()]), ..command("play", s, None) };
    apply_game(&mut r, &mut t, 0, action(&source));
    if b == "graveGone" {
        priority(&mut r, &mut t, enemy);
        apply_game(&mut r, &mut t, enemy, command("play", &other, Some(&corpse)));
        settle(&mut r, &mut t);
        assert!(r.regions.iter().all(|reg| reg.cards.iter().all(|c| c.definition != id)));
        return (r,t);
    }
    finish(&mut r, &mut t, true, None);
    let (region, c) = r.regions.iter().enumerate().find_map(|(i,reg)| reg.cards.iter().find(|c| c.definition == id).map(|c| (i,c))).unwrap();
    assert!(r.current_subtypes(c).contains(&"不死生物".into()) && !c.face_down);
    assert!(catalog::card(id).subtypes.iter().all(|s| r.current_subtypes(c).contains(s)));
    if b != "chaos" { assert_eq!(region, 1); }
    (r, t)
}

fn lamb(mut g: Game, b: &str) -> Tape {
    let enemy = g.capacity() - 1;
    let source = held(&mut g, "WM087", 0);
    let subject = if b == "sacrifice" { "BQ071" } else { "JC125" };
    let victim = field(&mut g, subject, 0, 0);
    if b == "enemy" { g.regions[0].cards[0].owner = enemy; }
    let by = if b == "own" { 0 } else { enemy };
    let kill = held(&mut g, "JC091", by);
    fund(&mut g, by, "JC091", 4);
    fund(&mut g, 0, "JC078", 4);
    fund(&mut g, 0, "JC018", 3);
    for reg in &mut g.regions { reg.skip = true; }
    if b == "combat" {
        g.regions[0].skip = false;
        field(&mut g, "JC086", enemy, 0);
        g.window = Some(Window::Before(0, 1));
    }
    let (mut r, mut t) = initial(g);
    if b == "earlier" {
        priority(&mut r, &mut t, by);
        apply_game(&mut r, &mut t, by, command("play", &kill, Some(&victim)));
        settle(&mut r, &mut t);
    }
    priority(&mut r, &mut t, 0);
    apply_game(&mut r, &mut t, 0, district(&source, 0));
    settle(&mut r, &mut t);
    if b == "combat" {
        until(&mut r, &mut t, "damage");
        let p = r.pending.as_ref().unwrap();
        let seat = p.seat;
        let a = Action { choice_id: Some(p.choice.id.clone()), allocations: Some([(victim.clone(), p.choice.amount.unwrap())].into()), ..Action::new("choose") };
        apply_game(&mut r, &mut t, seat, a);
    } else if b == "sacrifice" {
        priority(&mut r,&mut t,0);
        apply_game(&mut r,&mut t,0,act(&victim,"rescue",Some(&victim)));
        settle(&mut r,&mut t);
    } else if b != "earlier" {
        priority(&mut r, &mut t, by);
        apply_game(&mut r, &mut t, by, command("play", &kill, Some(&victim)));
        settle(&mut r, &mut t);
    }
    let turn = r.turn;
    while r.turn == turn {
        if r.pending.is_some() { let (s, a) = pick_choice(&r); apply_game(&mut r, &mut t, s, a); }
        else { pass(&mut r,&mut t); }
    }
    assert_eq!(r.regions[0].cards.iter().any(|c| c.definition == subject && c.id != victim && c.controller == if b == "enemy" { enemy } else { 0 }), !matches!(b, "own" | "sacrifice"));
    (r, t)
}

fn scholar(mut g: Game, b: &str) -> Tape {
    let enemy = g.capacity() - 1;
    let s = field(&mut g, "JC072", 0, 0);
    g.regions[0].cards[0].exhausted = b == "exhausted";
    if b == "noIcon" { g.turn_attribute_modifiers.push(hegemony_server::model::TurnAttributeModifier { target_instance:s.clone(),expires_turn:g.turn,lose_icons:true,..Default::default() }); }
    field(&mut g, "JC072", if b == "lose" { enemy } else { 0 }, 0);
    if b == "lose" { field(&mut g, "JC072", enemy, 0); }
    g.window = Some(Window::Before(0,0));
    let (mut r, mut t) = initial(g);
    next_window(&mut r,&mut t, |w| *w == Window::After(0,0));
    finish(&mut r,&mut t,false,None);
    assert_eq!(r.turn_attribute_modifiers.iter().any(|m| m.target_instance == s && m.grants_renown), b == "win");
    (r,t)
}

fn study(mut g: Game, b: &str) -> Tape {
    let spell = held(&mut g,"BQ074",0);
    let old = held(&mut g,"LC22",0);
    let drawn = deck(&mut g,0,&["JC125";4]);
    fund(&mut g,0,"BQ074",6);
    if b == "exposed" { g.players[0].society_zone.exposure = 1; }
    let (mut r,mut t) = initial(g);
    if b == "game" {
        apply_game(&mut r,&mut t,0,act(&spell,"contest",None));
        finish(&mut r,&mut t,false,None);
        assert!(!r.mystic_history.is_empty() && r.players[0].graveyard.iter().any(|c| c.definition == "BQ074"));
    } else if b == "exposed" {
        reject(&mut r,&mut t,0,command("asset",&spell,None));
    } else {
        apply_game(&mut r,&mut t,0,command("play",&spell,None));
        until(&mut r,&mut t,"discard");
        let target = if b == "oldHand" { old } else { r.players[0].hand.last().unwrap().id.clone() };
        pick(&mut r,&mut t,"discard",&target);
        assert_eq!(r.players[0].hand.len(),3);
        assert!(r.players[0].deck.len() < drawn.len());
    }
    (r,t)
}
fn laboratory(mut g: Game, b: &str) -> Tape {
    if matches!(b, "seven" | "six") {
        let host = g.regions[1].card.id.clone();
        super::dreamwalker::attach(&mut g,"BQ075",&host,0);
        for _ in 0..if b=="seven" {7} else {6} { grave(&mut g,"JC125",0); }
        g.window = Some(Window::End);
        let (mut r,mut t) = initial(g);
        next_window(&mut r,&mut t,|w| *w == Window::Prepare);
        if b=="seven" { let id=r.pending.as_ref().unwrap().choice.options[0].id.clone(); choose(&mut r,&mut t,vec![id]); }
        finish(&mut r,&mut t,false,None);
        assert_eq!(r.players[0].hand.len(),usize::from(b=="seven"));
        return (r,t);
    }
    let by = if b=="own" {0} else if b=="firstEnemy" {g.capacity()/2} else {g.capacity()-1};
    let src = held(&mut g,"BQ075",0);
    let spell = held(&mut g, if b=="own" {"BQ074"} else {"XG43"},by);
    fund(&mut g,by,if b=="own" {"JC078"} else {"JC038"},8);
    let (mut r,mut t)=initial(g);
    if b=="own" {
        apply_game(&mut r,&mut t,by,command("play",&spell,None));
        pick(&mut r,&mut t,"discard",&src);
    } else {
        next_window(&mut r,&mut t,|w| *w == Window::Action(1));
        let a=command("play",&spell,Some("p0"));
        apply_game(&mut r,&mut t,by,a);
        finish(&mut r,&mut t,b=="decline",None);
    }
    assert_eq!(r.attachments.iter().any(|a| a.card.definition=="BQ075" && a.host_id==r.regions[0].card.id), !matches!(b,"own"|"decline"));
    (r,t)
}

fn angel(mut g: Game, b: &str) -> Tape {
    let src=held(&mut g,"JC081",0);
    let qualified=held(&mut g,"JC078",0);
    let plain=held(&mut g,"JC125",0);
    let misc=held(&mut g,"JC089",0);
    let allowed=held(&mut g,"XQ47",0);
    fund(&mut g,0,if b=="loyalty" {"JC125"} else {"JC078"},9);
    if b=="free" { for _ in 0..6 {held(&mut g,"JC078",0);} }
    let (mut r,mut t)=initial(g);
    if b=="loyalty" {reject(&mut r,&mut t,0,deploy(&src,Some(0)));return (r,t);}
    let a=deploy(&src,Some(0));
    if b=="duplicate" { reject(&mut r,&mut t,0,Action{cost_selected:Some(vec![qualified.clone(),qualified.clone()]),..a.clone()}); }
    apply_game(&mut r,&mut t,0,a);
    let ids=if b=="free" {r.players[0].hand.iter().filter(|c| c.definition=="JC078").map(|c|c.id.clone()).collect()} else {vec![plain,qualified]};
    choose(&mut r,&mut t,ids);
    settle(&mut r,&mut t);
    assert_eq!(r.players[0].assets.iter().filter(|a|a.exhausted).count(),if b=="free" {0} else {6});
    if b=="attach" {
        let target=r.regions[0].cards[0].id.clone();
        priority(&mut r,&mut t,0);
        reject(&mut r,&mut t,0,command("play",&misc,Some(&target)));
        apply_game(&mut r,&mut t,0,command("play",&allowed,Some(&target)));
        settle(&mut r,&mut t);
        assert!(r.attachments.iter().any(|a| a.host_id==target));
    }
    (r,t)
}

fn child(mut g: Game,b:&str)->Tape {
    let by=if b=="other" {if g.capacity()==4 {1} else {g.capacity()-1}} else {0};
    field(&mut g,"JC079",0,0);
    field(&mut g,"WM077",by,0);
    let team=g.team(by);
    g.regions[0].influence[team]=catalog::card(&g.regions[0].card.definition).threshold.unwrap()-1;
    g.window=Some(Window::Before(0,2));
    let (mut r,mut t)=initial(g);
    next_window(&mut r,&mut t,|w|matches!(w,Window::Win(0,_)));
    finish(&mut r,&mut t,b=="decline",None);
    next_window(&mut r,&mut t,|w|!matches!(w,Window::Win(..)));
    finish(&mut r,&mut t,false,None);
    assert_eq!(r.players[0].score_cards.iter().any(|c|c.definition=="JC079"),b=="score");
    if b!="score" { assert!(r.players[0].deck.iter().any(|c|c.definition=="JC079")); }
    (r,t)
}

fn alchemist(mut g: Game,b:&str)->Tape {
    let enemy=g.capacity()-1;
    let source=field(&mut g,"JC124",0,0);
    let victim=if b=="self" {source.clone()} else {field(&mut g,"JC125",enemy,1)};
    if b!="self" {g.regions[1].cards[0].controller=0;}
    let first=held(&mut g,"JC091",enemy);
    let second=held(&mut g,"JC091",enemy);
    fund(&mut g,enemy,"JC091",6);fund(&mut g,0,"JC125",6);
    let (mut r,mut t)=initial(g);
    apply_game(&mut r,&mut t,0,act(&source,"stone",Some(&victim)));
    settle(&mut r,&mut t);
    if b=="twice" {
        priority(&mut r,&mut t,0);
        apply_game(&mut r,&mut t,0,act(&source,"stone",Some(&victim)));
        settle(&mut r,&mut t);
    }
    if b=="gone" {
        priority(&mut r,&mut t,enemy);
        apply_game(&mut r,&mut t,enemy,command("play",&first,Some(&source)));
        settle(&mut r,&mut t);
    }
    priority(&mut r,&mut t,enemy);
    apply_game(&mut r,&mut t,enemy,command("play",&second,Some(&victim)));
    let resolving=r.stack.last().unwrap().id.clone();
    while r.stack.iter().any(|i| i.id==resolving) { pass(&mut r,&mut t); }
    assert!(r.pending.is_none() && r.stack.len()==1);
    let f=r.stack.last().unwrap().frame.as_ref().unwrap();
    assert_eq!((f.actor,f.ability_key.as_str()),(0,"revive"));
    settle(&mut r,&mut t);
    let c=&r.regions[usize::from(b!="self")].cards[0];
    assert_eq!(c.philosopher_stones,0);
    assert_eq!(c.controller,c.owner);
    assert_ne!(c.id,victim);
    (r,t)
}

fn lady(mut g: Game,b:&str)->Tape {
    let seat=if b=="foreign" {1} else {0};
    field(&mut g,"JC071",seat,1);
    field(&mut g,"LC12",seat,1);
    let src=held(&mut g,"CQ20",0);
    let target=field(&mut g,"JC125",0,1);
    fund(&mut g,0,"JC078",8);
    let (mut r,mut t)=initial(g);
    apply_game(&mut r,&mut t,0,deploy(&src,Some(0)));
    settle(&mut r,&mut t);
    assert_eq!(r.players[0].assets.iter().filter(|a|a.exhausted).count() as u32,catalog::card("CQ20").cost-if seat==0 {2} else {0});
    let source=r.regions[0].cards[0].id.clone();
    let mode=if b=="foreign" {"star"} else {b};
    let a=|id:&str| Action {option:Some(mode.into()),..act(&source,"bestow",Some(id))};
    priority(&mut r,&mut t,0);
    reject(&mut r,&mut t,0,a(&source));
    apply_game(&mut r,&mut t,0,a(&target));
    finish(&mut r,&mut t,false,None);
    let c=see(&r,&target).unwrap();
    assert_eq!(match mode {"eye"=>c.permanent_investigation_markers,"blade"=>c.permanent_combat_markers,_=>c.permanent_influence_markers},1);
    priority(&mut r,&mut t,0);reject(&mut r,&mut t,0,a(&target));
    (r,t)
}

fn doctor(mut g:Game,b:&str)->Tape {
    let src=held(&mut g,"BQ072",0);
    if b!="noWin" {
        for seat in 0..g.capacity(){held(&mut g,if seat==0 {if b=="black" {"JC091"} else {"JC078"}} else {"JC125"},seat);}
    }
    fund(&mut g,0,"JC078",7);
    let hit=if b=="industry" {"BQ092"} else {"BQ075"};
    deck(&mut g,0,if b=="miss" {vec!["JC125";6]} else {vec!["JC125",hit,"JC125"]}.as_slice());
    for reg in &mut g.regions {reg.skip=true;}
    let (mut r,mut t)=initial(g);
    apply_game(&mut r,&mut t,0,deploy(&src,Some(1)));
    finish(&mut r,&mut t,b=="noWin",None);
    if b!="noWin" {
        let o = r.mystic_history.last().unwrap();
        assert!(o.winner_team == Some(0) && o.participants.contains(&0));
    }
    next_window(&mut r,&mut t,|w| *w==Window::End);
    if b!="noWin" {
        pick(&mut r,&mut t,"trigger","accept");
        until(&mut r,&mut t,"search");
        let selected=r.pending.as_ref().unwrap().choice.options.iter().find(|o|o.card.as_ref().is_some_and(|c|c.card_id.as_deref()==Some(hit))).map(|o|o.id.clone());
        assert_eq!(selected.is_some(), b!="miss");
        choose(&mut r,&mut t,selected.into_iter().collect());
    }
    assert_eq!(r.attachments.iter().any(|a|a.host_id==r.regions[1].card.id && a.card.definition==hit),!matches!(b,"miss"|"noWin"));
    (r,t)
}

fn book(mut g:Game,b:&str)->Tape {
    let src=held(&mut g,"CQ22",0);
    let enemy=g.capacity()-1;
    let own=field(&mut g,"JC125",0,0);
    let foreign=field(&mut g,"JC125",enemy,0);
    let by=if b=="enemy" {enemy} else {0};
    let spell=held(&mut g,if b=="collect" {"WM083"} else {"JC091"},by);
    for seat in 0..g.capacity(){held(&mut g,if seat==0 {"JC078"} else {"JC125"},seat);}
    fund(&mut g,0,"JC078",6);fund(&mut g,by,"JC091",4);
    let (mut r,mut t)=initial(g);
    let a=|mode:&str,target:&str| Action{option:Some(mode.into()),..command("play",&src,Some(target))};
    reject(&mut r,&mut t,0,a("borrow",&foreign));
    let collect=b=="collect";
    apply_game(&mut r,&mut t,0,a(if collect {"collect"} else {"borrow"},if collect {"society:p0"} else {&own}));
    settle(&mut r,&mut t);
    priority(&mut r,&mut t,by);
    let before=r.players[0].hand.len();
    apply_game(&mut r,&mut t,by,command("play",&spell,(!collect).then_some(own.as_str())));
    finish(&mut r,&mut t,false,None);
    if collect {
        let o=r.mystic_history.last().unwrap();
        assert_eq!(o.totals[0],catalog::card("JC078").cost as i64+1 + if r.capacity()==4 {catalog::card("JC125").cost as i64} else {0});
    } else {assert_eq!(r.players[0].hand.len(),before+usize::from(by!=0));}
    (r,t)
}
