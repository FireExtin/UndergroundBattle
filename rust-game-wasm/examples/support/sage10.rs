use super::{
    dreamwalker::{attach, command, next_window, pick, see},
    dreamwalker02::{deploy, priority},
    next20::{choose, deck, field, fund, held, initial, pass, reject, until},
    veil07::finish,
    *,
};
use hegemony_server::model::SealedCard;

pub(super) fn record(writer: &mut FixtureWriter) {
    for mode in ["duel", "teams"] {
        writer.push(elimination(mode));
        for &(id, branches) in CASES {
            for branch in branches {
                writer.push(case(id, branch, mode));
            }
        }
    }
}

#[test]
fn eliminated_hosts_release_other_players_cards() {
    for mode in ["duel", "teams"] {
        elimination(mode);
    }
}

fn elimination(mode: &str) -> Value {
    let seed = if mode == "duel" {
        u64::MAX
    } else {
        9007199254740993
    };
    let mut g = prepared_game(mode, "102938475610293847561040", seed);
    let owner = g.capacity() - 1;
    g.window = Some(Window::Prepare);
    deck(&mut g, 0, &[]);
    fund(&mut g, 0, "JC125", 1);
    let region = g.regions[0].card.id.clone();
    let character = field(&mut g, "JC125", 0, 0);
    attach(&mut g, "JC089", &character, owner);
    let attachment = attach(&mut g, "BQ075", &region, 0);
    for host_id in [attachment, g.players[0].assets[0].id.clone()] {
        let card = g.make_card("WM076", owner);
        g.sealed_cards.push(SealedCard { card, host_id });
    }
    let (mut r, mut t) = initial(g);
    while !r.players[0].eliminated {
        pass(&mut r, &mut t);
    }
    assert_eq!(
        r.players[owner]
            .hand
            .iter()
            .filter(|c| c.definition == "WM076")
            .count(),
        2
    );
    assert!(r.players[owner]
        .graveyard
        .iter()
        .any(|c| c.definition == "JC089"));
    assert!(r.sealed_cards.is_empty());
    json!({"name":format!("p3b10-elimination-{mode}"),"seed":seed.to_string(),"steps":t,
        "syntheticInitialLayout":true,"postInitialStateInjection":false})
}

type Tape = (RoomEnvelope, Vec<Value>);

const CASES: &[(&str, &[&str])] = &[
    (
        "JC077",
        &[
            "accept",
            "decline",
            "prevent",
            "foreign",
            "spirit",
            "otherRegion",
            "multiple",
            "hourglassAccept",
            "hourglassDecline",
        ],
    ),
    ("WM088", &["own", "friend", "enemy", "remove", "decline"]),
    ("JC080", &["two", "step", "reward", "decline"]),
    (
        "JC082",
        &["borrow", "collect", "multiple", "decline", "noWin"],
    ),
    ("JC083", &["match", "zero", "miss", "dash", "empty", "decline"]),
    ("JZ47", &["move", "decline"]),
    ("XG45", &["gain", "lose", "expose", "short"]),
    ("LC08", &["zero", "two", "three", "invalidated"]),
    (
        "LC09",
        &["monk", "ordinary", "decline", "skip", "removed", "deferred"],
    ),
    ("LC27", &["wound"]),
    ("JC115", &["spend", "expire", "step"]),
    ("DQBQ07", &["win", "decline", "eliminated"]),
    ("DQWM002", &["win", "decline", "eliminated"]),
    ("JC120", &["win", "decline", "other"]),
    ("JC121", &["attach", "decline", "twoSources", "hostLeaves"]),
    ("LC05", &["holy", "foreign", "none", "domainLost"]),
    ("XG44", &["guard", "lethal", "target"]),
    ("LC07", &["wound", "prevent", "decline"]),
];

#[test]
fn printed_abilities_in_both_rooms() {
    for &(id, branches) in CASES {
        for branch in branches {
            for mode in ["duel", "teams"] {
                case(id, branch, mode);
            }
        }
    }
}

