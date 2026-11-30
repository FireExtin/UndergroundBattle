use super::{
    dreamwalker::{attach, command, pick, see},
    dreamwalker02::{deploy, priority, sealed},
    dreamwalker04::{advance, winning_layout},
    next20::{choose, deck, field, fund, held, initial, reject, settle, until},
    *,
};

const CASES: &[(&str, &[&str])] = &[
    (
        "CQ35",
        &["combat", "scout", "bulwark", "support", "support-second"],
    ),
    ("CQ39", &["play", "asset", "score", "distance"]),
    ("CQ01", &["own", "other"]),
    (
        "JZ72",
        &[
            "shrine",
            "plain",
            "marked",
            "unmarked",
            "forecast",
            "enemy-deck",
            "district",
        ],
    ),
    ("CQ03", &["paid", "unpaid", "moved", "second-enemy"]),
    (
        "CQ04",
        &["zero", "one", "three", "five", "lost", "secret", "advance"],
    ),
    ("CQ02", &["higher", "tied", "decline", "spell"]),
    ("JZ05", &["owner", "control", "embrace", "generated"]),
    ("JZ01", &["pay", "decline", "already"]),
    ("JC010", &["destroy"]),
    ("DQBQ01", &["eyes"]),
    ("JZ03", &["enter", "arrival", "human", "remote"]),
    ("BQ103", &["marked", "plain"]),
    ("JC013", &["character", "attachment", "already"]),
    ("JC009", &["seal", "lost", "release"]),
    ("DQBQ02", &["search", "miss"]),
    ("DQBQ08", &["private"]),
    ("DQBQ09", &["search", "miss"]),
    ("JC011", &["reveal", "deploy"]),
    (
        "JC012",
        &["play", "reveal", "exhaust", "loyalty", "zero-loyalty"],
    ),
    ("BQ008", &["BQ096-BQ097-continuous"]),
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
        "CQ35" | "CQ01" => platform(g, id, branch),
        "CQ39" => task(g, branch),
        "JZ72" => shrine(g, branch),
        "CQ03" => transfer(g, branch),
        "CQ04" => museum(g, branch),
        "CQ02" => franklin(g, branch),
        "JZ05" | "JZ01" | "JZ03" => blink_case(g, id, branch),
        "JC009" | "JC010" | "JC013" => removal(g, id, branch),
        "DQBQ01" => los_angeles(g),
        "BQ103" => wolf(g, branch),
        "DQBQ02" | "DQBQ08" | "DQBQ09" => district(g, id, branch),
        "JC011" => demosthenes(g, branch),
        "JC012" => badge(g, branch),
        "BQ008" => anchor_icons(g),
        _ => panic!("missing fixture {id}"),
    };
    json!({"name":format!("p3b06-{id}-{branch}-{mode}"),"seed":seed.to_string(),"steps":steps,
        "syntheticInitialLayout":true,"postInitialStateInjection":false,"effectCards":[id]})
}

