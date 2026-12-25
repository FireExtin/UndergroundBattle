//! Evolutionary AI Deckbuilder (`deck-evolve`): breeds legal 50-card constructed decks + societies
//! across the entire 645-card pool using 28-thread parallel tournaments & per-card win-rate signals.
use super::{step_rng, Result};
use hegemony_server::{
    bot::{self, Difficulty, Rng},
    catalog::{self, CardDefinition, DeckEntry},
    deck::{self, DeckDraft},
    model::{Action, Game},
};
use std::{
    collections::{BTreeMap, HashMap},
    fs,
    io::Write,
    path::Path,
    thread,
    time::Instant,
};

const THREADS: usize = 28;
const COLORS: [&str; 8] = ["红", "黑", "蓝", "灰", "黄", "绿", "白", "紫"];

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

fn color_of(c: &CardDefinition) -> &str {
    c.color.trim().trim_end_matches('色')
}

fn eligible_cards_for_colors(colors: &[&str]) -> Vec<&'static CardDefinition> {
    catalog::catalog()
        .cards
        .iter()
        .filter(|c| {
            if !deck::is_player_card(c) {
                return false;
            }
            let col = color_of(c);
            col == "中立" || col == "褐" || col.is_empty() || colors.contains(&col)
        })
        .collect()
}

fn copy_cap(c: &CardDefinition, society_id: Option<&str>) -> usize {
    if c.unique || c.keywords.iter().any(|k| k == "唯一") {
        1
    } else if c.rule_traits.unlimited_copies
        || (society_id.is_some() && society_id == c.unlimited_copies_with.as_deref())
    {
        6
    } else {
        c.deck_copy_limit.unwrap_or(3).min(3)
    }
}

fn build_fresh_deck(name: String, colors: &[&str], society_id: Option<String>, rng: &mut Rng) -> Option<DeckDraft> {
    let pool = eligible_cards_for_colors(colors);
    if pool.is_empty() {
        return None;
    }
    let chars_low: Vec<_> = pool.iter().copied().filter(|c| c.kind == "character" && c.cost <= 3).collect();
    let chars_hi: Vec<_> = pool.iter().copied().filter(|c| c.kind == "character" && c.cost >= 4).collect();
    let spells: Vec<_> = pool.iter().copied().filter(|c| c.kind == "spell").collect();
    let emblems: Vec<_> = pool.iter().copied().filter(|c| c.subtypes.iter().any(|s| s == "徽章")).collect();
    let attaches: Vec<_> = pool.iter().copied().filter(|c| c.kind == "attachment").collect();

    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    let mut name_counts: HashMap<String, usize> = HashMap::new();
    let mut total = 0usize;

    let mut add_from = |bucket: &[&CardDefinition], target: usize, rng: &mut Rng| {
        if bucket.is_empty() {
            return;
        }
        for _ in 0..240 {
            if total >= target {
                break;
            }
            let c = bucket[rng.index(bucket.len())];
            let cap = copy_cap(c, society_id.as_deref());
            let cur_name = *name_counts.get(&c.name).unwrap_or(&0);
            if cur_name >= cap {
                continue;
            }
            let want = (cap - cur_name).min(target - total).min(if cap == 1 { 1 } else { 1 + rng.index(cap) });
            if want == 0 {
                continue;
            }
            *counts.entry(c.id.clone()).or_insert(0) += want;
            *name_counts.entry(c.name.clone()).or_insert(0) += want;
            total += want;
        }
    };

    // Prioritize matching emblems, healthy low-cost character curve, spells, and top-end.
    add_from(&emblems, 3, rng);
    add_from(&chars_low, 24, rng);
    add_from(&chars_hi, 34, rng);
    add_from(&spells, 45, rng);
    add_from(&attaches, 48, rng);
    add_from(&pool, 50, rng);

    let cards: Vec<DeckEntry> = counts
        .into_iter()
        .map(|(card_id, count)| DeckEntry { card_id, count })
        .collect();
    let draft = DeckDraft {
        id: format!("ai-evo-{}", rng.next() & 0xffff_ffff),
        name,
        description: format!("AI进化构筑 · {}", colors.join("")),
        society_id,
        core_card_id: None,
        cards,
        rules_version: catalog::RULES_VERSION.into(),
        card_pool_version: catalog::POOL_VERSION.into(),
        engine_version: catalog::ENGINE_VERSION.into(),
        updated_at: String::new(),
    };
    deck::validate(draft).ok()
}