fn case(id: &str, b: &str, mode: &str) -> Value {
    let seed = if mode == "duel" {
        u64::MAX
    } else {
        9007199254740993
    };
    let mut g = prepared_game(mode, "102938475610293847561040", seed);
    for seat in 0..g.capacity() {
        deck(&mut g, seat, &["JC125"; 10]);
    }
    let (_, steps) = match id {
        "JC077" if b.starts_with("hourglass") => hourglass(g, b),
        "JC077" | "LC27" | "JC121" | "LC07" => damage(g, id, b),
        "DQBQ07" | "DQWM002" | "JC120" => region(g, id, b),
        "JC115" => credit(g, b),
        "LC05" => deacon(g, b),
        "XG45" => headline(g, b),
        "LC08" => dispel(g, b),
        "LC09" => cross(g, b),
        "XG44" => barricade(g, b),
        "WM088" | "JC080" => investigate(g, id, b),
        "JC082" => book(g, b),
        "JC083" => sphinx(g, b),
        "JZ47" => thunderbird(g, b),
        _ => panic!("unknown scenario {id}"),
    };
    json!({"name":format!("p3b10-{id}-{b}-{mode}"),"seed":seed.to_string(),"steps":steps,
        "effectCards":[id],"syntheticInitialLayout":true,"postInitialStateInjection":false})
}

fn act(source: &str, key: &str, target: Option<&str>) -> Action {
    Action {
        ability_id: Some(key.into()),
        ..command("activate", source, target)
    }
}

fn damage(mut g: Game, id: &str, b: &str) -> Tape {
    let enemy = g.capacity() - 1;
    // Equal regional domains leave the spirit vulnerable to actual damage.
    if b != "prevent" {
        field(&mut g, "JC081", enemy, 0);
    }
    let owner = if b == "foreign" {
        if g.capacity() == 4 {
            1
        } else {
            enemy
        }
    } else {
        0
    };
    let victim = field(
        &mut g,
        if b == "spirit" { "BQ070" } else { "JC087" },
        owner,
        usize::from(b == "otherRegion"),
    );
    let mut source = if id == "JC121" {
        held(&mut g, id, 0)
    } else {
        field(&mut g, if id == "LC27" { "JC077" } else { id }, 0, 0)
    };
    let guardian = (b == "twoSources").then(|| field(&mut g, "JC077", 0, 0));
    let effect = if id == "LC27" {
        "LC27"
    } else if b == "hostLeaves" {
        "JC091"
    } else if b == "multiple" {
        "JC047"
    } else {
        "JC102"
    };
    let spell = held(&mut g, effect, 0);
    fund(&mut g, 0, "JC102", 6);
    fund(&mut g, 0, "JC091", 3);
    if b == "multiple" {
        fund(&mut g, 0, "JC047", 3);
    }
    let second = field(&mut g, "CQ35", 0, 0);
    let (mut r, mut t) = initial(g);
    if id == "JC121" {
        apply_game(&mut r, &mut t, 0, deploy(&source, Some(0)));
        pick(
            &mut r,
            &mut t,
            "trigger",
            if b == "decline" { "" } else { &victim },
        );
        finish(&mut r, &mut t, false, None);
        if b == "decline" {
            assert!(r.attachments.is_empty());
            return (r, t);
        }
        let a = r
            .attachments
            .iter()
            .find(|a| a.card.definition == id)
            .unwrap();
        assert_eq!(a.host_id, victim);
        source = a.card.id.clone();
        let v = r.game.view(0);
        assert_eq!(
            v.attachments
                .iter()
                .find(|a| a.card.instance_id == source)
                .unwrap()
                .card
                .icons
                .unwrap()
                .combat,
            2
        );
    }
    let hit = if id == "LC07" { &source } else { &victim };
    priority(&mut r, &mut t, 0);
    if b == "multiple" {
        apply_game(
            &mut r,
            &mut t,
            0,
            Action {
                region: Some(0),
                ..command("play", &spell, None)
            },
        );
    } else {
        apply_game(&mut r, &mut t, 0, command("play", &spell, Some(hit)));
    }
    if (id == "JC077" && matches!(b, "accept" | "decline" | "prevent" | "multiple"))
        || (id == "JC121" && b != "hostLeaves")
    {
        until(&mut r, &mut t, "redirectDamage");
        if let Some(guard) = guardian {
            assert!(r
                .pending
                .as_ref()
                .unwrap()
                .choice
                .options
                .iter()
                .any(|o| o.id == guard));
        }
        choose(
            &mut r,
            &mut t,
            if b == "decline" {
                vec![]
            } else {
                vec![source.clone()]
            },
        );
    }
    if b == "multiple" {
        pick(&mut r, &mut t, "redirectDamage", &source);
    }
    if id == "LC07" && b != "prevent" {
        pick(
            &mut r,
            &mut t,
            "trigger",
            if b == "decline" { "" } else { &second },
        );
    }
    finish(&mut r, &mut t, true, None);
    if id == "LC27" {
        assert_eq!(see(&r, &victim).unwrap().wounds, 1);
    } else if id == "LC07" {
        assert_eq!(see(&r, &second).unwrap().wounds, u32::from(b == "wound"));
    } else if b == "hostLeaves" {
        assert!(!r.attachments.iter().any(|a| a.card.id == source));
        assert!(r.players[0].graveyard.iter().any(|c| c.definition == id));
    } else if matches!(
        b,
        "prevent" | "accept" | "attach" | "twoSources" | "multiple"
    ) {
        assert_eq!(see(&r, &victim).unwrap().damage, 0);
        if b == "prevent" {
            assert_eq!(see(&r, &source).unwrap().damage, 0);
        }
    } else if b == "decline" || b == "foreign" || b == "otherRegion" {
        assert_eq!(see(&r, &victim).unwrap().damage, 1);
    }
    (r, t)
}

