use super::{
    dreamwalker::{attach, command, next_window, pick, see},
    dreamwalker02::{commits, deploy, priority, rewards, sealed},
    next20::{choose, deck, field, fund, grave, held, initial, pass, reject, settle, until},
    *,
};

const CASES: &[(&str, &[&str])] = &[
    ("BQ001", &["seal", "empty", "weight-one", "weight-two"]),
    ("BQ004", &["attachment", "decline", "empty"]),
    (
        "BQ006",
        &["weight-one", "weight-two", "decline", "lost-region"],
    ),
    ("BQ007", &["grave", "decline", "win", "lose", "moved"]),
    (
        "BQ008",
        &[
            "sun",
            "moon",
            "other-seat",
            "palace-one",
            "palace-mixed",
            "palace-double",
        ],
    ),
    ("BQ005", &["character", "attachment", "asset", "other-host"]),
    ("BQ011", &["one", "three", "short", "gamble"]),
    (
        "BQ003",
        &["top", "miss", "spell", "transaction-spell", "terminated"],
    ),
    ("BQ014", &["full", "discount", "free"]),
    ("XG43", &["self", "other", "short"]),
    ("BQ002", &["gamble", "moon", "sun"]),
    ("BQ015", &["deck", "empty"]),
    ("BQ012", &["one", "two", "short", "empty"]),
    ("WM078", &["lock", "wound", "friendly"]),
    ("BQ013", &["zero", "multiple", "insufficient"]),
    (
        "BQ009",
        &[
            "play",
            "forecast",
            "repress-self",
            "repress-other",
            "decline",
            "wrong-host",
        ],
    ),
    ("BQ010", &["inspect", "yellow", "no-yellow"]),
    ("CQ34", &["show", "inspect", "sun"]),
    (
        "JC122",
        &["hidden", "character", "response", "hide", "release"],
    ),
    ("JC123", &["hidden", "character", "response", "release"]),
];

pub(super) fn record(writer: &mut FixtureWriter) {
    for mode in ["duel", "teams"] {
        for &(id, branches) in CASES {
            for &branch in branches {
                writer.push(case(id, branch, mode));
            }
        }
    }
}

fn act(src: &str, key: &str, target: Option<&str>) -> Action {
    Action {
        ability_id: Some(key.into()),
        ..command("activate", src, target)
    }
}

fn hidden(g: &mut Game, def: &str, seat: usize, region: usize) -> String {
    let id = field(g, def, seat, region);
    g.regions[region].cards.last_mut().unwrap().face_down = true;
    id
}

fn inspect(r: &mut RoomEnvelope, t: &mut Vec<Value>, ids: &[String]) {
    until(r, t, "inspect");
    let actor = r.pending.as_ref().unwrap().seat;
    for seat in 0..r.players.len() {
        let prompt = r.game.view(seat).pending_choice;
        if seat == actor {
            assert_eq!(
                prompt
                    .unwrap()
                    .preview_cards
                    .iter()
                    .map(|c| &c.instance_id)
                    .collect::<Vec<_>>(),
                ids.iter().collect::<Vec<_>>()
            );
        } else {
            assert!(prompt.is_none());
        }
    }
    choose(r, t, vec![]);
}

