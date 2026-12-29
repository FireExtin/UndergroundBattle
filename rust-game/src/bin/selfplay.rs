//! Seeded, offline acceptance driver for the current kernel.
#[path = "selfplay/audit.rs"]
mod audit;
#[cfg(feature = "bot-eval")]
#[path = "selfplay/compare.rs"]
mod compare;
#[cfg(feature = "bot-eval")]
#[path = "selfplay/train.rs"]
mod train;
#[cfg(feature = "bot-eval")]
#[path = "selfplay/deck_evolve.rs"]
mod deck_evolve;
#[path = "selfplay/player.rs"]
mod player;
#[path = "selfplay/setup.rs"]
mod setup;

use hegemony_server::{
    model::{Action, ChoiceResolution, Game},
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
    players: Vec<String>,
    out: PathBuf,
}
impl Options {
    fn parse(mut args: impl Iterator<Item = String>) -> Result<Self> {
        let mut o = Self {
            games: 1,
            seed: 1,
            mode: "duel".into(),
            limit: 10000,
            command: None,
            players: vec![],
            out: "selfplay-out".into(),
        };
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
                "--player" if matches!(value.as_str(), "bot" | "random") && o.command.is_none() && o.players.len() < 2 => o.players.push(value),
                "--player-cmd" if o.command.is_none() && o.players.is_empty() => {
                    o.command = Some(value);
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

struct Census {
    expected: [usize; 5],
    removed: [usize; 4],
}

impl Census {
    fn new(g: &Game) -> Self {
        Self {
            expected: setup::counts(g).0,
            removed: [0; 4],
        }
    }

    fn observe(&mut self, g: &Game) -> Result<usize> {
        let (actual, generated) = setup::counts(g);
        for p in &g.players {
            let seat = p.seat;
            // Elimination retires the owner's cards. Borrowed cards that
            // survive it may retire later when their holder releases them.
            if p.eliminated {
                self.removed[seat] =
                    self.removed[seat].max(self.expected[seat].saturating_sub(actual[seat]));
            }
            let expected = self.expected[seat] - self.removed[seat];
            if actual[seat] != expected {
                return Err(format!(
                    "card count p{seat}: {expected} -> {}",
                    actual[seat]
                ));
            }
        }
        if actual[4] != self.expected[4] {
            return Err(format!(
                "card count world: {} -> {}",
                self.expected[4], actual[4]
            ));
        }
        Ok(generated)
    }
}

// Random seat order gives simultaneous teammates equal access to the next move.
fn options(g: &Game, rng: &mut Rng, players: &[String]) -> Result<(usize, Vec<Action>)> {
    let mut seats: Vec<_> = (0..g.players.len()).collect();
    rng.shuffle(&mut seats);
    if let Some(p) = &g.pending {
        seats = vec![p.seat];
    }
    for seat in seats {
        let actions = if players.get(g.team(seat)).or(players.first()).is_some_and(|p| p == "bot") {
            hegemony_server::bot::action(g, seat).into_iter().collect()
        } else if g.pending.is_some() {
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
    if let Some(source) = g.pending.as_ref().and_then(|p| match &p.resolution {
        ChoiceResolution::Declare { declaration, .. } => Some(&declaration.source),
        ChoiceResolution::Frame { frame, .. } => Some(&frame.source),
        _ => None,
    }) {
        result.insert(source.card.definition.clone());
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
    rejected: &mut Option<player::Answer>,
) -> Result<Value> {
    let mut g = setup::opening(&o.mode, seed)?;
    let mut census = Census::new(&g);
    let mut processes: Vec<player::Process> = o
        .command
        .iter()
        .flat_map(|cmd| (0..g.players.len()).map(move |_| cmd))
        .map(|c| player::Process::start(c))
        .collect::<Result<_>>()?;
    let mut generated_peak = 0;
    loop {
        g = restore(&g)?;
        generated_peak = generated_peak.max(census.observe(&g)?);
        if g.status == "finished" {
            break;
        }
        let mut rng = step_rng(seed, tape.len());
        let (seat, actions) = options(&g, &mut rng, &o.players)?;
        if tape.len() == o.limit {
            break;
        }
        let index = if processes.is_empty() {
            rng.index(actions.len())
        } else {
            let view = RoomEnvelope::from_game(g.clone()).view(seat, 0);
            let line = processes[seat]
                .query(seat, &view, &actions)
                .map_err(|e| format!("player p{seat} I/O: {e}"))?;
            let answer = player::Answer {
                seat,
                legal_count: actions.len(),
                line,
            };
            answer.index().inspect_err(|_| {
                *rejected = Some(answer);
            })?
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
        "turn":g.turn,"generatedPeak":generated_peak,"generatedFinal":setup::counts(&g).1,"removedOnElimination":&census.removed[..g.players.len()]}),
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
        let mut census = Census::new(&live);
        loop {
            cold = restore(&cold)?;
            census.observe(&cold)?;
            if serde_json::to_vec(&live).unwrap() != serde_json::to_vec(&cold).unwrap() {
                return Err("replay bytes".into());
            }
            if cold.status != "finished" {
                options(&cold, &mut step_rng(seed, prefix), &[])?;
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

fn failure_file(
    o: &Options,
    seed: u64,
    tape: &[Move],
    error: &str,
    rejected: Option<player::Answer>,
) -> Result<PathBuf> {
    let (n, repro, context) = first_failure(&o.mode, seed, tape);
    let reproduced = repro
        .and_then(|()| match &rejected {
            Some(a) => a.index().map(|_| ()),
            None => Ok(()),
        })
        .err();
    let r=RoomEnvelope::from_game(setup::opening(&o.mode,seed)?);
    let initial=json!({"state":serde_json::to_string(&r).unwrap(),"views":(0..r.players.len()).map(|s|r.view(s,0)).collect::<Vec<_>>()});
    let revision = initial["views"][0]["version"].as_u64().unwrap();
    let steps:Vec<_>=tape[..n].iter().enumerate().map(|(i,m)|json!({"seat":m.seat,"serverNowMs":"0","command":RoomCommand{
        command_id:format!("selfplay-{i}"), expected_version:revision+i as u64,action:m.action.clone().into()}})).collect();
    fs::create_dir_all(&o.out).map_err(|e| e.to_string())?;
    let path = o.out.join(format!("{}-{seed}.json", o.mode));
    let data = json!({"name":format!("selfplay-{}-{seed}",o.mode),"mode":o.mode,"seed":seed.to_string(),
        "failure":error,"reproduced":reproduced,"playerReply":rejected,"originalSteps":tape.len(),"context":context,"initial":initial,"steps":steps});
    fs::write(&path, serde_json::to_vec(&data).unwrap()).map_err(|e| e.to_string())?;
    Ok(path)
}

// Export the last transition with the exact input and projection fields consumed
// by the equivalence reader. The seed tape retains the path to this position.
fn command_case(mode: &str, seed: u64, tape: &[Move]) -> Result<()> {
    let mut game = setup::opening(mode, seed)?;
    let (last, prefix) = tape.split_last().ok_or("no game command in this prefix")?;
    for m in prefix {
        game.apply(m.seat, m.action.clone())?;
    }
    let before = RoomEnvelope::from_game(game);
    let views = |r: &RoomEnvelope| {
        (0..r.players.len())
            .map(|s| r.view(s, 0))
            .collect::<Vec<_>>()
    };
    let command = RoomCommand {
        command_id: format!("selfplay-{}", prefix.len()),
        expected_version: before.revision,
        action: last.action.clone().into(),
    };
    let transition = before.transition(last.seat, Some(command.clone()), 0)?;
    let after = RoomEnvelope::from_persisted(&transition.state)?;
    println!(
        "{}",
        json!({"name":format!("selfplay-{mode}-{seed}"),"initial":{"state":serde_json::to_string(&before).unwrap(),"views":views(&before)},
        "steps":[{"operation":"applyRoom","args":[last.seat,command,"0"],"seat":last.seat,"transition":transition,"views":views(&after)}]})
    );
    Ok(())
}

fn replay_file(path: &Path, export: bool) -> Result<()> {
    #[derive(Deserialize)]
    struct Row {
        seat: usize,
        command: RoomCommand,
    }
    #[derive(Deserialize)]
    struct Case {
        #[serde(rename = "playerReply")]
        player_reply: Option<player::Answer>,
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
    let seed = case.seed.parse().map_err(|_| "invalid seed")?;
    if export {
        return caught(|| command_case(&case.mode, seed, &tape));
    }
    let (n, result, context) = first_failure(&case.mode, seed, &tape);
    let result = result.and_then(|()| match case.player_reply {
        Some(a) => a.index().map(|_| ()),
        None => Ok(()),
    });
    println!(
        "{}",
        json!({"steps":n,"failure":result.as_ref().err(),"context":context})
    );
    result
}

fn main() -> std::process::ExitCode {
    let mut args = env::args().skip(1);
    let result = match args.next().as_deref() {
        Some(op @ ("replay" | "case")) => args
            .next()
            .ok_or("missing replay file".into())
            .and_then(|f| replay_file(Path::new(&f), op == "case")),
        #[cfg(feature = "bot-eval")]
        Some("compare") => compare::run(args),
        #[cfg(feature = "bot-eval")]
        Some("train-eval") => train::run_eval(args),
        #[cfg(feature = "bot-eval")]
        Some("frozen-eval") => train::run_frozen_eval(args),
        #[cfg(feature = "bot-eval")]
        Some("train-loop") => train::run_loop(args),
        #[cfg(feature = "bot-eval")]
        Some("inspect-decisions") => train::run_inspect_decisions(args),
        #[cfg(feature = "bot-eval")]
        Some("deck-evolve") => deck_evolve::run(args),
        Some("audit") => caught(audit::replay),
        Some("decks") => caught(|| {
            let seed: u64 = args.next().ok_or("missing seed")?.parse().map_err(|_| "invalid seed")?;
            let decks: Vec<_> = (0..4).map(|seat| setup::draft(seed, seat)).collect();
            println!("{}", serde_json::to_string(&decks).unwrap());
            Ok(())
        }),
        Some("fixture") => caught(|| {
            let mut r: RoomEnvelope =
                serde_json::from_reader(io::stdin().lock()).map_err(|e| e.to_string())?;
            setup::mix_world(&mut r.game);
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
                let mut rejected = None;
                let mut row = match caught(|| play(&o, seed, &mut tape, &mut used, &mut rejected)) {
                    Ok(row) => row,
                    Err(e) => {
                        failed = true;
                        let path = failure_file(&o, seed, &tape, &e, rejected)?;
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
    fn bot_plays_through_a_legal_zero_marker_discount() {
        let seed = 33;
        let mut game = setup::opening("duel", seed).unwrap();
        let players = ["bot".into(), "random".into()];
        for step in 0..1000 {
            if game.turn > 6 || game.status == "finished" {
                break;
            }
            let mut rng = step_rng(seed, step);
            let (seat, actions) = options(&game, &mut rng, &players).unwrap();
            game.apply(seat, actions[rng.index(actions.len())].clone()).unwrap();
        }
        assert!(game.turn > 6 || game.status == "finished");
    }

    #[test]
    fn random_public_decks_cover_every_player_print_and_starting_society() {
        use hegemony_server::catalog::catalog;
        let mut prints = BTreeSet::new();
        let mut societies = BTreeSet::new();
        for seed in 0..4096 {
            let draft = hegemony_server::deck::validate(setup::draft(seed, 0)).unwrap();
            assert_eq!(draft.cards.iter().map(|e| e.count).sum::<usize>(), hegemony_server::deck::MINIMUM_CARDS);
            prints.extend(draft.cards.into_iter().map(|e| e.card_id));
            societies.extend(draft.society_id);
        }
        assert_eq!(prints, catalog().cards.iter().filter(|c| hegemony_server::deck::is_player_card(c))
            .map(|c| c.id.clone()).collect());
        assert_eq!(societies, catalog().societies.iter().filter(|s| s.card.supported
            && !s.deck_constraints.iter().any(|r| matches!(r, hegemony_server::society::SocietyDeckConstraint::NotStartingSociety)))
            .map(|s| s.card.id.clone()).collect());
    }

    #[test]
    fn census_counts_a_copied_encounter_for_the_owner_of_maxim() {
        let mut g = setup::opening("duel", 8).unwrap();
        let (mut expected, generated) = setup::counts(&g);
        let copy = hegemony_server::model::Card {
            copy_original: Some("CQ05".into()), ..g.make_card("DQXQZY03", 1)
        };
        g.regions[0].cards.push(copy);
        expected[1] += 1;
        assert_eq!(setup::counts(&g), (expected, generated));
    }

    #[test]
    fn grave_seal_counts_the_owners_card_until_it_reaches_its_destination() {
        let mut g = setup::opening("duel", 8).unwrap();
        let initial = setup::counts(&g).0;
        let asset = g.make_card("LC17", 1);
        g.players[1].assets.push(asset);
        g.regions[0].card = g.make_card("DQJC107", 0);
        let card = g.make_card("JZ66", 1);
        g.effects.push_front(hegemony_server::model::Effect::GraveSeal { card });
        let expected = setup::counts(&g).0;
        assert_eq!(expected[1], initial[1] + 2);
        for kind in ["mulligan", "graveSealRegion"] {
            let p = g.pending.as_ref().unwrap();
            assert_eq!(p.choice.kind, kind);
            let choice = Action { choice_id: Some(p.choice.id.clone()), selected: Some(vec![]), ..Action::new("choose") };
            g.apply(p.seat, choice).unwrap();
            assert_eq!(setup::counts(&g).0, expected);
        }
        assert_eq!(g.players[1].graveyard.last().unwrap().definition, "JZ66");
    }

    #[test]
    fn localization_stops_at_the_first_rejected_player_command() {
        let g = setup::opening("duel", 0).unwrap();
        let (s, actions) = options(&g, &mut Rng(5), &[]).unwrap();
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
