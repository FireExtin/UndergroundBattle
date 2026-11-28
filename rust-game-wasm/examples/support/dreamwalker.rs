//! Prepared layouts followed exclusively by room commands. record_transition restores every receipt.
use super::{
    next20::{choose, deck, field, fund, grave, held, initial, pass, settle, until},
    *,
};
use hegemony_server::model::{Card, SealedCard};

pub(super) fn record(writer: &mut FixtureWriter) {
    for mode in ["duel", "teams"] {
        for branch in ["full", "empty", "response"] {
            let mut tape = effect_pilot::scenario("JZ62", branch, mode);
            tape["name"] = format!("p3b01-JZ62-{branch}-{mode}").into();
            writer.push(tape);
        }
        for (id, branches) in [
            ("JC098", &["skip", "hidden", "move"][..]),
            ("WM083", &["play"][..]),
            ("JC109", &["end"][..]),
            ("JC099", &["reveal", "deploy", "exhausted"][..]),
            ("JC108", &["reset", "ready-effect"][..]),
            ("TK002", &["win"][..]),
            ("XQ42", &["win"][..]),
            ("JC101", &["grant", "restore"][..]),
            ("DQBQ03", &["win"][..]),
            ("WM095", &["owner", "other", "self"][..]),
            ("JC100", &["pay", "decline", "duration", "external"][..]),
            ("JC110", &["ready", "exhaust", "decline", "invalid"][..]),
            ("CQ32", &["nightmare", "ordinary", "tie"][..]),
            ("WM066", &["self", "observed", "attachment", "lost-purple", "wrong-host", "no-purple", "moon", "sun"][..]),
        ] {
            for branch in branches {
                writer.push(case(id, branch, mode));
            }
        }
    }
}

pub(super) fn command(kind: &str, source: &str, target: Option<&str>) -> Action {
    Action { card_id: Some(source.into()), target_id: target.map(str::to_owned), ..Action::new(kind) }
}
fn activate(source: &str, key: &str, target: &str) -> Action {
    Action { ability_id: Some(key.into()), ..command("activate", source, Some(target)) }
}
pub(super) fn attach(g: &mut Game, id: &str, host: &str, seat: usize) -> String {
    let card = g.make_card(id, seat);
    let instance = card.id.clone();
    g.attachments.push(Attachment { card, host_id: host.into() });
    instance
}
pub(super) fn pick(r: &mut RoomEnvelope, steps: &mut Vec<Value>, kind: &str, id: &str) {
    until(r, steps, kind);
    choose(r, steps, if id.is_empty() { vec![] } else { vec![id.into()] });
}
pub(super) fn next_window(r: &mut RoomEnvelope, steps: &mut Vec<Value>, reached: impl Fn(&Window) -> bool) {
    for _ in 0..256 {
        if r.window.as_ref().is_some_and(&reached) {
            return;
        }
        if r.pending.is_some() {
            let (s, a) = pick_choice(&r.game);
            apply_game(r, steps, s, a);
        } else {
            pass(r, steps);
        }
    }
    panic!("window did not advance");
}
pub(super) fn see<'a>(g: &'a Game, id: &str) -> Option<&'a Card> {
    g.regions.iter().flat_map(|r| &r.cards).find(|c| c.id == id)
}