fn hourglass(mut g: Game, b: &str) -> Tape {
    let region = g.regions[0].card.id.clone();
    let clock = attach(&mut g, "JC048", &region, 0);
    let guard = field(&mut g, "JC077", 0, 0);
    let bearer = field(&mut g, "JC125", 0, 0);
    g.regions[0].cards.last_mut().unwrap().time_markers = 2;
    g.window = Some(Window::End);
    let (mut r, mut t) = initial(g);
    pick(&mut r, &mut t, "jc035-preparation-order", &clock);
    let redirect = b == "hourglassAccept";
    pick(&mut r, &mut t, "redirectDamage", if redirect { &guard } else { "" });
    finish(&mut r, &mut t, true, None);
    assert_eq!(see(&r, &bearer).is_some(), redirect);
    assert_eq!(r.attachments.iter().any(|a| a.card.id == clock), !redirect);
    (r, t)
}

fn region(mut g: Game, id: &str, b: &str) -> Tape {
    let by = if b == "other" {
        if g.capacity() == 4 {
            1
        } else {
            g.capacity() - 1
        }
    } else {
        0
    };
    if id == "JC120" {
        let host = g.regions[0].card.id.clone();
        attach(&mut g, id, &host, 0);
        if b == "other" {
            g.attachments.last_mut().unwrap().card.exhausted = true;
        }
    } else {
        g.regions[0].card = g.make_card(id, 0);
    }
    if b == "eliminated" && g.capacity() == 4 {
        g.players[1].eliminated = true;
    }
    field(&mut g, "WM077", by, 0);
    let team = g.team(by);
    g.regions[0].influence[team] = catalog::card(&g.regions[0].card.definition)
        .threshold
        .unwrap()
        - 1;
    g.window = Some(Window::Before(0, 2));
    let (mut r, mut t) = initial(g);
    next_window(&mut r, &mut t, |w| matches!(w, Window::Win(0, _)));
    finish(&mut r, &mut t, b == "decline", None);
    next_window(&mut r, &mut t, |w| !matches!(w, Window::Win(..)));
    finish(&mut r, &mut t, b == "decline", None);
    if id == "JC120" {
        assert_eq!(
            r.players[0].assets.iter().any(|c| c.definition == id),
            b == "win"
        );
    } else {
        for p in &r.players {
            assert_eq!(
                p.society_zone.secrecy,
                u32::from(!p.eliminated && b != "decline")
            );
        }
    }
    (r, t)
}

