//! Synthetic starting layouts followed by ordinary, restored room commands.
use super::{
    dreamwalker::{attach, command, next_window, pick, see},
    next20::{choose, deck, field, fund, grave, held, initial, pass, reject, settle, until},
    *,
};
use hegemony_server::model::SealedCard;

const CASES: &[(&str, &[&str])] = &[
    ("JC106", &["stars"]),
    ("TEST042", &["permission", "two-grants"]),
    ("BQ101", &["place", "decline", "region-lost"]),
    ("DQWM003", &["public", "win"]),
    ("WM093", &["exposure", "secrecy"]),
    ("DQBQ05", &["contest", "decline", "empty-deck"]),
    ("DQCQ01", &["contest", "short"]),
    ("DQCQ03", &["public", "win"]),
    ("BQ100", &["permission", "loyalty"]),
    ("XG41", &["carriers", "zero"]),
    ("JZ63", &["white-eye"]),
    ("CQ29", &["play", "reveal", "domain", "moon", "sun"]),
    ("BQ096", &["damage", "response", "sun"]),
    ("BQ097", &["grave"]),
    ("JC105", &["pay", "decline", "target-lost", "competing"]),
    ("BQ102", &["buff", "hand"]),
    (
        "JC119",
        &[
            "free",
            "decline",
            "optional-cost",
            "zero",
            "loyalty",
            "modes",
            "allocation",
            "sacrifice",
        ],
    ),
    ("CQ31", &["tie", "self", "grave", "loss"]),
    ("BQ098", &["history", "zero-point", "no-seal"]),
    ("BQ099", &["chaos", "rumor"]),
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

fn sealed(g: &mut Game, id: &str, owner: usize, host: &str) -> String {
    let card = g.make_card(id, owner);
    let instance = card.id.clone();
    g.sealed_cards.push(SealedCard {
        card,
        host_id: host.into(),
    });
    instance
}

fn deploy(card: &str, region: Option<usize>) -> Action {
    Action {
        region,
        ..command("deploy", card, None)
    }
}

fn ability(card: &str, key: &str, target: Option<&str>, cost: &[&str]) -> Action {
    Action {
        ability_id: Some(key.into()),
        cost_selected: (!cost.is_empty()).then(|| cost.iter().map(|s| s.to_string()).collect()),
        ..command("activate", card, target)
    }
}

fn commits(r: &mut RoomEnvelope, t: &mut Vec<Value>) {
    for _ in 0..r.players.iter().filter(|p| !p.eliminated).count() {
        until(r, t, "mystic-commit");
        let id = r.pending.as_ref().unwrap().choice.options[0].id.clone();
        choose(r, t, vec![id]);
    }
}

fn rewards(r: &mut RoomEnvelope, t: &mut Vec<Value>) {
    while r
        .pending
        .as_ref()
        .is_some_and(|p| p.choice.kind == "mystic-reward")
    {
        choose(r, t, vec![]);
    }
}

fn priority(r: &mut RoomEnvelope, t: &mut Vec<Value>, seat: usize) {
    while r.priority_team != r.team(seat) {
        pass(r, t);
    }
}

fn case(id: &str, branch: &str, mode: &str) -> Value {
    let seed = if mode == "duel" {
        u64::MAX
    } else {
        9_007_199_254_740_993
    };
    let mut g = prepared_game(mode, "102938475610293847561030", seed);
    let enemy = g.players.len() / 2;
    for seat in 0..g.players.len() {
        deck(&mut g, seat, &["JC125"; 8]);
    }
    let steps = match id {
        "JC106" => {
            fund(&mut g, 0, "JZ62", 2);
            let spell = held(&mut g, id, 0);
            let target = field(&mut g, "LC22", enemy, 1);
            for d in &mut g.regions {
                d.skip = true;
            }
            let (mut r, mut t) = initial(g);
            apply_game(&mut r, &mut t, 0, command("play", &spell, Some(&target)));
            settle(&mut r, &mut t);
            assert_eq!(r.current_icons(see(&r, &target).unwrap(), 1).combat, 2);
            assert!(r.game.view(0).regions[1].characters[0]
                .current_spirit_protection
                .is_some());
            next_window(&mut r, &mut t, |w| matches!(w, Window::Prepare));
            assert!(r.game.view(0).regions[1].characters[0]
                .current_spirit_protection
                .is_none());
            t
        }
        "TEST042" | "BQ100" | "JZ63" => permission(g, id, branch, enemy),
        "DQCQ01" | "DQBQ05" => district(g, id, branch),
        "DQCQ03" | "DQWM003" if branch == "win" => district(g, id, branch),
        "DQCQ03" | "DQWM003" | "WM093" => public(g, id, branch, enemy),
        "XG41" | "BQ098" | "CQ31" => contest(g, id, branch, enemy),
        "JC119" | "JC105" | "BQ101" => death(g, id, branch, enemy),
        "BQ096" | "BQ097" | "BQ102" | "CQ29" | "BQ099" => character(g, id, branch, enemy),
        _ => panic!("{id}"),
    };
    let branch = if branch == "public" {
        format!("{branch}-{}", district_cost_seats(id))
    } else {
        branch.into()
    };
    json!({"name":format!("p3b02-{id}-{branch}-{mode}"),"seed":seed.to_string(),"steps":steps,"syntheticInitialLayout":true})
}

fn permission(mut g: Game, id: &str, branch: &str, enemy: usize) -> Vec<Value> {
    let host = field(&mut g, "JC125", enemy, 2);
    if id == "JZ63" {
        fund(&mut g, 0, "JZ62", 3);
        let beast = sealed(&mut g, id, 0, &format!("society:p{enemy}"));
        let eye = field(&mut g, "JC007", enemy, 1);
        let remote = field(&mut g, "JC007", enemy, 2);
        let blank = field(&mut g, "JC125", 0, 1);
        let (mut r, mut t) = initial(g);
        apply_game(&mut r, &mut t, 0, deploy(&beast, Some(1)));
        until(&mut r, &mut t, "trigger");
        let opts = &r.pending.as_ref().unwrap().choice.options;
        assert!(opts.iter().all(|o| o.id != blank && o.id != remote));
        choose(&mut r, &mut t, vec![eye.clone()]);
        settle(&mut r, &mut t);
        assert!(see(&r, &eye).unwrap().exhausted && !see(&r, &remote).unwrap().exhausted);
        return t;
    }
    if branch == "two-grants" {
        field(&mut g, "BQ100", 0, 2);
    }
    let grant = held(&mut g, id, 0);
    let other = if enemy == 2 { 1 } else { enemy };
    let ours = sealed(&mut g, "JC125", 0, &host);
    let another = sealed(&mut g, "JC125", 0, &host);
    let foreign = sealed(&mut g, "JC125", other, &host);
    let wrong_host = sealed(&mut g, "JC125", 0, &format!("society:p{enemy}"));
    if id == "BQ100" {
        for _ in 0..8 {
            sealed(&mut g, "JC125", 0, "society:p0");
        }
    }
    fund(&mut g, 0, if branch == "loyalty" { "JC125" } else { "JZ62" }, 2);
    let (mut r, mut t) = initial(g);
    if branch == "loyalty" {
        reject(&mut r, &mut t, 0, deploy(&grant, Some(1)));
        return t;
    }
    let action = if id == "TEST042" {
        Action {
            region: Some(1),
            ..command("play", &grant, None)
        }
    } else {
        deploy(&grant, Some(1))
    };
    apply_game(&mut r, &mut t, 0, action);
    settle(&mut r, &mut t);
    assert_eq!(
        r.players[0].assets.iter().filter(|c| c.exhausted).count(),
        if id == "BQ100" { 0 } else { 2 }
    );
    reject(&mut r, &mut t, 0, deploy(&foreign, Some(1)));
    reject(&mut r, &mut t, 0, deploy(&wrong_host, Some(1)));
    apply_game(&mut r, &mut t, 0, deploy(&ours, Some(1)));
    if branch == "two-grants" {
        let id = r
            .attachments
            .iter()
            .find(|a| a.card.definition == "TEST042")
            .unwrap()
            .card
            .id
            .clone();
        pick(&mut r, &mut t, "sealedGrant", &id);
    }
    settle(&mut r, &mut t);
    if branch == "two-grants" {
        apply_game(&mut r, &mut t, 0, deploy(&another, Some(1)));
        settle(&mut r, &mut t);
        assert_eq!(
            r.turn_ability_usage
                .iter()
                .filter(|u| u.ability_key == "play-sealed")
                .count(),
            2
        );
    } else {
        reject(&mut r, &mut t, 0, deploy(&another, Some(1)));
    }
    assert!(r.regions[1]
        .cards
        .iter()
        .any(|c| c.definition == "JC125" && c.owner == 0));
    t
}

fn district(mut g: Game, id: &str, branch: &str) -> Vec<Value> {
    g.regions[0].card = g.make_card(id, 0);
    let original = g.regions[0].card.id.clone();
    g.regions[0].influence[0] = catalog::card(id).threshold.unwrap() - 1;
    field(&mut g, "JC002", 0, 0);
    for seat in 0..g.players.len() {
        let cards = if matches!(branch, "short" | "empty-deck") && seat == 1 {
            vec![]
        } else {
            vec!["JC125"; if branch == "short" { 2 } else { 6 }]
        };
        deck(&mut g, seat, &cards);
        g.players[seat].society_zone.exposure = 1;
        g.players[seat].society_zone.secrecy = 2;
    }
    g.window = Some(Window::Before(0, 2));
    let (mut r, mut t) = initial(g);
    while r.regions[0].card.id == original {
        if r.pending.is_some() {
            let (s, a) = pick_choice(&r.game);
            apply_game(&mut r, &mut t, s, a);
        } else {
            pass(&mut r, &mut t);
        }
    }
    if id != "DQWM003" {
        pick(&mut r, &mut t, "trigger", "accept");
    }
    if id == "DQBQ05" || id == "DQCQ01" {
        if id == "DQCQ01" {
            for seat in 0..r.players.len() {
                if branch == "short" && seat == 1 {
                    continue;
                }
                until(&mut r, &mut t, "investigation");
                let p = r.pending.as_ref().unwrap();
                assert_eq!(p.seat, seat);
                assert_eq!(p.choice.options.len(), r.players[seat].deck.len().min(5));
                assert!((0..r.players.len()).filter(|&s| s != seat).all(|s| r
                    .game
                    .view(s)
                    .pending_choice
                    .is_none()));
                let (s, a) = pick_choice(&r.game);
                apply_game(&mut r, &mut t, s, a);
            }
        }
        if branch == "empty-deck" && r.players.len() == 2 {
            while r.status == "playing" {
                pass(&mut r, &mut t);
            }
            assert!(r.players[1].eliminated);
            assert_eq!(r.players[0].hand.len(), 1);
            return t;
        }
        until(&mut r, &mut t, "optionalContest");
        assert_eq!(r.pending.as_ref().unwrap().seat, 0);
        if id == "DQBQ05" {
            assert!(r
                .players
                .iter()
                .filter(|p| !p.eliminated)
                .all(|p| p.hand.len() == 1));
            assert_eq!(r.players[1].eliminated, branch == "empty-deck");
        }
        if branch == "contest" {
            choose(&mut r, &mut t, vec!["contest".into()]);
            commits(&mut r, &mut t);
        } else {
            choose(&mut r, &mut t, vec![]);
        }
        settle(&mut r, &mut t);
        assert_eq!(r.mystic_history.len(), usize::from(branch == "contest"));
    } else {
        settle(&mut r, &mut t);
        for p in &r.players {
            assert_eq!(
                (p.society_zone.exposure, p.society_zone.secrecy),
                if id == "DQCQ03" { (0, 0) } else { (1, 2) }
            );
        }
    }
    t
}

fn district_cost_seats(id: &str) -> String {
    let cards: Vec<Value> = serde_json::from_str(include_str!(
        "../../../rust-game/data/effects/dreamwalker-02.json"
    ))
    .unwrap();
    cards.iter().find(|c| c["id"] == id).unwrap()["abilities"][0]["costs"][1]["seats"]
        .as_str()
        .unwrap()
        .into()
}

fn public(mut g: Game, id: &str, branch: &str, enemy: usize) -> Vec<Value> {
    let n = g.players.len();
    if id == "WM093" {
        fund(&mut g, 0, "JC125", 2);
        fund(&mut g, enemy, "JC125", 2);
        let veil = held(&mut g, id, 0);
        let hide = held(&mut g, "JC125", 0);
        if branch == "exposure" {
            g.players[0].society_zone.exposure = 2;
        } else {
            g.players[0].society_zone.secrecy = 2;
        }
        let (mut r, mut t) = initial(g);
        reject(
            &mut r,
            &mut t,
            0,
            command("play", &veil, Some(&format!("society:p{enemy}"))),
        );
        apply_game(&mut r, &mut t, 0, command("play", &veil, Some("society:p0")));
        settle(&mut r, &mut t);
        let a = Action {
            region: Some(1),
            ..command("conceal", &hide, None)
        };
        if branch == "exposure" {
            reject(&mut r, &mut t, 0, a);
        } else {
            let before = r.players[0].assets.iter().filter(|c| c.exhausted).count();
            apply_game(&mut r, &mut t, 0, a);
            assert_eq!(r.players[0].assets.iter().filter(|c| c.exhausted).count(), before);
        }
        let instance = r
            .attachments
            .iter()
            .find(|a| a.card.definition == id)
            .unwrap()
            .card
            .id
            .clone();
        next_window(&mut r, &mut t, |w| matches!(w, Window::Action(1)));
        apply_game(
            &mut r,
            &mut t,
            enemy,
            ability(&instance, "public-contest", None, &[]),
        );
        commits(&mut r, &mut t);
        settle(&mut r, &mut t);
        assert!(
            r.attachments
                .iter()
                .find(|a| a.card.id == instance)
                .unwrap()
                .card
                .exhausted
        );
        assert!(r.players[enemy].assets.iter().all(|c| c.exhausted));
        return t;
    }
    g.regions[1].card = g.make_card(id, enemy);
    let source = g.regions[1].card.id.clone();
    for seat in 0..n {
        fund(&mut g, seat, "JC125", 2);
    }
    let mine = field(&mut g, "JC125", 0, 1);
    let ally = field(&mut g, "JC125", if n == 4 { 1 } else { enemy }, 1);
    let foe = field(&mut g, "JC125", enemy, 1);
    let second = field(&mut g, "JC125", if n == 4 { 1 } else { enemy }, 1);
    let remaining = if n == 4 {
        vec![field(&mut g, "JC125", 2, 1), field(&mut g, "JC125", 3, 1)]
    } else {
        vec![]
    };
    let remote = field(&mut g, "JC125", 0, 2);
    let (mut r, mut t) = initial(g);
    let tap = |c: &str| ability(&source, "public-contest", None, &[c]);
    reject(&mut r, &mut t, 0, tap(&remote));
    let any = district_cost_seats(id) == "any";
    assert_eq!(r.legal_actions(0).iter().any(|a| a.action == tap(&ally)), any);
    if any {
        apply_game(&mut r, &mut t, 0, tap(&ally));
    } else {
        reject(&mut r, &mut t, 0, tap(&ally));
        reject(&mut r, &mut t, 0, tap(&foe));
        apply_game(&mut r, &mut t, 0, tap(&mine));
    }
    commits(&mut r, &mut t);
    settle(&mut r, &mut t);
    reject(&mut r, &mut t, 0, tap(&second));
    let next = if n == 4 { 1 } else { enemy };
    if n == 2 {
        next_window(&mut r, &mut t, |w| matches!(w, Window::Action(1)));
    }
    let payment = if any { &foe } else { &second };
    apply_game(&mut r, &mut t, next, tap(payment));
    commits(&mut r, &mut t);
    settle(&mut r, &mut t);
    if n == 4 {
        next_window(&mut r, &mut t, |w| matches!(w, Window::Action(1)));
        for (s, card) in (2..4).zip(remaining.iter()) {
            apply_game(&mut r, &mut t, s, tap(card));
            commits(&mut r, &mut t);
            settle(&mut r, &mut t);
            reject(&mut r, &mut t, s, tap(&mine));
        }
    }
    assert_eq!(r.mystic_history.len(), n);
    assert!(see(&r, payment).unwrap().exhausted);
    t
}

#[cfg(test)]
mod tests {
    use super::*;
    macro_rules! check { ($($id:ident),*) => {$(
        #[test] #[allow(non_snake_case)] fn $id() {
            let id = stringify!($id);
            for mode in ["duel","teams"] {
                for &branch in CASES.iter().find(|(c,_)| *c==id).unwrap().1 {
                    eprintln!("{id} {mode} {branch}");
                    case(id,branch,mode);
                }
            }
        }
    )*}; }
    check!(
        JC106, TEST042, BQ101, DQWM003, WM093, DQBQ05, DQCQ01, DQCQ03, BQ100, XG41, JZ63, CQ29, BQ096, BQ097,
        JC105, BQ102, JC119, CQ31, BQ098, BQ099
    );
}