fn case(id: &str, branch: &str, mode: &str) -> Value {
    let seed = if mode == "duel" {
        u64::MAX
    } else {
        9007199254740993
    };
    let mut g = prepared_game(mode, "102938475610293847561035", seed);
    let enemy = g.players.len() - 1;
    for seat in 0..g.players.len() {
        deck(&mut g, seat, &["JC125"; 8]);
    }
    let (mut r, mut t) = match id {
        "CQ34" if branch == "show" => {
            let src = hidden(&mut g, id, 0, 0);
            fund(&mut g, 0, "JC125", 3);
            for seat in 0..g.players.len() {
                held(&mut g, "JC125", seat);
            }
            let (mut r, mut t) = initial(g);
            apply_game(&mut r, &mut t, 0, command("reveal", &src, None));
            pick(&mut r, &mut t, "trigger", "accept");
            for _ in 0..r.players.len() {
                until(&mut r, &mut t, "mystic-commit");
                let id = r.pending.as_ref().unwrap().choice.options[0].id.clone();
                choose(&mut r, &mut t, vec![id]);
            }
            let shown = &r.mystic_history.last().unwrap().shown;
            assert_eq!(shown[0].value, 2);
            assert!(shown[1..].iter().all(|s| s.value == 0));
            (r, t)
        }
        "CQ34" => {
            let src = field(&mut g, id, 0, 0);
            g.players[0].society_zone.secrecy = u32::from(branch == "inspect");
            let hand = held(&mut g, "JC122", enemy);
            let top = g.players[enemy].deck[0].id.clone();
            g.window = Some(Window::End);
            let (mut r, mut t) = initial(g);
            if branch == "inspect" {
                pick(&mut r, &mut t, "jc035-preparation-order", &src);
                pick(&mut r, &mut t, "prepare-target", &format!("p{enemy}"));
                inspect(&mut r, &mut t, &[hand]);
                inspect(&mut r, &mut t, &[top]);
            } else {
                while !matches!(r.window, Some(Window::Prepare)) {
                    assert!(r.pending.is_none());
                    pass(&mut r, &mut t);
                }
                assert!(r.pending.is_none());
            }
            (r, t)
        }
        "JC122" | "JC123" => {
            let src = field(&mut g, id, 0, 0);
            fund(&mut g, 0, "JC125", 2);
            let spell = if branch == "hide" {
                fund(&mut g, enemy, "JC063", 2);
                Some(held(&mut g, "JC063", enemy))
            } else if branch == "release" {
                fund(&mut g, enemy, "BQ009", 2);
                Some(held(&mut g, "JC006", enemy))
            } else {
                None
            };
            let target = if branch == "hide" || id == "JC123" && branch == "release" {
                field(&mut g, "BQ001", enemy, 1)
            } else if branch == "character" {
                field(&mut g, "JC122", enemy, 1)
            } else {
                hidden(&mut g, "JC125", enemy, 1)
            };
            let (mut r, mut t) = initial(g);
            apply_game(&mut r, &mut t, 0, act(&src, "lock", Some(&target)));
            if branch == "response" {
                while r.priority_team != r.team(enemy) {
                    pass(&mut r, &mut t);
                }
                apply_game(&mut r, &mut t, enemy, command("reveal", &target, None));
                settle(&mut r, &mut t);
                assert!(r.regions[1].cards.iter().all(|c| c.lock_markers == 0));
            } else {
                settle(&mut r, &mut t);
                let c = see(&r, &target).unwrap();
                assert_eq!(c.lock_markers, 1);
                if id == "JC123" {
                    assert_eq!(r.current_icons(c, 1).influence, 0);
                }
                if let Some(spell) = spell {
                    priority(&mut r, &mut t, enemy);
                    if branch == "hide" {
                        apply_game(
                            &mut r,
                            &mut t,
                            enemy,
                            Action {
                                option: Some("hide".into()),
                                ..command("play", &spell, Some(&target))
                            },
                        );
                        settle(&mut r, &mut t);
                        assert!(!see(&r, &target).unwrap().face_down);
                    } else {
                        apply_game(&mut r, &mut t, enemy, command("play", &spell, Some(&src)));
                        settle(&mut r, &mut t);
                        assert!(see(&r, &src).is_none());
                        if id == "JC123" {
                            assert_eq!(r.current_icons(see(&r, &target).unwrap(), 1).influence, 1);
                        } else {
                            priority(&mut r, &mut t, enemy);
                            apply_game(&mut r, &mut t, enemy, command("reveal", &target, None));
                            settle(&mut r, &mut t);
                            assert!(!r.regions[1].cards[0].face_down);
                        }
                    }
                }
                if id == "JC122" && branch == "hidden" {
                    reject(&mut r, &mut t, enemy, command("reveal", &target, None));
                }
            }
            (r, t)
        }
        "BQ001" | "BQ006" => weights(g, id, branch, enemy),
        "BQ004" | "BQ007" | "BQ008" | "BQ003" => entries(g, id, branch, enemy),
        "BQ005" | "WM078" | "BQ013" => field_actions(g, id, branch, enemy),
        "BQ009" | "BQ010" => anchor_and_inspect(g, id, branch, enemy),
        _ => hand_actions(g, id, branch, enemy),
    };
    settle(&mut r, &mut t);
    json!({"name":format!("p3b05-{id}-{branch}-{mode}"),"seed":seed.to_string(),"steps":t,"syntheticInitialLayout":true})
}

#[cfg(test)]
mod tests {
    use super::*;
    macro_rules! check {
        ($($test:ident),*) => { $(#[test] fn $test() {
            let id = stringify!($test).to_ascii_uppercase();
            let branches = CASES.iter().find(|(name, _)| *name == id).unwrap().1;
            for branch in branches { for mode in ["duel", "teams"] {
                eprintln!("{id} {branch} {mode}");
                case(&id, branch, mode);
            } }
        })* };
    }
    check!(
        bq001, bq002, bq003, bq004, bq005, bq006, bq007, bq008, bq009, bq010, bq011, bq012, bq013,
        bq014, bq015, cq34, xg43, wm078, jc122, jc123
    );
}

type Trace = (RoomEnvelope, Vec<Value>);

fn order(r: &mut RoomEnvelope, t: &mut Vec<Value>, label: &str) {
    until(r, t, "batch3-entry-order");
    let id = r
        .pending
        .as_ref()
        .unwrap()
        .choice
        .options
        .iter()
        .find(|o| o.label.contains(label))
        .unwrap()
        .id
        .clone();
    choose(r, t, vec![id]);
}

fn seals(g: &Game, seat: usize, def: &str) -> usize {
    g.sealed_cards
        .iter()
        .filter(|s| s.host_id == format!("society:p{seat}") && s.card.definition == def)
        .count()
}