fn credit(mut g: Game, b: &str) -> Tape {
    let enemy = g.capacity() - 1;
    let source = attach(&mut g, "JC115", "society:p0", 0);
    let spell = held(&mut g, "JC102", 0);
    fund(&mut g, 0, "JC102", 1);
    let victim = field(&mut g, "CQ35", enemy, 0);
    let destroy = held(&mut g, "JC107", enemy);
    fund(&mut g, enemy, "JC107", 3);
    let (mut r, mut t) = initial(g);
    if b != "step" {
        next_window(&mut r, &mut t, |w| *w == Window::Action(1));
        apply_game(
            &mut r,
            &mut t,
            enemy,
            command("play", &destroy, Some(&source)),
        );
        priority(&mut r, &mut t, 0);
    }
    apply_game(&mut r, &mut t, 0, act(&source, "fund", None));
    assert_eq!(r.step_resources.len(), 1);
    if b == "spend" {
        priority(&mut r, &mut t, 0);
        apply_game(&mut r, &mut t, 0, command("play", &spell, Some(&victim)));
        assert!(r.step_resources.is_empty());
    }
    if b == "step" {
        next_window(&mut r, &mut t, |w| *w == Window::Action(1));
    } else {
        finish(&mut r, &mut t, true, None);
    }
    assert!(r.step_resources.is_empty());
    (r, t)
}

fn deacon(mut g: Game, b: &str) -> Tape {
    let other = if g.capacity() == 4 {
        1
    } else {
        g.capacity() - 1
    };
    let source = held(&mut g, "LC05", 0);
    let target = field(&mut g, "JC125", other, 0);
    field(&mut g, "JC125", 0, 1);
    fund(&mut g, 0, "CQ21", 1);
    if b != "none" {
        fund(&mut g, if b == "foreign" { other } else { 0 }, "JC077", 1);
    }
    let response = (b == "domainLost").then(|| {
        let holy = g.players[0].assets.last().unwrap().id.clone();
        fund(&mut g, 0, "CQ21", 2);
        (field(&mut g, "XQ23", 0, 1), holy)
    });
    let (mut r, mut t) = initial(g);
    apply_game(&mut r, &mut t, 0, deploy(&source, Some(0)));
    if let Some((clerk, holy)) = response {
        pick(&mut r, &mut t, "trigger", &target);
        priority(&mut r, &mut t, 0);
        apply_game(&mut r, &mut t, 0, act(&clerk, "xq23-return-asset-become-asset", Some(&holy)));
    }
    finish(&mut r, &mut t, false, Some(&target));
    assert_eq!(
        see(&r, &target).unwrap().permanent_defense_markers,
        u32::from(b == "holy")
    );
    (r, t)
}

