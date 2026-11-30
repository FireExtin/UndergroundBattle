use super::{
    dreamwalker::{attach, command, next_window, pick, see},
    next20::{choose, deck, field, fund, grave, held, initial, pass, reject, settle, until},
    *,
};
use hegemony_server::model::SealedCard;

const CASES: &[(&str, &[&str])] = &[
    ("WM075", &["host", "ordinary"]),
    ("XG34", &["ten", "zero", "short"]),
    ("WM089", &["play", "rumor"]),
    ("WM072", &["two", "zero"]),
    ("WM073", &["eyes", "moon-rumor", "sun-discard"]),
    ("XG29", &["nightmare", "ordinary", "lost"]),
    ("XG31", &["play", "reveal", "wound", "retreat", "bottom"]),
    ("DQWM004", &["entry", "shuffle", "release"]),
    ("WM080", &["slow", "seal", "prepare"]),
    ("WM081", &["grave", "wells", "empty"]),
    ("WM098", &["hand", "mill", "ordering", "lost", "leave"]),
    ("WM068", &["sealed", "dusk", "dream", "plain", "limit"]),
    ("WM074", &["entry", "top", "bottom"]),
    ("XG30", &["observed", "ally", "shown", "decline", "second"]),
    ("XG32", &["revival", "decline", "tapped", "enemy", "cap"]),
    (
        "WM071",
        &[
            "hand", "seal", "hidden", "no-match", "grave", "sealed", "moon", "sun",
        ],
    ),
    ("MSWM04", &["find"]),
    ("XG33", &["higher", "equal", "loss"]),
    ("XG35", &["host", "no-moon", "region-gone"]),
    ("WM070", &["entry", "paid-move"]),
];

pub(super) fn record(writer: &mut FixtureWriter) {
    for mode in ["duel", "teams"] {
        for &(id, branches) in CASES {
            for branch in branches {
                writer.push(case(id, branch, mode));
            }
        }
    }
}

fn activate(source: &str, key: &str, target: Option<&str>) -> Action {
    Action {
        ability_id: Some(key.into()),
        ..command("activate", source, target)
    }
}

fn seal(g: &mut Game, id: &str, owner: usize, host: &str) -> String {
    let card = g.make_card(id, owner);
    let instance = card.id.clone();
    g.sealed_cards.push(SealedCard {
        card,
        host_id: host.into(),
    });
    instance
}