fn contest_cards(g: &mut Game, own: &str, other: &str) -> String {
    for seat in 0..g.players.len() {
        held(g, if seat == 0 { own } else { other }, seat);
    }
    let src = held(g, "BQ002", 0);
    fund(g, 0, "JC125", 2);
    src
}

fn weights(mut g: Game, id: &str, branch: &str, enemy: usize) -> Trace {
    fund(&mut g, 0, "BQ009", 3);
    if branch == "lost-region" {
        g.world.clear();
        let source = hidden(&mut g, id, 0, 0);
        let winner = hidden(&mut g, "XQ37", 0, 1);
        fund(&mut g, 0, "XQ37", 2);
        g.regions[1].influence[0] = hegemony_server::catalog::card(&g.regions[1].card.definition)
            .threshold
            .unwrap()
            - 1;
        deck(&mut g, 0, &["BQ102"]);
        sealed(&mut g, "JC125", 0, "society:p0");
        let (mut r, mut t) = initial(g);
        apply_game(&mut r, &mut t, 0, command("reveal", &winner, None));
        pick(&mut r, &mut t, "trigger", "accept");
        for _ in 0..50 {
            if r.regions[1].vacant
                && r.game.legal_actions(0).iter().any(|a| {
                    a.action.kind == "reveal" && a.action.card_id.as_ref() == Some(&source)
                })
            {
                break;
            }
            if r.pending.is_some() {
                let (seat, action) = pick_choice(&r);
                apply_game(&mut r, &mut t, seat, action);
            } else {
                pass(&mut r, &mut t);
            }
        }
        assert!(r.regions[1].vacant);
        apply_game(&mut r, &mut t, 0, command("reveal", &source, None));
        until(&mut r, &mut t, "trigger");
        let choice = r.pending.as_ref().unwrap().choice.clone();
        assert!(choice.options.iter().all(|o| o.id != "region:1"));
        reject(
            &mut r,
            &mut t,
            0,
            Action {
                choice_id: Some(choice.id),
                selected: Some(vec!["region:1".into()]),
                ..Action::new("choose")
            },
        );
        pick(&mut r, &mut t, "trigger", "region:0");
        until(&mut r, &mut t, "search");
        let dream = r.pending.as_ref().unwrap().choice.options[0].id.clone();
        choose(&mut r, &mut t, vec![dream]);
        assert!(r.regions[0].cards.iter().any(|c| c.definition == "BQ102"));
        return (r, t);
    }
    if id == "BQ001" && !branch.starts_with("weight") {
        let src = hidden(&mut g, id, 0, 0);
        let star = (branch == "seal").then(|| held(&mut g, "BQ009", 0));
        let (mut r, mut t) = initial(g);
        apply_game(&mut r, &mut t, 0, command("reveal", &src, None));
        pick(&mut r, &mut t, "trigger", "accept");
        if let Some(star) = star {
            pick(&mut r, &mut t, "handSeal", &star);
        }
        settle(&mut r, &mut t);
        assert_eq!(seals(&r, 0, "BQ009"), usize::from(branch == "seal"));
        assert_eq!(r.players[0].hand.len(), 1);
        return (r, t);
    }
    field(&mut g, "BQ008", 0, 0);
    field(&mut g, "JC125", enemy, 2);
    g.regions[2].cards.last_mut().unwrap().exhausted = true;
    let anchor = sealed(&mut g, "BQ009", 0, "society:p0");
    sealed(&mut g, "BQ009", enemy, &format!("society:p{enemy}"));
    let src = if id == "BQ001" {
        field(&mut g, id, 0, 1);
        contest_cards(&mut g, "JC125", "JC125")
    } else {
        hidden(&mut g, id, 0, 0)
    };
    let candidates = deck(&mut g, 0, &["BQ102", "BQ097", "JC100", "JC125"]);
    let (mut r, mut t) = initial(g);
    if id == "BQ001" {
        apply_game(&mut r, &mut t, 0, act(&src, "gamble", None));
        commits(&mut r, &mut t);
    } else {
        apply_game(&mut r, &mut t, 0, command("reveal", &src, None));
        order(&mut r, &mut t, "费南迪尔");
        pick(&mut r, &mut t, "trigger", "");
        pick(&mut r, &mut t, "trigger", "region:1");
    }
    until(&mut r, &mut t, "anchorWeight");
    assert_eq!(r.pending.as_ref().unwrap().choice.options.len(), 1);
    choose(
        &mut r,
        &mut t,
        if branch == "weight-two" {
            vec![anchor]
        } else {
            vec![]
        },
    );
    if id == "BQ006" {
        until(&mut r, &mut t, "search");
        let options = &r.pending.as_ref().unwrap().choice.options;
        assert_eq!(
            options.iter().map(|o| &o.id).collect::<Vec<_>>(),
            candidates[..if branch == "weight-two" { 2 } else { 1 }]
                .iter()
                .collect::<Vec<_>>()
        );
        let picked = if branch == "decline" {
            vec![]
        } else {
            vec![options.last().unwrap().id.clone()]
        };
        choose(&mut r, &mut t, picked);
        assert_eq!(r.regions[1].cards.len(), usize::from(branch != "decline"));
    } else {
        assert_eq!(
            r.mystic_history.last().unwrap().shown[0].value,
            if branch == "weight-two" { 2 } else { 1 }
        );
    }
    (r, t)
}