fn contest(mut g: Game, id: &str, branch: &str, enemy: usize) -> Vec<Value> {
    for seat in 0..g.players.len() {
        deck(
            &mut g,
            seat,
            &[if (seat == 0) != (branch == "loss") {
                "JC110"
            } else {
                "JC125"
            }],
        );
    }
    if id == "XG41" {
        fund(&mut g, 0, "JC042", 1);
        let source = held(&mut g, id, 0);
        let carrier = field(&mut g, "JC125", 0, 2);
        g.regions[2].cards[0].time_markers = 2;
        let attachment = attach(&mut g, "CQ15", &carrier, 0);
        g.attachments[0].card.time_markers = 1;
        field(&mut g, "JC125", if enemy == 2 { 1 } else { enemy }, 2);
        g.regions[2].cards[1].time_markers = 3;
        let (mut r, mut t) = initial(g);
        apply_game(&mut r, &mut t, 0, command("play", &source, None));
        until(&mut r, &mut t, "timeCost");
        let options = &r.pending.as_ref().unwrap().choice.options;
        assert_eq!(options.len(), 3);
        let ids = options.iter().map(|o| o.id.clone()).collect::<Vec<_>>();
        assert!(ids.iter().any(|i| i.starts_with(&attachment)));
        let x = if branch == "zero" { 0 } else { 3 };
        choose(&mut r, &mut t, ids[..x].to_vec());
        commits(&mut r, &mut t);
        let shown = &r.mystic_history.last().unwrap().shown;
        assert_eq!(shown.iter().find(|s| s.seat == 0).unwrap().value, 3 + x as i64);
        assert!(shown.iter().filter(|s| s.seat != 0).all(|s| s.value == 0));
        settle(&mut r, &mut t);
        return t;
    }
    if id == "BQ098" {
        for r in &mut g.regions {
            r.skip = true;
        }
        fund(&mut g, 0, "JZ62", 4);
        let host = field(&mut g, "JC125", enemy, 2);
        let source = sealed(&mut g, id, 0, &host);
        let shadow = field(&mut g, "BQ102", 0, 1);
        let payment = held(&mut g, "JC125", 0);
        field(&mut g, "BQ100", 0, 2);
        for s in 0..g.players.len() {
            deck(
                &mut g,
                s,
                &[if branch == "zero-point" { "JC125" } else { "JC110" }; 4],
            );
        }
        let (mut r, mut t) = initial(g);
        apply_game(&mut r, &mut t, 0, deploy(&source, Some(1)));
        settle(&mut r, &mut t);
        if branch != "no-seal" {
            apply_game(&mut r, &mut t, 0, ability(&shadow, "shadow", None, &[&payment]));
            settle(&mut r, &mut t);
            let seal = r
                .sealed_cards
                .iter()
                .find(|s| s.host_id == "society:p0")
                .unwrap()
                .card
                .id
                .clone();
            apply_game(&mut r, &mut t, 0, deploy(&seal, Some(1)));
            settle(&mut r, &mut t);
            assert!(r.sealed_cards.is_empty());
        }
        next_window(&mut r, &mut t, |w| matches!(w, Window::End));
        if branch != "no-seal" {
            commits(&mut r, &mut t);
            for s in &r.mystic_history[0].shown {
                let base = if branch == "zero-point" { 0 } else { 3 };
                assert_eq!(s.value, base - i64::from(r.team(s.seat) != r.team(0)));
            }
            assert_eq!(r.mystic_history[0].winner_team, Some(r.team(0)));
            settle(&mut r, &mut t);
        }
        assert_eq!(r.mystic_history.len(), usize::from(branch != "no-seal"));
        next_window(&mut r, &mut t, |w| matches!(w, Window::Prepare));
        assert!(r.society_sealed_this_turn.as_ref().unwrap().is_empty());
        return t;
    }
    fund(&mut g, 0, "JZ62", 5);
    if branch == "grave" || branch == "loss" {
        grave(&mut g, id, 0);
        if enemy == 2 {
            grave(&mut g, id, 1);
        }
        let spell = held(&mut g, "WM083", 0);
        let (mut r, mut t) = initial(g);
        apply_game(&mut r, &mut t, 0, command("play", &spell, None));
        commits(&mut r, &mut t);
        rewards(&mut r, &mut t);
        if branch == "grave" {
            pick(&mut r, &mut t, "trigger", "accept");
            settle(&mut r, &mut t);
            assert!(r
                .regions
                .iter()
                .flat_map(|d| &d.cards)
                .any(|c| c.definition == id && c.owner == 0));
        } else {
            settle(&mut r, &mut t);
            assert!(r.players[0].graveyard.iter().any(|c| c.definition == id));
        }
        return t;
    }
    if branch == "tie" {
        for i in 0..g.regions.len() {
            field(&mut g, "JC125", enemy, i);
            field(&mut g, "JC125", 0, i);
        }
    }
    let src = held(&mut g, id, 0);
    let (mut r, mut t) = initial(g);
    apply_game(&mut r, &mut t, 0, deploy(&src, None));
    pick(&mut r, &mut t, "trigger", "accept");
    if branch == "tie" {
        until(&mut r, &mut t, "lowestCost");
        let opts = &r.pending.as_ref().unwrap().choice.options;
        assert_eq!(opts.len(), 2);
        let victim = opts[0].id.clone();
        choose(&mut r, &mut t, vec![victim.clone()]);
        assert!(see(&r, &victim).is_none());
    }
    settle(&mut r, &mut t);
    assert_eq!(
        r.players[0].graveyard.iter().any(|c| c.definition == id),
        branch == "self"
    );
    t
}