fn case(id: &str, branch: &str, mode: &str) -> Value {
    let seed = if mode == "duel" {
        u64::MAX
    } else {
        9007199254740993
    };
    let mut g = prepared_game(mode, "102938475610293847561032", seed);
    let enemy = g.players.len() / 2;
    for s in 0..g.players.len() {
        deck(&mut g, s, &["JC125"; 8]);
    }
    let (mut r, mut t) = match id {
        "WM075" => {
            fund(&mut g, 0, "JZ62", 1);
            let host = field(
                &mut g,
                if branch == "host" { "JZ65" } else { "JC125" },
                enemy,
                0,
            );
            let old = g.current_icons(see(&g, &host).unwrap(), 0);
            seal(&mut g, "JC125", 0, &host);
            let src = held(&mut g, id, 0);
            let (mut r, mut t) = initial(g);
            apply_game(&mut r, &mut t, 0, command("play", &src, Some(&host)));
            settle(&mut r, &mut t);
            assert_eq!(
                r.current_icons(see(&r, &host).unwrap(), 0).investigation,
                old.investigation + u32::from(branch == "host")
            );
            (r, t)
        }
        "XG34" => {
            fund(&mut g, 0, "JZ62", 8);
            let mut defs = vec!["WM069", "JZ58", "JC125"];
            if branch != "short" {
                defs.extend(["JC125"; 7]);
                defs.push("JZ58");
            }
            let ids = deck(&mut g, 0, &defs);
            let src = held(&mut g, id, 0);
            if branch == "zero" {
                g.players[0].society_zone.exposure = 1;
            }
            let (mut r, mut t) = initial(g);
            reject(
                &mut r,
                &mut t,
                0,
                Action {
                    region: Some(0),
                    ..command("conceal", &src, None)
                },
            );
            if branch == "zero" {
                reject(&mut r, &mut t, 0, command("asset", &src, None));
            }
            apply_game(&mut r, &mut t, 0, command("play", &src, None));
            until(&mut r, &mut t, "search");
            let hits: Vec<_> = r
                .pending
                .as_ref()
                .unwrap()
                .choice
                .options
                .iter()
                .map(|o| o.id.clone())
                .collect();
            assert_eq!(hits, &ids[..2]);
            for s in 1..r.players.len() {
                assert!(r.game.view(s).pending_choice.is_none());
            }
            let picks = if branch == "zero" { vec![] } else { hits };
            choose(&mut r, &mut t, picks.clone());
            assert_eq!(r.players[0].hand.len(), picks.len());
            (r, t)
        }
        "WM089" if branch == "play" => {
            let src = held(&mut g, id, 0);
            let (mut r, mut t) = initial(g);
            reject(&mut r, &mut t, 0, command("play", &src, None));
            reject(&mut r, &mut t, 0, command("asset", &src, None));
            (r, t)
        }
        "WM089" => {
            let src = held(&mut g, id, 0);
            let host = field(&mut g, "JC125", 0, 1);
            g.regions[0].card = g.make_card("DQBQ04", 0);
            g.regions[0].influence[0] = catalog::card("DQBQ04").threshold.unwrap() - 1;
            field(&mut g, "JC002", 0, 0);
            g.window = Some(Window::Before(0, 2));
            let (mut r, mut t) = initial(g);
            pick(&mut r, &mut t, "trigger", "accept");
            pick(&mut r, &mut t, "discard", &src);
            pick(&mut r, &mut t, "rumor", &host);
            assert!(r
                .sealed_cards
                .iter()
                .any(|s| s.card.definition == id && s.host_id == host));
            (r, t)
        }
        "WM072" => {
            let n = if branch == "two" { 2 } else { 0 };
            g.regions[0].influence = [0, n];
            let src = held(&mut g, id, 0);
            fund(&mut g, 0, "JZ62", 3);
            let (mut r, mut t) = initial(g);
            apply_game(
                &mut r,
                &mut t,
                0,
                Action {
                    region: Some(0),
                    ..command("play", &src, None)
                },
            );
            settle(&mut r, &mut t);
            assert_eq!(r.regions[0].influence, [n, 0]);
            (r, t)
        }
        "WM073" if branch != "eyes" => {
            fund(&mut g, 0, "JC070", 3);
            let src = held(&mut g, "JC130", 0);
            let card = held(&mut g, id, 0);
            let host = field(&mut g, "JC032", enemy, 0);
            g.players[0].society_zone.secrecy = u32::from(branch == "moon-rumor");
            let (mut r, mut t) = initial(g);
            apply_game(&mut r, &mut t, 0, command("play", &src, None));
            pick(&mut r, &mut t, "discard", &card);
            if branch == "moon-rumor" {
                pick(&mut r, &mut t, "rumor", &host);
            }
            settle(&mut r, &mut t);
            assert_eq!(
                r.sealed_cards.iter().any(|s| s.card.definition == id),
                branch == "moon-rumor"
            );
            assert_eq!(
                r.players[0].graveyard.iter().any(|c| c.definition == id),
                branch == "sun-discard"
            );
            (r, t)
        }
        "WM073" => {
            let mine = field(&mut g, "JC032", 0, 0);
            field(&mut g, "JC094", enemy, 1);
            let no_eye = field(&mut g, "JC125", enemy, 2);
            let src = held(&mut g, id, 0);
            fund(&mut g, 0, "JZ62", 4);
            let (mut r, mut t) = initial(g);
            apply_game(&mut r, &mut t, 0, command("play", &src, None));
            settle(&mut r, &mut t);
            assert_eq!(see(&r, &mine).unwrap().wounds, 2);
            assert_eq!(see(&r, &no_eye).unwrap().wounds, 0);
            assert!(r.players[enemy]
                .graveyard
                .iter()
                .any(|c| c.definition == "JC094"));
            (r, t)
        }
        "XG29" => {
            let src = field(&mut g, id, 0, 0);
            let target = field(&mut g, "JC032", enemy, 1);
            let card = seal(
                &mut g,
                if branch == "ordinary" {
                    "JC125"
                } else {
                    "JZ58"
                },
                enemy,
                &src,
            );
            fund(&mut g, 0, "JZ62", 2);
            let response = held(&mut g, "JC063", enemy);
            fund(&mut g, enemy, "JC063", 3);
            let (mut r, mut t) = initial(g);
            let action = Action {
                selected: Some(vec![card.clone(), target.clone()]),
                ..activate(&src, "transfer", None)
            };
            assert!(r.legal_actions(0).iter().any(|a| a.action == action));
            apply_game(&mut r, &mut t, 0, action);
            if branch == "lost" {
                while r.priority_team != r.team(enemy) {
                    pass(&mut r, &mut t);
                }
                apply_game(
                    &mut r,
                    &mut t,
                    enemy,
                    Action {
                        option: Some("hide".into()),
                        ..command("play", &response, Some(&target))
                    },
                );
            }
            settle(&mut r, &mut t);
            let moved = r.sealed_cards.iter().find(|s| s.card.id == card).unwrap();
            assert_eq!(moved.card.owner, enemy);
            assert_eq!(
                moved.host_id,
                if branch == "lost" {
                    src
                } else {
                    target.clone()
                }
            );
            if branch != "lost" {
                assert_eq!(
                    see(&r, &target).unwrap().wounds,
                    u32::from(branch == "nightmare")
                );
            }
            (r, t)
        }
        "XG31" if matches!(branch, "retreat" | "bottom") => {
            let original = winning_layout(&mut g, "DQJC108");
            let c = field(&mut g, id, 0, 0);
            g.regions[0]
                .cards
                .iter_mut()
                .find(|s| s.id == c)
                .unwrap()
                .exhausted = true;
            g.players[0].society_zone.secrecy = u32::from(branch == "retreat");
            let (mut r, mut t) = initial(g);
            while r.regions[0].card.id == original {
                advance(&mut r, &mut t);
            }
            let dest = if branch == "retreat" {
                &r.players[0].hand
            } else {
                &r.players[0].deck
            };
            assert!(dest.iter().any(|c| c.definition == id));
            (r, t)
        }
        "XG31" => {
            for s in enemy..g.players.len() {
                field(&mut g, "JC094", s, 0);
            }
            let target = field(&mut g, "JC032", enemy, 2);
            let count = 6 - (g.players.len() - enemy) - 1;
            fund(&mut g, 0, "JZ62", count);
            let action = match branch {
                "play" => command("deploy", &held(&mut g, id, 0), None),
                "reveal" => {
                    let src = field(&mut g, id, 0, 1);
                    g.regions[1].cards.last_mut().unwrap().face_down = true;
                    command("reveal", &src, None)
                }
                _ => activate(&field(&mut g, id, 0, 1), "wound", Some(&target)),
            };
            let (mut r, mut t) = initial(g);
            apply_game(&mut r, &mut t, 0, action);
            settle(&mut r, &mut t);
            if branch == "wound" {
                assert_eq!(see(&r, &target).unwrap().wounds, 1);
            } else {
                assert!(r.players[0].assets.iter().all(|c| c.exhausted));
            }
            (r, t)
        }
        "DQWM004" => lake(g, branch),
        "WM080" | "WM081" | "WM074" => local(g, id, branch, enemy),
        "WM098" => well(g, branch, enemy),
        "WM068" | "WM070" => walkers(g, id, branch),
        "WM071" | "MSWM04" => matron(g, id, branch, enemy),
        "XG30" | "XG33" => contest(g, id, branch, enemy),
        "XG32" | "XG35" => spells(g, id, branch, enemy),
        _ => panic!("{id}"),
    };
    if r.status == "playing" {
        settle(&mut r, &mut t);
    }
    json!({"name":format!("p3b04-{id}-{branch}-{mode}"),"seed":seed.to_string(),"steps":t,"syntheticInitialLayout":true})
}

