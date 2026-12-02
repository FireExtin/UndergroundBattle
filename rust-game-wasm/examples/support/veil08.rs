use super::{
    dreamwalker::{attach, command, pick, see},
    dreamwalker02::{deploy, priority},
    next20::{deck, field, fund, grave, held, initial, pass, reject, settle, until},
    veil07::finish,
    *,
};

type Tape = (RoomEnvelope, Vec<Value>);

const CASES: &[(&str, &[&str])] = &[
    ("XQ05", &["self", "mage", "otherSeat", "nonMage", "limit"]),
    ("XQ01", &["ready", "exhausted", "otherRegion"]),
    ("XG01", &["cast", "decline", "otherSeat"]),
    ("XQ04", &["character", "attachment", "spell", "reveal", "handAbility", "gone"]),
    ("XG04", &["higher", "equalEnemy", "gone"]),
    ("XQ02", &["owners", "empty"]),
    ("XG05", &["find","pay","decline","broke","skip","ally","effect"]),
    ("BQ106", &["entry","hidden","won"]),
    ("WM009", &["all","shown","decline","noYellow"]),
    ("XG42", &["societies","destroyedRegions"]),
    ("CQ37", &["moon","plain"]),
    ("TK004", &["badge","neutral","leave"]),
    ("XG06", &["match","other","exhausted","otherSeat","nonSpell"]),
    ("XQ06", &["seal","damage","wound","combat"]),
];

#[test]
fn actual_room_commands() {
    for &(id, branches) in CASES {
        for branch in branches {
            for mode in ["duel", "teams"] { eprintln!("{id} {branch} {mode}"); case(id, branch, mode); }
        }
    }
}

pub(super) fn record(writer: &mut FixtureWriter) {
    for &(id, branches) in CASES {
        for branch in branches {
            for mode in ["duel", "teams"] { writer.push(case(id, branch, mode)); }
        }
    }
}

fn case(id: &str, branch: &str, mode: &str) -> Value {
    let seed = if mode == "duel" { u64::MAX } else { 9007199254740993 };
    let mut g = prepared_game(mode, "102938475610293847561038", seed);
    for seat in 0..g.players.len() {
        deck(&mut g, seat, &["JC125"; 10]);
    }
    let (_, steps) = match id {
        "XQ05" => flame(g, branch),
        "XQ01" | "XG01" => spell_observers(g, id, branch),
        "XQ04" | "XG04" => counter(g, id, branch),
        "XQ02" => ritual(g, branch),
        "XG05" => cube(g, branch),
        "BQ106" => shield_master(g, branch),
        "WM009" | "XG42" => wave(g, id, branch),
        "CQ37" | "TK004" => alchemy(g, id, branch),
        "XG06" => relic(g, branch),
        "XQ06" => dreamer(g, branch),
        _ => panic!("unknown fixture {id}"),
    };
    json!({"name":format!("p3b08-{id}-{branch}-{mode}"),"seed":seed.to_string(),"steps":steps,
        "syntheticInitialLayout":true,"postInitialStateInjection":false,"effectCards":[id]})
}

fn act(id: &str, key: &str, target: Option<&str>) -> Action {
    Action { ability_id: Some(key.into()), ..command("activate", id, target) }
}

fn flame(mut g: Game, b: &str) -> Tape {
    let owner = usize::from(b == "otherSeat");
    if b != "self" { field(&mut g, "XQ05", owner, 0); }
    let target = field(&mut g, "JC125", 0, 1);
    let play = held(&mut g, match b { "self" => "XQ05", "nonMage" => "JC125", _ => "XG01" }, 0);
    let again = held(&mut g, "XG01", 0);
    fund(&mut g, 0, "XQ05", 12);
    let (mut r, mut t) = initial(g);
    apply_game(&mut r, &mut t, 0, deploy(&play, Some(0)));
    finish(&mut r, &mut t, false, Some(&target));
    assert_eq!(see(&r, &target).unwrap().exhausted, !matches!(b, "otherSeat" | "nonMage"));
    if b == "limit" {
        priority(&mut r, &mut t, 0);
        apply_game(&mut r, &mut t, 0, deploy(&again, Some(0)));
        attachment_pass_top(&mut r, &mut t);
        assert!(r.pending.is_none() && r.stack.is_empty());
    }
    (r,t)
}