fn entries(mut g: Game, id: &str, branch: &str, enemy: usize) -> Trace {
    if id == "BQ008" && branch.starts_with("palace-") {
        field(&mut g, id, 0, 0);
        let first = sealed(&mut g, "BQ009", 0, "society:p0");
        let second = sealed(&mut g, "BQ009", 0, "society:p0");
        let palace = held(&mut g, "BQ100", 0);
        let extra = match branch {
            "palace-double" => 2,
            "palace-mixed" => 1,
            _ => 0,
        };
        fund(&mut g, 0, "JZ62", 6 - extra);
        let (mut r, mut t) = initial(g);
        apply_game(&mut r, &mut t, 0, deploy(&palace, Some(1)));
        until(&mut r, &mut t, "anchorWeight");
        let prompt = &r.pending.as_ref().unwrap().choice;
        assert_eq!(prompt.min, Some(extra));
        if extra == 2 {
            let short = Action {
                choice_id: Some(prompt.id.clone()),
                selected: Some(vec![first.clone()]),
                ..Action::new("choose")
            };
            reject(&mut r, &mut t, 0, short);
        }
        choose(
            &mut r,
            &mut t,
            [first, second].into_iter().take(extra).collect(),
        );
        settle(&mut r, &mut t);
        assert!(r.regions[1].cards.iter().any(|c| c.definition == "BQ100"));
        assert_eq!(
            r.players[0].assets.iter().filter(|c| c.exhausted).count(),
            6 - extra
        );
        assert_eq!(seals(&r, 0, "BQ009"), 2);
        return (r, t);
    }
    fund(&mut g, 0, "BQ009", 6);
    if id == "BQ004" {
        field(&mut g, id, 0, 0);
        fund(&mut g, 0, "XQ42", 2);
        let dream = held(&mut g, "XQ42", 0);
        let star = (branch != "empty").then(|| held(&mut g, "BQ009", 0));
        let (mut r, mut t) = initial(g);
        apply_game(
            &mut r,
            &mut t,
            0,
            Action {
                region: Some(0),
                ..command("play", &dream, None)
            },
        );
        order(&mut r, &mut t, "幻华");
        pick(&mut r, &mut t, "trigger", "");
        pick(&mut r, &mut t, "trigger", "accept");
        if let Some(star) = star {
            pick(
                &mut r,
                &mut t,
                "handSeal",
                if branch == "decline" { "" } else { &star },
            );
        }
        settle(&mut r, &mut t);
        assert_eq!(seals(&r, 0, "BQ009"), usize::from(branch == "attachment"));
        assert_eq!(
            r.players[0].deck.len(),
            if branch == "attachment" { 7 } else { 8 }
        );
        return (r, t);
    }
    if id == "BQ007" && !matches!(branch, "grave" | "decline") {
        field(&mut g, id, 0, 0);
        if branch == "moved" {
            field(&mut g, id, 0, 1);
        }
        let gamble = contest_cards(
            &mut g,
            if branch == "lose" { "JC125" } else { "BQ004" },
            if branch == "lose" { "BQ004" } else { "JC125" },
        );
        let (mut r, mut t) = initial(g);
        apply_game(&mut r, &mut t, 0, act(&gamble, "gamble", None));
        commits(&mut r, &mut t);
        if branch == "moved" {
            order(&mut r, &mut t, "塞西莉亚");
        }
        for _ in 0..if branch == "moved" { 2 } else { 1 } {
            pick(&mut r, &mut t, "trigger", "accept");
        }
        settle(&mut r, &mut t);
        let outcome = r.mystic_history.last().unwrap();
        assert_eq!(outcome.winner_team, Some(usize::from(branch == "lose")));
        assert_eq!(
            seals(&r, 0, if branch == "lose" { "JC125" } else { "BQ004" }),
            1
        );
        return (r, t);
    }
    if id == "BQ008" {
        let actor = if branch == "other-seat" {
            if g.players.len() == 4 {
                1
            } else {
                enemy
            }
        } else {
            0
        };
        if branch == "other-seat" {
            field(&mut g, id, 0, 0);
        }
        g.players[0].society_zone.exposure = u32::from(branch == "sun");
        let mage = held(
            &mut g,
            if branch == "other-seat" { "BQ001" } else { id },
            actor,
        );
        fund(&mut g, actor, "BQ009", 2);
        let target = field(&mut g, "JC125", enemy, 1);
        g.regions[1].cards[0].exhausted = true;
        let (mut r, mut t) = initial(g);
        while r.window != Some(Window::Action(r.team(actor))) {
            pass(&mut r, &mut t);
        }
        priority(&mut r, &mut t, actor);
        if branch == "sun" {
            reject(&mut r, &mut t, actor, command("asset", &mage, None));
        }
        let deploy = r
            .game
            .legal_actions(actor)
            .into_iter()
            .find(|a| a.action.kind == "deploy" && a.action.card_id.as_ref() == Some(&mage))
            .unwrap()
            .action;
        apply_game(&mut r, &mut t, actor, deploy);
        if branch != "other-seat" {
            pick(&mut r, &mut t, "trigger", &target);
        }
        settle(&mut r, &mut t);
        assert_eq!(seals(&r, 0, "JC125"), usize::from(branch != "other-seat"));
        return (r, t);
    }
    if id == "BQ003" && matches!(branch, "spell" | "transaction-spell" | "terminated") {
        field(&mut g, id, 0, 0);
        let spell = held(
            &mut g,
            match branch {
                "terminated" => "JC008",
                "transaction-spell" => "XQ03",
                _ => "BQ009",
            },
            0,
        );
        let target = field(
            &mut g,
            if branch == "terminated" {
                "WM058"
            } else {
                "JC125"
            },
            enemy,
            0,
        );
        let (mut r, mut t) = initial(g);
        apply_game(
            &mut r,
            &mut t,
            0,
            command(
                "play",
                &spell,
                (branch != "spell").then_some(target.as_str()),
            ),
        );
        pick(&mut r, &mut t, "trigger", "accept");
        if branch == "terminated" {
            pick(&mut r, &mut t, "trigger", "accept");
            pick(&mut r, &mut t, "wm058-payment", "decline");
        }
        settle(&mut r, &mut t);
        assert_eq!(seals(&r, 0, "JC125"), 1);
        if branch == "terminated" {
            assert!(r.log.iter().any(|l| l.text.contains("终止灵能激发")));
        }
        return (r, t);
    }
    let src = held(&mut g, id, 0);
    if id == "BQ007" {
        grave(&mut g, "BQ009", 0);
        grave(&mut g, "BQ009", 0);
        grave(&mut g, "JC125", 0);
        grave(&mut g, "BQ009", enemy);
    } else {
        deck(
            &mut g,
            0,
            if branch == "top" {
                &["JC125", "BQ009", "BQ009"]
            } else {
                &["JC125"; 3]
            },
        );
    }
    let (mut r, mut t) = initial(g);
    apply_game(&mut r, &mut t, 0, deploy(&src, Some(0)));
    pick(
        &mut r,
        &mut t,
        "trigger",
        if branch == "decline" { "" } else { "accept" },
    );
    if id == "BQ003" {
        until(&mut r, &mut t, "search");
        let ids = r
            .pending
            .as_ref()
            .unwrap()
            .choice
            .options
            .iter()
            .take(1)
            .map(|o| o.id.clone())
            .collect();
        choose(&mut r, &mut t, ids);
        assert_eq!(
            r.players[0].deck[0].definition,
            if branch == "top" { "BQ009" } else { "JC125" }
        );
    } else {
        settle(&mut r, &mut t);
        assert_eq!(
            seals(&r, 0, "BQ009"),
            if branch == "decline" { 0 } else { 2 }
        );
        assert_eq!(r.regions[0].cards[0].shield, 1);
    }
    (r, t)
}

