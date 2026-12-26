//! Society and cost-curve champions from parallel tournaments and per-card win rates.
use super::{setup, step_rng, Result};
use hegemony_server::{
    bot::{self, Difficulty, Rng},
    catalog::{self, DeckEntry},
    deck::{self, DeckDraft},
    model::{Action, Game},
};
use std::{
    collections::{HashMap, HashSet},
    fs,
    io::Write,
    path::Path,
    thread,
    time::Instant,
};

const THREADS: usize = 28;

fn hw1_code(d: &DeckDraft) -> String {
    let cards: Vec<String> = d
        .cards
        .iter()
        .map(|e| format!("{}*{}", e.card_id, e.count))
        .collect();
    format!(
        "HW1:{}:{}:{}",
        d.society_id.as_deref().unwrap_or(""),
        d.core_card_id.as_deref().unwrap_or(""),
        cards.join(",")
    )
}

pub(super) fn load_seeds(path: Option<&str>) -> Result<Vec<DeckDraft>> {
    let mut seeds = Vec::new();
    if let Some(path) = path {
        let raw = fs::read(path).map_err(|e| format!("{path}: {e}"))?;
        let decks: Vec<DeckDraft> = serde_json::from_slice(&raw).map_err(|e| format!("{path}: {e}"))?;
        for draft in decks {
            seeds.push(deck::validate(draft)?);
        }
    }
    seeds.extend(catalog::catalog().decks.iter().filter_map(|d| deck::preset(&d.id).ok()));
    Ok(seeds)
}

fn bucket(d: &DeckDraft) -> (Option<&str>, &'static str) {
    let size: usize = d.cards.iter().map(|e| e.count).sum();
    let cheap: usize = d.cards.iter().filter(|e| catalog::card(&e.card_id).cost <= 2).map(|e| e.count).sum();
    let curve = match cheap * 100 / size {
        0..=40 => "高费",
        60.. => "低费",
        _ => "中速",
    };
    (d.society_id.as_deref(), curve)
}

pub(super) fn population(seeds: &[DeckDraft], size: usize, rng: &mut Rng) -> Result<Vec<DeckDraft>> {
    let mut pop = seeds.to_vec();
    let societies = setup::starting_societies();
    for cheap in [36, 25, 14] {
        for society in &societies {
            if pop.len() >= size {
                return Ok(pop);
            }
            let mut d = setup::draft_for(rng, pop.len(), Some(society), Some(cheap));
            d.id = format!("ai-{}-{cheap}", society.card.id);
            d.name = format!("{}·{}", society.card.name, bucket(&d).1);
            pop.push(deck::validate(d)?);
        }
    }
    let parents = pop.len();
    while pop.len() < size {
        let slot = pop.len() - parents;
        let parent = &pop[slot % parents];
        let mut child = mutate(parent, 4 + rng.index(5), None, rng)
            .unwrap_or_else(|| parent.clone());
        child.id = format!("ai-g1-{slot}");
        pop.push(child);
    }
    Ok(pop)
}