fn case(id: &str, branch: &str, mode: &str) -> Value {
    let seed = if mode == "duel" { u64::MAX } else { 9007199254740993 };
    let mut g = prepared_game(mode, "102938475610293847561029", seed);
    let enemy = g.players.len() / 2;
    let other = if mode == "teams" { 1 } else { enemy };
    for seat in 0..g.players.len() {
        deck(&mut g, seat, &["JC125"; 8]);
    }
    if branch == "duration" || branch == "nightmare" {
        for district in &mut g.regions {
            district.skip = true;
        }
    }
    let steps = match id {
        "JC098" => {
            let crowd = field(&mut g, id, enemy, 0);
            g.regions[0].cards[0].exhausted = true;
            let action = match branch {
                "move" => {
                    fund(&mut g, 0, "JC125", 1);
                    let ghost = field(&mut g, "XG25", 0, 1);
                    Some(activate(&ghost, "next20-xg25-move", &crowd))
                }
                "hidden" => {
                    fund(&mut g, 0, "JC063", 3);
                    let chase = held(&mut g, "JC063", 0);
                    Some(Action { option: Some("hide".into()), ..command("play", &chase, Some(&crowd)) })
                }
                _ => None,
            };
            let (mut r, mut t) = initial(g);
            assert_eq!(r.current_icons(see(&r, &crowd).unwrap(), 0).combat, 1);
            if let Some(a) = action {
                apply_game(&mut r, &mut t, 0, a);
                settle(&mut r, &mut t);
            }
            assert_eq!(r.regions[1].cards.iter().any(|c| c.id == crowd), branch == "move");
            assert_eq!(r.regions[0].cards.iter().any(|c| c.face_down), branch == "hidden");
            for region in 0..2 {
                next_window(&mut r, &mut t, |w| matches!(w, Window::Before(i, _) if *i == region));
                let skip = (region == 0 && branch == "skip") || (region == 1 && branch == "move");
                assert_eq!(r.window, Some(Window::Before(region, usize::from(skip))));
            }
            t
        }
        "WM083" | "CQ32" => {
            fund(&mut g, 0, "JZ62", 5);
            let src = held(&mut g, id, 0);
            let victim = field(&mut g, "JC125", enemy, 2);
            let burial = grave(&mut g, if branch == "ordinary" { "JC125" } else { "JC100" }, 0);
            for seat in 0..g.players.len() {
                let d = if seat == 0 {
                    if id == "WM083" {
                        "WM083"
                    } else {
                        "JC110"
                    }
                } else if seat == enemy && branch == "tie" {
                    "JC108"
                } else if seat == 1 && mode == "teams" && branch != "tie" {
                    "JC110"
                } else {
                    "JC125"
                };
                deck(&mut g, seat, &[d]);
            }
            let (mut r, mut t) = initial(g);
            let action = if id == "CQ32" {
                Action { region: Some(2), ..command("deploy", &src, None) }
            } else {
                command("play", &src, None)
            };
            apply_game(&mut r, &mut t, 0, action);
            if id == "CQ32" {
                pick(&mut r, &mut t, "trigger", "accept");
            }
            for _ in 0..r.players.len() {
                until(&mut r, &mut t, "mystic-commit");
                let shown = r.pending.as_ref().unwrap().choice.options[0].id.clone();
                choose(&mut r, &mut t, vec![shown]);
            }
            let outcome = r.mystic_history.last().unwrap();
            assert_eq!(outcome.shown[0].value, 5);
            if mode == "teams" && branch != "tie" {
                assert_eq!(outcome.shown[1].value, 3);
            }
            assert_eq!(outcome.winner_team.is_none(), branch == "tie");
            if id == "CQ32" && branch != "tie" {
                while r.pending.as_ref().is_some_and(|p| p.choice.kind == "mystic-reward") {
                    choose(&mut r, &mut t, vec![]);
                }
                pick(&mut r, &mut t, "trigger", &victim);
                pick(&mut r, &mut t, "graveSeal", &burial);
                assert!(r.sealed_cards.iter().any(|s| s.host_id == victim));
                assert_eq!(see(&r, &victim).unwrap().controller, if branch == "nightmare" { 0 } else { enemy });
            }
            settle(&mut r, &mut t);
            if branch == "nightmare" {
                next_window(&mut r, &mut t, |w| matches!(w, Window::Prepare));
                assert_eq!(see(&r, &victim).unwrap().controller, enemy);
            }
            t
        }
        "JC109" => {
            let host = field(&mut g, id, 0, 2);
            let old = g.make_card("JC125", enemy);
            g.sealed_cards.push(SealedCard { card: old, host_id: host.clone() });
            deck(&mut g, 0, &["JC125", "JC099"]);
            g.first_team = 1;
            g.window = Some(Window::After(g.regions.len() - 1, 2));
            let (mut r, mut t) = initial(g);
            pick(&mut r, &mut t, "trigger", "accept");
            until(&mut r, &mut t, "spirit_search");
            let opts = &r.pending.as_ref().unwrap().choice.options;
            assert_eq!(opts.len(), 1);
            let selected = opts[0].id.clone();
            choose(&mut r, &mut t, vec![selected]);
            assert_eq!(r.current_icons(see(&r, &host).unwrap(), 2).combat, 2);
            t
        }
        "JC100" if branch == "external" => {
            let source = field(&mut g, "JC108", 0, 1);
            let host = field(&mut g, "JC125", enemy, 1);
            fund(&mut g, 0, "JC125", 2);
            deck(&mut g, 0, &[id]);
            let (mut r, mut t) = initial(g);
            apply_game(&mut r, &mut t, 0, activate(&source, "seal-top", &host));
            pick(&mut r, &mut t, "trigger", "accept");
            pick(&mut r, &mut t, "payAssets", "pay");
            assert!(see(&r, &host).is_none() && r.players[0].hand.iter().any(|c| c.definition == id));
            t
        }
        "JC099" | "JC100" => {
            fund(&mut g, 0, "JZ62", 6);
            let enemy_card = if branch == "duration" {
                "JZ62"
            } else if id == "JC099" {
                "JC110"
            } else {
                "JC125"
            };
            let host = field(&mut g, enemy_card, enemy, 2);
            let remote = field(&mut g, "JC110", enemy, 1);
            let seal = g.make_card("JC125", enemy);
            g.sealed_cards.push(SealedCard { card: seal, host_id: remote.clone() });
            let friend = field(&mut g, "JC110", if mode == "teams" { 1 } else { 0 }, 1);
            let seal = g.make_card("JC125", enemy);
            g.sealed_cards.push(SealedCard { card: seal, host_id: friend.clone() });
            let hand_actions = if branch == "exhausted" {
                fund(&mut g, 0, "JC125", 8);
                vec![held(&mut g, "JC110", 0), held(&mut g, "JC110", 0)]
            } else {
                vec![]
            };
            let deck_before = g.players[0].deck.clone();
            let src = if branch == "deploy" {
                held(&mut g, id, 0)
            } else {
                let src = field(&mut g, id, 0, 2);
                g.regions[2].cards.last_mut().unwrap().face_down = true;
                src
            };
            let (mut r, mut t) = initial(g);
            let a = if branch == "deploy" {
                Action { region: Some(2), ..command("deploy", &src, None) }
            } else {
                command("reveal", &src, None)
            };
            apply_game(&mut r, &mut t, 0, a);
            if branch != "deploy" {
                pick(&mut r, &mut t, "trigger", &host);
            }
            if id == "JC100" {
                pick(&mut r, &mut t, "trigger", "accept");
                pick(&mut r, &mut t, "payAssets", if branch == "decline" { "" } else { "pay" });
                if branch == "pay" {
                    assert!(see(&r, &host).is_none());
                    assert!(r.players[0].hand.iter().any(|c| c.definition == id));
                } else {
                    assert!(r.sealed_cards.iter().any(|s| s.host_id == host && s.card.definition == id));
                    if branch == "duration" {
                        assert_eq!(r.defense(see(&r, &host).unwrap(), 2), 1);
                        next_window(&mut r, &mut t, |w| matches!(w, Window::Prepare));
                        assert_eq!(r.defense(see(&r, &host).unwrap(), 2), 2);
                    }
                }
            } else {
                settle(&mut r, &mut t);
                assert_eq!(r.current_magic_count(see(&r, &remote).unwrap()), 0);
                assert_eq!(r.current_magic_count(see(&r, &host).unwrap()), u32::from(branch == "deploy"));
                assert_eq!(r.players[0].deck, deck_before[usize::from(branch != "deploy")..]);
                assert_eq!(r.current_magic_count(see(&r, &friend).unwrap()), 1);
                let ghost = r.regions[2].cards.iter().find(|c| c.definition == "JC099").unwrap().id.clone();
                for (card, mode) in hand_actions.iter().zip(["exhaust", "ready"]) {
                    apply_game(&mut r, &mut t, 0, activate(card, "seal-from-hand", &ghost));
                    pick(&mut r, &mut t, "trigger", "accept");
                    pick(&mut r, &mut t, "hostReadiness", mode);
                    assert_eq!(r.current_magic_count(see(&r, &remote).unwrap()), u32::from(mode == "exhaust"));
                    settle(&mut r, &mut t);
                }
            }
            t
        }
        "JC108" => {
            let src = field(&mut g, id, 0, 2);
            let host = field(&mut g, "JC125", enemy, 1);
            g.regions[1].cards[0].exhausted = true;
            let ally = field(&mut g, "JC125", if mode == "teams" { 1 } else { 0 }, 1);
            g.regions[1].cards[1].exhausted = true;
            let c = g.make_card("JC125", 0);
            g.sealed_cards.push(SealedCard { card: c, host_id: ally.clone() });
            fund(&mut g, 0, "JC125", 1);
            if branch == "ready-effect" {
                deck(&mut g, 0, &["JC110"]);
            }
            g.window = Some(Window::End);
            let (mut r, mut t) = initial(g);
            apply_game(&mut r, &mut t, 0, activate(&src, "seal-top", &host));
            if branch == "ready-effect" {
                pick(&mut r, &mut t, "trigger", "accept");
                pick(&mut r, &mut t, "hostReadiness", "ready");
                assert!(!see(&r, &host).unwrap().exhausted);
            }
            settle(&mut r, &mut t);
            assert!(see(&r, &src).unwrap().exhausted);
            next_window(&mut r, &mut t, |w| matches!(w, Window::Prepare));
            assert_eq!(see(&r, &host).unwrap().exhausted, branch == "reset");
            assert!(!see(&r, &ally).unwrap().exhausted);
            t
        }
        "JC110" => {
            fund(&mut g, 0, "JC125", 4);
            fund(&mut g, enemy, "JC063", 3);
            let src = held(&mut g, id, 0);
            let reply = held(&mut g, "JC063", enemy);
            let host = field(&mut g, "JC125", enemy, 2);
            g.regions[2].cards[0].exhausted = branch == "ready";
            let (mut r, mut t) = initial(g);
            apply_game(&mut r, &mut t, 0, activate(&src, "seal-from-hand", &host));
            if branch == "invalid" {
                while r.priority_team != r.team(enemy) {
                    pass(&mut r, &mut t);
                }
                apply_game(
                    &mut r,
                    &mut t,
                    enemy,
                    Action { option: Some("hide".into()), ..command("play", &reply, Some(&host)) },
                );
                settle(&mut r, &mut t);
                assert!(r.players[0].graveyard.iter().any(|c| c.definition == id));
                assert!(r.sealed_cards.is_empty());
            } else {
                pick(&mut r, &mut t, "trigger", "accept");
                pick(&mut r, &mut t, "hostReadiness", if branch == "decline" { "" } else { branch });
                assert_eq!(see(&r, &host).unwrap().exhausted, branch == "exhaust");
                assert_eq!(r.sealed_cards[0].host_id, host);
            }
            assert_eq!(r.players[0].assets.iter().filter(|c| c.exhausted).count(), 4);
            t
        }
        "WM066" if branch == "attachment" => {
            field(&mut g, id, 0, 2);
            let site = g.regions[0].card.id.clone();
            let industry = attach(&mut g, "BQ092", &site, 0);
            fund(&mut g, 0, "BQ092", 1);
            fund(&mut g, 0, "JZ62", 1);
            let leak = held(&mut g, "BQ088", 0);
            let corpse = grave(&mut g, "XQ46", 0);
            let (mut r, mut t) = initial(g);
            apply_game(
                &mut r,
                &mut t,
                0,
                Action { region: Some(0), option: Some("seal".into()), ..command("play", &leak, Some(&industry)) },
            );
            pick(&mut r, &mut t, "bq088-seal", &corpse);
            pick(&mut r, &mut t, "trigger", "region:1");
            settle(&mut r, &mut t);
            assert!(r.sealed_cards.iter().any(|s| s.host_id == industry && s.card.definition == "XQ46"));
            assert_eq!(r.regions[1].cards.iter().filter(|c| c.definition == "TK005").count(), 1);
            t
        }
        "WM066" if matches!(branch, "moon" | "sun") => {
            g.players[0].society_zone.secrecy = u32::from(branch == "moon");
            let host = field(&mut g, id, 0, 1);
            let research = held(&mut g, "JC130", 0);
            let discarded = held(&mut g, id, 0);
            fund(&mut g, 0, "JC070", 5);
            let (mut r, mut t) = initial(g);
            assert_eq!(r.game.view(0).regions[1].characters[0].current_spirit_protection.is_some(), branch == "moon");
            apply_game(&mut r, &mut t, 0, command("play", &research, None));
            pick(&mut r, &mut t, "discard", &discarded);
            if branch == "moon" {
                pick(&mut r, &mut t, "rumor", &host);
                assert!(r.sealed_cards.iter().any(|s| s.card.definition == id));
            } else {
                assert!(r.players[0].graveyard.iter().any(|c| c.definition == id));
            }
            settle(&mut r, &mut t);
            t
        }
        "WM066" => {
            let src = field(&mut g, "JC108", 0, 2);
            if branch == "self" {
                deck(&mut g, 0, &[id]);
            } else {
                field(&mut g, id, 0, 2);
            }
            let host = field(&mut g, "JC125", if branch == "wrong-host" { other } else { 0 }, 2);
            fund(&mut g, 0, "JC125", 4);
            if branch != "no-purple" {
                fund(&mut g, 0, "JZ62", 1);
            }
            let purple = g.players[0].assets.last().unwrap().id.clone();
            let responder = field(&mut g, "XQ23", 0, 2);
            let (mut r, mut t) = initial(g);
            apply_game(&mut r, &mut t, 0, activate(&src, "seal-top", &host));
            if matches!(branch, "wrong-host" | "no-purple") {
                attachment_pass_top(&mut r, &mut t);
                assert!(r.pending.is_none() && r.effects.is_empty());
            } else {
                pick(&mut r, &mut t, "trigger", "region:1");
                assert!(r.pending.is_none());
                if branch == "lost-purple" {
                    while r.priority_team != 0 {
                        pass(&mut r, &mut t);
                    }
                    apply_game(&mut r, &mut t, 0, activate(&responder, "xq23-return-asset-become-asset", &purple));
                }
            }
            settle(&mut r, &mut t);
            assert_eq!(
                r.regions[1].cards.iter().filter(|c| c.definition == "TK005").count(),
                usize::from(matches!(branch, "self" | "observed"))
            );
            t
        }
        "TK002" | "XQ42" | "DQBQ03" => district_case(g, id, enemy),
        "JC101" => abyss_case(g, branch, enemy),
        "WM095" => radio_case(g, branch, other),
        _ => panic!("{id}"),
    };
    json!({"name": format!("p3b01-{id}-{branch}-{mode}"),"seed":seed.to_string(),"steps":steps,"syntheticInitialLayout":true})
}

