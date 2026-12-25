//! Multi-threaded AlphaZero self-play ("左脚踩右脚") trainer & mirror benchmark for Master bot.
use super::{step_rng, Result};
use hegemony_server::{
    bot::{self, nn_train, Difficulty, MasterBudget, NnModel, Rng},
    deck,
    model::{Action, Game},
};
use std::{
    fs,
    path::Path,
    sync::Arc,
    thread,
    time::Instant,
};

const POOL: [&str; 8] = [
    "rb-sacrifice",
    "bg-suppression",
    "yg-xeno-hunters",
    "wp-spirit-renown",
    "veil-sanctuary",
    "hunters-return",
    "mist-court",
    "clock-watch",
];

fn opening_pool(mode: &str, pair: u64, seed: u64) -> Result<Game> {
    let n = if mode == "teams" { 4 } else { 2 };
    let mut rng = Rng(seed ^ 0x517c_c1b7_2722_0a95);
    let mut picks = Vec::with_capacity(n);
    for _ in 0..n {
        let id = POOL[rng.index(POOL.len())];
        picks.push(deck::preset(id)?);
    }
    let mut game = Game::new_with_deck(
        format!("az-{mode}-{pair}"),
        "TRAIN".into(),
        mode.into(),
        "P0".into(),
        picks.remove(0),
        seed,
    )?;
    for (i, d) in picks.into_iter().enumerate() {
        game.join_with_deck(format!("P{}", i + 1), d)?;
    }
    for seat in 0..game.capacity() {
        game.apply(seat, Action::new("ready"))?;
    }
    game.apply(0, Action::new("start"))?;
    Ok(game)
}

fn next_seat(game: &Game, seed: u64, steps: usize) -> usize {
    if let Some(p) = &game.pending {
        return p.seat;
    }
    let mut rng = step_rng(seed, steps);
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
}

struct EvalStats {
    wins: usize,
    losses: usize,
    draws: usize,
    turns_sum: u64,
    micros: Vec<u64>,
}

fn eval_vs_standard(
    mode: &str,
    start_pair: u64,
    pairs: u64,
    model: Option<Arc<NnModel>>,
    budget: MasterBudget,
    threads: usize,
) -> Result<EvalStats> {
    let tasks: Vec<(u64, usize)> = (0..pairs)
        .flat_map(|i| {
            let pair = start_pair + i;
            [(pair, 0usize), (pair, 1usize)]
        })
        .collect();
    let chunk_size = tasks.len().div_ceil(threads.max(1));
    let results = thread::scope(|scope| {
        let mut handles = Vec::new();
        for chunk in tasks.chunks(chunk_size) {
            let m = model.clone();
            handles.push(scope.spawn(move || -> Result<EvalStats> {
                let mut st = EvalStats {
                    wins: 0,
                    losses: 0,
                    draws: 0,
                    turns_sum: 0,
                    micros: Vec::new(),
                };
                for &(pair, master_team) in chunk {
                    let seed = Rng(pair.wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ 0x1234_5678).next();
                    let mut game = opening_pool(mode, pair, seed)?;
                    let mut steps = 0usize;
                    while game.status == "playing" && steps < 4000 {
                        let seat = next_seat(&game, seed, steps);
                        let action = if game.team(seat) == master_team {
                            let t0 = Instant::now();
                            let s_seed = game
                                .seed
                                .wrapping_mul(0x9e37_79b9_7f4a_7c15)
                                .wrapping_add(game.version.wrapping_mul(0xbf58_476d_1ce4_e5b9))
                                ^ ((seat as u64 + 1).wrapping_mul(0x94d0_49bb_1331_11eb));
                            let a = bot::master_search(&game, seat, m.as_deref(), budget, s_seed)
                                .unwrap()
                                .action;
                            st.micros.push(t0.elapsed().as_micros() as u64);
                            a
                        } else {
                            bot::action_with_difficulty(&game, seat, Difficulty::Standard).unwrap()
                        };
                        game.apply(seat, action)?;
                        steps += 1;
                    }
                    st.turns_sum += game.turn as u64;
                    match game.winner_team {
                        Some(w) if w == master_team => st.wins += 1,
                        Some(_) => st.losses += 1,
                        None => st.draws += 1,
                    }
                }
                Ok(st)
            }));
        }
        let mut total = EvalStats {
            wins: 0,
            losses: 0,
            draws: 0,
            turns_sum: 0,
            micros: Vec::new(),
        };
        for h in handles {
            let part = h.join().unwrap()?;
            total.wins += part.wins;
            total.losses += part.losses;
            total.draws += part.draws;
            total.turns_sum += part.turns_sum;
            total.micros.extend(part.micros);
        }
        Ok::<_, String>(total)
    })?;
    Ok(results)
}