fn spell_observers(mut g: Game, id: &str, b: &str) -> Tape {
    let seat = usize::from(b == "otherSeat");
    field(&mut g, "XG01", seat, 0);
    if id == "XQ01" {
        let r = usize::from(b == "otherRegion");
        field(&mut g, "XQ01", 0, r);
        g.regions[r].cards.last_mut().unwrap().exhausted = b == "exhausted";
    }
    let subject = field(&mut g, "WM004", 0, 0);
    let spell = held(&mut g, "JZ05", 0);
    fund(&mut g, 0, "JZ05", 6);
    let (mut r, mut t) = initial(g);
    if b == "ready" { reject(&mut r, &mut t, 0, act(&subject,"blink",None)); }
    apply_game(&mut r, &mut t, 0, command("play", &spell, Some(&subject)));
    finish(&mut r, &mut t, b == "decline", None);
    assert_eq!(r.players[seat].hand.len(), usize::from(!matches!(b,"decline"|"otherSeat"|"ready")));
    (r,t)
}

fn counter(mut g: Game, id: &str, b: &str) -> Tape {
    let enemy = g.players.len() - 1;
    let target = field(&mut g, "JC086", 0, 0);
    let (orig, action) = match b {
        "spell" => ("WM062", command("play", &held(&mut g,"WM062",0), Some(&target))),
        "attachment" => ("WM094", command("play",&held(&mut g,"WM094",0),Some("society:p0"))),
        "handAbility" => ("BQ011",act(&held(&mut g,"BQ011",0),"gamble",None)),
        "reveal" => {
            let src = field(&mut g, "JC125", 0, 0);
            g.regions[0].cards.last_mut().unwrap().face_down = true;
            ("JC125",command("reveal",&src,None))
        }
        _ => ("JC125",deploy(&held(&mut g,"JC125",0),Some(0))),
    };
    fund(&mut g, 0, "WM004", 8);
    fund(&mut g, 0, "WM062", 1);
    fund(&mut g, enemy, id, 4);
    let spell = held(&mut g, id, enemy);
    let other = held(&mut g,"XQ04",0);
    g.players[enemy].society_zone.secrecy = 3;
    if b == "equalEnemy" { g.players[0].society_zone.secrecy = 3; }
    for s in 0..g.players.len() { held(&mut g,"JC125",s); }
    let (mut r, mut t) = initial(g);
    apply_game(&mut r,&mut t,0,action);
    let stack = r.stack[0].id.clone();
    priority(&mut r,&mut t,enemy);
    let a = command("play",&spell,Some(&stack));
    if b == "handAbility" { reject(&mut r,&mut t,enemy,a); return (r,t); }
    apply_game(&mut r,&mut t,enemy,a);
    if b == "gone" {
        priority(&mut r,&mut t,0);
        apply_game(&mut r,&mut t,0,command("play",&other,Some(&stack)));
    }
    finish(&mut r,&mut t,false,None);
    assert_eq!(r.players[0].graveyard.iter().any(|c|c.definition==orig),b!="equalEnemy");
    (r,t)
}

fn ritual(mut g: Game, b: &str) -> Tape {
    let enemy = g.players.len()-1;
    if b == "owners" {
        grave(&mut g,"WM004",enemy);
        let foreign = g.make_card("WM001",0);
        g.players[enemy].graveyard.push(foreign);
    }
    g.regions[0].influence[0] = 1;
    let spell=held(&mut g,"XQ02",0);
    fund(&mut g,0,"XQ02",3);
    let (mut r,mut t)=initial(g);
    apply_game(&mut r,&mut t,0,command("play",&spell,Some(&format!("p{enemy}"))));
    pick(&mut r,&mut t,"repressPlayer","p0");
    settle(&mut r,&mut t);
    assert!(r.players[0].deck.iter().any(|c|c.definition=="XQ02"));
    assert!(r.players[enemy].graveyard.is_empty());
    assert_eq!(r.players[0].deck.iter().any(|c|c.definition=="WM001"),b=="owners");
    assert_eq!(r.players[enemy].deck.iter().any(|c|c.definition=="WM004"),b=="owners");
    (r,t)
}

