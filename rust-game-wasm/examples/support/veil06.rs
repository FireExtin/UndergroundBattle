use super::{
    dreamwalker::{attach, command, pick, see},
    dreamwalker02::{deploy, priority},
    dreamwalker04::{advance, winning_layout},
    next20::{choose, deck, field, fund, held, initial, reject, settle, until},
    *,
};

const CASES: &[(&str, &[&str])] = &[
    ("DQBQ02", &["search", "miss"]), ("DQBQ08", &["private"]), ("DQBQ09", &["search", "miss"]),
    ("JC011", &["reveal", "deploy"]), ("JC012", &["play", "reveal", "exhaust", "loyalty"]),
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
    Action { ability_id: Some(key.into()), ..command("activate", src, target) }
}

fn hidden(g: &mut Game, id: &str, seat: usize, region: usize) -> String {
    let src = field(g, id, seat, region);
    g.regions[region].cards.last_mut().unwrap().face_down = true;
    src
}

fn case(id: &str, branch: &str, mode: &str) -> Value {
    let seed = if mode == "duel" { u64::MAX } else { 9007199254740993 };
    let mut g = prepared_game(mode, "102938475610293847561036", seed);
    for seat in 0..g.players.len() { deck(&mut g, seat, &["JC125"; 8]); }
    let (_, steps) = match id {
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
        let cards = if branch == "miss" && seat == 0 { ["JC125"; 3] } else { ["BQ011", "JC012", "JC125"] };
        deck(&mut g, seat, &cards);
    }
    let (mut r, mut t) = initial(g);
    while r.regions[0].card.id == original { advance(&mut r, &mut t); }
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
    (r,t)
}

fn demosthenes(mut g: Game, branch: &str) -> Tape {
    fund(&mut g, 0, "JC012", 6);
    let action = if branch == "reveal" {
        command("reveal", &hidden(&mut g, "JC011", 0, 0), None)
    } else { deploy(&held(&mut g, "JC011", 0), Some(0)) };
    let others: Vec<_> = (0..g.players.len()).map(|s| field(&mut g, "JC125", s, 0)).collect();
    let enemy = g.players.len()-1;
    let remote = field(&mut g, "JC125", enemy, 1);
    let (mut r, mut t) = initial(g);
    apply_game(&mut r, &mut t, 0, action);
    if branch == "reveal" { pick(&mut r, &mut t, "trigger", "accept"); }
    settle(&mut r, &mut t);
    for (s, c) in others.iter().enumerate() {
        assert_eq!(see(&r,c).unwrap().exhausted, branch=="reveal" && r.team(s)!=r.team(0));
    }
    assert!(!see(&r,&remote).unwrap().exhausted);
    (r,t)
}

fn badge(mut g: Game, branch: &str) -> Tape {
    let src = attach(&mut g, "JC012", "society:p0", 0);
    let enemy = g.players.len()-1;
    let target = field(&mut g, "JC125", enemy, 0);
    let printed = if branch == "loyalty" { "JC125" } else { "JC012" };
    fund(&mut g, 0, printed, if branch=="reveal" {5} else {1});
    let play = if branch=="reveal" {
        command("reveal", &hidden(&mut g, "JC011", 0, 0), None)
    } else { command("play", &held(&mut g, "JC012", 0), Some("society:p0")) };
    let (mut r, mut t) = initial(g);
    if branch=="exhaust" {
        apply_game(&mut r,&mut t,0,act(&src,"exhaust",Some(&target)));
        settle(&mut r,&mut t);
        assert!(see(&r,&target).unwrap().exhausted);
        assert_eq!(r.players[0].graveyard.last().unwrap().definition,"JC012");
    } else {
        apply_game(&mut r,&mut t,0,act(&src,"discount",None));
        settle(&mut r,&mut t);
        priority(&mut r,&mut t,0);
        if branch=="loyalty" {
            reject(&mut r,&mut t,0,play);
            assert_eq!(r.modifiers[0].uses,1);
        } else {
            apply_game(&mut r,&mut t,0,play);
            settle(&mut r,&mut t);
            assert!(r.players[0].assets.iter().all(|c| c.exhausted));
            assert!(r.modifiers.iter().all(|m| m.uses==0));
        }
    }
    (r,t)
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
