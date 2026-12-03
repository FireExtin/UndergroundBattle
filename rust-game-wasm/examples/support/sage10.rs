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
        ],
    ),
    ("LC27", &["wound"]),
    ("JC115", &["spend", "expire", "step"]),
    ("DQBQ07", &["win", "decline", "eliminated"]),
    ("DQWM002", &["win", "decline", "eliminated"]),
    ("JC120", &["win", "decline", "other"]),
    ("JC121", &["attach", "decline", "twoSources", "hostLeaves"]),
    ("LC05", &["holy", "foreign", "none"]),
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
        "JC077" | "LC27" | "JC121" | "LC07" => damage(g, id, b),
        "DQBQ07" | "DQWM002" | "JC120" => region(g, id, b),
        "JC115" => credit(g, b),
        "LC05" => deacon(g, b),
        "XG44" => barricade(g, b),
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
        fund(&mut g, if b == "holy" { 0 } else { other }, "JC077", 1);
    }
    let (mut r, mut t) = initial(g);
    apply_game(&mut r, &mut t, 0, deploy(&source, Some(0)));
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