fn cube(mut g: Game, b: &str) -> Tape {
    let enemy = g.players.len()-1;
    if b == "find" {
        let hits = deck(&mut g,0,&["JC125","JC011","WM004"]);
        let c=held(&mut g,"XG05",0);
        fund(&mut g,0,"XG05",2);
        let (mut r,mut t)=initial(g);
        apply_game(&mut r,&mut t,0,command("play",&c,Some("society:p0")));
        pick(&mut r,&mut t,"trigger","accept");
        pick(&mut r,&mut t,"search",&hits[1]);
        assert_eq!(r.players[0].hand[0].definition,"JC011");
        assert!(!r.log.iter().any(|e|e.text.contains("展示") && e.text.contains("德莫斯提尼")));
        return (r,t);
    }
    attach(&mut g,"XG05","society:p0",0);
    let seat = if b=="ally" { if g.players.len()==4 {1} else {0} } else {enemy};
    let effect = b=="effect";
    let c=field(&mut g,if effect {"XQ22"} else {"JC125"},seat,0);
    g.regions[0].cards.last_mut().unwrap().exhausted=true;
    if b!="broke" {fund(&mut g,seat,"JC125",3);}
    if !effect {g.window=Some(Window::End);}
    let (mut r,mut t)=initial(g);
    if effect {
        priority(&mut r,&mut t,seat);
        apply_game(&mut r,&mut t,seat,act(&c,"batch3-xq22-orient",None));
        pick(&mut r,&mut t,"xq22-orientation","ready");
    } else {
        let turn=r.turn;
        while r.turn==turn {pass(&mut r,&mut t);}
    }
    if b!="ally" {
        pick(&mut r,&mut t,"trigger",if b=="skip" {""} else {"accept"});
        if !matches!(b,"skip"|"broke") {
            assert!(r.stack.last().is_some());
            pick(&mut r,&mut t,"readyPayment",if b=="pay" {"pay"} else {""});
        } else { settle(&mut r,&mut t); }
    }
    assert_eq!(see(&r,&c).unwrap().exhausted,matches!(b,"effect"|"decline"|"broke"));
    (r,t)
}

fn wave(mut g: Game,id:&str,b:&str)->Tape {
    let enemy=g.players.len()-1;
    let host=field(&mut g,"JC125",enemy,0);
    let equipment=attach(&mut g,"JZ07",&host,enemy);
    let society=attach(&mut g,"WM094","society:p0",0);
    let secret=attach(&mut g,"WM045",&format!("society:p{enemy}"),enemy);
    g.attachments.last_mut().unwrap().card.face_down=true;
    let region=g.regions[0].card.id.clone();
    g.regions[0].destroyed=true;
    let local=attach(&mut g,"JZ04",&region,0);
    let live_region=g.regions[1].card.id.clone();
    let live=attach(&mut g,"JZ04",&live_region,enemy);
    let spell=held(&mut g,id,0);
    if b=="shown" || b=="decline" || b=="noYellow" {
        let gamble=held(&mut g,"BQ002",0);
        fund(&mut g,0,if b=="noYellow" {"JC125"} else {"WM004"},5);
        for s in 1..g.players.len(){held(&mut g,"JC125",s);}
        let (mut r,mut t)=initial(g);
        apply_game(&mut r,&mut t,0,act(&gamble,"gamble",None));
        finish(&mut r,&mut t,b=="decline",Some(&secret));
        assert_eq!(r.attachments.iter().any(|a|a.card.id==secret),b!="shown");
        return (r,t);
    }
    fund(&mut g,0,if id=="XG42" {"JC042"} else {"WM004"},4);
    let (mut r,mut t)=initial(g);
    apply_game(&mut r,&mut t,0,Action{option:(id=="XG42").then(||b.into()),..command("play",&spell,None)});
    settle(&mut r,&mut t);
    let alive=|id:&str|r.attachments.iter().any(|a|a.card.id==id);
    assert_eq!(alive(&equipment),id=="XG42");
    assert_eq!(alive(&live),id=="XG42");
    assert_eq!(alive(&society),b=="destroyedRegions");
    assert_eq!(alive(&secret),b=="destroyedRegions");
    assert_eq!(alive(&local),b=="societies");
    (r,t)
}