// Swap copies with the same resource symbols and loyalty requirements, including domain loyalty.
pub(super) fn mutate(
    parent: &DeckDraft,
    swaps: usize,
    win_rates: Option<&HashMap<String, f64>>,
    rng: &mut Rng,
) -> Option<DeckDraft> {
    let rate = |id: &str| win_rates.and_then(|rates| rates.get(id)).copied().unwrap_or(0.5);
    let originals: Vec<_> = parent.cards.iter().map(|e| catalog::card(&e.card_id)).collect();
    let mut names: HashSet<_> = originals.iter().map(|c| &c.name).collect();
    if let Some(core) = &parent.core_card_id {
        names.insert(&catalog::card(core).name);
    }
    let mut slots: Vec<_> = parent.cards.iter().enumerate()
        .flat_map(|(i, e)| std::iter::repeat_n(i, e.count)).collect();
    rng.shuffle(&mut slots);
    if win_rates.is_some() {
        slots.sort_by(|&a, &b| rate(&originals[a].id).total_cmp(&rate(&originals[b].id)));
    }
    let mut next = parent.clone();
    let mut added = 0;
    for i in slots {
        let old = originals[i];
        let candidates: Vec<_> = catalog::catalog().cards.iter().filter(|c|
            c.color == old.color && c.magic == old.magic && c.loyalty == old.loyalty
            && deck::is_player_card(c) && !names.contains(&c.name)
        ).collect();
        if candidates.is_empty() {
            continue;
        }
        let mut new = candidates[rng.index(candidates.len())];
        if win_rates.is_some() {
            for _ in 0..3 {
                let other = candidates[rng.index(candidates.len())];
                if rate(&other.id) > rate(&new.id) {
                    new = other;
                }
            }
        }
        names.insert(&new.name);
        next.cards[i].count -= 1;
        next.cards.push(DeckEntry { card_id: new.id.clone(), count: 1 });
        added += 1;
        if added == swaps {
            next.cards.retain(|e| e.count > 0);
            return deck::validate(next).ok();
        }
    }
    None
}