fn barricade(mut g: Game, b: &str) -> Tape {
    let enemy = g.capacity() - 1;
    let host = g.regions[0].card.id.clone();
    let wall = attach(&mut g, "XG44", &host, enemy);
    let other = field(&mut g, "JC125", enemy, 0);
    let spell = held(&mut g, "LC27", 0);
    fund(&mut g, 0, "JC125", 3);
    if b != "target" {
        let id = field(&mut g, "JC125", 0, 0);
        g.regions[0]
            .cards
            .iter_mut()
            .find(|c| c.id == id)
            .unwrap()
            .permanent_combat_markers = if b == "guard" { 1 } else { 3 };
        g.window = Some(Window::Before(0, 1));
    }
    let (mut r, mut t) = initial(g);
    if b == "target" {
        reject(&mut r, &mut t, 0, command("play", &spell, Some(&wall)));
    } else {
        until(&mut r, &mut t, "damage");
        let p = r.pending.clone().unwrap();
        assert_eq!(
            p.choice
                .options
                .iter()
                .find(|o| o.id == wall)
                .unwrap()
                .card
                .as_ref()
                .unwrap()
                .defense,
            Some(2)
        );
        let n = p.choice.amount.unwrap();
        let allocate = |allocations| Action {
            choice_id: Some(p.choice.id.clone()),
            allocations: Some(allocations),
            ..Action::new("choose")
        };
        reject(
            &mut r,
            &mut t,
            p.seat,
            allocate([(other.clone(), n)].into()),
        );
        apply_game(
            &mut r,
            &mut t,
            p.seat,
            allocate([(wall.clone(), n.min(2)), (other, n.saturating_sub(2))].into()),
        );
        assert_eq!(
            r.attachments.iter().any(|a| a.card.id == wall),
            b == "guard"
        );
    }
    (r, t)
}

fn investigate(mut g: Game, id: &str, b: &str) -> Tape {
    let target = match b {
        "friend" => 1,
        "enemy" | "remove" => g.capacity() - 1,
        _ => 0,
    };
    if b == "remove" {
        g.players[target].society_zone.exposure = 1;
    }
    let professor = id == "JC080";
    if professor {
        field(&mut g, id, 0, 0);
    }
    let spell = held(&mut g, "WM088", 0);
    fund(&mut g, 0, "JC125", 4);
    if b == "step" {
        g.window = Some(Window::Prepare);
    }
    if b == "reward" {
        g.window = Some(Window::Before(0, 0));
    }
    let (mut r, mut t) = initial(g);
    if b == "step" || b == "reward" {
        next_window(&mut r, &mut t, |w| {
            matches!(w, Window::Draw | Window::After(0, 0))
        });
        finish(&mut r, &mut t, false, None);
    } else {
        apply_game(
            &mut r,
            &mut t,
            0,
            command("play", &spell, Some(&format!("society:p{target}"))),
        );
        until(&mut r, &mut t, "exposure");
        assert_eq!(r.players[0].hand.len(), 2);
        assert_eq!(
            r.pending.as_ref().unwrap().choice.options.len(),
            if b == "remove" { 2 } else { 1 }
        );
        pick(
            &mut r,
            &mut t,
            "exposure",
            match b {
                "remove" => "remove",
                "decline" => "",
                _ => "add",
            },
        );
        finish(&mut r, &mut t, b == "decline", None);
        assert_eq!(
            r.players[target].society_zone.exposure,
            u32::from(b != "remove" && b != "decline")
        );
    }
    if professor {
        assert_eq!(
            r.regions[0].influence[0],
            match b {
                "two" => 2,
                "step" | "reward" => 1,
                _ => 0,
            }
        );
    }
    (r, t)
}

fn sphinx(mut g: Game, b: &str) -> Tape {
    let source = field(&mut g, "JC083", 0, 0);
    field(&mut g, "JC080", 0, 0);
    let top = match b { "dash" => "XQ19", "zero" => "JC125", _ => "JC102" };
    let layout = if b == "empty" {
        vec![]
    } else {
        vec![top, "JC125"]
    };
    deck(&mut g, 0, &layout);
    g.window = Some(Window::End);
    let (mut r, mut t) = initial(g);
    pick(
        &mut r,
        &mut t,
        "jc035-preparation-order",
        if b == "decline" { "" } else { &source },
    );
    if b != "decline" {
        until(&mut r, &mut t, "guessCost");
        let choice_id = r.pending.as_ref().unwrap().choice.id.clone();
        let submit = |digits: String| Action {
            choice_id: Some(choice_id.clone()),
            option: Some(digits),
            ..Action::new("choose")
        };
        let guess = match b {
            "match" => catalog::card(top).cost.to_string(),
            "dash" | "zero" => "0".into(),
            _ => "184467440737095516160000000000000001".into(),
        };
        if b == "miss" {
            reject(&mut r, &mut t, 0, submit("1.5".into()));
        }
        apply_game(&mut r, &mut t, 0, submit(guess.clone()));
        assert!(r.log.iter().any(|e| e.text.ends_with(&format!("猜测印刷费用为{guess}"))));
        finish(&mut r, &mut t, false, None);
        assert_eq!(r.players[0].hand.len(), usize::from(matches!(b, "match" | "zero")));
        if matches!(b, "dash" | "miss") {
            assert_eq!(r.players[0].deck.last().unwrap().definition, top);
        }
        assert_eq!(r.regions[0].influence[0], 0);
    }
    (r, t)
}