fn generate_selfplay(
    start_id: u64,
    games: u64,
    model: Option<Arc<NnModel>>,
    threads: usize,
) -> Result<Vec<nn_train::Sample>> {
    let ids: Vec<u64> = (0..games).map(|i| start_id + i).collect();
    let chunk_size = ids.len().div_ceil(threads.max(1));
    thread::scope(|scope| {
        let mut handles = Vec::new();
        for chunk in ids.chunks(chunk_size) {
            let m = model.clone();
            handles.push(scope.spawn(move || -> Result<Vec<nn_train::Sample>> {
                let mut out = Vec::new();
                for &gid in chunk {
                    let mode = if gid % 4 == 0 { "teams" } else { "duel" };
                    let seed = Rng(gid.wrapping_mul(0xbf58_476d_1ce4_e5b9) ^ 0xfeed_face).next();
                    let mut game = opening_pool(mode, gid, seed)?;
                    let mut steps = 0usize;
                    let b = MasterBudget::selfplay(mode == "teams");
                    let mut trace: Vec<(usize, [f32; hegemony_server::bot::nn::STATE_DIM], Vec<[f32; hegemony_server::bot::nn::ACTION_DIM]>, Vec<f32>, f32)> = Vec::new();
                    while game.status == "playing" && steps < 3500 {
                        let seat = next_seat(&game, seed, steps);
                        let s_seed = game
                            .seed
                            .wrapping_mul(0x9e37_79b9_7f4a_7c15)
                            .wrapping_add(game.version.wrapping_mul(0xbf58_476d_1ce4_e5b9))
                            ^ ((seat as u64 + 1).wrapping_mul(0x94d0_49bb_1331_11eb));
                        let res = bot::master_search(&game, seat, m.as_deref(), b, s_seed).unwrap();
                        if !res.action_feats.is_empty() {
                            trace.push((
                                game.team(seat),
                                res.state_feat,
                                res.action_feats,
                                res.visit_probs,
                                res.root_q,
                            ));
                        }
                        game.apply(seat, res.action)?;
                        steps += 1;
                    }
                    let Some(winner) = game.winner_team else {
                        continue;
                    };
                    for (team, state, actions, probs, root_q) in trace {
                        let outcome = if team == winner { 1.0f32 } else { -1.0f32 };
                        out.push(nn_train::Sample {
                            state,
                            actions,
                            target_probs: probs,
                            target_value: 0.70 * outcome + 0.30 * root_q,
                        });
                    }
                }
                Ok(out)
            }));
        }
        let mut all = Vec::new();
        for h in handles {
            all.extend(h.join().unwrap()?);
        }
        Ok(all)
    })
}

fn print_eval(label: &str, st: &mut EvalStats) {
    let total = st.wins + st.losses + st.draws;
    st.micros.sort_unstable();
    let p50 = st.micros.get(st.micros.len() / 2).copied().unwrap_or(0);
    let p95 = st
        .micros
        .get(st.micros.len() * 95 / 100)
        .copied()
        .unwrap_or(0);
    let avg = if st.micros.is_empty() {
        0.0
    } else {
        st.micros.iter().sum::<u64>() as f64 / st.micros.len() as f64
    };
    println!(
        "{label}: {}/{} ({:.1}%) losses={} draws={} avg_turn={:.2} think p50={:.2}ms p95={:.2}ms avg={:.2}ms",
        st.wins,
        total,
        if total > 0 { st.wins as f64 * 100.0 / total as f64 } else { 0.0 },
        st.losses,
        st.draws,
        if total > 0 { st.turns_sum as f64 / total as f64 } else { 0.0 },
        p50 as f64 / 1000.0,
        p95 as f64 / 1000.0,
        avg / 1000.0,
    );
}

pub(super) fn run_eval(args: impl Iterator<Item = String>) -> Result<()> {
    let args: Vec<_> = args.collect();
    let usage = "train-eval <duel|teams> <start-pair> <pairs> [weights-path]";
    let [mode, start, pairs] = args.get(..3).ok_or(usage)? else {
        return Err(usage.into());
    };
    let start: u64 = start.parse().map_err(|_| usage)?;
    let pairs: u64 = pairs.parse().map_err(|_| usage)?;
    let model = match args.get(3) {
        Some(path) => {
            let bytes = fs::read(path).map_err(|e| format!("read {path}: {e}"))?;
            Some(Arc::new(
                NnModel::from_bytes(&bytes).ok_or("invalid weights file")?,
            ))
        }
        None => None,
    };
    let mut st = eval_vs_standard(mode, start, pairs, model, MasterBudget::live(mode == "teams"), 12)?;
    print_eval(&format!("Master({mode}) vs Standard"), &mut st);
    Ok(())
}