pub fn run_for_pool(
    out_dir: &str,
    gens: usize,
    pop_n: usize,
    matches_n: usize,
    seeds: &[DeckDraft],
    seed_offset: u64,
    model: Option<std::sync::Arc<hegemony_server::bot::NnModel>>,
) -> Result<Vec<DeckDraft>> {
    fs::create_dir_all(out_dir).map_err(|e| e.to_string())?;
    let mut rng = Rng(0x2026_dec4_0001 ^ seed_offset);
    let mut pop = population(seeds, pop_n, &mut rng)?;

    let t0 = Instant::now();
    println!(
        "=== AI Co-Evolution Deckbuilder (society/curve champions): pop={}, gens={}, matches/deck={}, nn={} ===",
        pop.len(),
        gens,
        matches_n,
        model.is_some()
    );
    let _ = std::io::stdout().flush();

    let mut card_wins: HashMap<String, u64> = HashMap::new();
    let mut card_games: HashMap<String, u64> = HashMap::new();
    let mut final_champions: Vec<DeckDraft> = Vec::new();

    for gen in 1..=gens {
        let gt = Instant::now();
        let mut fixtures: Vec<(usize, usize, bool, u64)> = Vec::new();
        for i in 0..pop.len() {
            for m in 0..matches_n {
                let opp = (i + 1 + rng.index(pop.len() - 1)) % pop.len();
                let seed = Rng(((gen as u64) << 32) ^ ((i as u64) << 16) ^ (m as u64) ^ 0x9e37_79b9 ^ seed_offset).next();
                fixtures.push((i, opp, m % 2 == 0, seed));
            }
        }
        let chunk_size = fixtures.len().div_ceil(THREADS);
        let outcomes: Vec<(usize, usize, Option<usize>)> = thread::scope(|scope| {
            let mut handles = Vec::new();
            for chunk in fixtures.chunks(chunk_size) {
                let pop_ref = &pop;
                let mref = model.clone();
                handles.push(scope.spawn(move || {
                    let mut res = Vec::with_capacity(chunk.len());
                    for &(a, b, a_first, seed) in chunk {
                        let w = if a_first {
                            play_duel(&pop_ref[a], &pop_ref[b], seed, mref.as_deref()).map(|t| if t == 0 { a } else { b })
                        } else {
                            play_duel(&pop_ref[b], &pop_ref[a], seed, mref.as_deref()).map(|t| if t == 0 { b } else { a })
                        };
                        res.push((a, b, w));
                    }
                    res
                }));
            }
            let mut all = Vec::new();
            for h in handles {
                all.extend(h.join().unwrap());
            }
            all
        });

        let mut wins = vec![0u64; pop.len()];
        let mut played = vec![0u64; pop.len()];
        for (a, b, winner) in outcomes {
            played[a] += 1;
            played[b] += 1;
            if let Some(w) = winner {
                wins[w] += 1;
            }
            for &side in &[a, b] {
                let won = winner == Some(side);
                for e in &pop[side].cards {
                    *card_games.entry(e.card_id.clone()).or_insert(0) += 1;
                    if won {
                        *card_wins.entry(e.card_id.clone()).or_insert(0) += 1;
                    }
                }
            }
        }

        let card_wr: HashMap<String, f64> = card_games
            .iter()
            .map(|(k, &g)| {
                let w = *card_wins.get(k).unwrap_or(&0);
                (k.clone(), (w as f64 + 6.0) / (g as f64 + 12.0))
            })
            .collect();

        let mut ranked: Vec<usize> = (0..pop.len()).collect();
        ranked.sort_by(|&a, &b| {
            let ra = wins[a] as f64 / played[a].max(1) as f64;
            let rb = wins[b] as f64 / played[b].max(1) as f64;
            rb.total_cmp(&ra)
        });

        let mut seen = HashSet::new();
        let mut elites: Vec<_> = ranked.iter().copied().filter(|&i| seen.insert(bucket(&pop[i]))).collect();
        let champions = elites.len();
        let target_elite = (pop.len() * 2 / 5).max(8);
        for &i in &ranked {
            if elites.len() >= target_elite {
                break;
            }
            if !elites.contains(&i) {
                elites.push(i);
            }
        }

        println!(
            "--- DeckGen {gen}/{gens} ({:.1}s, {} games, society_curve_buckets={}) ---",
            gt.elapsed().as_secs_f64(),
            fixtures.len(),
            champions
        );
        for (rank, &i) in elites.iter().take(6).enumerate() {
            let wr = wins[i] as f64 * 100.0 / played[i].max(1) as f64;
            println!(
                "  #{}: {} | {}/{} ({:.1}%) | curve={}",
                rank + 1,
                pop[i].name,
                wins[i],
                played[i],
                wr,
                bucket(&pop[i]).1
            );
        }
        let _ = std::io::stdout().flush();

        final_champions = elites.iter().take(champions).map(|&i| pop[i].clone()).collect();
        fs::write(
            Path::new(out_dir).join("top-decks.json"),
            serde_json::to_string_pretty(&final_champions).unwrap(),
        )
        .map_err(|e| e.to_string())?;
        let mut codes = String::new();
        for (rank, d) in final_champions.iter().enumerate() {
            codes.push_str(&format!("#{} {}\n{}\n\n", rank + 1, d.name, hw1_code(d)));
        }
        fs::write(Path::new(out_dir).join("top-decks-hw1.txt"), codes).map_err(|e| e.to_string())?;

        if gen < gens {
            let mut next_pop: Vec<DeckDraft> = elites.iter().map(|&i| pop[i].clone()).collect();
            let mut slot = 0usize;
            while next_pop.len() < pop.len() {
                let parent = &next_pop[rng.index(elites.len())];
                let mut child = mutate(parent, 2 + rng.index(4), Some(&card_wr), &mut rng)
                    .unwrap_or_else(|| parent.clone());
                child.id = format!("ai-g{}-{slot}", gen + 1);
                child.name = format!("AI进化G{}#{}·{}", gen + 1, slot, bucket(&child).1);
                next_pop.push(child);
                slot += 1;
            }
            pop = next_pop;
        }
    }
    println!(
        "Co-evolution deckbuilding complete in {:.1}s -> {out_dir}/top-decks.json ({} diverse champions)",
        t0.elapsed().as_secs_f64(),
        final_champions.len()
    );
    Ok(final_champions)
}

