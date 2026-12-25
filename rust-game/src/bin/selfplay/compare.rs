//! Paired seats use the same physical decks, shuffle, first team and initial board.
use super::{player, step_rng, Result};
use hegemony_server::{
    bot::{self, Rng},
    model::{Action, Game},
};
use serde_json::json;
use std::time::Instant;

fn lineup(pair: u64, teams: bool) -> Vec<u64> {
    let offset = pair % 4;
    let partner = 1 + pair / 4 % 3;
    let mut slots = vec![0, partner];
    if teams {
        slots.extend((1..4).filter(|&i| i != partner));
    }
    slots.into_iter().map(|i| (offset + i) % 4).collect()
}

fn opening(mode: &str, pair: u64, seed: u64, emblems: bool) -> Result<Game> {
    const EMBLEMS: [&str; 4] = ["veil-sanctuary", "hunters-return", "mist-court", "clock-watch"];
    let mut decks = lineup(pair, mode == "teams")
        .into_iter()
        .map(|family| {
            if emblems {
                hegemony_server::deck::preset(EMBLEMS[family as usize]).unwrap()
            } else {
                bot::deck((seed & !3) | family)
            }
        });
    let mut game = Game::new_with_deck(
        format!("compare-{pair}"),
        "PAIRED".into(),
        mode.into(),
        "P0".into(),
        decks.next().unwrap(),
        seed,
    )?;
    for (i, deck) in decks.enumerate() {
        game.join_with_deck(format!("P{}", i + 1), deck)?;
    }
    for seat in 0..game.capacity() {
        game.apply(seat, Action::new("ready"))?;
    }
    game.apply(0, Action::new("start"))?;
    Ok(game)
}

fn play(mut game: Game, pair: u64, seed: u64, new_team: usize, opponent: &str) -> Result<()> {
    let first = game.first_team;
    let mut micros = Vec::new();
    let mut steps = 0;
    while game.status == "playing" {
        let mut rng = step_rng(seed, steps);
        let seat = if let Some(p) = &game.pending {
            p.seat
        } else {
            let seats: Vec<_> = game
                .players
                .iter()
                .filter(|p| {
                    game.team(p.seat) == game.priority_team
                        && !p.eliminated
                        && !game.passed.contains(&p.seat)
                })
                .map(|p| p.seat)
                .collect();
            seats[rng.index(seats.len())]
        };
        let action = if game.team(seat) == new_team {
            let start = Instant::now();
            let a = bot::action(&game, seat).unwrap();
            micros.push(start.elapsed().as_micros() as u64);
            a
        } else if opponent == "legacy" {
            bot::legacy_action(&game, seat).unwrap()
        } else {
            let menu = player::menu(&game.view(seat), &mut rng);
            menu[rng.index(menu.len())].clone()
        };
        game.apply(seat, action.clone()).map_err(|e| {
            format!("pair {pair}, new team {new_team}, step {steps}, seat {seat}, {action:?}: {e}")
        })?;
        steps += 1;
        if steps == 10000 && game.status == "playing" {
            return Err(format!(
                "pair {pair}, new team {new_team}: unresolved after {steps} actions"
            ));
        }
    }
    println!(
        "{}",
        json!({"mode":game.mode,"opponent":opponent,"pair":pair,"seed":seed.to_string(),
        "newTeam":new_team,"firstTeam":first,"winner":game.winner_team,"turn":game.turn,
        "decks":lineup(pair,game.mode=="teams"),"steps":steps,"decisionMicros":micros})
    );
    Ok(())
}

pub(super) fn run(args: impl Iterator<Item = String>) -> Result<()> {
    let args: Vec<_> = args.collect();
    let usage = "compare <duel|teams> <legacy|random> <first-pair> <pairs> [emblems]";
    let (mode, opponent, start, count, emblems) = match args.as_slice() {
        [m, o, s, c] => (m, o, s, c, false),
        [m, o, s, c, pool] if pool == "emblems" => (m, o, s, c, true),
        _ => return Err(usage.into()),
    };
    if !matches!(mode.as_str(), "duel" | "teams")
        || !matches!(opponent.as_str(), "legacy" | "random")
    {
        return Err(usage.into());
    }
    let start: u64 = start.parse().map_err(|_| usage)?;
    let count = count.parse::<u64>().map_err(|_| usage)?;
    for i in 0..count {
        let pair = start.wrapping_add(i);
        let seed = Rng(pair).next();
        let game = opening(mode, pair, seed, emblems)?;
        for team in 0..2 {
            play(game.clone(), pair, seed, team, opponent)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_family_rotates_through_each_seat_and_partner() {
        for seat in 0..4 {
            let families: Vec<_> = (0..4).map(|p| lineup(p, true)[seat]).collect();
            for d in 0..4 {
                assert!(families.contains(&d));
            }
        }
        let rivals: Vec<_> = [0, 4, 8].map(|p| lineup(p, false)[1]).into();
        assert_eq!(rivals, [1, 2, 3]);
    }
}
