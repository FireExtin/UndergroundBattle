//! Seeded, offline acceptance driver for the current kernel.
#[path = "selfplay/audit.rs"]
mod audit;
#[path = "selfplay/player.rs"]
mod player;
#[path = "selfplay/setup.rs"]
mod setup;

use hegemony_server::{
    model::{Action, Game},
    room::{RoomCommand, RoomEnvelope, SessionAction},
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use setup::Rng;
use std::{
    collections::BTreeSet,
    env, fs, io,
    panic::{catch_unwind, AssertUnwindSafe},
    path::{Path, PathBuf},
};

type Result<T> = std::result::Result<T, String>;
fn caught<T>(f: impl FnOnce() -> Result<T>) -> Result<T> {
    catch_unwind(AssertUnwindSafe(f)).map_err(|p| {
        format!(
            "panic: {}",
            p.downcast_ref::<String>()
                .map(String::as_str)
                .or_else(|| p.downcast_ref::<&str>().copied())
                .unwrap_or("kernel")
        )
    })?
}

#[derive(Clone, Serialize, Deserialize)]
struct Move {
    seat: usize,
    action: Action,
}

struct Options {
    games: u64,
    seed: u64,
    mode: String,
    limit: usize,
    command: Option<String>,
    out: PathBuf,
}
impl Options {
    fn parse(mut args: impl Iterator<Item = String>) -> Result<Self> {
        let mut o = Self {
            games: 1,
            seed: 1,
            mode: "duel".into(),
            limit: 5000,
            command: None,
            out: "selfplay-out".into(),
        };
        let mut player_set = false;
        while let Some(flag) = args.next() {
            let value = args
                .next()
                .ok_or_else(|| format!("missing value for {flag}"))?;
            match flag.as_str() {
                "--games" => o.games = value.parse().map_err(|_| "invalid --games")?,
                "--seed" => o.seed = value.parse().map_err(|_| "invalid u64 seed")?,
                "--mode" if matches!(value.as_str(), "duel" | "teams") => o.mode = value,
                "--max-steps" => o.limit = value.parse().map_err(|_| "invalid --max-steps")?,
                "--out" => o.out = value.into(),
                "--player" if value == "random" && !player_set => player_set = true,
                "--player-cmd" if !player_set => {
                    o.command = Some(value);
                    player_set = true;
                }
                _ => return Err(format!("invalid option: {flag} {value}")),
            }
        }
        Ok(o)
    }
}

fn restore(g: &Game) -> Result<Game> {
    let bytes = serde_json::to_string(g).map_err(|e| e.to_string())?;
    let next = Game::from_persisted(&bytes)?;
    if serde_json::to_vec(&next).unwrap() != bytes.as_bytes() {
        return Err("roundtrip".into());
    }
    Ok(next)
}

fn census(g: &Game, expected: &[usize; 5]) -> Result<usize> {
    let (actual, generated) = setup::counts(g);
    for i in 0..5 {
        if actual[i] != expected[i] && (i == 4 || !g.players[i].eliminated) {
            return Err(format!(
                "card count {}: {} -> {}",
                if i == 4 {
                    "world".into()
                } else {
                    format!("p{i}")
                },
                expected[i],
                actual[i]
            ));
        }
    }
    Ok(generated)
}

// Random seat order gives simultaneous teammates equal access to the next move.
fn options(g: &Game, rng: &mut Rng) -> Result<(usize, Vec<Action>)> {
    let mut seats: Vec<_> = (0..g.players.len()).collect();
    rng.shuffle(&mut seats);
    if let Some(p) = &g.pending {
        seats = vec![p.seat];
    }
    for seat in seats {
        let actions = if g.pending.is_some() {
            player::menu(&g.view(seat), rng)
        } else {
            g.legal_actions(seat)
                .into_iter()
                .map(|a| a.action)
                .collect()
        };
        if !actions.is_empty() {
            return Ok((seat, actions));
        }
    }
    Err("no legal action".into())
}

fn cards(g: &Game, m: &Move) -> BTreeSet<String> {
    let a = &m.action;
    let mut result = BTreeSet::new();
    let ids: BTreeSet<_> = a
        .card_id
        .iter()
        .chain(&a.target_id)
        .chain(a.selected.iter().flatten())
        .chain(a.top.iter().flatten())
        .chain(a.bottom.iter().flatten())
        .chain(a.allocations.iter().flat_map(|a| a.keys()))
        .collect();
    setup::physical(g, |c| {
        if ids.contains(&c.id) {
            result.insert(c.definition.clone());
        }
    });
    if let Some(frame) = g.stack.last().and_then(|s| s.frame.as_ref()) {
        result.insert(frame.source.card.definition.clone());
    }
    result
}

fn step_rng(seed: u64, n: usize) -> Rng {
    Rng(seed ^ (n as u64).wrapping_mul(0xd1342543de82ef95))
}

fn play(
    o: &Options,
    seed: u64,
    tape: &mut Vec<Move>,
    used: &mut BTreeSet<String>,
) -> Result<Value> {
    let mut g = setup::opening(&o.mode, seed)?;
    let expected = setup::counts(&g).0;
    let mut processes: Vec<player::Process> = o
        .command
        .iter()
        .flat_map(|cmd| (0..g.players.len()).map(move |_| cmd))
        .map(|c| player::Process::start(c))
        .collect::<Result<_>>()?;
    let mut generated_peak = 0;
    loop {
        g = restore(&g)?;
        generated_peak = generated_peak.max(census(&g, &expected)?);
        if g.status == "finished" {
            break;
        }
        let mut rng = step_rng(seed, tape.len());
        let (seat, actions) = options(&g, &mut rng)?;
        if tape.len() == o.limit {
            break;
        }
        let index = if processes.is_empty() {
            rng.index(actions.len())
        } else {
            let view = RoomEnvelope::from_game(g.clone()).view(seat, 0);
            processes[seat]
                .index(seat, &view, &actions)
                .map_err(|e| format!("player p{seat}: {e}"))?
        };
        let m = Move {
            seat,
            action: actions[index].clone(),
        };
        used.extend(cards(&g, &m));
        tape.push(m.clone());
        g.apply(m.seat, m.action)?;
    }
    let mut replay = setup::opening(&o.mode, seed)?;
    for m in tape.iter() {
        replay.apply(m.seat, m.action.clone())?;
    }
    if serde_json::to_vec(&replay).unwrap() != serde_json::to_vec(&g).unwrap() {
        return Err("replay bytes".into());
    }
    Ok(
        json!({"outcome":if g.status=="finished" {"finished"} else {"maxSteps"},"winnerTeam":g.winner_team,
        "turn":g.turn,"generatedPeak":generated_peak,"generatedFinal":setup::counts(&g).1}),
    )
}

// Walk prefix lengths in order. Stop on the first failing observation, including
// a post-command stall or a difference between live and cold-restored play.
fn first_failure(mode: &str, seed: u64, tape: &[Move]) -> (usize, Result<()>, Value) {
    let mut prefix = 0;
    let mut context = Value::Null;
    let result = caught(|| {
        let mut live = setup::opening(mode, seed)?;
        let mut cold = setup::opening(mode, seed)?;
        let expected = setup::counts(&live).0;
        loop {
            cold = restore(&cold)?;
            census(&cold, &expected)?;
            if serde_json::to_vec(&live).unwrap() != serde_json::to_vec(&cold).unwrap() {
                return Err("replay bytes".into());
            }
            if cold.status != "finished" {
                options(&cold, &mut step_rng(seed, prefix))?;
            }
            let Some(m) = tape.get(prefix) else { break };
            context = json!({"turn":cold.turn,"sourceAndTargets":cards(&cold,m),"pending":cold.pending.as_ref().map(|p|&p.choice.title),
                "stack":cold.stack.iter().map(|s|&s.label).collect::<Vec<_>>(),"log":cold.log.iter().rev().take(3).collect::<Vec<_>>()});
            prefix += 1;
            cold.apply(m.seat, m.action.clone())?;
            live.apply(m.seat, m.action.clone())?;
        }
        Ok(())
    });
    (prefix, result, context)
}

fn failure_file(o: &Options, seed: u64, tape: &[Move], error: &str) -> Result<PathBuf> {
    let (n, repro, context) = first_failure(&o.mode, seed, tape);
    let initial=caught(||{
        let r=RoomEnvelope::from_game(setup::opening(&o.mode,seed)?);
        Ok(json!({"state":serde_json::to_string(&r).unwrap(),"views":(0..r.players.len()).map(|s|r.view(s,0)).collect::<Vec<_>>()}))
    }).ok();
    let revision = initial
        .as_ref()
        .map_or(0, |v| v["views"][0]["version"].as_u64().unwrap());
    let steps:Vec<_>=tape[..n].iter().enumerate().map(|(i,m)|json!({"seat":m.seat,"serverNowMs":"0","command":RoomCommand{
        command_id:format!("selfplay-{i}"), expected_version:revision+i as u64,action:m.action.clone().into()}})).collect();
    fs::create_dir_all(&o.out).map_err(|e| e.to_string())?;
    let path = o.out.join(format!("{}-{seed}.json", o.mode));
    let data = json!({"name":format!("selfplay-{}-{seed}",o.mode),"mode":o.mode,"seed":seed.to_string(),
        "failure":error,"reproduced":repro.err(),"context":context,"initial":initial,"steps":steps});
    fs::write(&path, serde_json::to_vec(&data).unwrap()).map_err(|e| e.to_string())?;
    Ok(path)
}

fn replay_file(path: &Path) -> Result<()> {
    #[derive(Deserialize)]
    struct Row {
        seat: usize,
        command: RoomCommand,
    }
    #[derive(Deserialize)]
    struct Case {
        seed: String,
        mode: String,
        steps: Vec<Row>,
    }
    let case: Case = serde_json::from_reader(fs::File::open(path).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;
    let tape = case
        .steps
        .into_iter()
        .map(|r| match r.command.action {
            SessionAction::Game { action } => Ok(Move {
                seat: r.seat,
                action,
            }),
            _ => Err("expected kernel game action"),
        })
        .collect::<std::result::Result<Vec<_>, _>>()?;
    let (n, result, context) = first_failure(
        &case.mode,
        case.seed.parse().map_err(|_| "invalid seed")?,
        &tape,
    );
    println!(
        "{}",
        json!({"steps":n,"failure":result.as_ref().err(),"context":context})
    );
    result
}

fn main() -> std::process::ExitCode {
    let mut args = env::args().skip(1);
    let result = match args.next().as_deref() {
        Some("replay") => args
            .next()
            .ok_or("missing replay file".into())
            .and_then(|f| replay_file(Path::new(&f))),
        Some("audit") => caught(audit::replay),
        Some("fixture") => caught(|| {
            let mut r: RoomEnvelope =
                serde_json::from_reader(io::stdin().lock()).map_err(|e| e.to_string())?;
            setup::deal(&mut r.game);
            println!("{}", serde_json::to_string(&r).unwrap());
            Ok(())
        }),
        Some("choice") => caught(|| {
            let seed = args
                .next()
                .ok_or("missing seed")?
                .parse()
                .map_err(|_| "invalid seed")?;
            let view = serde_json::from_reader(io::stdin().lock()).map_err(|e| e.to_string())?;
            let mut rng = Rng(seed);
            let menu = player::menu(&view, &mut rng);
            println!(
                "{}",
                serde_json::to_string(&menu[rng.index(menu.len())]).unwrap()
            );
            Ok(())
        }),
        _ => Options::parse(env::args().skip(1)).and_then(|o| {
            let mut failed = false;
            for i in 0..o.games {
                let seed = o.seed.wrapping_add(i);
                let mut tape = vec![];
                let mut used = BTreeSet::new();
                let mut row = match caught(|| play(&o, seed, &mut tape, &mut used)) {
                    Ok(row) => row,
                    Err(e) => {
                        failed = true;
                        let path = failure_file(&o, seed, &tape, &e)?;
                        json!({"outcome":"failed","failure":e,"repro":path})
                    }
                };
                row["seed"] = json!(seed.to_string());
                row["mode"] = json!(o.mode);
                row["steps"] = json!(tape.len());
                row["cards"] = json!(used);
                println!("{row}");
            }
            if failed {
                Err("selfplay failures recorded".into())
            } else {
                Ok(())
            }
        }),
    };
    match result {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            std::process::ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mixed_decks_and_mulligans_use_the_same_prints_for_both_modes() {
        for mode in ["duel", "teams"] {
            let g = setup::opening(mode, u64::MAX).unwrap();
            for p in &g.players {
                let cards: Vec<_> = p
                    .hand
                    .iter()
                    .chain(&p.deck)
                    .map(|c| hegemony_server::catalog::card(&c.definition))
                    .collect();
                assert_eq!(cards.len(), hegemony_server::deck::MINIMUM_CARDS);
                assert_eq!(
                    cards.iter().map(|c| &c.name).collect::<BTreeSet<_>>().len(),
                    cards.len()
                );
                assert!(cards.iter().any(|c| !c.supported && c.color == "紫"));
                let actual: BTreeSet<_> = cards.iter().map(|c| &c.id).collect();
                assert_eq!(
                    actual,
                    p.deck_snapshot
                        .as_ref()
                        .unwrap()
                        .cards
                        .iter()
                        .map(|e| &e.card_id)
                        .collect()
                );
            }
            let (seat, menu) = options(&g, &mut Rng(0)).unwrap();
            let view = g.view(seat);
            for (opt, card) in view.pending_choice.unwrap().options.iter().zip(&view.hand) {
                assert_eq!(opt.card.as_ref().unwrap().card_id, card.card_id);
            }
            for m in menu {
                let mut played = g.clone();
                played.apply(seat, m).unwrap();
                census(&played, &setup::counts(&g).0).unwrap();
            }
        }
    }

    #[test]
    fn localization_stops_at_the_first_rejected_player_command() {
        let g = setup::opening("duel", 0).unwrap();
        let (s, actions) = options(&g, &mut Rng(5)).unwrap();
        let ok = Move {
            seat: s,
            action: actions[0].clone(),
        };
        let bad = Move {
            seat: 4,
            action: Action::new("pass"),
        };
        let (prefix, err, _) = first_failure("duel", 0, &[ok.clone(), bad, ok]);
        assert_eq!(prefix, 2);
        assert!(err.is_err());
    }
}