fn play_duel(d0: &DeckDraft, d1: &DeckDraft, seed: u64, model: Option<&hegemony_server::bot::NnModel>) -> Option<usize> {
    let mut g = Game::new_with_deck("evo".into(), "EVO".into(), "duel".into(), "P0".into(), d0.clone(), seed).ok()?;
    g.join_with_deck("P1".into(), d1.clone()).ok()?;
    g.apply(0, Action::new("ready")).ok()?;
    g.apply(1, Action::new("ready")).ok()?;
    g.apply(0, Action::new("start")).ok()?;
    let mut steps = 0usize;
    while g.status == "playing" && steps < 3500 {
        let seat = if let Some(p) = &g.pending {
            p.seat
        } else {
            let mut rng = step_rng(seed, steps);
            let seats: Vec<_> = g
                .players
                .iter()
                .filter(|p| g.team(p.seat) == g.priority_team && !p.eliminated && !g.passed.contains(&p.seat))
                .map(|p| p.seat)
                .collect();
            if seats.is_empty() {
                break;
            }
            seats[rng.index(seats.len())]
        };
        let act = if let Some(m) = model {
            // Fast 1-ply NN policy guidance using the latest co-evolving Master model.
            let v = g.view(seat);
            if v.pending_choice.is_some() || v.legal_actions.len() <= 1 {
                bot::action_with_difficulty(&g, seat, Difficulty::Standard)?
            } else {
                let s_seed = g.seed.wrapping_mul(0x9e37_79b9_7f4a_7c15).wrapping_add(g.version);
                let b = hegemony_server::bot::MasterBudget {
                    worlds: 1,
                    sims_per_world: 1,
                    max_candidates: 6,
                    rollout_steps: 4,
                    turn_horizon: 0,
                    c_puct: 1.0,
                    nn_value_weight: 0.65,
                    nn_policy_weight: 1.05,
                    explore_noise: 0.0,
                };
                bot::master_search(&g, seat, Some(m), b, s_seed).map(|r| r.action)?
            }
        } else {
            bot::action_with_difficulty(&g, seat, Difficulty::Standard)?
        };
        g.apply(seat, act).ok()?;
        steps += 1;
    }
    g.winner_team
}

pub(super) fn run(args: impl Iterator<Item = String>) -> Result<()> {
    let args: Vec<_> = args.collect();
    let usage = "deck-evolve <out-dir> <generations> <pop-size> <matches-per-deck> [--seed-decks <json>]";
    let [out_dir, gens, pop_n, matches_n, rest @ ..] = args.as_slice() else { return Err(usage.into()); };
    let seeds = load_seeds(match rest {
        [] => None,
        [flag, path] if flag == "--seed-decks" => Some(path),
        _ => return Err(usage.into()),
    })?;
    let gens: usize = gens.parse().map_err(|_| usage)?;
    let pop_n: usize = pop_n.parse().map_err(|_| usage)?;
    let matches_n: usize = matches_n.parse().map_err(|_| usage)?;
    if gens == 0 || matches_n == 0 { return Err(usage.into()); }
    run_for_pool(out_dir, gens, pop_n, matches_n, &seeds, 0, None)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_starting_society_gets_three_legal_curves() {
        let societies = setup::starting_societies();
        let pool = population(&[], societies.len() * 3, &mut Rng(7)).unwrap();
        let buckets: HashSet<_> = pool.iter().map(bucket).collect();
        assert!(buckets.len() >= 100);
        for s in societies {
            for curve in ["低费", "中速", "高费"] {
                assert!(buckets.contains(&(Some(s.card.id.as_str()), curve)), "{} {curve}", s.card.id);
            }
        }
    }

    #[test]
    fn external_seed_enters_the_population_before_presets() {
        let d = setup::draft(21, 0);
        let path = tempfile::NamedTempFile::new().unwrap();
        serde_json::to_writer(&path, &[&d]).unwrap();
        let seeds = load_seeds(path.path().to_str()).unwrap();
        assert_eq!(population(&seeds, 20, &mut Rng(42)).unwrap()[0], d);
    }
}
