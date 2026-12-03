use super::{
    dreamwalker::{command, pick},
    dreamwalker02::deploy,
    next20::{choose, deck, field, fund, held, initial, pass},
    *,
};

pub(super) fn record(writer: &mut FixtureWriter) {
    for mode in ["duel", "teams"] {
        writer.push(borrowed_asset(mode));
        for &(id, branches) in CASES {
            for branch in branches {
                writer.push(card_case(mode, id, branch));
            }
        }
    }
    writer.push(terminal_stack());
}

fn borrowed_asset(mode: &str) -> Value {
    let seed = if mode == "duel" {
        u64::MAX
    } else {
        9007199254740993
    };
    let mut g = prepared_game(mode, "102938475610293847561041", seed);
    let owner = g.capacity() / 2;
    g.window = Some(Window::Action(1));
    g.first_team = 1;
    g.active_team = 1;
    g.priority_team = 1;
    deck(&mut g, 0, &[]);
    fund(&mut g, owner, "JC125", 2);
    fund(&mut g, 0, "JC125", 1);
    let spy = held(&mut g, "WM076", owner);
    let fate = held(&mut g, "WM084", 0);
    let (mut r, mut t) = initial(g);
    apply_game(&mut r, &mut t, owner, deploy(&spy, Some(0)));
    pick(&mut r, &mut t, "trigger", "p0");
    while !r.stack.is_empty() {
        pass(&mut r, &mut t);
    }
    while !r
        .legal_actions(0)
        .iter()
        .any(|a| a.action.card_id.as_ref() == Some(&fate) && a.action.kind == "play")
    {
        pass(&mut r, &mut t);
    }
    apply_game(&mut r, &mut t, 0, command("play", &fate, None));
    pick(&mut r, &mut t, "seatModes", "1");
    let mut asset = None;
    while !r.players[0].eliminated {
        if let Some(card) = r.players[0].assets.iter().find(|c| c.owner == owner) {
            asset = Some((card.id.clone(), card.exhausted));
        }
        if let Some(p) = &r.pending {
            let selected = p
                .choice
                .options
                .first()
                .map(|o| o.id.clone())
                .into_iter()
                .collect();
            choose(&mut r, &mut t, selected);
        } else {
            pass(&mut r, &mut t);
        }
    }
    let (id, exhausted) = asset.unwrap();
    let returned = r.players[owner].assets.iter().find(|c| c.id == id).unwrap();
    assert_eq!(
        (
            &returned.definition,
            returned.controller,
            returned.exhausted
        ),
        (&"WM076".to_string(), owner, exhausted)
    );
    json!({"name":format!("p3b11-wm084-elimination-{mode}"),"seed":seed.to_string(),"steps":t,"syntheticInitialLayout":true,"postInitialStateInjection":false})
}

fn terminal_stack() -> Value {
    let mut g = prepared_game("duel", "102938475610293847561042", u64::MAX);
    g.window = Some(Window::Action(1));
    g.active_team = 1;
    g.priority_team = 1;
    g.players[0].society_zone.secrecy = 1;
    deck(&mut g, 0, &[]);
    fund(&mut g, 1, "JC002", 5);
    let construct = held(&mut g, "LC18", 1);
    let mutant = field(&mut g, "WM067", 0, 0);
    let host = field(&mut g, "LC24", 1, 0);
    let (mut r, mut t) = initial(g);
    apply_game(&mut r, &mut t, 1, deploy(&construct, Some(0)));
    super::dreamwalker02::priority(&mut r, &mut t, 0);
    apply_game(
        &mut r,
        &mut t,
        0,
        Action {
            ability_id: Some("seal".into()),
            ..command("activate", &mutant, Some(&host))
        },
    );
    pick(&mut r, &mut t, "hostReadiness", "exhaust");
    assert!(r.players[0].eliminated);
    assert_eq!(r.status, "finished");
    let card = r.stack[0].card.as_ref().unwrap();
    assert_eq!((card.definition.as_str(), card.owner), ("LC18", 1));
    json!({"name":"p3b11-lc18-terminal-stack-duel","seed":u64::MAX.to_string(),"steps":t,"syntheticInitialLayout":true,"postInitialStateInjection":false})
}

#[test]
fn owner_keeps_cards_after_elimination() {
    borrowed_asset("duel");
    borrowed_asset("teams");
    terminal_stack();
}

const CASES: &[(&str, &[&str])] = &[
    ("LC29", &["honor", "rescue"]),
    ("JZ71", &["self", "shiki"]),
    ("LC13", &["seal", "decline", "ordinary", "campaign"]),
    ("WM048", &["moon", "clear"]),
    ("WM053", &["short", "four", "replace"]),
    ("WM052", &["public"]),
    (
        "WM054",
        &["grave", "enemyDiscard", "otherEnemy", "friendlyDiscard"],
    ),
    ("JC127", &["two", "three"]),
];