fn death(mut g: Game, id: &str, branch: &str, enemy: usize) -> Vec<Value> {
    fund(&mut g, 0, "JZ62", 6);
    let site = 1;
    if branch == "region-lost" {
        g.regions[site].card = g.make_card("DQJC115", 0);
        let original = g.regions[site].card.id.clone();
        g.regions[site].influence[0] = catalog::card("DQJC115").threshold.unwrap() - 1;
        let victim = field(&mut g, "JC125", 0, site);
        attach(&mut g, id, &victim, 0);
        sealed(&mut g, "JC125", 0, &victim);
        sealed(&mut g, "JC125", 0, "society:p0");
        field(&mut g, "BQ058", 0, 2);
        field(&mut g, "BQ046", 0, site);
        field(&mut g, "JC002", 0, site);
        g.core_zones.push(
            serde_json::from_value(json!({"owner":0,"definition":"BQ046","rest":0,"card":null})).unwrap(),
        );
        let spell = held(&mut g, "XQ45", 0);
        g.window = Some(Window::Before(site, 2));
        let (mut r, mut t) = initial(g);
        next_window(&mut r, &mut t, |w| matches!(w,Window::Win(i,0) if *i==site));
        pick(&mut r, &mut t, "trigger", "accept");
        priority(&mut r, &mut t, 0);
        apply_game(&mut r, &mut t, 0, command("play", &spell, Some(&victim)));
        pick(&mut r, &mut t, "bq058-destination", "region:0");
        while r.regions[site].card.id == original {
            if r.pending.is_some() {
                let (s, a) = pick_choice(&r.game);
                apply_game(&mut r, &mut t, s, a);
            } else {
                pass(&mut r, &mut t);
            }
        }
        pick(&mut r, &mut t, "trigger", "accept");
        settle(&mut r, &mut t);
        assert!(r.sealed_cards.iter().any(|s| s.host_id == "society:p0"));
        assert!(r.regions[site].cards.is_empty());
        return t;
    }
    if id == "JC119" {
        let keeper = field(&mut g, id, 0, site);
        g.regions[site].cards[0].face_down = true;
        // This hand card is held by the keeper’s seat and belongs to another seat.
        let mut guest = g.make_card("JC125", enemy);
        guest.controller = 0;
        let foreign = guest.id.clone();
        g.players[0].hand.push(guest);
        let name = match branch {
            "optional-cost" => "BQ029",
            "zero" => "XG41",
            "loyalty" => "JC037",
            "modes" => "CQ28",
            "allocation" => "CQ14",
            "sacrifice" => "JZ36",
            _ => "JC106",
        };
        if branch == "optional-cost" {
            fund(&mut g, 0, "BQ029", 2);
        }
        if matches!(branch, "zero" | "allocation" | "sacrifice") {
            fund(&mut g, 0, "JC042", 3);
        }
        if branch == "modes" {
            fund(&mut g, 0, "JC091", 4);
        }
        let sealer = field(&mut g, "JC108", enemy, 2);
        fund(&mut g, enemy, "JZ62", 1);
        let hand = if branch == "decline" {
            foreign.clone()
        } else {
            held(&mut g, name, 0)
        };
        let host = field(&mut g, "LC22", enemy, 2);
        let kill = held(&mut g, "JC091", 0);
        fund(&mut g, 0, "JC091", 3);
        let (mut r, mut t) = initial(g);
        apply_game(&mut r, &mut t, 0, command("reveal", &keeper, None));
        pick(&mut r, &mut t, "trigger", "accept");
        pick(&mut r, &mut t, "handSeal", &hand);
        settle(&mut r, &mut t);
        let original = r.regions[site].cards[0].id.clone();
        let name = if branch == "decline" { "JC125" } else { name };
        let secret = r
            .sealed_cards
            .iter()
            .find(|s| s.card.definition == name)
            .unwrap()
            .card
            .id
            .clone();
        for seat in 0..r.players.len() {
            let v = r.game.view(seat);
            let s = v
                .sealed_cards
                .iter()
                .find(|s| s.card.instance_id == secret)
                .unwrap();
            assert_eq!(s.card.card_id.as_deref(), (seat == 0).then_some(name));
        }
        apply_game(&mut r, &mut t, 0, command("play", &kill, Some(&original)));
        priority(&mut r, &mut t, enemy);
        apply_game(
            &mut r,
            &mut t,
            enemy,
            ability(&sealer, "seal-top", Some(&original), &[]),
        );
        pick(&mut r, &mut t, "trigger", "accept");
        until(&mut r, &mut t, "freeSealedPlay");
        assert!(r
            .game
            .view(enemy)
            .sealed_cards
            .iter()
            .any(|s| s.card.card_id.as_deref() == Some(name)));
        let actions = r
            .pending
            .as_ref()
            .unwrap()
            .choice
            .options
            .iter()
            .map(|o| (serde_json::from_str::<Action>(&o.id).unwrap(), o.id.clone()))
            .collect::<Vec<_>>();
        if branch == "loyalty" {
            assert!(actions.iter().all(|(a, _)| a.card_id.as_ref() != Some(&secret)));
        }
        let paid = r.players[0].assets.iter().filter(|c| c.exhausted).count();
        if matches!(branch, "loyalty" | "decline") {
            choose(&mut r, &mut t, vec![]);
        } else {
            let (_, selected) = actions
                .iter()
                .find(|(a, _)| {
                    a.card_id.as_ref() == Some(&secret)
                        && (name != "JC106" || a.target_id.as_ref() == Some(&host))
                })
                .unwrap();
            choose(&mut r, &mut t, vec![selected.clone()]);
            if name == "BQ029" {
                assert!(r
                    .stack
                    .iter()
                    .filter_map(|s| s.frame.as_ref())
                    .any(|f| f.already_paid.iter().any(
                        |p| matches!(p,hegemony_server::model::PaidCost::BQ029ExtraAssets(v) if v.is_empty())
                    )));
            }
            if name == "XG41" {
                commits(&mut r, &mut t);
            }
            if name == "CQ14" {
                until(&mut r, &mut t, "cq14-regions");
                choose(&mut r, &mut t, vec!["1:0".into(), "1:1".into()]);
            }
            if name == "CQ28" {
                for _ in 0..2 {
                    pick(&mut r, &mut t, "cq28-before-payment", "item-3");
                }
            }
            if name == "JZ36" {
                assert!(r
                    .stack
                    .iter()
                    .filter_map(|s| s.frame.as_ref())
                    .any(|f| f.already_paid.iter().any(
                        |p| matches!(p,hegemony_server::model::PaidCost::JZ36Sacrificed(v) if v.is_empty())
                    )));
            }
        }
        settle(&mut r, &mut t);
        assert_eq!(r.players[0].assets.iter().filter(|c| c.exhausted).count(), paid);
        assert!(r.players[enemy]
            .hand
            .iter()
            .any(|c| c.owner == enemy && c.definition == "JC125"));
        if name == "CQ14" {
            assert_eq!(
                r.regions[1]
                    .cards
                    .iter()
                    .filter(|c| c.definition == "TK008")
                    .count(),
                2
            );
        }
        assert!(r.sealed_cards.iter().all(|s| s.host_id != original));
        return t;
    }
    let victim = field(&mut g, if id == "JC105" { "BQ102" } else { "JC125" }, 0, site);
    let target = field(&mut g, "JC125", enemy, 2);
    let spell = held(&mut g, if id == "JC105" { "BQ090" } else { "JC102" }, 0);
    fund(&mut g, 0, "JC091", 2);
    let source = if id == "BQ101" {
        held(&mut g, id, 0)
    } else {
        field(&mut g, id, 0, site)
    };
    if branch == "competing" {
        field(&mut g, id, 0, 2);
    }
    let pick_card = sealed(&mut g, "JC125", 0, "society:p0");
    sealed(&mut g, "JC106", 0, "society:p0");
    let reply = held(&mut g, "JC063", enemy);
    fund(&mut g, enemy, "JC063", 2);
    let (mut r, mut t) = initial(g);
    if id == "BQ101" {
        reject(&mut r, &mut t, 0, command("play", &source, Some(&target)));
        apply_game(&mut r, &mut t, 0, command("play", &source, Some(&victim)));
        settle(&mut r, &mut t);
    } else {
        assert_eq!(
            r.current_icons(see(&r, &victim).unwrap(), site).influence,
            if branch == "competing" { 2 } else { 1 }
        );
    }
    apply_game(&mut r, &mut t, 0, command("play", &spell, Some(&victim)));
    if branch == "competing" {
        until(&mut r, &mut t, "batch3-entry-order");
        let first = r.pending.as_ref().unwrap().choice.options[0].id.clone();
        choose(&mut r, &mut t, vec![first]);
    }
    pick(
        &mut r,
        &mut t,
        "trigger",
        if id == "JC105" { &target } else { "accept" },
    );
    if branch == "competing" {
        pick(&mut r, &mut t, "trigger", &target);
        pick(&mut r, &mut t, "payAssets", "pay");
        settle(&mut r, &mut t);
        assert_eq!(r.players[0].assets.iter().filter(|c| c.exhausted).count(), 4);
        assert_eq!(
            r.sealed_cards
                .iter()
                .filter(|s| s.host_id == target && s.card.definition == "BQ102")
                .count(),
            1
        );
        return t;
    }
    if branch == "target-lost" {
        priority(&mut r, &mut t, enemy);
        apply_game(
            &mut r,
            &mut t,
            enemy,
            Action {
                option: Some("hide".into()),
                ..command("play", &reply, Some(&target))
            },
        );
    }
    if id == "JC105" {
        if branch != "target-lost" {
            pick(
                &mut r,
                &mut t,
                "payAssets",
                if branch == "pay" { "pay" } else { "" },
            );
        }
        settle(&mut r, &mut t);
        assert_eq!(
            r.sealed_cards
                .iter()
                .any(|s| s.host_id == target && s.card.definition == "BQ102"),
            branch == "pay"
        );
        assert_eq!(
            r.players[0].graveyard.iter().any(|c| c.definition == "BQ102"),
            branch != "pay"
        );
    } else {
        pick(
            &mut r,
            &mut t,
            "sealed",
            if branch == "decline" { "" } else { &pick_card },
        );
        settle(&mut r, &mut t);
        assert_eq!(
            r.regions[site].cards.iter().any(|c| c.definition == "JC125"),
            branch != "decline"
        );
    }
    t
}