fn shield_master(mut g: Game, b:&str)->Tape {
    let other=g.players.len()-1;
    let friendly=field(&mut g,"JC125",0,1);
    let wrong=field(&mut g,"JC125",1,0);
    if b=="hidden" {g.regions[1].cards.last_mut().unwrap().face_down=true;}
    let mestre=held(&mut g,"BQ106",0);
    fund(&mut g,0,"WM004",8);
    let cast=held(&mut g,"JZ05",0);
    let gamble=held(&mut g,"BQ002",0);
    let bounce=if b=="entry" {held(&mut g,"JC006",other)} else {String::new()};
    fund(&mut g,other,"JC006",4);
    for s in 1..g.players.len(){held(&mut g,"JC125",s);}
    let (mut r,mut t)=initial(g);
    apply_game(&mut r,&mut t,0,deploy(&mestre,Some(0)));
    settle(&mut r,&mut t);
    let master=r.regions[0].cards.iter().find(|c|c.definition=="BQ106").unwrap().id.clone();
    assert_eq!(see(&r,&master).unwrap().shield,1);
    if b=="entry" {
        priority(&mut r,&mut t,other);
        apply_game(&mut r,&mut t,other,command("play",&bounce,Some(&master)));
        settle(&mut r,&mut t);
        assert_eq!(see(&r,&master).unwrap().shield,0);
    } else {
        priority(&mut r,&mut t,0);
        if b=="won" {
            apply_game(&mut r,&mut t,0,act(&gamble,"gamble",None));
            finish(&mut r,&mut t,false,Some(&friendly));
        } else {
            apply_game(&mut r,&mut t,0,command("play",&cast,Some(&master)));
            until(&mut r,&mut t,"trigger");
            assert!(!r.pending.as_ref().unwrap().choice.options.iter().any(|o|o.id==wrong));
            pick(&mut r,&mut t,"trigger",&friendly);
            settle(&mut r,&mut t);
        }
        assert_eq!(see(&r,&friendly).unwrap().shield,1);
    }
    (r,t)
}

fn alchemy(mut g:Game,id:&str,b:&str)->Tape {
    let mage=held(&mut g,"CQ37",0);
    fund(&mut g,0,"JC029",3);
    fund(&mut g,0,"WM009",3);
    let shown=held(&mut g,"JC125",0);
    g.players[0].society_zone.secrecy=u32::from(b=="moon");
    for s in 1..g.players.len(){held(&mut g,"JC125",s);}
    let second=held(&mut g,"BQ002",0);
    held(&mut g,if b=="badge" {"CQ37"} else {"BQ106"},0);
    let a=held(&mut g,"JZ07",0);
    let remove=held(&mut g,"JZ06",0);
    fund(&mut g,0,"JC006",5);
    for s in 1..g.players.len(){held(&mut g,"JC125",s);}
    let (mut r,mut t)=initial(g);
    apply_game(&mut r,&mut t,0,deploy(&mage,Some(0)));
    pick(&mut r,&mut t,"trigger","accept");
    pick(&mut r,&mut t,"mystic-commit",&shown);
    finish(&mut r,&mut t,false,Some("region:1"));
    assert_eq!(r.mystic_history[0].shown.iter().find(|s|s.seat==0).unwrap().value,4);
    let token=r.regions[1].cards.iter().find(|c|c.definition=="TK004").unwrap().clone();
    assert_eq!((token.owner,token.controller),(0,0));
    assert!(token.generated.is_some());
    if id=="TK004" {
        priority(&mut r,&mut t,0);
        reject(&mut r,&mut t,0,Action{option:Some("borrow".into()),..command("play",&a,Some(&token.id))});
        if b=="leave" {
            apply_game(&mut r,&mut t,0,command("play",&remove,None));
            pick(&mut r,&mut t,"waveRegion","region:1");
            settle(&mut r,&mut t);
            assert!(!r.players[0].hand.iter().any(|c|c.definition=="TK004"));
            assert!(see(&r,&token.id).is_none());
        } else {
            apply_game(&mut r,&mut t,0,act(&second,"gamble",None));
            finish(&mut r,&mut t,false,None);
            let x=r.mystic_history.last().unwrap().shown.iter().find(|s|s.seat==0).unwrap();
            assert_eq!(x.value,i64::from(catalog::card(&x.card.definition).cost)+i64::from(b=="badge"));
        }
    }
    (r,t)
}