fn field_actions(mut g: Game, id: &str, branch: &str, enemy: usize) -> Trace {
    if id == "WM078" {
        let src = field(&mut g, id, 0, 0);
        let other = if branch == "friendly" {
            if g.players.len() == 4 {
                1
            } else {
                0
            }
        } else {
            enemy
        };
        hidden(&mut g, "JC125", other, 0);
        let c = g.regions[0].cards.last_mut().unwrap();
        if branch == "wound" {
            c.wounds = 1;
        } else {
            c.lock_markers = 1;
        }
        fund(&mut g, 0, "JC125", 4);
        let equip = held(&mut g, "JC116", 0);
        let (mut r, mut t) = initial(g);
        assert_eq!(
            r.game.view(0).regions[0]
                .characters
                .iter()
                .find(|c| c.instance_id == src)
                .unwrap()
                .current_wound,
            Some(2)
        );
        let eyes = r.current_icons(see(&r, &src).unwrap(), 0).investigation;
        reject(&mut r, &mut t, 0, command("play", &equip, Some(&src)));
        apply_game(&mut r, &mut t, 0, act(&src, "move", None));
        until(&mut r, &mut t, "moveRegion");
        assert!(r
            .pending
            .as_ref()
            .unwrap()
            .choice
            .options
            .iter()
            .all(|o| o.id != "region:0"));
        pick(&mut r, &mut t, "moveRegion", "region:1");
        assert_eq!(
            r.current_icons(see(&r, &src).unwrap(), 1).investigation
                + u32::from(branch != "friendly"),
            eyes
        );
        reject(&mut r, &mut t, 0, act(&src, "move", None));
        return (r, t);
    }
    if id == "BQ013" {
        fund(
            &mut g,
            0,
            "BQ009",
            if branch == "zero" {
                4
            } else if branch == "multiple" {
                2
            } else {
                1
            },
        );
        let spell = held(&mut g, id, 0);
        let first = field(&mut g, "BQ001", 0, 0);
        let second = field(&mut g, "BQ001", 0, 1);
        let ally = if g.players.len() == 4 { 1 } else { enemy };
        let foreign = field(&mut g, "BQ001", ally, 0);
        let tapped = field(&mut g, "JC125", enemy, 0);
        g.regions[0].cards.last_mut().unwrap().exhausted = true;
        let (mut r, mut t) = initial(g);
        let play = Action {
            region: Some(0),
            ..command("play", &spell, None)
        };
        if branch == "insufficient" {
            reject(&mut r, &mut t, 0, play);
            return (r, t);
        }
        apply_game(&mut r, &mut t, 0, play);
        until(&mut r, &mut t, "exhaustCost");
        assert_eq!(r.pending.as_ref().unwrap().choice.options.len(), 2);
        assert!(r
            .pending
            .as_ref()
            .unwrap()
            .choice
            .options
            .iter()
            .all(|o| o.id != foreign));
        choose(
            &mut r,
            &mut t,
            if branch == "zero" {
                vec![]
            } else {
                vec![first.clone(), second]
            },
        );
        settle(&mut r, &mut t);
        assert!(see(&r, &tapped).is_none());
        assert!(see(&r, &foreign).unwrap().exhausted);
        assert_eq!(see(&r, &first).is_none(), branch == "multiple");
        return (r, t);
    }
    let src = field(&mut g, id, 0, 0);
    let target = match branch {
        "asset" => {
            fund(&mut g, enemy, "JC125", 1);
            g.players[enemy].assets[0].id.clone()
        }
        "attachment" => {
            let host = g.regions[1].card.id.clone();
            attach(&mut g, "XQ42", &host, enemy)
        }
        _ => field(&mut g, "JC125", enemy, 1),
    };
    let (spell, hand) = if branch == "other-host" {
        fund(&mut g, 0, "XQ44", 2);
        let spell = held(&mut g, "XQ44", 0);
        let cards = deck(&mut g, 0, &["BQ102"]);
        (spell, cards[0].clone())
    } else {
        fund(&mut g, 0, "BQ009", 1);
        let spell = held(&mut g, "BQ011", 0);
        let hand = g.players[0].deck[0].id.clone();
        (spell, hand)
    };
    let (mut r, mut t) = initial(g);
    apply_game(&mut r, &mut t, 0, act(&src, "exhaust", Some(&target)));
    settle(&mut r, &mut t);
    let tired = match branch {
        "asset" => r.players[enemy].assets[0].exhausted,
        "attachment" => r.attachments[0].card.exhausted,
        _ => see(&r, &target).unwrap().exhausted,
    };
    assert!(tired && see(&r, &src).unwrap().exhausted);
    priority(&mut r, &mut t, 0);
    apply_game(
        &mut r,
        &mut t,
        0,
        command(
            "play",
            &spell,
            (branch == "other-host").then_some(target.as_str()),
        ),
    );
    until(
        &mut r,
        &mut t,
        if branch == "other-host" {
            "xq44_dream_seal_search"
        } else {
            "search"
        },
    );
    choose(&mut r, &mut t, vec![hand]);
    if branch != "other-host" {
        pick(&mut r, &mut t, "trigger", "accept");
    }
    settle(&mut r, &mut t);
    assert_eq!(see(&r, &src).unwrap().exhausted, branch == "other-host");
    (r, t)
}