fn check_bench_window() -> Result<()> {
    if Path::new("/home/ddd/Documents/Codex/exchange/runs/bench-window").exists() {
        return Err("exchange bench-window active; yielding cleanly".into());
    }
    Ok(())
}

pub(super) fn run_loop(args: impl Iterator<Item = String>) -> Result<()> {
    let args: Vec<_> = args.collect();
    let usage = "train-loop <out-dir> <generations> <games-per-gen> <epochs>";
    let [out_dir, gens, games, epochs] = args.as_slice() else {
        return Err(usage.into());
    };
    let gens: usize = gens.parse().map_err(|_| usage)?;
    let games: u64 = games.parse().map_err(|_| usage)?;
    let epochs: usize = epochs.parse().map_err(|_| usage)?;
    fs::create_dir_all(out_dir).map_err(|e| e.to_string())?;

    let t0 = Instant::now();
    check_bench_window()?;
    let mut gen0_duel = eval_vs_standard("duel", 1000, 24, None, MasterBudget::live(false), 12)?;
    print_eval("Gen0(IS-MCTS-only) duel vs Standard", &mut gen0_duel);
    let mut gen0_teams = eval_vs_standard("teams", 2000, 12, None, MasterBudget::live(true), 12)?;
    print_eval("Gen0(IS-MCTS-only) teams vs Standard", &mut gen0_teams);

    let mut current: Option<Arc<NnModel>> = None;
    let mut best_score = gen0_duel.wins + gen0_teams.wins;
    let mut prev_samples: Vec<nn_train::Sample> = Vec::new();

    for gen in 1..=gens {
        check_bench_window()?;
        let gt = Instant::now();
        let start_id = (gen as u64) * 10_000;
        let fresh = generate_selfplay(start_id, games, current.clone(), 12)?;
        let fresh_n = fresh.len();
        let mut combined: Vec<nn_train::Sample> = Vec::with_capacity(prev_samples.len() + fresh.len());
        combined.extend(prev_samples);
        combined.extend(fresh);
        let total_n = combined.len();

        let mut candidate = current
            .as_deref()
            .cloned()
            .unwrap_or_else(|| NnModel::random_init(0x2026_1225 + gen as u64));
        let report = nn_train::fit(
            &mut candidate,
            &combined,
            epochs,
            if gen == 1 { 3e-3 } else { 1.5e-3 },
            128,
            0xabcd_0000 + gen as u64,
        );
        let gen_path = Path::new(out_dir).join(format!("gen-{gen}.bin"));
        fs::write(&gen_path, candidate.to_bytes()).map_err(|e| e.to_string())?;

        let arc_cand = Arc::new(candidate.clone());
        let mut d_st = eval_vs_standard("duel", 1000, 24, Some(arc_cand.clone()), MasterBudget::live(false), 12)?;
        let mut t_st = eval_vs_standard("teams", 2000, 12, Some(arc_cand.clone()), MasterBudget::live(true), 12)?;
        println!(
            "=== Gen {gen} ({:.1}s, fresh={fresh_n}, buf={total_n}, vmse={:.4}, pce={:.4}) ===",
            gt.elapsed().as_secs_f64(),
            report.value_mse,
            report.policy_ce
        );
        print_eval(&format!("Gen{gen} duel vs Standard"), &mut d_st);
        print_eval(&format!("Gen{gen} teams vs Standard"), &mut t_st);

        let score = d_st.wins + t_st.wins;
        if score >= best_score {
            best_score = score;
            let best_path = Path::new(out_dir).join("best.bin");
            fs::write(&best_path, candidate.to_bytes()).map_err(|e| e.to_string())?;
            println!("  -> NEW BEST saved to {} (combined {best_score}/72)", best_path.display());
            current = Some(arc_cand);
        } else {
            println!("  -> kept previous best ({best_score}/72), still feeding latest selfplay into buffer");
            current = Some(arc_cand);
        }
        use std::io::Write;
        let _ = std::io::stdout().flush();

        // Keep most recent 2 generations in rolling buffer (cap 60,000 samples).
        let keep_from = combined.len().saturating_sub((fresh_n * 2).min(60_000));
        prev_samples = combined.split_off(keep_from);
    }
    println!(
        "AlphaZero loop complete in {:.1}s, best combined score = {best_score}/72",
        t0.elapsed().as_secs_f64()
    );
    Ok(())
}