#[cfg(test)]
macro_rules! card_tests {
    ($($name:ident => $id:literal),*) => {$(
        #[test]
        fn $name() {
            for branch in CASES.iter().find(|(id, _)| *id == $id).unwrap().1 {
                for mode in ["duel", "teams"] {
                    eprintln!("{} {branch} {mode}", $id);
                    case($id, branch, mode);
                }
            }
        }
    )*}
}
#[cfg(test)]
card_tests!(lake_cases=>"DQWM004", mia_cases=>"WM080", ghost_cases=>"WM081", well_cases=>"WM098",
    mage_cases=>"WM068", garden_cases=>"WM074", george_cases=>"XG30", touch_cases=>"XG32",
    matron_cases=>"WM071", society_cases=>"MSWM04", torment_cases=>"XG33", pain_cases=>"XG35", siren_cases=>"WM070");

#[test]
fn batch_four_commands() {
    for &(id, branches) in &CASES[..7] {
        for branch in branches {
            for mode in ["duel", "teams"] {
                eprintln!("{id} {branch} {mode}");
                case(id, branch, mode);
            }
        }
    }
}
type Tape = (RoomEnvelope, Vec<Value>);

pub(super) fn advance(r: &mut RoomEnvelope, t: &mut Vec<Value>) {
    if r.pending.is_some() {
        let (seat, a) = pick_choice(&r.game);
        apply_game(r, t, seat, a);
    } else {
        pass(r, t);
    }
}

pub(super) fn winning_layout(g: &mut Game, id: &str) -> String {
    g.regions[0].card = g.make_card(id, 0);
    g.regions[0].influence[0] = catalog::card(id).threshold.unwrap() - 1;
    field(g, "JC002", 0, 0);
    g.window = Some(Window::Before(0, 2));
    g.regions[0].card.id.clone()
}