fn district_case(mut g: Game, id: &str, enemy: usize) -> Vec<Value> {
    let district = if id == "DQBQ03" { id } else { "DQJC115" };
    g.regions[0].card = g.make_card(district, 0);
    let original = g.regions[0].card.id.clone();
    g.regions[0].influence[0] = catalog::card(district).threshold.unwrap() - 1;
    field(&mut g, "JC002", 0, 0);
    let remote = field(&mut g, "JC125", enemy, 1);
    g.regions[1].cards[0].controller = 0;
    let hidden = field(&mut g, "JC125", enemy, 1);
    g.regions[1].cards.last_mut().unwrap().face_down = true;
    let generated = |g: &mut Game, id: &str| {
        let mut c = g.make_card(id, 0);
        c.generated = Some(serde_json::from_value(json!({"kind":id,"birth_instance":c.id,"owner":0})).unwrap());
        c
    };
    let token = generated(&mut g, "TK005");
    g.regions[1].cards.push(token);
    let mut spell = String::new();
    if id == "TK002" {
        let card = generated(&mut g, id);
        g.attachments.push(Attachment { card, host_id: original.clone() });
        let types = g.current_subtypes(&g.regions[0].card);
        assert!(types.iter().any(|s| s == "黄昏") && types.iter().any(|s| s == "异界"));
        assert_eq!(g.view(0).regions[0].current_subtypes, types);
    }
    if id == "XQ42" {
        fund(&mut g, 0, "JZ62", 3);
        spell = held(&mut g, id, 0);
    } else {
        g.window = Some(Window::Before(0, 2));
    }
    let (mut r, mut t) = initial(g);
    if id == "XQ42" {
        apply_game(&mut r, &mut t, 0, Action { region: Some(0), ..command("play", &spell, None) });
        pick(&mut r, &mut t, "trigger", "accept");
        settle(&mut r, &mut t);
        assert_eq!(r.players[0].hand.len(), 1);
        assert!(r.attachments.iter().any(|a| a.host_id == original && a.card.definition == id));
    }
    if id == "DQBQ03" {
        assert!(r.game.view(0).regions[0].characters[0].current_spirit_protection.is_some());
    }
    next_window(&mut r, &mut t, |w| matches!(w, Window::Win(0, 0)));
    while r.regions[0].card.id == original {
        if r.pending.is_some() {
            let (s, a) = pick_choice(&r.game);
            apply_game(&mut r, &mut t, s, a);
        } else {
            pass(&mut r, &mut t);
        }
    }
    if id == "DQBQ03" {
        pick(&mut r, &mut t, "trigger", "accept");
        settle(&mut r, &mut t);
        assert!(see(&r, &remote).is_none() && see(&r, &hidden).is_some());
        assert!(r.players[enemy].hand.iter().any(|c| c.definition == "JC125" && c.owner == enemy));
        assert!(r.players.iter().all(|p| p.hand.iter().all(|c| c.definition != "TK005")));
    }
    if id == "XQ42" {
        assert!(r.players[0].hand.iter().any(|c| c.definition == id));
    }
    if id == "TK002" {
        assert!(r.players.iter().all(|p| p.deck.iter().chain(&p.graveyard).all(|c| c.definition != id)));
    }
    assert!(r.attachments.iter().all(|a| a.host_id != original));
    t
}