fn hand_actions(mut g: Game, id: &str, branch: &str, enemy: usize) -> Trace {
    let src = held(&mut g, id, 0);
    if branch == "gamble" {
        fund(&mut g, 0, "BQ009", 2);
        for seat in 0..g.players.len() {
            held(&mut g, "JC125", seat);
        }
        let (mut r, mut t) = initial(g);
        apply_game(&mut r, &mut t, 0, act(&src, "gamble", None));
        assert!(r.players[0].graveyard.iter().any(|c| c.definition == id));
        assert_eq!(
            r.players[0].assets.iter().filter(|c| c.exhausted).count(),
            2
        );
        commits(&mut r, &mut t);
        assert_eq!(r.mystic_history.len(), 1);
        return (r, t);
    }
    if id == "BQ002" {
        g.players[0].society_zone.secrecy = u32::from(branch == "moon");
        fund(&mut g, 0, "BQ009", 2);
        let equip = held(&mut g, "JC116", 0);
        let (mut r, mut t) = initial(g);
        apply_game(&mut r, &mut t, 0, deploy(&src, Some(0)));
        settle(&mut r, &mut t);
        let c = &r.regions[0].cards[0];
        assert_eq!(
            r.current_icons(c, 0).investigation,
            u32::from(branch == "moon")
                + hegemony_server::catalog::card(id)
                    .permanent_icons
                    .investigation
        );
        let target = c.id.clone();
        priority(&mut r, &mut t, 0);
        reject(&mut r, &mut t, 0, command("play", &equip, Some(&target)));
        return (r, t);
    }
    if id == "XG43" {
        let target = if branch == "self" {
            0
        } else if branch == "other" && g.players.len() == 4 {
            1
        } else {
            enemy
        };
        let n: usize = if branch == "short" { 1 } else { 3 };
        let cards = (0..n)
            .map(|_| held(&mut g, "JC125", target))
            .collect::<Vec<_>>();
        fund(&mut g, 0, "JC029", 3);
        let (mut r, mut t) = initial(g);
        apply_game(
            &mut r,
            &mut t,
            0,
            command("play", &src, Some(&format!("p{target}"))),
        );
        until(&mut r, &mut t, "discard");
        assert_eq!(r.pending.as_ref().unwrap().seat, target);
        choose(&mut r, &mut t, cards.into_iter().rev().take(2).collect());
        assert_eq!(r.players[target].hand.len(), n.saturating_sub(2));
        return (r, t);
    }
    if id == "BQ011" {
        g.players[0].society_zone.secrecy = u32::from(branch != "one");
        fund(&mut g, 0, "BQ009", 1);
        let cards = deck(
            &mut g,
            0,
            if branch == "short" {
                &["JC125"; 2]
            } else {
                &["JC125"; 5]
            },
        );
        let n = match branch {
            "one" => 1,
            "three" => 3,
            _ => 2,
        };
        let (mut r, mut t) = initial(g);
        apply_game(&mut r, &mut t, 0, command("play", &src, None));
        until(&mut r, &mut t, "search");
        assert_eq!(r.pending.as_ref().unwrap().choice.min, Some(n));
        choose(&mut r, &mut t, cards.into_iter().rev().take(n).collect());
        assert_eq!(seals(&r, 0, "JC125"), n);
        return (r, t);
    }
    if id == "BQ014" {
        let marks = match branch {
            "full" => 0,
            "discount" => 2,
            _ => 5,
        };
        g.players[0].society_zone.secrecy = marks;
        fund(&mut g, 0, "BQ009", 4);
        let card = g.players[0].deck[1].definition.clone();
        let (mut r, mut t) = initial(g);
        apply_game(&mut r, &mut t, 0, command("play", &src, None));
        assert_eq!(
            r.players[0].assets.iter().filter(|c| c.exhausted).count(),
            4usize.saturating_sub(marks as usize)
        );
        until(&mut r, &mut t, "handSeal");
        assert_eq!(r.pending.as_ref().unwrap().choice.options.len(), 3);
        let chosen = r.players[0].hand[1].id.clone();
        choose(&mut r, &mut t, vec![chosen]);
        assert_eq!((r.players[0].hand.len(), seals(&r, 0, &card)), (2, 1));
        return (r, t);
    }
    if id == "BQ012" {
        g.players[0].society_zone.divination = u32::from(branch != "one");
        g.players[enemy].society_zone.divination = 4;
        fund(&mut g, 0, "BQ009", 2);
        let cards = deck(
            &mut g,
            0,
            match branch {
                "empty" => &[],
                "short" => &["BQ009"],
                _ => &["JC122", "BQ009", "JC125"],
            },
        );
        let (mut r, mut t) = initial(g);
        apply_game(&mut r, &mut t, 0, command("play", &src, None));
        let n = if branch == "one" { 1 } else { 2 };
        if !cards.is_empty() {
            until(&mut r, &mut t, "investigation");
            let p = r.pending.clone().unwrap();
            assert_eq!(p.choice.options.len(), n.min(cards.len()));
            apply_game(
                &mut r,
                &mut t,
                0,
                Action {
                    choice_id: Some(p.choice.id.clone()),
                    top: Some(cards[1..n.min(cards.len())].to_vec()),
                    bottom: Some(vec![cards[0].clone()]),
                    ..Action::new("choose")
                },
            );
        }
        settle(&mut r, &mut t);
        assert_eq!(r.players[0].society_zone.divination, n as u32);
        assert_eq!(r.players[enemy].society_zone.divination, 4);
        assert_eq!(r.players[0].eliminated, cards.len() < n);
        assert_eq!(r.players[0].hand.len(), if cards.len() < n { 0 } else { n });
        if branch == "two" {
            assert_eq!(r.players[0].hand[0].definition, "BQ009");
        }
        return (r, t);
    }
    fund(&mut g, 0, "BQ009", 9);
    if branch == "empty" {
        deck(&mut g, 0, &[]);
    } else {
        deck(&mut g, 0, &["BQ009", "BQ009", "JC125"]);
    }
    let gamble = contest_cards(&mut g, "JC125", "JC125");
    let draw = held(&mut g, "BQ012", 0);
    fund(&mut g, 0, "BQ009", 2);
    let (mut r, mut t) = initial(g);
    apply_game(&mut r, &mut t, 0, command("play", &src, None));
    assert!(r
        .stack
        .iter()
        .all(|s| s.card.as_ref().is_none_or(|c| c.definition != "BQ015")));
    assert!(r.players[0].cannot_draw && r.players[1..].iter().all(|p| !p.cannot_draw));
    assert_eq!(seals(&r, 0, "BQ009"), if branch == "deck" { 2 } else { 0 });
    if branch == "deck" {
        for _ in 0..2 {
            pick(&mut r, &mut t, "trigger", "");
        }
    }
    settle(&mut r, &mut t);
    priority(&mut r, &mut t, 0);
    apply_game(&mut r, &mut t, 0, act(&gamble, "gamble", None));
    commits(&mut r, &mut t);
    settle(&mut r, &mut t);
    assert_eq!(r.players[0].deck.len(), 1);
    priority(&mut r, &mut t, 0);
    apply_game(&mut r, &mut t, 0, command("play", &draw, None));
    settle(&mut r, &mut t);
    assert!(r.players[0].hand.is_empty() && !r.players[0].eliminated);
    assert_eq!(r.players[0].deck.len(), 1);
    next_window(&mut r, &mut t, |w| matches!(w, Window::Draw));
    next_window(&mut r, &mut t, |w| matches!(w, Window::Action(_)));
    assert!(r.players[0].hand.is_empty() && !r.players[0].eliminated);
    assert!(r.players[1..].iter().all(|p| !p.hand.is_empty()));
    (r, t)
}