fn lake(mut g: Game, branch: &str) -> Tape {
    let entry = branch == "entry";
    let original = winning_layout(&mut g, if entry { "DQJC108" } else { "DQWM004" });
    if entry {
        let c = g.make_card("DQWM004", 0);
        g.world.insert(0, c);
        g.players.last_mut().unwrap().deck.clear();
    } else {
        for s in 0..g.players.len() {
            seal(&mut g, "JZ58", s, &original);
        }
    }
    let (mut r, mut t) = initial(g);
    while r.regions[0].card.id == original {
        advance(&mut r, &mut t);
    }
    if entry {
        settle(&mut r, &mut t);
        for s in 0..r.players.len() {
            let n = r
                .sealed_cards
                .iter()
                .filter(|c| c.card.owner == s && c.host_id == r.regions[0].card.id)
                .count();
            assert_eq!(n, usize::from(s != r.players.len() - 1));
        }
    } else {
        pick(
            &mut r,
            &mut t,
            "trigger",
            if branch == "shuffle" { "accept" } else { "" },
        );
        settle(&mut r, &mut t);
        for p in &r.players {
            let zone = if branch == "shuffle" {
                &p.deck
            } else {
                &p.hand
            };
            assert!(zone
                .iter()
                .any(|c| c.definition == "JZ58" && c.owner == p.seat));
        }
    }
    (r, t)
}

fn local(mut g: Game, id: &str, branch: &str, enemy: usize) -> Tape {
    let site = g.regions[0].card.id.clone();
    let target = field(&mut g, "JC032", enemy, 0);
    let wrong = field(&mut g, "JC125", enemy, 1);
    let (src, a) = match (id, branch) {
        ("WM080", "slow") => {
            fund(&mut g, 0, "JC125", 3);
            let src = held(&mut g, id, 0);
            (
                src.clone(),
                Action {
                    region: Some(0),
                    ..command("deploy", &src, None)
                },
            )
        }
        ("WM080", "prepare") => {
            let src = field(&mut g, id, 0, 0);
            seal(&mut g, "JC125", enemy, &src);
            g.window = Some(Window::End);
            let (mut r, mut t) = initial(g);
            pick(&mut r, &mut t, "jc035-preparation-order", &src);
            settle(&mut r, &mut t);
            assert_eq!(see(&r, &src).unwrap().wounds, 1);
            return (r, t);
        }
        ("WM080", _) => {
            let src = field(&mut g, id, 0, 0);
            (src.clone(), activate(&src, "seal", Some(&target)))
        }
        ("WM081", "grave") => {
            let well = attach(&mut g, "WM098", &site, 0);
            let src = grave(&mut g, id, 0);
            fund(&mut g, 0, "JC125", 2);
            (
                src.clone(),
                Action {
                    cost_selected: Some(vec![well]),
                    ..activate(&src, "rise", None)
                },
            )
        }
        ("WM081", _) => {
            let src = field(&mut g, id, 0, 0);
            for s in [0, 0, enemy] {
                let well = attach(&mut g, "WM098", &site, s);
                if s == enemy || branch == "wells" {
                    seal(&mut g, "JC125", s, &well);
                }
            }
            (src.clone(), activate(&src, "wound", Some(&target)))
        }
        (_, "entry") => {
            attach(&mut g, id, &site, enemy);
            let c = held(&mut g, "JC125", 0);
            (
                c.clone(),
                Action {
                    region: Some(0),
                    ..command("deploy", &c, None)
                },
            )
        }
        _ => {
            let src = attach(&mut g, id, &site, 0);
            fund(&mut g, 0, "JC125", 1);
            (src.clone(), activate(&src, "forecast", None))
        }
    };
    let (mut r, mut t) = initial(g);
    if branch == "seal" {
        reject(&mut r, &mut t, 0, activate(&src, "seal", Some(&wrong)));
    }
    apply_game(&mut r, &mut t, 0, a);
    if branch == "top" || branch == "bottom" {
        until(&mut r, &mut t, "investigation");
        let p = r.pending.as_ref().unwrap();
        let peek = r.players[0].deck[0].id.clone();
        assert_eq!(r.players[0].society_zone.exposure, 0);
        for s in 1..r.players.len() {
            assert!(r.game.view(s).pending_choice.is_none());
        }
        let to_top = branch == "top";
        let action = Action {
            choice_id: Some(p.choice.id.clone()),
            top: Some(if to_top { vec![peek.clone()] } else { vec![] }),
            bottom: Some(if to_top { vec![] } else { vec![peek.clone()] }),
            ..Action::new("choose")
        };
        apply_game(&mut r, &mut t, 0, action);
        let d = &r.players[0].deck;
        assert_eq!(
            if to_top {
                &d[0].id
            } else {
                &d.last().unwrap().id
            },
            &peek
        );
        assert_eq!(r.players[0].society_zone.exposure, 1);
    }
    settle(&mut r, &mut t);
    match branch {
        "slow" | "entry" => assert!(r.regions[0].cards.last().unwrap().exhausted),
        "seal" => assert!(r
            .sealed_cards
            .iter()
            .any(|s| s.card.definition == "JC032" && s.host_id == src)),
        "grave" => {
            assert!(r.regions[0].cards.iter().any(|c| c.definition == id));
            assert!(r.attachments[0].card.exhausted);
        }
        "wells" | "empty" => assert_eq!(
            see(&r, &target).unwrap().wounds,
            if branch == "wells" { 2 } else { 0 }
        ),
        _ => {}
    }
    (r, t)
}