fn book(mut g: Game, b: &str) -> Tape {
    let foe = g.capacity() - 1;
    let holder = field(&mut g, "JC125", foe, 0);
    if b == "borrow" {
        g.first_team = g.team(foe);
    }
    let investigator = if b == "noWin" {
        if g.capacity() == 4 {
            1
        } else {
            foe
        }
    } else {
        0
    };
    field(&mut g, "WM004", investigator, 1);
    let book = held(&mut g, "JC082", 0);
    let second = held(&mut g, "JC082", 0);
    let removal = held(&mut g, "JC107", 0);
    fund(&mut g, 0, "JC082", 12);
    fund(&mut g, 0, "JC107", 3);
    let (mut r, mut t) = initial(g);
    let play = |id: &str, mode: &str, target: &str| Action {
        option: Some(mode.into()),
        ..command("play", id, Some(target))
    };
    reject(&mut r, &mut t, 0, play(&book, "collect", "society:p1"));
    apply_game(
        &mut r,
        &mut t,
        0,
        if b == "borrow" {
            play(&book, "borrow", &holder)
        } else {
            play(&book, "collect", "society:p0")
        },
    );
    finish(&mut r, &mut t, false, None);
    let mut src = r.attachments.last().unwrap().card.id.clone();
    priority(&mut r, &mut t, 0);
    if b == "borrow" {
        reject(&mut r, &mut t, 0, act(&src, "collect", None));
        assert_eq!(
            r.game.view(0).regions[0]
                .characters
                .iter()
                .find(|c| c.instance_id == holder)
                .unwrap()
                .icons
                .unwrap()
                .investigation,
            1
        );
        return (r, t);
    }
    apply_game(&mut r, &mut t, 0, act(&src, "collect", None));
    finish(&mut r, &mut t, false, None);
    if b == "multiple" {
        priority(&mut r, &mut t, 0);
        apply_game(&mut r, &mut t, 0, command("play", &removal, Some(&src)));
        finish(&mut r, &mut t, false, None);
        priority(&mut r, &mut t, 0);
        apply_game(&mut r, &mut t, 0, play(&second, "collect", "society:p0"));
        finish(&mut r, &mut t, false, None);
        src = r.attachments.last().unwrap().card.id.clone();
        priority(&mut r, &mut t, 0);
        apply_game(&mut r, &mut t, 0, act(&src, "collect", None));
        finish(&mut r, &mut t, false, None);
    }
    let n = if b == "multiple" { 2 } else { 1 };
    assert_eq!(r.players[0].investigation_rewards.len(), n);
    next_window(&mut r, &mut t, |w| matches!(w, Window::After(1, 0)));
    let before = r.players[0].hand.len();
    finish(&mut r, &mut t, b == "decline", None);
    let wins = b != "noWin";
    assert_eq!(r.players[0].investigation_rewards.len(), usize::from(!wins));
    assert_eq!(
        r.players[0].hand.len() - before,
        if wins {
            1 + if b == "decline" { 0 } else { n }
        } else {
            0
        }
    );
    if !wins {
        next_window(&mut r, &mut t, |w| matches!(w, Window::Prepare));
        assert!(r.players[0].investigation_rewards.is_empty());
    }
    (r, t)
}