fn anchor_icons(mut g: Game) -> Tape {
    field(&mut g, "BQ096", 0, 0);
    field(&mut g, "BQ097", 0, 0);
    sealed(&mut g, "BQ009", 0, "society:p0");
    for _ in 0..5 {
        sealed(&mut g, "JC125", 0, "society:p0");
    }
    let guide = held(&mut g, "BQ008", 0);
    let bounce = held(&mut g, "JC006", 0);
    fund(&mut g, 0, "JC012", 8);
    let (mut r, mut t) = initial(g);
    let icons = |room: &Game| {
        let view = room.view(0);
        let cards = &view.regions[0].characters;
        let nymph = cards[0].icons.unwrap();
        let gray = cards[1].icons.unwrap();
        (nymph.investigation, gray.investigation, gray.influence)
    };
    assert_eq!(icons(&r), (0, 0, 0));
    apply_game(&mut r, &mut t, 0, deploy(&guide, Some(1)));
    settle(&mut r, &mut t);
    assert_eq!(icons(&r), (3, 1, 1));
    priority(&mut r, &mut t, 0);
    let target = r.regions[1].cards[0].id.clone();
    apply_game(&mut r, &mut t, 0, command("play", &bounce, Some(&target)));
    settle(&mut r, &mut t);
    assert_eq!(r.sealed_cards.len(), 6);
    assert_eq!(icons(&r), (0, 0, 0));
    assert!(t.iter().flat_map(|s| s["views"].as_array().unwrap())
        .all(|v| v["pendingChoice"]["kind"] != "anchorWeight"));
    (r, t)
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
    let printed = if branch.ends_with("loyalty") {
        "JC125"
    } else {
        "JC012"
    };
    fund(&mut g, 0, printed, if branch == "reveal" { 5 } else { 1 });
    let play = if branch == "zero-loyalty" {
        deploy(&held(&mut g, "JZ03", 0), Some(0))
    } else if branch == "reveal" {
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
        if branch.ends_with("loyalty") {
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
mod tests {
    use super::*;
    macro_rules! cards {
        ($($card:ident),*) => {$(#[test]
            fn $card() {
                let id=stringify!($card).to_uppercase();
                let (_,branches)=CASES.iter().find(|(c,_)|*c==id).unwrap();
                for branch in *branches { for mode in ["duel","teams"] {
                    eprintln!("{id} {branch} {mode}");
                    case(&id,branch,mode);
                }}
            }
        )*}
    }
    cards!(
        cq35, cq39, cq01, bq103, dqbq01, dqbq02, dqbq08, dqbq09, jz72, cq02, cq03, cq04, jc009,
        jc010, jc011, jc012, jc013, jz01, jz03, jz05, bq008
    );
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
    fund(&mut g, enemy, "JC005", 1);
    let disintegrate = held(&mut g, "JC005", enemy);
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
            if branch == "release" {
                let host = r.sealed_cards.last().unwrap().host_id.clone();
                priority(&mut r, &mut t, enemy);
                apply_game(
                    &mut r,
                    &mut t,
                    enemy,
                    command("play", &disintegrate, Some(&host)),
                );
                settle(&mut r, &mut t);
                assert!(r.players[enemy]
                    .hand
                    .iter()
                    .any(|c| c.definition == "JC125"));
            }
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
    if id == "JZ05" && branch == "generated" {
        fund(&mut g, 0, "BQ049", 2);
        let create = held(&mut g, "BQ049", 0);
        let blink = held(&mut g, "JZ05", 0);
        let (mut r, mut t) = initial(g);
        apply_game(
            &mut r,
            &mut t,
            0,
            Action {
                option: Some("generate".into()),
                region: Some(0),
                ..command("play", &create, None)
            },
        );
        settle(&mut r, &mut t);
        priority(&mut r, &mut t, 0);
        let token = r.regions[0].cards[0].clone();
        apply_game(&mut r, &mut t, 0, command("play", &blink, Some(&token.id)));
        settle(&mut r, &mut t);
        let returned = &r.regions[0].cards[0];
        assert_ne!(returned.id, token.id);
        assert!(
            returned.generated.is_some()
                && returned.generated == token.generated
                && !returned.face_down
        );
        return (r, t);
    }
    if id == "JZ05" {
        let owner = if matches!(branch, "control" | "embrace") {
            enemy
        } else {
            0
        };
        let target = field(&mut g, "LC01", owner, 0);
        let spell = held(&mut g, "JZ05", 0);
        let control = held(
            &mut g,
            if branch == "embrace" {
                "JC036"
            } else {
                "JC129"
            },
            0,
        );
        fund(&mut g, 0, "XQ16", 5);
        fund(&mut g, 0, "JC104", 5);
        let (mut r, mut t) = initial(g);
        if matches!(branch, "control" | "embrace") {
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
fn platform(mut g: Game, id: &str, branch: &str) -> Tape {
    let enemy = g.players.len() - 1;
    fund(&mut g, 0, "JC012", 5);
    if id == "CQ01" {
        let mech = field(&mut g, "CQ35", if branch == "own" { 0 } else { enemy }, 1);
        let guide = held(&mut g, id, 0);
        let (mut r, mut t) = initial(g);
        apply_game(&mut r, &mut t, 0, deploy(&guide, Some(0)));
        settle(&mut r, &mut t);
        assert_eq!(
            r.current_icons(see(&r, &mech).unwrap(), 1).combat,
            u32::from(branch == "own")
        );
        assert_eq!(
            r.game.view(0).regions[0].characters[0]
                .current_mobility
                .unwrap_or(false),
            branch == "own"
        );
        return (r, t);
    }
    let src = held(&mut g, id, 0);
    if branch == "support-second" {
        g.first_team = 1;
    }
    let (mut r, mut t) = initial(g);
    reject(&mut r, &mut t, 0, command("asset", &src, None));
    apply_game(&mut r, &mut t, 0, deploy(&src, Some(0)));
    pick(
        &mut r,
        &mut t,
        "trigger",
        if branch == "support-second" {
            "support"
        } else {
            branch
        },
    );
    settle(&mut r, &mut t);
    let c = &r.regions[0].cards[0];
    let icons = r.current_icons(c, 0);
    let view = &r.game.view(0).regions[0].characters[0];
    let expected = match branch {
        "combat" => (0, 2, 0),
        "scout" => (1, 0, 1),
        "bulwark" => (0, 1, 1),
        "support" => (1, 1, 1),
        _ => (0, 0, 0),
    };
    assert_eq!(
        (icons.investigation, icons.combat, icons.influence),
        expected
    );
    assert_eq!(r.defense(c, 0), 2 + u32::from(branch == "bulwark"));
    assert_eq!(
        view.current_guard.unwrap_or(0),
        if branch == "bulwark" { 3 } else { 0 }
    );
    assert_eq!(
        view.current_wound.unwrap_or(0),
        if branch == "combat" { 2 } else { 0 }
    );
    assert_eq!(view.current_retreat.unwrap_or(false), branch == "scout");
    assert_eq!(
        view.current_mobility.unwrap_or(false),
        branch.starts_with("support")
    );
    (r, t)
}

fn task(mut g: Game, branch: &str) -> Tape {
    if branch == "score" {
        winning_layout(&mut g, "CQ39");
        let enemy = g.players.len() - 1;
        g.regions[0].card = g.make_card("CQ39", enemy);
        field(&mut g, "CQ01", 0, 0);
        let world = g.world.len();
        let (mut r, mut t) = initial(g);
        let engineer = r.regions[0].cards.last().unwrap();
        let icons = r.current_icons(engineer, 0);
        assert_eq!((icons.investigation, icons.influence), (1, 2));
        while !r.regions[0].vacant {
            advance(&mut r, &mut t);
        }
        let scored = r.players[0].score_cards.last().unwrap();
        assert_eq!(
            (scored.definition.as_str(), scored.controller, scored.owner),
            ("CQ39", 0, enemy)
        );
        assert_eq!(r.world.len(), world);
        return (r, t);
    }
    let original = g.regions.len();
    let src = held(&mut g, "CQ39", 0);
    let seat = usize::from(g.players.len() == 4);
    let traveler = held(&mut g, "JC125", seat);
    fund(&mut g, seat, "JC012", 2);
    fund(&mut g, 0, "JC012", 3);
    let (mut r, mut t) = initial(g);
    apply_game(
        &mut r,
        &mut t,
        0,
        command(if branch == "asset" { "asset" } else { "play" }, &src, None),
    );
    settle(&mut r, &mut t);
    if branch == "asset" {
        assert_eq!(r.players[0].assets.last().unwrap().definition, "CQ39");
    } else {
        assert_eq!(r.regions.len(), original + 1);
        assert_eq!(r.regions.last().unwrap().card.definition, "CQ39");
        if branch == "distance" {
            priority(&mut r, &mut t, seat);
            if r.players.len() == 4 {
                reject(&mut r, &mut t, seat, deploy(&traveler, Some(2)));
            }
            apply_game(&mut r, &mut t, seat, deploy(&traveler, Some(original)));
            settle(&mut r, &mut t);
            assert_eq!(r.regions[original].cards[0].definition, "JC125");
        }
    }
    (r, t)
}

fn shrine(mut g: Game, branch: &str) -> Tape {
    let host = g.regions[0].card.id.clone();
    let enemy = g.players.len() - 1;
    fund(&mut g, 0, "JC012", 8);
    if matches!(branch, "shrine" | "plain") {
        if branch == "shrine" {
            attach(&mut g, "TEST042", &host, enemy);
        }
        let j = held(&mut g, "JZ72", 0);
        let (mut r, mut t) = initial(g);
        apply_game(&mut r, &mut t, 0, deploy(&j, Some(0)));
        settle(&mut r, &mut t);
        let a = r
            .attachments
            .iter()
            .find(|a| a.card.definition == "JZ72")
            .unwrap();
        assert_eq!(a.host_id, host);
        assert_eq!(
            r.current_icons(&a.card, 0).combat,
            catalog::card("JZ72").permanent_icons.combat + u32::from(branch == "shrine")
        );
        return (r, t);
    }
    let district = if branch == "district" {
        g.regions[1].card.id.clone()
    } else {
        host
    };
    attach(&mut g, "JZ72", &district, enemy);
    g.players[0].society_zone.secrecy = u32::from(matches!(branch, "marked" | "enemy-deck"));
    if branch == "district" {
        let original = winning_layout(&mut g, "DQBQ02");
        for seat in 0..g.players.len() {
            deck(&mut g, seat, &["BQ009"; 4]);
        }
        let (mut r, mut t) = initial(g);
        while r.regions[0].card.id == original {
            advance(&mut r, &mut t);
        }
        until(&mut r, &mut t, "trigger");
        let lengths: Vec<_> = r.players.iter().map(|p| p.deck.len()).collect();
        let random = r.random;
        pick(&mut r, &mut t, "trigger", "accept");
        settle(&mut r, &mut t);
        assert_ne!(r.random, random);
        assert_eq!(
            r.players.iter().map(|p| p.deck.len()).collect::<Vec<_>>(),
            lengths
        );
        return (r, t);
    }
    if branch == "enemy-deck" {
        attach(&mut g, "WM027", "society:p0", 0);
        let gamble = held(&mut g, "BQ011", 0);
        let high = held(&mut g, "CQ02", 0);
        for s in 1..g.players.len() {
            held(&mut g, "JC125", s);
        }
        let (mut r, mut t) = initial(g);
        apply_game(&mut r, &mut t, 0, act(&gamble, "gamble", None));
        until(&mut r, &mut t, "mystic-commit");
        while r
            .pending
            .as_ref()
            .is_some_and(|p| p.choice.kind == "mystic-commit")
        {
            let p = r.pending.as_ref().unwrap();
            let id = if p.seat == 0 {
                high.clone()
            } else {
                p.choice.options[0].id.clone()
            };
            choose(&mut r, &mut t, vec![id]);
        }
        dreamwalker02::rewards(&mut r, &mut t);
        pick(&mut r, &mut t, "trigger", "accept");
        pick(&mut r, &mut t, "wm027_enemy_deck", &format!("p{enemy}"));
        until(&mut r, &mut t, "wm027_top_ten");
        let id = r.pending.as_ref().unwrap().choice.options[0].id.clone();
        choose(&mut r, &mut t, vec![id]);
        assert!(r
            .sealed_cards
            .iter()
            .any(|s| s.host_id == format!("society:p{enemy}")));
        return (r, t);
    }
    let spell = held(
        &mut g,
        if branch == "forecast" {
            "BQ012"
        } else {
            "BQ011"
        },
        0,
    );
    let (mut r, mut t) = initial(g);
    let random = r.random;
    apply_game(&mut r, &mut t, 0, command("play", &spell, None));
    if branch == "forecast" {
        until(&mut r, &mut t, "investigation");
        advance(&mut r, &mut t);
    }
    settle(&mut r, &mut t);
    assert!(r.sealed_cards.is_empty());
    if branch != "forecast" {
        assert_ne!(r.random, random);
        assert_eq!(r.players[0].deck.len(), 8);
    }
    (r, t)
}

fn transfer(mut g: Game, branch: &str) -> Tape {
    let enemy = if branch == "second-enemy" {
        g.players.len() / 2
    } else {
        g.players.len() - 1
    };
    let target = field(&mut g, "BQ103", enemy, 0);
    let mage = field(&mut g, "JC011", 0, 1);
    fund(&mut g, 0, "JC012", 3);
    let spell = held(&mut g, "CQ03", 0);
    let owl = field(&mut g, "JZ03", 0, 2);
    let (mut r, mut t) = initial(g);
    apply_game(&mut r, &mut t, 0, command("play", &spell, Some(&target)));
    let paid = branch == "paid";
    pick(&mut r, &mut t, "exhaustCost", if paid { &mage } else { "" });
    pick(&mut r, &mut t, "moveRegion", "region:2");
    if branch == "moved" {
        pick(&mut r, &mut t, "trigger", "accept");
        pick(&mut r, &mut t, "payAssets", "pay");
    }
    settle(&mut r, &mut t);
    assert!(r.regions[2]
        .cards
        .iter()
        .any(|c| c.id == target && c.exhausted == paid));
    assert_eq!(see(&r, &mage).unwrap().exhausted, paid);
    assert_eq!(see(&r, &owl).is_none(), branch == "moved");
    (r, t)
}

fn museum(mut g: Game, branch: &str) -> Tape {
    let enemy = g.players.len() - 1;
    fund(&mut g, 0, "JC012", 5);
    let src = if branch == "secret" {
        held(&mut g, "CQ04", 0)
    } else {
        attach(&mut g, "CQ04", "society:p0", 0)
    };
    let n = match branch {
        "one" => 1,
        "three" => 3,
        "five" | "lost" => 5,
        _ => 0,
    };
    if branch == "secret" {
        g.players[0].society_zone.secrecy = 1;
    } else {
        g.attachments[0].card.advancement_markers = n;
    }
    let character = field(&mut g, "JC125", enemy, 0);
    let item = attach(&mut g, "JC012", &format!("society:p{enemy}"), enemy);
    let response = held(&mut g, "JZ05", enemy);
    fund(&mut g, enemy, "JC012", 2);
    let (mut r, mut t) = initial(g);
    let mut src = src;
    if branch == "secret" {
        apply_game(
            &mut r,
            &mut t,
            0,
            Action {
                option: Some("secret-plan".into()),
                ..command("play", &src, Some("society:p0"))
            },
        );
        settle(&mut r, &mut t);
        let a = r
            .attachments
            .iter()
            .find(|a| a.card.definition == "CQ04")
            .unwrap();
        assert!(a.card.face_down);
        src = a.card.id.clone();
        priority(&mut r, &mut t, 0);
    }
    if branch == "advance" {
        apply_game(&mut r, &mut t, 0, act(&src, "batch4-plan-advance", None));
        settle(&mut r, &mut t);
        assert_eq!(r.attachments[0].card.advancement_markers, 1);
        return (r, t);
    }
    let action = if n >= 5 {
        Action {
            selected: Some(vec![character.clone(), item.clone()]),
            ..act(&src, "complete", None)
        }
    } else {
        act(&src, "complete", (n >= 3).then_some(character.as_str()))
    };
    assert!(r.game.legal_actions(0).iter().any(|m| m.action == action));
    apply_game(&mut r, &mut t, 0, action);
    if branch == "lost" {
        priority(&mut r, &mut t, enemy);
        apply_game(
            &mut r,
            &mut t,
            enemy,
            command("play", &response, Some(&character)),
        );
    }
    settle(&mut r, &mut t);
    assert_eq!(
        r.players[0].hand.len(),
        usize::from(n >= 1 && branch != "lost")
    );
    assert_eq!(
        r.players[enemy]
            .hand
            .iter()
            .any(|c| c.definition == "JC125"),
        n >= 3 && branch != "lost"
    );
    assert_eq!(
        r.attachments.iter().all(|a| a.card.id != item),
        n >= 5 && branch != "lost"
    );
    (r, t)
}

fn franklin(mut g: Game, branch: &str) -> Tape {
    let enemy = g.players.len() - 1;
    fund(&mut g, 0, "JC012", 8);
    if branch == "spell" {
        field(&mut g, "CQ02", 0, 0);
        let target = field(&mut g, "JC125", enemy, 0);
        let spell = held(&mut g, "BQ009", 0);
        let (mut r, mut t) = initial(g);
        apply_game(&mut r, &mut t, 0, command("play", &spell, None));
        pick(&mut r, &mut t, "trigger", &target);
        settle(&mut r, &mut t);
        assert!(see(&r, &target).is_none());
        return (r, t);
    }
    g.players[0].society_zone.secrecy = 1;
    g.players[enemy].society_zone.secrecy = u32::from(branch == "tied");
    deck(
        &mut g,
        0,
        &[
            "BQ009", "JC125", "XQ03", "JC125", "BQ009", "JC125", "XQ03", "JC125", "BQ009",
        ],
    );
    let src = held(&mut g, "CQ02", 0);
    let (mut r, mut t) = initial(g);
    apply_game(&mut r, &mut t, 0, deploy(&src, Some(0)));
    pick(&mut r, &mut t, "trigger", "accept");
    until(&mut r, &mut t, "search");
    let opts = &r.pending.as_ref().unwrap().choice.options;
    assert_eq!(opts.len(), if branch == "tied" { 2 } else { 4 });
    let selected = opts
        .iter()
        .take(if branch == "decline" { 0 } else { opts.len() })
        .map(|o| o.id.clone())
        .collect();
    choose(&mut r, &mut t, selected);
    assert_eq!(
        r.players[0].hand.len(),
        match branch {
            "tied" => 2,
            "decline" => 0,
            _ => 4,
        }
    );
    (r, t)
}