fn well(mut g: Game, branch: &str, enemy: usize) -> Tape {
    let site = g.regions[1].card.id.clone();
    let well = attach(&mut g, "WM098", &site, enemy);
    if branch == "leave" {
        let mine = seal(&mut g, "JZ58", 0, &well);
        seal(&mut g, "JC003", enemy, &well);
        let src = held(&mut g, "WM084", enemy);
        fund(&mut g, enemy, "JC125", 1);
        g.window = Some(Window::Action(1));
        g.active_team = 1;
        g.priority_team = 1;
        let (mut r, mut t) = initial(g);
        apply_game(&mut r, &mut t, enemy, command("play", &src, None));
        pick(&mut r, &mut t, "seatModes", "0");
        pick(&mut r, &mut t, "seatSelection", &well);
        settle(&mut r, &mut t);
        assert!(r.players[0]
            .deck
            .iter()
            .any(|c| c.definition == "JZ58" && c.id != mine));
        assert!(r.players[enemy]
            .hand
            .iter()
            .any(|c| c.definition == "JC003"));
        return (r, t);
    }
    let response = if branch == "lost" {
        fund(&mut g, 0, "JC005", 4);
        Some(held(&mut g, "JC005", 0))
    } else {
        None
    };
    let second = if branch == "ordering" {
        Some(attach(&mut g, "WM098", &site, enemy))
    } else {
        None
    };
    let (mut r, mut t) = if branch == "mill" {
        let src = held(&mut g, "JZ49", enemy);
        deck(&mut g, 0, &["WM089", "JC125", "JC125"]);
        fund(&mut g, enemy, "JC091", 2);
        g.window = Some(Window::Action(1));
        g.active_team = 1;
        g.priority_team = 1;
        let (mut r, mut t) = initial(g);
        apply_game(
            &mut r,
            &mut t,
            enemy,
            Action {
                region: Some(0),
                ..command("deploy", &src, None)
            },
        );
        pick(&mut r, &mut t, "trigger", "p0");
        (r, t)
    } else {
        let src = held(&mut g, "JC130", 0);
        let card = held(&mut g, "WM089", 0);
        fund(&mut g, 0, "JC070", 5);
        let (mut r, mut t) = initial(g);
        apply_game(&mut r, &mut t, 0, command("play", &src, None));
        pick(&mut r, &mut t, "discard", &card);
        (r, t)
    };
    if let Some(response) = response {
        while r.priority_team != 0 {
            pass(&mut r, &mut t);
        }
        apply_game(&mut r, &mut t, 0, command("play", &response, Some(&well)));
        settle(&mut r, &mut t);
        assert!(r.players[0]
            .graveyard
            .iter()
            .any(|c| c.definition == "WM089"));
        assert!(!r.sealed_cards.iter().any(|s| s.card.definition == "WM089"));
        return (r, t);
    }
    if second.is_some() {
        until(&mut r, &mut t, "batch3-entry-order");
        let selected = r
            .pending
            .as_ref()
            .unwrap()
            .choice
            .options
            .iter()
            .find(|o| o.id.starts_with(&well))
            .unwrap()
            .id
            .clone();
        choose(&mut r, &mut t, vec![selected]);
    }
    settle(&mut r, &mut t);
    let expected = second.unwrap_or(well);
    assert!(r
        .sealed_cards
        .iter()
        .any(|s| s.card.definition == "WM089" && s.host_id == expected));
    (r, t)
}