fn abyss_case(mut g: Game, branch: &str, enemy: usize) -> Vec<Value> {
    fund(&mut g, 0, "JZ62", 6);
    fund(&mut g, enemy, "JZ62", 4);
    let host = field(&mut g, "JC108", 0, 2);
    let victim = field(&mut g, "JC125", enemy, 2);
    let sword = attach(&mut g, "CQ15", &host, 0);
    let curse = held(&mut g, "JC101", 0);
    let remove = held(&mut g, "JC107", 0);
    let before = g.current_icons(see(&g, &host).unwrap(), 2);
    let (mut r, mut t) = initial(g);
    apply_game(&mut r, &mut t, 0, command("play", &curse, Some(&host)));
    settle(&mut r, &mut t);
    assert_eq!(r.current_magic_count(see(&r, &host).unwrap()), 0);
    assert_eq!(r.current_icons(see(&r, &host).unwrap(), 2), before);
    if branch == "restore" {
        let target = r.attachments.iter().find(|a| a.card.definition == "JC101").unwrap().card.id.clone();
        apply_game(&mut r, &mut t, 0, command("play", &remove, Some(&target)));
        settle(&mut r, &mut t);
        assert_eq!(r.current_magic_count(see(&r, &host).unwrap()), 1);
        apply_game(&mut r, &mut t, 0, activate(&host, "seal-top", &victim));
        settle(&mut r, &mut t);
        assert_eq!(r.sealed_cards[0].host_id, victim);
    } else {
        let actions = r.legal_actions(0);
        assert!(actions.iter().all(|a| a.action != activate(&host, "seal-top", &victim)));
        let action = actions
            .iter()
            .find(|a| {
                a.action.ability_id == Some(format!("cq15-host:{sword}"))
                    && a.action.target_id.as_deref() == Some(&victim)
            })
            .unwrap()
            .action
            .clone();
        apply_game(&mut r, &mut t, 0, action);
        settle(&mut r, &mut t);
        assert!(see(&r, &victim).is_none());
    }
    t
}