fn anchor_and_inspect(mut g: Game, id: &str, branch: &str, enemy: usize) -> Trace {
    if id == "BQ010" && branch == "inspect" {
        fund(&mut g, 0, "BQ009", 2);
        let src = held(&mut g, id, 0);
        let hand = held(&mut g, "JC122", enemy);
        let (mut r, mut t) = initial(g);
        apply_game(
            &mut r,
            &mut t,
            0,
            command("play", &src, Some(&format!("p{enemy}"))),
        );
        inspect(&mut r, &mut t, &[hand]);
        assert_eq!(r.players[0].hand.len(), 1);
        return (r, t);
    }
    if id == "BQ010" {
        if branch == "yellow" {
            fund(&mut g, 0, "BQ009", 1);
        }
        let gamble = contest_cards(&mut g, id, "JC125");
        let (mut r, mut t) = initial(g);
        apply_game(&mut r, &mut t, 0, act(&gamble, "gamble", None));
        commits(&mut r, &mut t);
        rewards(&mut r, &mut t);
        assert_eq!(r.mystic_history.last().unwrap().shown[0].value, 3);
        if branch == "yellow" {
            pick(&mut r, &mut t, "trigger", "p0");
            let hand = r.players[0]
                .hand
                .iter()
                .map(|c| c.id.clone())
                .collect::<Vec<_>>();
            inspect(&mut r, &mut t, &hand);
        }
        assert_eq!(seals(&r, 0, id), usize::from(branch == "yellow"));
        return (r, t);
    }
    let src = held(&mut g, id, 0);
    if branch == "play" {
        let (mut r, mut t) = initial(g);
        apply_game(&mut r, &mut t, 0, command("play", &src, None));
        settle(&mut r, &mut t);
        assert_eq!(r.players[0].graveyard.last().unwrap().definition, id);
        assert!(r.sealed_cards.is_empty());
        return (r, t);
    }
    if branch == "wrong-host" {
        let host = field(&mut g, "JC125", 0, 0);
        let sealer = field(&mut g, "XQ40", 0, 0);
        fund(&mut g, 0, "BQ009", 2);
        let (mut r, mut t) = initial(g);
        apply_game(
            &mut r,
            &mut t,
            0,
            act(&sealer, "draw-hand-seal", Some(&host)),
        );
        pick(&mut r, &mut t, "handSeal", &src);
        settle(&mut r, &mut t);
        assert!(r
            .sealed_cards
            .iter()
            .any(|s| s.host_id == host && s.card.definition == id));
        return (r, t);
    }
    let dealer = hidden(&mut g, "BQ001", 0, 0);
    fund(&mut g, 0, "BQ009", 1);
    let target = if branch == "repress-self" {
        0
    } else if g.players.len() == 4 {
        1
    } else {
        enemy
    };
    let team = g.team(target);
    g.regions[1].influence[team] = 2;
    let (mut r, mut t) = initial(g);
    apply_game(&mut r, &mut t, 0, command("reveal", &dealer, None));
    pick(&mut r, &mut t, "trigger", "accept");
    pick(&mut r, &mut t, "handSeal", &src);
    pick(
        &mut r,
        &mut t,
        "trigger",
        match branch {
            "forecast" => "forecast",
            "decline" => "",
            _ => "repress",
        },
    );
    if branch.starts_with("repress") {
        pick(&mut r, &mut t, "trigger", &format!("p{target}"));
        until(&mut r, &mut t, "target");
        assert_eq!(r.pending.as_ref().unwrap().seat, target);
        pick(&mut r, &mut t, "target", "region:1");
        assert_eq!(r.regions[1].influence[team], 1);
    } else if branch == "forecast" {
        until(&mut r, &mut t, "investigation");
        assert_eq!(r.pending.as_ref().unwrap().choice.options.len(), 1);
        let (s, a) = pick_choice(&r);
        apply_game(&mut r, &mut t, s, a);
    }
    assert_eq!(seals(&r, 0, id), 1);
    (r, t)
}