fn walkers(mut g: Game, id: &str, branch: &str) -> Tape {
    let site = g.regions[0].card.id.clone();
    if id == "WM068" {
        let src = field(&mut g, id, 0, 0);
        if branch == "limit" {
            fund(&mut g, 0, "JZ62", 4);
            let sources: Vec<_> = (0..4).map(|_| field(&mut g, "JC108", 0, 2)).collect();
            let (mut r, mut t) = initial(g);
            for (n, s) in sources.iter().enumerate() {
                apply_game(&mut r, &mut t, 0, activate(s, "seal-top", Some(&src)));
                if n < 3 {
                    pick(&mut r, &mut t, "trigger", "accept");
                } else {
                    while !r.stack.is_empty() {
                        pass(&mut r, &mut t);
                    }
                    assert!(r.pending.is_none());
                }
                settle(&mut r, &mut t);
                assert_eq!(r.regions[0].influence[0], (n + 1).min(3) as u32);
            }
            return (r, t);
        }
        match branch {
            "sealed" => {
                seal(&mut g, "JC125", 0, &src);
            }
            "dusk" => {
                attach(&mut g, "TK002", &site, 0);
            }
            "dream" => {
                field(&mut g, "JZ62", 0, 0);
            }
            _ => {}
        }
        let (mut r, mut t) = initial(g);
        assert_eq!(
            r.spirit_protected(see(&r, &src).unwrap()),
            branch != "plain"
        );
        if branch == "plain" {
            next_window(&mut r, &mut t, |w| matches!(w, Window::Before(0, 0)));
        } else {
            pick(&mut r, &mut t, "trigger", "region:1");
            settle(&mut r, &mut t);
        }
        assert!(r.regions[usize::from(branch != "plain")]
            .cards
            .iter()
            .any(|c| c.id == src));
        return (r, t);
    }
    g.first_team = usize::from(branch == "paid-move");
    let targets: Vec<_> = (0..g.regions.len())
        .map(|i| field(&mut g, "JC007", 0, i))
        .collect();
    fund(&mut g, 0, "JZ62", 5);
    let paid = branch == "paid-move";
    let src = if paid {
        field(&mut g, id, 0, 0)
    } else {
        held(&mut g, id, 0)
    };
    let human = held(&mut g, "JC125", 0);
    let other = held(&mut g, "JZ58", 0);
    let (mut r, mut t) = initial(g);
    if paid {
        let cost = |c: String| Action {
            cost_selected: Some(vec![c]),
            ..activate(&src, "move", None)
        };
        reject(&mut r, &mut t, 0, cost(other));
        apply_game(&mut r, &mut t, 0, cost(human));
        settle(&mut r, &mut t);
        assert!(r
            .sealed_cards
            .iter()
            .any(|s| s.host_id == src && s.card.definition == "JC125"));
        pick(&mut r, &mut t, "trigger", "region:1");
    } else {
        apply_game(&mut r, &mut t, 0, command("deploy", &src, None));
    }
    until(&mut r, &mut t, "trigger");
    let i = r
        .regions
        .iter()
        .position(|s| s.cards.iter().any(|c| c.definition == id))
        .unwrap();
    let original = r.regions[i]
        .cards
        .iter()
        .find(|c| c.definition == id)
        .unwrap()
        .id
        .clone();
    let old = r.current_icons(see(&r, &targets[i]).unwrap(), i).influence;
    choose(&mut r, &mut t, vec![targets[i].clone()]);
    settle(&mut r, &mut t);
    assert_eq!(
        r.current_icons(see(&r, &targets[i]).unwrap(), i).influence,
        0
    );
    assert_eq!(
        r.current_icons(see(&r, &original).unwrap(), i).influence,
        old
    );
    (r, t)
}