fn character(mut g: Game, id: &str, branch: &str, enemy: usize) -> Vec<Value> {
    if matches!(branch, "rumor" | "moon") || id == "CQ29" && branch == "sun" {
        let moon = branch != "sun";
        g.players[0].society_zone.secrecy = u32::from(moon);
        let host = field(&mut g, id, 0, 1);
        let copy = held(&mut g, id, 0);
        let research = held(&mut g, "JC130", 0);
        fund(&mut g, 0, "JC070", 5);
        let (mut r, mut t) = initial(g);
        apply_game(&mut r, &mut t, 0, command("play", &research, None));
        pick(&mut r, &mut t, "discard", &copy);
        if moon {
            pick(&mut r, &mut t, "rumor", &host);
        }
        settle(&mut r, &mut t);
        assert_eq!(
            r.sealed_cards
                .iter()
                .any(|s| s.card.definition == id && s.host_id == host),
            moon
        );
        return t;
    }
    if id == "BQ096" || id == "BQ097" {
        let src = field(&mut g, id, 0, 1);
        g.players[0].society_zone.secrecy = u32::from(branch != "sun");
        let initial_count = if id == "BQ096" { 5 } else { 6 };
        for _ in 0..initial_count {
            sealed(&mut g, "JC125", 0, "society:p0");
        }
        let first = grave(&mut g, if id == "BQ097" { id } else { "JC125" }, 0);
        let second = grave(&mut g, "JC125", 0);
        let mage = field(&mut g, "LC24", 0, 2);
        let target = field(&mut g, "LC24", enemy, 1);
        let remote = field(&mut g, "LC24", enemy, 2);
        let no_magic = field(&mut g, "JC125", enemy, 1);
        let reply = held(&mut g, "JC063", enemy);
        fund(&mut g, enemy, "JC063", 2);
        let (mut r, mut t) = initial(g);
        assert_eq!(
            r.game.view(0).regions[1].characters[0]
                .current_spirit_protection
                .is_some(),
            branch != "sun"
        );
        let before = r.current_icons(see(&r, &src).unwrap(), 1);
        if id == "BQ096" {
            for other in [&remote, &no_magic] {
                reject(
                    &mut r,
                    &mut t,
                    0,
                    ability(&src, "burn", Some(other), &[&first, &second]),
                );
            }
            reject(
                &mut r,
                &mut t,
                0,
                ability(&src, "burn", Some(&target), &[&first, &first]),
            );
            apply_game(
                &mut r,
                &mut t,
                0,
                ability(&src, "burn", Some(&target), &[&first, &second]),
            );
            if branch == "response" {
                priority(&mut r, &mut t, enemy);
                apply_game(
                    &mut r,
                    &mut t,
                    enemy,
                    Action {
                        option: Some("hide".into()),
                        ..command("play", &reply, Some(&target))
                    },
                );
            }
            settle(&mut r, &mut t);
            assert!(see(&r, &src).unwrap().exhausted);
            assert_eq!(
                r.players[enemy].graveyard.iter().any(|c| c.definition == "LC24"),
                branch != "response"
            );
            assert_eq!(
                r.current_icons(see(&r, &src).unwrap(), 1).investigation,
                before.investigation + 3
            );
        } else {
            reject(&mut r, &mut t, 0, ability(&first, "grave-seal", None, &[&remote]));
            apply_game(&mut r, &mut t, 0, ability(&first, "grave-seal", None, &[&mage]));
            settle(&mut r, &mut t);
            assert_eq!(r.players[0].hand.len(), 1);
            assert!(see(&r, &mage).unwrap().exhausted);
            let now = r.current_icons(see(&r, &src).unwrap(), 1);
            assert_eq!(now.investigation, before.investigation + 1);
            assert_eq!(now.influence, before.influence + 1);
        }
        assert_eq!(
            r.sealed_cards
                .iter()
                .filter(|s| s.host_id == "society:p0")
                .count(),
            7
        );
        return t;
    }
    if id == "BQ102" {
        let hand = held(&mut g, id, 0);
        let board = field(&mut g, id, 0, 1);
        let cost = held(&mut g, "JC125", 0);
        fund(&mut g, 0, "JZ62", 2);
        for d in &mut g.regions {
            d.skip = true;
        }
        let (mut r, mut t) = initial(g);
        if branch == "buff" {
            let before = r.defense(see(&r, &board).unwrap(), 1);
            apply_game(&mut r, &mut t, 0, ability(&board, "shadow", None, &[&cost]));
            settle(&mut r, &mut t);
            let c = see(&r, &board).unwrap();
            assert_eq!(r.defense(c, 1), before + 1);
            assert_eq!(
                (r.current_icons(c, 1).combat, r.current_icons(c, 1).influence),
                (1, 1)
            );
            reject(&mut r, &mut t, 0, ability(&board, "shadow", None, &[&hand]));
            next_window(&mut r, &mut t, |w| matches!(w, Window::Prepare));
            assert_eq!(r.defense(see(&r, &board).unwrap(), 1), before);
        } else {
            apply_game(&mut r, &mut t, 0, ability(&hand, "gambit", None, &[]));
            assert!(r.players[0].graveyard.iter().any(|c| c.definition == id));
            commits(&mut r, &mut t);
            settle(&mut r, &mut t);
            assert_eq!(r.mystic_history.len(), 1);
        }
        return t;
    }
    if id == "CQ29" {
        let monk = field(&mut g, id, 0, 1);
        fund(&mut g, 0, "JZ62", if branch == "domain" { 2 } else { 5 });
        let third = (branch == "domain").then(|| held(&mut g, "JZ62", 0));
        g.players[0].society_zone.secrecy = 1;
        let src = if branch == "reveal" {
            let id = field(&mut g, "JC040", 0, 2);
            g.regions[2].cards[0].face_down = true;
            id
        } else {
            held(&mut g, if branch == "domain" { "WM003" } else { "JC040" }, 0)
        };
        let (mut r, mut t) = initial(g);
        if let Some(asset) = third {
            reject(&mut r, &mut t, 0, deploy(&src, Some(2)));
            apply_game(&mut r, &mut t, 0, command("asset", &asset, None));
        }
        apply_game(
            &mut r,
            &mut t,
            0,
            if branch == "reveal" {
                command("reveal", &src, None)
            } else {
                deploy(&src, Some(2))
            },
        );
        pick(&mut r, &mut t, "trigger", "accept");
        settle(&mut r, &mut t);
        let v = r.game.view(0);
        assert_eq!(
            v.regions[1]
                .characters
                .iter()
                .find(|c| c.instance_id == monk)
                .unwrap()
                .current_barrier,
            Some(true)
        );
        assert_eq!(v.regions[2].characters[0].current_barrier, Some(true));
        return t;
    }
    fund(&mut g, 0, "JZ62", 7);
    let beast = held(&mut g, id, 0);
    let hidden = held(&mut g, "JC125", 0);
    let ally_hidden = held(&mut g, "JC125", 1);
    fund(&mut g, 1, "JC125", 1);
    let missile = held(&mut g, "JC102", enemy);
    fund(&mut g, enemy, "JZ62", 2);
    for i in 0..g.regions.len() {
        field(&mut g, "JC125", enemy, i);
        g.regions[i].cards[0].face_down = true;
    }
    let (mut r, mut t) = initial(g);
    reject(&mut r, &mut t, 0, command("asset", &beast, None));
    apply_game(&mut r, &mut t, 0, deploy(&beast, None));
    settle(&mut r, &mut t);
    let index = r
        .regions
        .iter()
        .position(|d| d.cards.iter().any(|c| c.definition == id))
        .unwrap();
    let c = r.regions[index]
        .cards
        .iter()
        .find(|c| c.definition == id)
        .unwrap();
    let instance = c.id.clone();
    assert_eq!(c.shield, 1);
    assert!(!r.regions[index].cards[0].exhausted);
    let (hider, hand) = if r.players.len() == 4 && index > 2 {
        (1, &ally_hidden)
    } else {
        (0, &hidden)
    };
    apply_game(
        &mut r,
        &mut t,
        hider,
        Action {
            region: Some(index),
            ..command("conceal", hand, None)
        },
    );
    assert!(r.regions[index].cards.last().unwrap().exhausted);
    next_window(&mut r, &mut t, |w| matches!(w, Window::Action(1)));
    apply_game(&mut r, &mut t, enemy, command("play", &missile, Some(&instance)));
    settle(&mut r, &mut t);
    let c = see(&r, &instance).unwrap();
    assert_eq!((c.shield, c.damage), (0, 0));
    next_window(&mut r, &mut t, |w| matches!(w,Window::Before(i,_) if *i==index));
    assert_eq!(r.window, Some(Window::Before(index, 1)));
    t
}
