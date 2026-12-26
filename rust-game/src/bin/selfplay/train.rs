//! Self-play training and paired evaluation for the Master bot.
use super::{deck_evolve, setup, step_rng, Result};
use hegemony_server::{
    bot::{self, nn, nn_train, Difficulty, MasterBudget, NnModel, Rng},
    deck::DeckDraft,
    model::{Action, Game},
};
use std::{
    fs,
    io::Write,
    path::Path,
    sync::Arc,
    thread,
    time::Instant,
};

const THREADS: usize = 30;

fn distinct_pool(decks: impl IntoIterator<Item = DeckDraft>) -> Vec<DeckDraft> {
    let mut pool: Vec<DeckDraft> = Vec::new();
    for d in decks {
        if !pool.iter().any(|p| p.society_id == d.society_id && p.core_card_id == d.core_card_id && p.cards == d.cards) {
            pool.push(d);
        }
    }
    pool
}

fn lineup(n: usize, pool: &[DeckDraft], training: bool, rng: &mut Rng) -> Vec<DeckDraft> {
    let mut indices: Vec<_> = (0..pool.len()).collect();
    rng.shuffle(&mut indices);
    // In teams, seats 0/1 play against 2/3. Repeat within a team only when necessary.
    let distinct = pool.len().min(n);
    let mut picks: Vec<_> = (0..n)
        .map(|seat| pool[indices[seat * distinct / n]].clone())
        .collect();
    if training && rng.index(5) == 0 {
        let seat = rng.index(n);
        let swaps = 4 + rng.index(5);
        for _ in 0..4 {
            if let Some(d) = deck_evolve::mutate(&picks[seat], swaps, None, rng) {
                picks[seat] = d;
                break;
            }
        }
    }
    picks
}