fn matron(mut g: Game, id: &str, branch: &str, enemy: usize) -> Tape {
    if id == "MSWM04" {
        let c = g.make_card(id, 0);
        let src = c.id.clone();
        g.players[0].society_zone.card = Some(c);
        g.players[0].society_zone.revival = 1;
        let hit = deck(&mut g, 0, &["JC125", "WM071"])[1].clone();
        let (mut r, mut t) = initial(g);
        apply_game(&mut r, &mut t, 0, activate(&src, "search", None));
        pick(&mut r, &mut t, "search", &hit);
        assert!(r.players[0].hand.iter().any(|c| c.definition == "WM071"));
        assert_eq!(r.players[0].society_zone.revival, 0);
        return (r, t);
    }
    if branch == "grave" || branch == "sealed" {
        let (src, a, discard) = if branch == "grave" {
            fund(&mut g, 0, "JC070", 3);
            let c = held(&mut g, id, 0);
            let s = held(&mut g, "JC130", 0);
            (c, command("play", &s, None), true)
        } else {
            let s = field(&mut g, "JC108", 0, 1);
            let host = field(&mut g, "WM068", 0, 0);
            fund(&mut g, 0, "JC125", 1);
            deck(&mut g, 0, &[id, "JC125"]);
            (host.clone(), activate(&s, "seal-top", Some(&host)), false)
        };
        let (mut r, mut t) = initial(g);
        apply_game(&mut r, &mut t, 0, a);
        if discard {
            pick(&mut r, &mut t, "discard", &src);
        } else {
            pick(&mut r, &mut t, "trigger", "accept");
        }
        settle(&mut r, &mut t);
        assert!(r.players[0].deck.iter().any(|c| c.definition == id));
        assert!(!r.players[0].graveyard.iter().any(|c| c.definition == id));
        assert!(!r.sealed_cards.iter().any(|c| c.card.definition == id));
        return (r, t);
    }
    let src = field(&mut g, id, 0, 0);
    if matches!(branch, "moon" | "sun") {
        if branch == "moon" {
            g.players[0].society_zone.secrecy = 1;
        } else {
            g.players[0].society_zone.exposure = 1;
        }
        let (mut r, mut t) = initial(g);
        if branch == "moon" {
            pick(&mut r, &mut t, "trigger", "region:1");
            settle(&mut r, &mut t);
        } else {
            next_window(&mut r, &mut t, |w| matches!(w, Window::Before(0, 0)));
        }
        assert!(r.regions[usize::from(branch == "moon")]
            .cards
            .iter()
            .any(|c| c.id == src));
        return (r, t);
    }
    let host = field(&mut g, "JC032", enemy, 1);
    let deckids = deck(
        &mut g,
        0,
        if branch == "no-match" {
            &["JC125", "JC125", "JC125"]
        } else {
            &["JC125", "JZ58", "JZ62"]
        },
    );
    g.window = Some(Window::After(g.regions.len() - 1, 2));
    let (mut r, mut t) = initial(g);
    pick(
        &mut r,
        &mut t,
        "trigger",
        if branch == "seal" {
            "withHost"
        } else {
            "withoutHost"
        },
    );
    if branch == "seal" {
        pick(&mut r, &mut t, "trigger", &host);
    }
    if branch == "no-match" {
        settle(&mut r, &mut t);
        assert!(r.players[0].hand.is_empty());
        return (r, t);
    }
    pick(&mut r, &mut t, "search", &deckids[2]);
    until(&mut r, &mut t, "searchPlacement");
    for s in 1..r.players.len() {
        assert!(r.game.view(s).pending_choice.is_none());
    }
    choose(&mut r, &mut t, vec![branch.into()]);
    match branch {
        "hand" => assert!(r.players[0].hand.iter().any(|c| c.definition == "JZ62")),
        "hidden" => assert!(r.regions[0]
            .cards
            .iter()
            .any(|c| c.definition == "JZ62" && c.face_down)),
        "seal" => assert!(r
            .sealed_cards
            .iter()
            .any(|s| s.card.definition == "JZ62" && s.host_id == host)),
        _ => {}
    }
    (r, t)
}

fn contest(mut g: Game, id: &str, branch: &str, enemy: usize) -> Tape {
    if id == "XG30" && matches!(branch, "observed" | "ally") {
        field(&mut g, id, 0, 0);
        let src = field(&mut g, "JC108", 0, 0);
        fund(&mut g, 0, "JZ62", 1);
        let target = field(
            &mut g,
            "JC032",
            if branch == "observed" {
                enemy
            } else {
                enemy - 1
            },
            1,
        );
        let (mut r, mut t) = initial(g);
        apply_game(&mut r, &mut t, 0, activate(&src, "seal-top", Some(&target)));
        if branch == "observed" {
            pick(&mut r, &mut t, "trigger", "accept");
        }
        settle(&mut r, &mut t);
        assert_eq!(see(&r, &target).unwrap().exhausted, branch == "observed");
        return (r, t);
    }
    let george = id == "XG30";
    let target = field(&mut g, "JC032", enemy, 1);
    let own = field(&mut g, "JC094", 0, 1);
    g.regions[1].cards.last_mut().unwrap().wounds = 1;
    if george {
        field(&mut g, "XG30", 0, 0);
    } else {
        g.players[0].society_zone.secrecy = 2;
        if branch == "equal" {
            g.players.last_mut().unwrap().society_zone.secrecy = 2;
        }
        if enemy == 2 {
            g.players[1].society_zone.secrecy = 3;
        }
    }
    for s in 0..g.players.len() {
        deck(
            &mut g,
            s,
            if s == if branch == "loss" { enemy } else { 0 } {
                &["WM089", "WM089", "JC125"]
            } else {
                &["JC125"; 3]
            },
        );
    }
    fund(&mut g, 0, "JZ62", 4);
    let spells: Vec<_> = (0..if branch == "second" { 2 } else { 1 })
        .map(|_| held(&mut g, "XG33", 0))
        .collect();
    let (mut r, mut t) = initial(g);
    for (n, src) in spells.iter().enumerate() {
        apply_game(
            &mut r,
            &mut t,
            0,
            command("play", src, Some(&format!("p{enemy}"))),
        );
        until(&mut r, &mut t, "seatSelection");
        assert_eq!(
            r.pending.as_ref().unwrap().choice.player_id,
            format!("p{enemy}")
        );
        choose(&mut r, &mut t, vec![target.clone()]);
        for _ in 0..r.players.len() {
            until(&mut r, &mut t, "mystic-commit");
            let p = &r.pending.as_ref().unwrap().choice;
            let choice = p
                .options
                .iter()
                .find(|o| o.card.as_ref().and_then(|c| c.card_id.as_deref()) == Some("WM089"))
                .unwrap_or_else(|| p.options.last().unwrap())
                .id
                .clone();
            choose(&mut r, &mut t, vec![choice]);
        }
        if george && n == 0 {
            pick(
                &mut r,
                &mut t,
                "trigger",
                if branch == "decline" { "" } else { &own },
            );
        }
        while r.mystic_contest.is_some() {
            if r.pending
                .as_ref()
                .is_some_and(|p| p.choice.kind == "mystic-reward")
            {
                choose(&mut r, &mut t, vec![]);
            } else {
                advance(&mut r, &mut t);
            }
        }
        settle(&mut r, &mut t);
        let outcome = r.mystic_history.last().unwrap();
        let shown = outcome
            .shown
            .iter()
            .find(|s| s.card.definition == "WM089")
            .unwrap();
        assert!(shown.value >= 12);
        if george {
            assert_eq!(
                r.sealed_cards
                    .iter()
                    .filter(|c| c.host_id == own && c.card.definition == "WM089")
                    .count(),
                usize::from(branch != "decline")
            );
        } else {
            assert_eq!(see(&r, &own).is_none(), branch != "equal");
            assert_eq!(see(&r, &target).is_none(), branch != "equal");
            if branch == "loss" {
                assert_eq!(outcome.winner_team, Some(1));
            }
        }
    }
    (r, t)
}