fn thunderbird(mut g: Game, b: &str) -> Tape {
    let foe = g.capacity() - 1;
    let bird = field(&mut g, "JZ47", 0, 0);
    let bolt = held(&mut g, "JC102", foe);
    let equipment = held(&mut g, "JC082", 0);
    let extra = held(&mut g, "JZ47", 0);
    fund(&mut g, 0, "JC082", 3);
    fund(&mut g, foe, "JC102", 3);
    let (mut r, mut t) = initial(g);
    reject(&mut r, &mut t, 0, command("asset", &extra, None));
    reject(
        &mut r,
        &mut t,
        0,
        Action {
            option: Some("borrow".into()),
            ..command("play", &equipment, Some(&bird))
        },
    );
    next_window(&mut r, &mut t, |w| *w == Window::Action(1));
    reject(&mut r, &mut t, foe, command("play", &bolt, Some(&bird)));
    next_window(&mut r, &mut t, |w| matches!(w, Window::Mobility));
    pick(
        &mut r,
        &mut t,
        "trigger",
        if b == "move" { "region:1" } else { "" },
    );
    finish(&mut r, &mut t, false, None);
    assert!(r.regions[usize::from(b == "move")]
        .cards
        .iter()
        .any(|c| c.id == bird));
    (r, t)
}

fn headline(mut g: Game, b: &str) -> Tape {
    let source = attach(&mut g, "XG45", "society:p0", 0);
    let foe = g.capacity() - 1;
    fund(&mut g, 0, "JC125", 1);
    let target = field(&mut g, if b == "lose" { "JC070" } else { "JC125" }, foe, 0);
    let voters = (0..3)
        .map(|i| {
            field(
                &mut g,
                "JC070",
                if i == 2 && b == "short" { 1 } else { 0 },
                1,
            )
        })
        .collect::<Vec<_>>();
    field(&mut g, "JC076", foe, 1);
    for r in &mut g.regions {
        r.skip = true;
    }
    let (mut r, mut t) = initial(g);
    if b == "gain" || b == "lose" {
        apply_game(&mut r, &mut t, 0, act(&source, "headline", Some(&target)));
        pick(&mut r, &mut t, "renown", b);
        finish(&mut r, &mut t, false, None);
        let has = |r: &RoomEnvelope| {
            r.game.view(0).regions[0]
                .characters
                .iter()
                .find(|c| c.instance_id == target)
                .unwrap()
                .current_renown
                == Some(true)
        };
        assert_eq!(has(&r), b == "gain");
        next_window(&mut r, &mut t, |w| *w == Window::Prepare);
        assert_eq!(has(&r), b == "lose");
    } else {
        let enemy = format!("society:p{foe}");
        let payment = act(&source, "expose", Some(&enemy));
        reject(
            &mut r,
            &mut t,
            0,
            act(&source, "expose", Some("society:p0")),
        );
        if b == "short" {
            reject(&mut r, &mut t, 0, payment);
        } else {
            apply_game(&mut r, &mut t, 0, payment);
            until(&mut r, &mut t, "exhaustCost");
            assert_eq!(r.pending.as_ref().unwrap().choice.options.len(), 3);
            choose(&mut r, &mut t, voters.clone());
            assert!(voters.iter().all(|id| see(&r, id).unwrap().exhausted));
            finish(&mut r, &mut t, false, None);
            assert_eq!(r.players[foe].society_zone.exposure, 1);
        }
    }
    (r, t)
}