fn dominant_colors(d: &DeckDraft) -> Vec<&'static str> {
    let mut freq: HashMap<&str, usize> = HashMap::new();
    for e in &d.cards {
        let col = color_of(catalog::card(&e.card_id));
        if let Some(&c) = COLORS.iter().find(|&&x| x == col) {
            *freq.entry(c).or_insert(0) += e.count;
        }
    }
    let mut ranked: Vec<_> = freq.into_iter().collect();
    ranked.sort_by(|a, b| b.1.cmp(&a.1));
    let out: Vec<&'static str> = ranked.into_iter().take(2).map(|(c, _)| c).collect();
    if out.is_empty() {
        vec!["红", "黑"]
    } else {
        out
    }
}

fn mutate_deck(
    parent: &DeckDraft,
    card_wr: &HashMap<String, f64>,
    gen: usize,
    slot: usize,
    rng: &mut Rng,
) -> DeckDraft {
    let colors = dominant_colors(parent);
    let pool = eligible_cards_for_colors(&colors);
    let mut map: BTreeMap<String, usize> = parent.cards.iter().map(|e| (e.card_id.clone(), e.count)).collect();
    let mut total: usize = map.values().sum();

    // Drop 2-5 copies biased toward lower win-rate cards.
    let swaps = 2 + rng.index(4);
    for _ in 0..swaps {
        if map.is_empty() {
            break;
        }
        let keys: Vec<String> = map.keys().cloned().collect();
        // Tournament-pick a weaker card from 3 random candidates in the deck.
        let mut worst = keys[rng.index(keys.len())].clone();
        let mut worst_wr = *card_wr.get(&worst).unwrap_or(&0.5);
        for _ in 0..2 {
            let cand = &keys[rng.index(keys.len())];
            let wr = *card_wr.get(cand).unwrap_or(&0.5);
            if wr < worst_wr {
                worst = cand.clone();
                worst_wr = wr;
            }
        }
        if let Some(c) = map.get_mut(&worst) {
            *c -= 1;
            total -= 1;
            if *c == 0 {
                map.remove(&worst);
            }
        }
    }

    // Optionally experiment with a compatible society (15% chance, avoiding MSBQ02 50+1 core rule).
    let mut society_id = parent.society_id.clone();
    if rng.index(100) < 15 {
        let socs: Vec<_> = catalog::catalog()
            .societies
            .iter()
            .filter(|s| s.card.supported && s.card.id != "MSBQ02")
            .collect();
        if !socs.is_empty() {
            if rng.index(3) == 0 {
                society_id = None;
            } else {
                let s = socs[rng.index(socs.len())];
                society_id = Some(s.card.id.clone());
            }
        }
    }

    // Refill to 50 cards biased toward higher win-rate candidates in matching colors.
    let mut name_counts: HashMap<String, usize> = HashMap::new();
    for (id, &cnt) in &map {
        *name_counts.entry(catalog::card(id).name.clone()).or_insert(0) += cnt;
    }
    for _ in 0..240 {
        if total >= 50 {
            break;
        }
        let mut best_c = pool[rng.index(pool.len())];
        let mut best_wr = *card_wr.get(&best_c.id).unwrap_or(&0.5);
        for _ in 0..3 {
            let cand = pool[rng.index(pool.len())];
            let wr = *card_wr.get(&cand.id).unwrap_or(&0.5);
            if wr > best_wr {
                best_c = cand;
                best_wr = wr;
            }
        }
        let cap = copy_cap(best_c, society_id.as_deref());
        let cur = *name_counts.get(&best_c.name).unwrap_or(&0);
        if cur >= cap {
            continue;
        }
        *map.entry(best_c.id.clone()).or_insert(0) += 1;
        *name_counts.entry(best_c.name.clone()).or_insert(0) += 1;
        total += 1;
    }

    let cards: Vec<DeckEntry> = map
        .into_iter()
        .map(|(card_id, count)| DeckEntry { card_id, count })
        .collect();
    let cand = DeckDraft {
        id: format!("ai-g{gen}-{slot}"),
        name: format!("AI进化G{gen}#{}·{}", slot + 1, colors.join("")),
        description: format!("由 {} 进化而来", parent.name),
        society_id,
        core_card_id: None,
        cards,
        rules_version: catalog::RULES_VERSION.into(),
        card_pool_version: catalog::POOL_VERSION.into(),
        engine_version: catalog::ENGINE_VERSION.into(),
        updated_at: String::new(),
    };
    deck::validate(cand).unwrap_or_else(|_| parent.clone())
}

