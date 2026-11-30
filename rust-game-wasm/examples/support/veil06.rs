use super::{
    dreamwalker::{attach, command, pick, see},
    dreamwalker02::{deploy, priority, sealed},
    dreamwalker04::{advance, winning_layout},
    next20::{choose, deck, field, fund, held, initial, reject, settle, until},
    *,
};

const CASES: &[(&str, &[&str])] = &[
    ("JZ05", &["owner", "control"]),
    ("JZ01", &["pay", "decline", "already"]),
    ("JC010", &["destroy"]),
    ("DQBQ01", &["eyes"]),
    ("JZ03", &["enter", "arrival", "human", "remote"]),
    ("BQ103", &["marked", "plain"]),
    ("JC013", &["character", "attachment", "already"]),
    ("JC009", &["seal", "lost"]),
    ("DQBQ02", &["search", "miss"]),
    ("DQBQ08", &["private"]),
    ("DQBQ09", &["search", "miss"]),
    ("JC011", &["reveal", "deploy"]),
    ("JC012", &["play", "reveal", "exhaust", "loyalty"]),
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

type Tape = (RoomEnvelope, Vec<Value>);

fn act(src: &str, key: &str, target: Option<&str>) -> Action {
    Action {
        ability_id: Some(key.into()),
        ..command("activate", src, target)
    }
}

fn hidden(g: &mut Game, id: &str, seat: usize, region: usize) -> String {
    let src = field(g, id, seat, region);
    g.regions[region].cards.last_mut().unwrap().face_down = true;
    src
}

fn case(id: &str, branch: &str, mode: &str) -> Value {
    let seed = if mode == "duel" {
        u64::MAX
    } else {
        9007199254740993
    };
    let mut g = prepared_game(mode, "102938475610293847561036", seed);
    for seat in 0..g.players.len() {
        deck(&mut g, seat, &["JC125"; 8]);
    }
    let (_, steps) = match id {
        "JZ05" | "JZ01" | "JZ03" => blink_case(g, id, branch),
        "JC009" | "JC010" | "JC013" => removal(g, id, branch),
        "DQBQ01" => los_angeles(g),
        "BQ103" => wolf(g, branch),
        "DQBQ02" | "DQBQ08" | "DQBQ09" => district(g, id, branch),
        "JC011" => demosthenes(g, branch),
        "JC012" => badge(g, branch),
        _ => panic!("missing fixture {id}"),
    };
    json!({"name":format!("p3b06-{id}-{branch}-{mode}"),"seed":seed.to_string(),"steps":steps,
        "syntheticInitialLayout":true,"postInitialStateInjection":false,"effectCards":[id]})
}

fn district(mut g: Game, id: &str, branch: &str) -> Tape {
    let original = winning_layout(&mut g, id);
    for seat in 0..g.players.len() {
        let cards = if branch == "miss" && seat == 0 {
            ["JC125"; 3]
        } else {
            ["BQ011", "JC012", "JC125"]
        };
        deck(&mut g, seat, &cards);
    }
    let (mut r, mut t) = initial(g);
    while r.regions[0].card.id == original {
        advance(&mut r, &mut t);
    }
    pick(&mut r, &mut t, "trigger", "accept");
    for seat in 0..r.players.len() {
        until(&mut r, &mut t, "search");
        let prompt = r.game.view(seat).pending_choice.unwrap();
        for other in (0..r.players.len()).filter(|s| *s != seat) {
            assert!(r.game.view(other).pending_choice.is_none());
        }
        if branch == "miss" && seat == 0 {
            assert!(prompt.options.is_empty());
            choose(&mut r, &mut t, vec![]);
        } else {
            assert!(prompt.options.iter().all(|o| match id {
                "DQBQ02" => o.card.as_ref().unwrap().kind == "spell",
                "DQBQ09" => o.card.as_ref().unwrap().kind == "attachment",
                _ => true,
            }));
            let option = prompt.options.last().unwrap();
            let def = option.card.as_ref().unwrap().card_id.clone().unwrap();
            choose(&mut r, &mut t, vec![option.id.clone()]);
            assert_eq!(r.players[seat].hand.last().unwrap().definition, def);
            if id == "DQBQ08" {
                assert!(r.log.iter().any(|l| l.text.contains("将一张牌置于手中")));
            }
        }
    }
    (r, t)
}

fn demosthenes(mut g: Game, branch: &str) -> Tape {
    fund(&mut g, 0, "JC012", 6);
    let action = if branch == "reveal" {
        command("reveal", &hidden(&mut g, "JC011", 0, 0), None)
    } else {
        deploy(&held(&mut g, "JC011", 0), Some(0))
    };
    let others: Vec<_> = (0..g.players.len())
        .map(|s| field(&mut g, "JC125", s, 0))
        .collect();
    let enemy = g.players.len() - 1;
    let remote = field(&mut g, "JC125", enemy, 1);
    let (mut r, mut t) = initial(g);
    apply_game(&mut r, &mut t, 0, action);
    if branch == "reveal" {
        pick(&mut r, &mut t, "trigger", "accept");
    }
    settle(&mut r, &mut t);
    for (s, c) in others.iter().enumerate() {
        assert_eq!(
            see(&r, c).unwrap().exhausted,
            branch == "reveal" && r.team(s) != r.team(0)
        );
    }
    assert!(!see(&r, &remote).unwrap().exhausted);
    (r, t)
}

fn badge(mut g: Game, branch: &str) -> Tape {
    let src = attach(&mut g, "JC012", "society:p0", 0);
    let enemy = g.players.len() - 1;
    let target = field(&mut g, "JC125", enemy, 0);
    let printed = if branch == "loyalty" {
        "JC125"
    } else {
        "JC012"
    };
    fund(&mut g, 0, printed, if branch == "reveal" { 5 } else { 1 });
    let play = if branch == "reveal" {
        command("reveal", &hidden(&mut g, "JC011", 0, 0), None)
    } else {
        command("play", &held(&mut g, "JC012", 0), Some("society:p0"))
    };
    let (mut r, mut t) = initial(g);
    if branch == "exhaust" {
        apply_game(&mut r, &mut t, 0, act(&src, "exhaust", Some(&target)));
        settle(&mut r, &mut t);
        assert!(see(&r, &target).unwrap().exhausted);
        assert_eq!(r.players[0].graveyard.last().unwrap().definition, "JC012");
    } else {
        apply_game(&mut r, &mut t, 0, act(&src, "discount", None));
        settle(&mut r, &mut t);
        priority(&mut r, &mut t, 0);
        if branch == "loyalty" {
            reject(&mut r, &mut t, 0, play);
            assert_eq!(r.modifiers[0].uses, 1);
        } else {
            apply_game(&mut r, &mut t, 0, play);
            settle(&mut r, &mut t);
            assert!(r.players[0].assets.iter().all(|c| c.exhausted));
            assert!(r.modifiers.iter().all(|m| m.uses == 0));
        }
    }
    (r, t)
}

#[cfg(test)]
#[test]
fn printed_commands() {
    for &(id, branches) in CASES {
        for branch in branches {
            for mode in ["duel", "teams"] {
                eprintln!("{id} {branch} {mode}");
                case(id, branch, mode);
            }
        }
    }
}
fn los_angeles(mut g: Game) -> Tape {
    let original = winning_layout(&mut g, "DQBQ01");
    for seat in 0..g.players.len() {
        for _ in 0..seat {
            field(&mut g, "JZ01", seat, 1);
            g.regions[1].cards.last_mut().unwrap().exhausted = true;
        }
    }
    let (mut r, mut t) = initial(g);
    while r.regions[0].card.id == original {
        advance(&mut r, &mut t);
    }
    pick(&mut r, &mut t, "trigger", "accept");
    for seat in 0..r.players.len() {
        until(&mut r, &mut t, "investigation");
        let p = r.pending.as_ref().unwrap();
        assert_eq!(p.seat, seat);
        assert_eq!(p.choice.options.len(), 2 + 2 * seat);
        let (seat, a) = pick_choice(&r.game);
        apply_game(&mut r, &mut t, seat, a);
    }
    (r, t)
}

fn wolf(mut g: Game, branch: &str) -> Tape {
    let src = hidden(&mut g, "BQ103", 0, 0);
    g.players[0].society_zone.secrecy = u32::from(branch == "marked");
    deck(&mut g, 0, &["JC125", "BQ103", "BQ103"]);
    fund(&mut g, 0, "JC012", 1);
    let (mut r, mut t) = initial(g);
    apply_game(&mut r, &mut t, 0, command("reveal", &src, None));
    pick(&mut r, &mut t, "trigger", "accept");
    until(&mut r, &mut t, "search");
    let p = r.pending.as_ref().unwrap();
    assert_eq!(p.choice.options.len(), 2);
    let id = p.choice.options[0].id.clone();
    choose(&mut r, &mut t, vec![id]);
    assert_eq!(r.players[0].hand.last().unwrap().definition, "BQ103");
    assert_eq!(
        r.game.view(0).regions[0].characters[0]
            .current_mobility
            .unwrap_or(false),
        branch == "marked"
    );
    (r, t)
}

fn removal(mut g: Game, id: &str, branch: &str) -> Tape {
    let enemy = g.players.len() - 1;
    let target = if branch == "attachment" {
        attach(&mut g, "JC012", &format!("society:p{enemy}"), enemy)
    } else {
        field(&mut g, "JC125", enemy, 0)
    };
    if matches!(branch, "already" | "destroy") {
        g.regions[0].cards[0].exhausted = true;
    }
    let src = if id == "JC009" {
        held(&mut g, id, 0)
    } else {
        field(&mut g, id, 0, 0)
    };
    if id == "JC013" {
        for owner in [0, enemy] {
            sealed(&mut g, "JC125", owner, &target);
        }
    }
    fund(&mut g, 0, "JC012", 4);
    fund(&mut g, enemy, "JC012", 2);
    let response = held(&mut g, "JZ05", enemy);
    let team = g.team(enemy);
    g.regions[1].influence[team] = 1;
    let (mut r, mut t) = initial(g);
    if id == "JC009" {
        apply_game(&mut r, &mut t, 0, command("play", &src, Some("society:p0")));
        pick(&mut r, &mut t, "trigger", &target);
        if branch == "lost" {
            priority(&mut r, &mut t, enemy);
            apply_game(
                &mut r,
                &mut t,
                enemy,
                command("play", &response, Some(&target)),
            );
            settle(&mut r, &mut t);
            assert!(r.sealed_cards.is_empty());
            assert_eq!(r.regions[1].influence[team], 1);
        } else {
            pick(&mut r, &mut t, "repressPlayer", &format!("p{enemy}"));
            until(&mut r, &mut t, "target");
            assert_eq!(r.pending.as_ref().unwrap().seat, enemy);
            pick(&mut r, &mut t, "target", "region:1");
            assert_eq!(r.regions[1].influence[team], 0);
            assert_eq!(r.sealed_cards.last().unwrap().card.owner, enemy);
        }
    } else if id == "JC010" {
        reject(&mut r, &mut t, 0, act(&src, "destroy", Some(&src)));
        apply_game(&mut r, &mut t, 0, act(&src, "destroy", Some(&target)));
        settle(&mut r, &mut t);
        assert!(see(&r, &src).unwrap().exhausted);
        assert!(r.players[enemy]
            .graveyard
            .iter()
            .any(|c| c.definition == "JC125"));
    } else {
        apply_game(&mut r, &mut t, 0, act(&src, "exhaust", Some(&target)));
        settle(&mut r, &mut t);
        assert_eq!(
            r.sealed_cards.len(),
            if branch == "already" { 2 } else { 0 }
        );
        if branch != "already" {
            for owner in [0, enemy] {
                assert!(r.players[owner]
                    .graveyard
                    .iter()
                    .any(|c| c.definition == "JC125"));
            }
        }
    }
    (r, t)
}

fn blink_case(mut g: Game, id: &str, branch: &str) -> Tape {
    let enemy = g.players.len() - 1;
    fund(&mut g, 0, "JC012", 8);
    if id == "JZ05" {
        let owner = if branch == "control" { enemy } else { 0 };
        let target = field(&mut g, "LC01", owner, 0);
        let spell = held(&mut g, "JZ05", 0);
        let control = held(&mut g, "JC129", 0);
        fund(&mut g, 0, "JC104", 5);
        let (mut r, mut t) = initial(g);
        if branch == "control" {
            apply_game(&mut r, &mut t, 0, command("play", &control, Some(&target)));
            settle(&mut r, &mut t);
            assert_eq!(see(&r, &target).unwrap().controller, 0);
            priority(&mut r, &mut t, 0);
        }
        apply_game(&mut r, &mut t, 0, command("play", &spell, Some(&target)));
        settle(&mut r, &mut t);
        let returned = &r.regions[0].cards[0];
        assert!(returned.id != target && !returned.face_down && returned.controller == owner);
        return (r, t);
    }
    if id == "JZ01" {
        let src = field(&mut g, id, 0, 0);
        let tap = field(&mut g, "BQ005", 0, 1);
        let target = field(&mut g, "JC125", enemy, 0);
        g.regions[0].cards.last_mut().unwrap().exhausted = branch == "already";
        let (mut r, mut t) = initial(g);
        apply_game(&mut r, &mut t, 0, act(&tap, "exhaust", Some(&target)));
        if branch != "already" {
            pick(&mut r, &mut t, "trigger", &src);
            pick(
                &mut r,
                &mut t,
                "payAssets",
                if branch == "pay" { "pay" } else { "" },
            );
        }
        settle(&mut r, &mut t);
        assert_eq!(see(&r, &src).is_none(), branch == "pay");
        return (r, t);
    }
    if branch == "enter" {
        let src = held(&mut g, id, 0);
        let (mut r, mut t) = initial(g);
        apply_game(&mut r, &mut t, 0, deploy(&src, Some(0)));
        pick(&mut r, &mut t, "trigger", "accept");
        until(&mut r, &mut t, "investigation");
        assert_eq!(r.pending.as_ref().unwrap().choice.options.len(), 1);
        advance(&mut r, &mut t);
        return (r, t);
    }
    let owl = field(&mut g, id, 0, if branch == "remote" { 1 } else { 2 });
    let arrival = held(
        &mut g,
        if branch == "human" { "JC125" } else { "BQ103" },
        enemy,
    );
    fund(&mut g, enemy, "JC012", 4);
    let (mut r, mut t) = initial(g);
    dreamwalker::next_window(&mut r, &mut t, |w| *w == Window::Action(1));
    priority(&mut r, &mut t, enemy);
    apply_game(&mut r, &mut t, enemy, deploy(&arrival, Some(2)));
    if branch == "arrival" {
        pick(&mut r, &mut t, "trigger", "accept");
        pick(&mut r, &mut t, "payAssets", "pay");
    }
    settle(&mut r, &mut t);
    assert_eq!(see(&r, &owl).is_none(), branch == "arrival");
    (r, t)
}