fn dispel(mut g: Game, b: &str) -> Tape {
    let foe = g.capacity() - 1;
    let spell = held(&mut g, "LC08", 0);
    let monks = (0..3)
        .map(|_| field(&mut g, "JC070", 0, 1))
        .collect::<Vec<_>>();
    let angel = field(&mut g, "JC081", foe, 0);
    let target = field(&mut g, "CQ35", foe, 0);
    let remove = held(&mut g, "LC08", foe);
    fund(&mut g, foe, "LC08", 3);
    field(&mut g, "JC076", foe, 1);
    fund(&mut g, 0, "LC08", 3);
    let n = match b {
        "zero" => 0,
        "two" => 2,
        _ => 3,
    };
    for c in g.players[0].assets.iter_mut().take(n) {
        c.exhausted = true;
    }
    let (mut r, mut t) = initial(g);
    reject(&mut r, &mut t, 0, command("play", &spell, Some(&angel)));
    reject(&mut r, &mut t, 0, command("play", &spell, Some(&monks[0])));
    apply_game(&mut r, &mut t, 0, command("play", &spell, Some(&target)));
    until(&mut r, &mut t, "exhaustCost");
    assert_eq!(r.pending.as_ref().unwrap().choice.min, Some(n));
    assert_eq!(r.pending.as_ref().unwrap().choice.options.len(), 3);
    choose(&mut r, &mut t, monks[..n].to_vec());
    assert!(r.players[0].assets.iter().all(|c| c.exhausted));
    assert_eq!(
        monks
            .iter()
            .filter(|id| see(&r, id).unwrap().exhausted)
            .count(),
        n
    );
    if b == "invalidated" {
        priority(&mut r, &mut t, foe);
        apply_game(
            &mut r,
            &mut t,
            foe,
            Action {
                cost_selected: Some(vec![]),
                ..command("play", &remove, Some(&target))
            },
        );
    }
    finish(&mut r, &mut t, true, None);
    assert!(see(&r, &target).is_none());
    assert_eq!(
        r.players[foe]
            .graveyard
            .iter()
            .filter(|c| c.definition == "CQ35")
            .count(),
        1
    );
    (r, t)
}

fn cross(mut g: Game, b: &str) -> Tape {
    let foe = g.capacity() - 1;
    let def = match b {
        "ordinary" => "JC125",
        "deferred" => "XG25",
        _ => "JC070",
    };
    let target = field(&mut g, def, foe, 0);
    g.regions[0].cards.last_mut().unwrap().controller = 0;
    let charm = held(&mut g, "LC09", 0);
    let kill = held(&mut g, if b == "deferred" { "LC08" } else { "JC091" }, 0);
    let disarm = held(&mut g, "JC005", foe);
    fund(&mut g, foe, "JC005", 4);
    fund(&mut g, 0, "LC09", 1);
    fund(&mut g, 0, "JC091", 4);
    let (mut r, mut t) = initial(g);
    apply_game(&mut r, &mut t, 0, command("play", &charm, Some(&target)));
    assert_eq!(
        r.players[0].assets.iter().filter(|c| c.exhausted).count(),
        if matches!(b, "ordinary" | "deferred") {
            2
        } else {
            0
        }
    );
    finish(&mut r, &mut t, false, None);
    let cross = r.attachments.last().unwrap().card.id.clone();
    priority(&mut r, &mut t, 0);
    apply_game(
        &mut r,
        &mut t,
        0,
        Action {
            cost_selected: (b == "deferred").then(Vec::new),
            ..command("play", &kill, Some(&target))
        },
    );
    until(&mut r, &mut t, "trigger");
    assert!(r.awaiting_collection.contains(&cross));
    pick(
        &mut r,
        &mut t,
        "trigger",
        if b == "skip" { "" } else { "accept" },
    );
    if b == "removed" {
        priority(&mut r, &mut t, foe);
        apply_game(&mut r, &mut t, foe, command("play", &disarm, Some(&cross)));
    } else if b != "skip" {
        pick(
            &mut r,
            &mut t,
            "sacrifice",
            if b == "decline" { "" } else { "sacrifice" },
        );
    }
    finish(&mut r, &mut t, true, None);
    assert!(r.awaiting_collection.is_empty());
    assert!(r.players[0]
        .graveyard
        .iter()
        .any(|c| c.definition == "LC09"));
    let back = r.regions[0].cards.iter().find(|c| c.definition == def);
    if matches!(b, "skip" | "decline" | "removed") {
        assert!(back.is_none());
    } else {
        let back = back.unwrap();
        assert_eq!(back.controller, foe);
        assert!(back.exhausted);
        assert_ne!(back.id, target);
    }
    (r, t)
}