fn radio_case(mut g: Game, branch: &str, other: usize) -> Vec<Value> {
    fund(&mut g, 0, "JZ62", 5);
    fund(&mut g, 0, "JC070", 2);
    let radio = held(&mut g, "WM095", 0);
    let research = held(&mut g, "JC130", 0);
    let owner = if branch != "other" { 0 } else { other };
    let discarded_id = if branch == "self" { "WM095" } else { "JC100" };
    let mut dream = g.make_card(discarded_id, owner);
    dream.controller = 0;
    let discarded = dream.id.clone();
    g.players[0].hand.push(dream);
    let host = field(&mut g, "JC125", 0, 2);
    let (mut r, mut t) = initial(g);
    apply_game(&mut r, &mut t, 0, command("play", &radio, Some("society:p0")));
    settle(&mut r, &mut t);
    apply_game(&mut r, &mut t, 0, command("play", &research, None));
    until(&mut r, &mut t, "discard");
    choose(&mut r, &mut t, vec![discarded]);
    if branch != "other" {
        assert!(matches!(r.pending.as_ref().unwrap().resolution, ChoiceResolution::Rumor { .. }));
        choose(&mut r, &mut t, vec![host.clone()]);
        assert!(r.sealed_cards.iter().any(|s| s.host_id == host && s.card.definition == discarded_id));
    } else {
        assert!(r.players[owner].graveyard.iter().any(|c| c.definition == "JC100"));
    }
    settle(&mut r, &mut t);
    t
}