fn opening_pool(mode: &str, pair: u64, seed: u64, pool: &[DeckDraft], training: bool) -> Result<Game> {
    let n = if mode == "teams" { 4 } else { 2 };
    let mut rng = Rng(seed ^ 0x517c_c1b7_2722_0a95);
    let mut picks = lineup(n, pool, training, &mut rng);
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
    pool: &[DeckDraft],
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
                    let mut game = opening_pool(mode, pair, seed, pool, false)?;
                    let mut steps = 0usize;
                    while game.status == "playing" && steps < 4000 {
                        let seat = next_seat(&game, seed, steps);
                        let action = if game.team(seat) == master_team {
                            let t0 = Instant::now();
                            let s_seed = game
                                .seed
                                .wrapping_mul(0x9e37_79b9_7f4a_7c15)
                                .wrapping_add(game.version.wrapping_mul(0xbf58_476d1ce4_e5b9))
                                ^ ((seat as u64 + 1).wrapping_mul(0x94d0_49bb1331_11eb));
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
    pool: &[DeckDraft],
    threads: usize,
) -> Result<Vec<nn_train::Sample>> {
    let ids: Vec<u64> = (0..games).map(|i| start_id + i).collect();
    let chunk_size = ids.len().div_ceil(threads.max(1));
    let has_model = model.is_some();
    thread::scope(|scope| {
        let mut handles = Vec::new();
        for chunk in ids.chunks(chunk_size) {
            let m = model.clone();
            handles.push(scope.spawn(move || -> Result<Vec<nn_train::Sample>> {
                let mut out = Vec::new();
                for &gid in chunk {
                    // 37.5% 2v2 teams, 62.5% duel across full preset + co-evolved constructed pool.
                    let mode = if gid % 8 < 3 { "teams" } else { "duel" };
                    // Mix ~35% vs-Standard games into each generation to prevent pure self-play drift.
                    let vs_standard = has_model && (gid % 20 < 7);
                    let master_team = (gid as usize) % 2;
                    let seed = Rng(gid.wrapping_mul(0xbf58_476d1ce4_e5b9) ^ 0xfeed_face).next();
                    let mut game = opening_pool(mode, gid, seed, pool, true)?;
                    let mut steps = 0usize;
                    let b = MasterBudget::selfplay(mode == "teams");
                    let mut trace: Vec<(usize, nn::StateInput, Vec<nn::ActionInput>, Vec<f32>, f32)> = Vec::new();
                    while game.status == "playing" && steps < 3500 {
                        let seat = next_seat(&game, seed, steps);
                        let action = if vs_standard && game.team(seat) != master_team {
                            bot::action_with_difficulty(&game, seat, Difficulty::Standard).unwrap()
                        } else {
                            let s_seed = game
                                .seed
                                .wrapping_mul(0x9e37_79b9_7f4a_7c15)
                                .wrapping_add(game.version.wrapping_mul(0xbf58_476d1ce4_e5b9))
                                ^ ((seat as u64 + 1).wrapping_mul(0x94d0_49bb1331_11eb));
                            let res = bot::master_search(&game, seat, m.as_deref(), b, s_seed).unwrap();
                            if let Some(sf) = res.state_feat {
                                if !res.action_feats.is_empty() {
                                    trace.push((
                                        game.team(seat),
                                        sf,
                                        res.action_feats,
                                        res.visit_probs,
                                        res.root_q,
                                    ));
                                }
                            }
                            res.action
                        };
                        game.apply(seat, action)?;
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
                            target_value: 0.75 * outcome + 0.25 * root_q,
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
    let _ = std::io::stdout().flush();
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
    let pool = deck_evolve::load_seeds(None)?;
    let mut st = eval_vs_standard(mode, start, pairs, model, MasterBudget::live(mode == "teams"), &pool, THREADS)?;
    print_eval(&format!("Master-HWN3({mode}) vs Standard"), &mut st);
    Ok(())
}

pub(super) fn run_loop(args: impl Iterator<Item = String>) -> Result<()> {
    let args: Vec<_> = args.collect();
    let usage = "train-loop <out-dir> <generations> <games-per-gen> <epochs> [extra-decks-json] [init-weights] [start-gen]";
    let [out_dir, gens, games, epochs] = args.get(..4).ok_or(usage)? else {
        return Err(usage.into());
    };
    let gens: usize = gens.parse().map_err(|_| usage)?;
    let games: u64 = games.parse().map_err(|_| usage)?;
    let epochs: usize = epochs.parse().map_err(|_| usage)?;
    let extra_decks = args.get(4).map(String::as_str).filter(|s| !s.is_empty());
    let init_model = match args.get(5).filter(|s| !s.is_empty()) {
        Some(path) => {
            let bytes = fs::read(path).map_err(|e| format!("read {path}: {e}"))?;
            Some(Arc::new(
                NnModel::from_bytes(&bytes).ok_or("invalid init weights file")?,
            ))
        }
        None => None,
    };
    let start_gen: usize = match args.get(6) {
        Some(s) => s.parse().map_err(|_| usage)?,
        None => 1,
    };
    let seeds = deck_evolve::load_seeds(extra_decks)?;
    let size = seeds.len() + 3 * setup::starting_societies().len();
    let mut pool = distinct_pool(deck_evolve::population(&seeds, size, &mut Rng(0x2026_dec4_0001))?);
    fs::create_dir_all(out_dir).map_err(|e| e.to_string())?;
    println!(
        "HWN4 AlphaZero Co-Evo: threads={THREADS}, weights={} ({:.1} KB f16), state_base={}, deck_pool={}, start_gen={start_gen}, end_gen={gens}, resumed={}",
        nn::WEIGHT_COUNT,
        (8 + nn::WEIGHT_COUNT * 2) as f64 / 1024.0,
        nn::STATE_BASE,
        pool.len(),
        init_model.is_some()
    );
    let _ = std::io::stdout().flush();

    let t0 = Instant::now();
    // 100-game promotion benchmark (64 duel + 36 teams) for lower variance.
    let mut gen0_duel = eval_vs_standard("duel", 1000, 32, init_model.clone(), MasterBudget::fast_eval(false), &pool, THREADS)?;
    print_eval("Baseline duel vs Standard", &mut gen0_duel);
    let mut gen0_teams = eval_vs_standard("teams", 2000, 18, init_model.clone(), MasterBudget::fast_eval(true), &pool, THREADS)?;
    print_eval("Baseline teams vs Standard", &mut gen0_teams);

    let mut current: Option<Arc<NnModel>> = init_model;
    let mut best_score = gen0_duel.wins + gen0_teams.wins;
    let mut prev_samples: Vec<nn_train::Sample> = Vec::new();

    for gen in start_gen..=gens {
        if gen > 1 && gen % 3 == 1 {
            let co_dir = format!("{out_dir}/co-decks-g{gen}");
            let champs = deck_evolve::run_for_pool(&co_dir, 4, 2 * size, 6, &seeds, gen as u64 * 997, current.clone())?;
            pool = distinct_pool(seeds.iter().cloned().chain(champs));
            println!("  -> Co-evolved deck pool updated: {} decks", pool.len());
            let _ = std::io::stdout().flush();
        }
        let gt = Instant::now();
        let start_id = 4_000_000 + (gen as u64) * 10_000;
        let fresh = generate_selfplay(start_id, games, current.clone(), &pool, THREADS)?;
        let fresh_n = fresh.len();
        let mut combined: Vec<nn_train::Sample> = Vec::with_capacity(prev_samples.len() + fresh.len());
        combined.extend(prev_samples);
        combined.extend(fresh);
        let total_n = combined.len();

        let mut candidate = current
            .as_deref()
            .cloned()
            .unwrap_or_else(|| NnModel::random_init(0x2026_1225_0004 + gen as u64));
        let lr = if gen == 1 {
            1.4e-3
        } else if gen <= 6 {
            9e-4
        } else {
            5e-4
        };
        let report = nn_train::fit(
            &mut candidate,
            &combined,
            epochs,
            lr,
            256,
            0xdead_0000 + gen as u64,
        );
        let gen_path = Path::new(out_dir).join(format!("gen-{gen}.bin"));
        fs::write(&gen_path, candidate.to_bytes()).map_err(|e| e.to_string())?;

        let arc_cand = Arc::new(candidate.clone());
        let mut d_st = eval_vs_standard("duel", 1000, 32, Some(arc_cand.clone()), MasterBudget::fast_eval(false), &pool, THREADS)?;
        let mut t_st = eval_vs_standard("teams", 2000, 18, Some(arc_cand.clone()), MasterBudget::fast_eval(true), &pool, THREADS)?;
        println!(
            "=== Gen {gen}/{gens} ({:.1}s, fresh={fresh_n}, buf={total_n}, vmse={:.4}, pce={:.4}) ===",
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
            println!("  -> NEW BEST saved to {} (combined {best_score}/100)", best_path.display());
        } else {
            println!("  -> kept previous best ({best_score}/100), continuing progression");
        }
        let _ = std::io::stdout().flush();
        current = Some(arc_cand);

        // Keep most recent 4 generations in rolling buffer (cap 220,000 samples).
        let keep_from = combined.len().saturating_sub((fresh_n * 4).min(220_000));
        prev_samples = combined.split_off(keep_from);
    }
    println!(
        "HWN4 AlphaZero Co-Evo complete in {:.1}s, best combined = {best_score}/100",
        t0.elapsed().as_secs_f64()
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use hegemony_server::deck;

    #[test]
    fn no_opposing_mirrors_even_in_small_team_pools() {
        let pool = deck_evolve::load_seeds(None).unwrap();
        for size in 2..=5 {
            for n in [2, 4] {
                let picks = lineup(n, &pool[..size], false, &mut Rng(9));
                for d in &picks[..n / 2] {
                    assert!(!picks[n / 2..].contains(d));
                }
            }
        }
        assert_eq!(lineup(2, &pool[..1], false, &mut Rng(0)), vec![pool[0].clone(); 2]);
    }

    #[test]
    fn training_mutates_one_legal_deck_in_about_a_fifth_of_games() {
        let mut rng = Rng(73);
        let pool = deck_evolve::population(&[], 3 * setup::starting_societies().len(), &mut rng).unwrap();
        let mut games = 0;
        for _ in 0..1000 {
            let lineup = lineup(4, &pool, true, &mut rng);
            let mut changed = 0;
            for d in lineup {
                let parent = pool.iter().find(|p| p.id == d.id).unwrap();
                if d == *parent { continue; }
                assert_eq!(d.society_id, parent.society_id);
                assert_eq!(d.core_card_id, parent.core_card_id);
                assert_eq!(d.cards.iter().map(|e| e.count).sum::<usize>(), 50);
                let added: usize = d.cards.iter()
                    .filter(|e| !parent.cards.iter().any(|p| p.card_id == e.card_id))
                    .map(|e| e.count).sum();
                assert!((4..=8).contains(&added));
                deck::validate(d).unwrap();
                changed += 1;
            }
            assert!(changed <= 1);
            games += changed;
        }
        println!("{games} mutated lineups per 1000 games");
        assert!((165..=235).contains(&games), "{games}");
    }
}