fn relic(mut g:Game,b:&str)->Tape {
    if matches!(b, "exhausted" | "otherSeat" | "nonSpell") {
        let seat = usize::from(b == "otherSeat");
        attach(&mut g, "XG06", "society:p0", 0);
        let source = &mut g.attachments.last_mut().unwrap().card;
        source.chosen_domain = Some("心灵".into());
        source.exhausted = b == "exhausted";
        let id = if b == "nonSpell" { "WM004" } else { "JZ05" };
        let printed = catalog::card(id).cost as usize;
        let c = held(&mut g,id,seat);
        let target = field(&mut g,"JC125",seat,1);
        fund(&mut g,seat,"WM004",printed);
        let (mut r, mut t) = initial(g);
        priority(&mut r,&mut t,seat);
        let a=if b == "nonSpell" {deploy(&c,Some(0))} else {command("play",&c,Some(&target))};
        apply_game(&mut r,&mut t,seat,a);
        assert_eq!(r.players[seat].assets.iter().filter(|c|c.exhausted).count(),printed);
        settle(&mut r,&mut t);
        return (r,t);
    }
    let c=held(&mut g,"XG06",0);
    fund(&mut g,0,"WM004",3);
    let spell=held(&mut g,"JZ05",0);
    let target=field(&mut g,"JC125",0,1);
    let (mut r,mut t)=initial(g);
    apply_game(&mut r,&mut t,0,command("play",&c,Some("society:p0")));
    pick(&mut r,&mut t,"trigger","accept");
    until(&mut r,&mut t,"domain");
    assert_eq!(r.pending.as_ref().unwrap().choice.options.len(),5);
    pick(&mut r,&mut t,"domain",if b=="match" {&catalog::card("JZ05").magic} else {"死亡"});
    priority(&mut r,&mut t,0);
    apply_game(&mut r,&mut t,0,command("play",&spell,Some(&target)));
    assert_eq!(r.players[0].assets.iter().filter(|c|c.exhausted).count(),if b=="match"{2}else{3});
    settle(&mut r,&mut t);
    (r,t)
}

fn dreamer(mut g:Game,b:&str)->Tape {
    let enemy=g.players.len()-1;
    if b == "combat" {
        let mage = field(&mut g,"XQ06",0,0);
        field(&mut g,"WM004",enemy,0);
        for _ in 0..2 { field(&mut g,"TK004",enemy,0); }
        g.window = Some(Window::Before(0,1));
        let (mut r,mut t)=initial(g);
        until(&mut r,&mut t,"damage");
        let p=r.pending.as_ref().unwrap();
        let seat=p.seat;
        let a=Action { choice_id:Some(p.choice.id.clone()), allocations:Some([(mage, p.choice.amount.unwrap())].into()), ..Action::new("choose") };
        apply_game(&mut r,&mut t,seat,a);
        assert!(r.players[0].graveyard.iter().any(|c|c.definition=="XQ06"));
        return (r,t);
    }
    let target=field(&mut g,"JC125",enemy,0);
    g.regions[0].cards.last_mut().unwrap().exhausted=true;
    let ready=field(&mut g,"JC125",enemy,0);
    let remote=field(&mut g,"JC125",enemy,1);
    g.regions[1].cards.last_mut().unwrap().exhausted=true;
    let mage=held(&mut g,"XQ06",0);
    fund(&mut g,0,"WM004",6);
    let caster = if b == "wound" { 0 } else { enemy };
    let hit=held(&mut g,if b=="wound" {"WM073"} else {"JC102"},caster);
    fund(&mut g,caster,"JC102",5);
    field(&mut g,"WM004",enemy,0);
    let (mut r,mut t)=initial(g);
    apply_game(&mut r,&mut t,0,deploy(&mage,Some(0)));
    until(&mut r,&mut t,"trigger");
    let options=&r.pending.as_ref().unwrap().choice.options;
    assert!(options.iter().any(|o|o.id==target));
    assert!(options.iter().all(|o|o.id!=ready && o.id!=remote));
    pick(&mut r,&mut t,"trigger",&target);
    settle(&mut r,&mut t);
    assert!(r.sealed_cards.iter().any(|s|s.host_id=="society:p0" && s.card.definition=="JC125"));
    if b!="seal" {
        let src=r.regions[0].cards.iter().find(|c|c.definition=="XQ06").unwrap().id.clone();
        assert!(!r.spirit_protected(see(&r,&src).unwrap()));
        priority(&mut r,&mut t,caster);
        apply_game(&mut r,&mut t,caster,command("play",&hit,(b=="damage").then_some(&src)));
        finish(&mut r,&mut t,false,None);
        if b=="damage" { assert_eq!(see(&r,&src).unwrap().damage,0); }
        else { assert!(r.players[0].graveyard.iter().any(|c|c.definition=="XQ06")); }
    }
    (r,t)
}