fn spells(mut g: Game, id: &str, branch: &str, enemy: usize) -> Tape {
    fund(&mut g, 0, "JZ62", 6);
    if id == "XG32" {
        let src = held(&mut g, id, 0);
        let owner = if branch == "enemy" { enemy } else { 0 };
        let target = field(&mut g, "JZ58", owner, 1);
        g.regions[1].cards.last_mut().unwrap().exhausted = branch == "tapped";
        g.players[0].society_zone.revival = if branch == "cap" { 8 } else { 0 };
        let (mut r, mut t) = initial(g);
        apply_game(&mut r, &mut t, 0, command("play", &src, Some(&target)));
        if matches!(branch, "revival" | "decline" | "cap") {
            pick(
                &mut r,
                &mut t,
                "revival",
                if branch == "decline" { "" } else { "add" },
            );
        }
        settle(&mut r, &mut t);
        assert!(see(&r, &target).unwrap().exhausted);
        assert_eq!(
            r.players[0].society_zone.revival,
            match branch {
                "revival" => 1,
                "cap" => 8,
                _ => 0,
            }
        );
        return (r, t);
    }
    let site = 1;
    let lost = branch == "region-gone";
    g.players[0].society_zone.secrecy = u32::from(branch != "no-moon");
    let hit = deck(&mut g, 0, &["JC125", "JZ58", "JC125"])[1].clone();
    if lost {
        g.regions[site].card = g.make_card("DQJC115", 0);
        g.regions[site].influence[0] = catalog::card("DQJC115").threshold.unwrap() - 1;
        field(&mut g, "BQ058", 0, 2);
        field(&mut g, "BQ046", 0, site);
        field(&mut g, "JC002", 0, site);
        g.core_zones.push(
            serde_json::from_value(json!({"owner":0,"definition":"BQ046","rest":0,"card":null}))
                .unwrap(),
        );
        g.window = Some(Window::Before(site, 2));
    }
    let original = g.regions[site].card.id.clone();
    let host = field(&mut g, "JC125", 0, site);
    seal(&mut g, "JC125", 0, &host);
    let spell = held(&mut g, "XQ45", 0);
    let attach_id = if lost {
        attach(&mut g, id, &host, 0)
    } else {
        held(&mut g, id, 0)
    };
    let (mut r, mut t) = initial(g);
    if lost {
        next_window(&mut r, &mut t, |w| matches!(w,Window::Win(i,0) if *i==site));
        pick(&mut r, &mut t, "trigger", "accept");
        while r.priority_team != 0 {
            pass(&mut r, &mut t);
        }
    } else {
        apply_game(&mut r, &mut t, 0, command("play", &attach_id, Some(&host)));
        settle(&mut r, &mut t);
    }
    apply_game(&mut r, &mut t, 0, command("play", &spell, Some(&host)));
    if lost {
        pick(&mut r, &mut t, "bq058-destination", "region:0");
        while r.regions[site].card.id == original {
            advance(&mut r, &mut t);
        }
    }
    if branch != "no-moon" {
        pick(&mut r, &mut t, "trigger", "accept");
        if !lost {
            pick(&mut r, &mut t, "search", &hit);
        }
    }
    settle(&mut r, &mut t);
    assert_eq!(
        r.regions[site].cards.iter().any(|c| c.definition == "JZ58"),
        branch == "host"
    );
    assert!(r.players[0].graveyard.iter().any(|c| c.definition == id));
    (r, t)
}