pub fn run_for_pool(
    out_dir: &str,
    gens: usize,
    pop_n: usize,
    matches_n: usize,
    seed_offset: u64,
    model: Option<std::sync::Arc<hegemony_server::bot::NnModel>>,
) -> Result<Vec<DeckDraft>> {
    fs::create_dir_all(out_dir).map_err(|e| e.to_string())?;
    let mut rng = Rng(0x2026_dec4_0001 ^ seed_offset);
    let presets: Vec<DeckDraft> = catalog::catalog()
        .decks
        .iter()
        .filter_map(|d| deck::preset(&d.id).ok())
        .collect();
    let mut pop: Vec<DeckDraft> = presets.clone();
    let pairs = [
        ["红", "黑"], ["蓝", "灰"], ["黄", "绿"], ["白", "紫"],
        ["黄", "白"], ["绿", "黑"], ["蓝", "紫"], ["红", "灰"],
        ["红", "白"], ["黑", "紫"], ["蓝", "绿"], ["黄", "灰"],
    ];
    let mut idx = 0usize;
    while pop.len() < pop_n.max(presets.len()) {
        let cols = pairs[idx % pairs.len()];
        idx += 1;
        if let Some(d) = build_fresh_deck(format!("AI初创#{}·{}{}", pop.len() + 1, cols[0], cols[1]), &cols, None, &mut rng) {
            pop.push(d);
        }
    }

    let t0 = Instant::now();
    println!(
        "=== AI Co-Evolution Deckbuilder (per-color champions): pop={}, gens={}, matches/deck={}, nn={} ===",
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

        // Per-color-pair diversity: keep the #1 champion from EVERY dominant 2-color combo!
        let mut seen_color_keys: std::collections::HashSet<String> = std::collections::HashSet::new();
        let mut elites: Vec<usize> = Vec::new();
        for &i in &ranked {
            let mut cols = dominant_colors(&pop[i]);
            cols.sort();
            let key = cols.join("");
            if seen_color_keys.insert(key) {
                elites.push(i);
            }
        }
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
            "--- DeckGen {gen}/{gens} ({:.1}s, {} games, color_diverse_elites={}) ---",
            gt.elapsed().as_secs_f64(),
            fixtures.len(),
            seen_color_keys.len()
        );
        for (rank, &i) in elites.iter().take(6).enumerate() {
            let wr = wins[i] as f64 * 100.0 / played[i].max(1) as f64;
            println!(
                "  #{}: {} | {}/{} ({:.1}%) | colors={}",
                rank + 1,
                pop[i].name,
                wins[i],
                played[i],
                wr,
                dominant_colors(&pop[i]).join("")
            );
        }
        let _ = std::io::stdout().flush();

        final_champions = elites.iter().take(12).map(|&i| pop[i].clone()).collect();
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
                next_pop.push(mutate_deck(parent, &card_wr, gen + 1, slot, &mut rng));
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
    let usage = "deck-evolve <out-dir> <generations> <pop-size> <matches-per-deck>";
    let [out_dir, gens, pop_n, matches_n] = args.as_slice() else {
        return Err(usage.into());
    };
    let gens: usize = gens.parse().map_err(|_| usage)?;
    let pop_n: usize = pop_n.parse().map_err(|_| usage)?;
    let matches_n: usize = matches_n.parse().map_err(|_| usage)?;
    let _ = run_for_pool(out_dir, gens, pop_n, matches_n, 0, None)?;
    Ok(())
}