pub(super) fn act(id: &str, key: &str, target: Option<&str>) -> Action {
    Action {
        ability_id: Some(key.into()),
        ..command("activate", id, target)
    }
}
pub(super) fn region_action(action: Action, region: usize) -> Action {
    Action {
        region: Some(region),
        ..action
    }
}

#[test]
fn printed_cards() {
    for (id, subtitle) in [
        ("LC14", "上帝之声"),
        ("LC15", "超凡入圣"),
        ("JZ71", "南柯一梦"),
        ("WM048", "易形者"),
        ("ZHWM048", "易形者"),
    ] {
        assert_eq!(catalog::card(id).subtitle.as_deref(), Some(subtitle));
    }
    for &(id, branches) in CASES {
        for branch in branches {
            for mode in ["duel", "teams"] {
                card_case(mode, id, branch);
            }
        }
    }
}
fn card_case(mode: &str, id: &str, b: &str) -> Value {
    use super::{
        dreamwalker::attach,
        dreamwalker02::sealed,
        next20::{grave, until},
        veil07::finish,
    };
    let seed = if mode == "duel" {
        u64::MAX
    } else {
        9007199254740993
    };
    let mut g = prepared_game(mode, "102938475610293847561043", seed);
    let enemy = g.capacity() - 1;
    for s in 0..g.capacity() {
        deck(&mut g, s, &["JC125"; 8]);
    }
    let t = match id {
        "LC29" => {
            fund(&mut g, 0, "JC125", 2);
            let c = held(&mut g, id, 0);
            let rescued = field(&mut g, "JC125", enemy, 0);
            g.regions[0].cards[0].controller = 0;
            let (mut r, mut t) = initial(g);
            apply_game(
                &mut r,
                &mut t,
                0,
                Action {
                    option: Some(b.into()),
                    ..command("play", &c, (b == "rescue").then_some(rescued.as_str()))
                },
            );
            finish(&mut r, &mut t, false, None);
            if b == "honor" {
                assert_eq!(r.players[0].honor, 2);
            } else {
                assert_eq!(r.players[enemy].hand.len(), 1);
            }
            t
        }
        "JZ71" => {
            let target = field(&mut g, id, enemy, 0);
            let playing = if b == "self" {
                fund(&mut g, 0, "LC23", 4);
                fund(&mut g, 0, "LC24", 1);
                held(&mut g, id, 0)
            } else {
                field(&mut g, id, 0, 0);
                fund(&mut g, 0, "JC080", 1);
                held(&mut g, "JZ72", 0)
            };
            deck(&mut g, 0, &["JC125", "LC23", "LC24"]);
            let (mut r, mut t) = initial(g);
            apply_game(&mut r, &mut t, 0, deploy(&playing, Some(0)));
            pick(&mut r, &mut t, "trigger", &target);
            until(&mut r, &mut t, "investigation");
            let p = r.pending.as_ref().unwrap();
            let mut ids: Vec<_> = p.choice.options.iter().map(|o| o.id.clone()).collect();
            ids.reverse();
            let a = Action {
                choice_id: Some(p.choice.id.clone()),
                top: Some(ids),
                bottom: Some(vec![]),
                ..Action::new("choose")
            };
            apply_game(&mut r, &mut t, 0, a);
            finish(&mut r, &mut t, true, None);
            assert!(r
                .sealed_cards
                .iter()
                .any(|s| s.host_id == target && s.card.definition == "LC24"));
            t
        }
        "LC13" => {
            let host = g.regions[0].card.id.clone();
            attach(&mut g, "TK002", &host, 0);
            if b == "campaign" {
                g.campaign_threat = Some(2);
            }
            fund(&mut g, 0, "JC080", 1);
            let c = held(&mut g, id, 0);
            let sealing = b == "seal" || b == "decline";
            let (mut r, mut t) = initial(g);
            apply_game(
                &mut r,
                &mut t,
                0,
                Action {
                    option: Some(if sealing { "seal" } else { "answer" }.into()),
                    region: sealing.then_some(0),
                    ..command("play", &c, None)
                },
            );
            until(&mut r, &mut t, "investigation");
            let (s, a) = pick_choice(&r.game);
            apply_game(&mut r, &mut t, s, a);
            if sealing {
                pick(
                    &mut r,
                    &mut t,
                    "sealResolving",
                    if b == "seal" { "seal" } else { "" },
                );
            }
            finish(&mut r, &mut t, false, None);
            assert_eq!(r.players[0].hand.len(), 1);
            assert_eq!(r.campaign_threat, (b == "campaign").then_some(1));
            assert_eq!(
                r.sealed_cards
                    .iter()
                    .any(|s| s.host_id == host && s.card.definition == id),
                b == "seal"
            );
            t
        }
        "WM048" => {
            let c = field(&mut g, id, 0, 0);
            fund(&mut g, 0, "JC125", 2);
            g.players[0].society_zone.secrecy = u32::from(b == "moon");
            sealed(&mut g, "JC125", enemy, &c);
            let (mut r, mut t) = initial(g);
            assert_eq!(
                r.game.view(0).regions[0].characters[0]
                    .current_renown
                    .is_some(),
                b == "moon"
            );
            for face in ["ZHWM048", "WM048"] {
                super::dreamwalker02::priority(&mut r, &mut t, 0);
                apply_game(&mut r, &mut t, 0, act(&c, "transform", None));
                finish(&mut r, &mut t, false, None);
                assert_eq!(r.regions[0].cards[0].definition, face);
                let v = &r.game.view(0).regions[0].characters[0];
                assert_eq!(
                    v.current_mobility.is_some(),
                    face == "ZHWM048" && b == "moon"
                );
                assert_eq!(v.current_renown.is_some(), face == "WM048" && b == "moon");
                assert_eq!(r.regions[0].cards[0].id, c);
                assert_eq!(r.sealed_cards[0].host_id, c);
            }
            t
        }
        "WM053" => {
            fund(&mut g, 0, "JC080", 4);
            for _ in 0..if b == "four" { 4 } else { 1 } {
                held(&mut g, "JC125", 0);
            }
            let c = held(&mut g, id, 0);
            if b == "replace" {
                let region = g.regions[0].card.id.clone();
                let lab = attach(&mut g, "BQ076", &region, 0);
                sealed(&mut g, "LC24", 0, &lab);
            }
            let (mut r, mut t) = initial(g);
            apply_game(&mut r, &mut t, 0, command("play", &c, None));
            finish(&mut r, &mut t, false, None);
            assert_eq!(r.players[0].hand.len(), if b == "replace" { 2 } else { 4 });
            t
        }
        "WM052" => {
            fund(&mut g, 0, "JC080", 1);
            let c = held(&mut g, id, 0);
            let public = held(&mut g, "JZ47", 0);
            let dest = g.regions.len() - 1;
            let (mut r, mut t) = initial(g);
            apply_game(
                &mut r,
                &mut t,
                0,
                region_action(command("play", &c, None), dest),
            );
            pick(&mut r, &mut t, "showCharacter", &public);
            assert!(r.regions[dest]
                .cards
                .iter()
                .any(|c| c.definition == "JZ47" && c.face_down && c.controller == 0));
            t
        }
        "WM054" => {
            let shrine = attach(&mut g, id, "society:p0", 0);
            let (mut r, mut t) = if b == "grave" {
                fund(&mut g, 0, "JC125", 1);
                let target = grave(&mut g, "LC24", enemy);
                let (mut r, mut t) = initial(g);
                apply_game(&mut r, &mut t, 0, act(&shrine, "enshrine", Some(&target)));
                (r, t)
            } else {
                let by = match b {
                    "otherEnemy" => g.capacity() / 2,
                    "friendlyDiscard" => g.capacity() / 2 - 1,
                    _ => enemy,
                };
                let spell = held(&mut g, "XG43", by);
                fund(&mut g, by, "JC030", 8);
                held(&mut g, "LC24", 0);
                g.active_team = g.team(by);
                g.priority_team = g.team(by);
                g.window = Some(Window::Action(g.team(by)));
                let (mut r, mut t) = initial(g);
                apply_game(&mut r, &mut t, by, command("play", &spell, Some("p0")));
                (r, t)
            };
            finish(&mut r, &mut t, false, None);
            if b == "grave" {
                assert_eq!(r.players[enemy].deck.last().unwrap().definition, "LC24");
            } else {
                assert_eq!(r.players[0].hand.len(), usize::from(b != "friendlyDiscard"));
            }
            t
        }
        "JC127" => {
            let host = g.regions[0].card.id.clone();
            attach(&mut g, "XG44", &host, enemy);
            field(&mut g, "JC125", 0, 0);
            field(&mut g, "JC125", enemy, 0);
            g.regions[0].influence = [1, 2];
            g.regions[0].card.time_markers = if b == "two" { 2 } else { 3 };
            fund(&mut g, 0, "JC042", 3);
            let c = held(&mut g, id, 0);
            let (mut r, mut t) = initial(g);
            apply_game(
                &mut r,
                &mut t,
                0,
                region_action(command("play", &c, None), 0),
            );
            finish(&mut r, &mut t, false, None);
            assert_eq!(r.regions[0].influence, [0, 0]);
            assert_eq!(r.regions[0].cards.len(), if b == "two" { 2 } else { 0 });
            assert_eq!(r.attachments.len(), 1);
            t
        }
        _ => panic!("{id}"),
    };
    json!({"name":format!("p3b11-{id}-{b}-{mode}"),"seed":seed.to_string(),"steps":t,"effectCards":[id],"syntheticInitialLayout":true,"postInitialStateInjection":false})
}
