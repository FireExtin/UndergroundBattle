//! Self-play training and paired evaluation for the Master bot.
use super::{deck_evolve, setup, Result};
use hegemony_server::{
    bot::{self, nn, nn_train, Difficulty, MasterBudget, NnModel, Rng, SearchTrace},
    deck::DeckDraft,
    model::{Action, Game, LegalAction, View},
};
use serde::Deserialize;
use serde_json::{json, Value};
use std::{
    collections::HashSet,
    fs::{self, File},
    io::{self, BufRead, BufReader, BufWriter, Write},
    path::Path,
    process::{Command, Stdio},
    sync::{Arc, Mutex},
    thread,
    time::Instant,
};

const THREADS: usize = 30;
const EVAL_STEPS: usize = 4000;

fn read_model(path: &Path) -> Result<Arc<NnModel>> {
    let bytes = fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    NnModel::from_bytes(&bytes).map(Arc::new)
        .ok_or_else(|| format!("{}: invalid HWN4 weights", path.display()))
}

fn search_seed(game: &Game, seat: usize) -> u64 {
    game.seed.wrapping_mul(0x9e37_79b9_7f4a_7c15)
        .wrapping_add(game.version.wrapping_mul(0xbf58_476d1ce4_e5b9))
        ^ ((seat as u64 + 1).wrapping_mul(0x94d0_49bb1331_11eb))
}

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

fn next_seat(game: &Game) -> usize {
    if let Some(p) = &game.pending {
        return p.seat;
    }
    let mut rng = Rng(game.seed ^ game.version.wrapping_mul(0xd134_2543_de82_ef95));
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

#[derive(Clone, Copy)]
enum Outcome {
    Win,
    Loss,
    Draw,
    Truncated,
}

impl Outcome {
    fn of(game: &Game, team: usize) -> Self {
        match game.winner_team {
            Some(w) if w == team => Self::Win,
            Some(_) => Self::Loss,
            None if game.status == "finished" => Self::Draw,
            None => Self::Truncated,
        }
    }

    fn score(self) -> Option<f64> {
        match self {
            Self::Win => Some(1.0),
            Self::Loss => Some(0.0),
            Self::Draw => Some(0.5),
            Self::Truncated => None,
        }
    }
}

#[derive(Clone, Default)]
struct EvalStats {
    outcomes: Vec<Outcome>,
    micros: Vec<u64>,
}

impl EvalStats {
    fn truncations(&self) -> usize {
        self.outcomes.iter().filter(|o| matches!(o, Outcome::Truncated)).count()
    }

    fn paired_delta(&self, reference: Option<&Self>) -> (Option<f64>, usize) {
        let (mut sum, mut count) = (0.0, 0);
        let pair_score = |pair: &[Outcome]| Some((pair[0].score()? + pair[1].score()?) / 2.0);
        for (i, pair) in self.outcomes.chunks_exact(2).enumerate() {
            let baseline = reference.map_or(Some(0.5), |r| pair_score(&r.outcomes[2*i..2*i+2]));
            if let (Some(a), Some(b)) = (pair_score(pair), baseline) {
                sum += a - b;
                count += 1;
            }
        }
        ((count > 0).then(|| sum / count as f64), count)
    }
}

fn schedule(mode: &str, start: u64, pairs: u64, catalog: &[DeckDraft]) -> Result<Vec<Game>> {
    (start..start + pairs).map(|pair| {
        let seed = Rng(pair.wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ 0x1234_5678).next();
        opening_pool(mode, pair, seed, catalog, false)
    }).collect()
}

fn frozen_catalog() -> Result<Vec<DeckDraft>> {
    let presets = deck_evolve::load_seeds(None)?;
    let seeded = (0..32).map(|i| setup::draft(0xf202_6122_6000 + i, i as usize));
    Ok(distinct_pool(presets.into_iter().chain(seeded)))
}

fn eval_vs_standard(
    schedule: &[Game],
    model: Option<&NnModel>,
    budget: MasterBudget,
    max_steps: usize,
) -> Result<EvalStats> {
    let tasks: Vec<_> = schedule.iter().flat_map(|game| [(game, 0), (game, 1)]).collect();
    let chunk_size = tasks.len().div_ceil(THREADS);
    thread::scope(|scope| {
        let mut handles = Vec::new();
        for chunk in tasks.chunks(chunk_size) {
            handles.push(scope.spawn(move || -> Result<EvalStats> {
                let mut st = EvalStats::default();
                for &(opening, master_team) in chunk {
                    let mut game = opening.clone();
                    for _ in 0..max_steps {
                        if game.status != "playing" {
                            break;
                        }
                        let seat = next_seat(&game);
                        let action = if game.team(seat) == master_team {
                            let t0 = Instant::now();
                            let a = bot::master_search(&game, seat, model, budget, search_seed(&game, seat))
                                .unwrap().action;
                            st.micros.push(t0.elapsed().as_micros() as u64);
                            a
                        } else {
                            bot::action_with_difficulty(&game, seat, Difficulty::Standard).unwrap()
                        };
                        game.apply(seat, action)?;
                    }
                    st.outcomes.push(Outcome::of(&game, master_team));
                }
                Ok(st)
            }));
        }
        let mut total = EvalStats::default();
        for h in handles {
            let part = h.join().unwrap()?;
            total.outcomes.extend(part.outcomes);
            total.micros.extend(part.micros);
        }
        Ok(total)
    })
}

fn evaluate_frozen(schedule: &[Game], serialized: &NnModel, max_steps: usize) -> Result<EvalStats> {
    let budget = MasterBudget::fast_eval(schedule[0].mode == "teams");
    eval_vs_standard(schedule, Some(serialized), budget, max_steps)
}

fn wilson(wins: usize, finished: usize) -> Option<(f64, f64)> {
    if finished == 0 {
        return None;
    }
    let n = finished as f64;
    let p = wins as f64 / n;
    let z = 1.959_963_984_54_f64;
    let d = 1.0 + z*z / n;
    let center = (p + z*z / (2.0*n)) / d;
    let radius = z * (p * (1.0 - p) / n + z*z / (4.0*n*n)).sqrt() / d;
    Some(((center - radius).max(0.0), (center + radius).min(1.0)))
}

fn print_eval(label: &str, st: &EvalStats, reference: Option<&EvalStats>) {
    let wins = st.outcomes.iter().filter(|o| matches!(o, Outcome::Win)).count();
    let losses = st.outcomes.iter().filter(|o| matches!(o, Outcome::Loss)).count();
    let draws = st.outcomes.iter().filter(|o| matches!(o, Outcome::Draw)).count();
    let interval = wilson(wins, wins + losses + draws)
        .map(|(lo, hi)| format!("{:.1}%–{:.1}%", 100.0 * lo, 100.0 * hi))
        .unwrap_or_else(|| "n/a".into());
    let (delta, pairs) = st.paired_delta(reference);
    let delta = delta.map(|d| format!("{:+.2} pp", 100.0 * d)).unwrap_or_else(|| "n/a".into());
    let mut micros = st.micros.clone();
    micros.sort_unstable();
    let percentile = |p| micros.get((micros.len() * p as usize).div_ceil(100).saturating_sub(1))
        .copied().unwrap_or(0) as f64 / 1000.0;
    let avg = micros.iter().sum::<u64>() as f64 / micros.len().max(1) as f64 / 1000.0;
    println!(
        "{label}: wins={wins} losses={losses} draws={draws} truncations={} Wilson 95% CI (win rate)={interval} paired delta={delta} ({pairs}/{} complete pairs) think p50={:.2}ms p95={:.2}ms avg={avg:.2}ms",
        st.truncations(), st.outcomes.len() / 2, percentile(50), percentile(95)
    );
}

fn td_target(outcome: f32, root_q: Option<f32>) -> f32 {
    root_q.map_or(outcome, |q| 0.60 * outcome + 0.40 * q.clamp(-1.0, 1.0))
}

#[derive(Deserialize)]
struct Features {
    state_base: Vec<f32>,
    state_ids: [Vec<u16>; 3],
    action_bases: Vec<Vec<f32>>,
    action_ids: Vec<[Option<u16>; 2]>,
}

impl Features {
    fn into_inputs(self) -> Result<(nn::StateInput, Vec<nn::ActionInput>)> {
        let [hand_ids, my_board_ids, op_board_ids] = self.state_ids;
        if self.action_bases.len() != self.action_ids.len()
            || hand_ids.iter().chain(&my_board_ids).chain(&op_board_ids)
                .chain(self.action_ids.iter().flatten().flatten())
                .any(|&slot| slot as usize >= nn::MAX_CARDS)
        {
            return Err("invalid feature slots or action shape".into());
        }
        let state = nn::StateInput {
            base: self.state_base.try_into().map_err(|_| "invalid state feature length")?,
            hand_ids, my_board_ids, op_board_ids,
        };
        let actions = self.action_bases.into_iter().zip(self.action_ids)
            .map(|(base, [card_id, target_id])| Ok(nn::ActionInput {
                base: base.try_into().map_err(|_| "invalid action feature length")?,
                card_id, target_id,
            }))
            .collect::<Result<_>>()?;
        Ok((state, actions))
    }
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct ExternalSearch {
    candidate_indices: Vec<usize>,
    visit_probs: Vec<f32>,
    rule_scores: Option<Vec<i32>>,
    root_q: Option<f32>,
    value_team: Option<usize>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ExternalDecision {
    source: Option<String>,
    room_id: Option<String>,
    version: Option<Value>,
    revision: Option<Value>,
    seat: Option<usize>,
    team: Option<usize>,
    accepted: Option<bool>,
    supervision: Option<String>,
    outcome: Option<f32>,
    winner_team: Option<usize>,
    #[serde(rename = "root_q")]
    root_q: Option<f32>,
    visits: Option<Vec<u32>>,
    features: Option<Features>,
    view: Option<View>,
    legal_actions: Option<Vec<LegalAction>>,
    chosen_index: Option<usize>,
    executed_index: Option<usize>,
    #[serde(alias = "rule_scores")]
    rule_scores: Option<Vec<i32>>,
    search: Option<ExternalSearch>,
}

impl ExternalDecision {
    fn sample(self) -> Result<Option<nn_train::Sample>> {
        if self.accepted == Some(false) || self.supervision.as_deref() == Some("menu") {
            return Ok(None);
        }
        let search = self.search.unwrap_or_default();
        let outcome = self.outcome.or_else(|| Some(if self.team? == self.winner_team? { 1.0 } else { -1.0 }));
        let q = self.root_q.or_else(|| search.root_q.map(|q| {
            if self.team.zip(search.value_team).is_some_and(|(a, b)| a != b) { -q } else { q }
        }));
        if outcome.into_iter().chain(q).any(|v| !(-1.0..=1.0).contains(&v)) {
            return Err("outcome and root_q must be in [-1, 1]".into());
        }
        let Some(target_value) = outcome.map(|v| td_target(v, q)).or(q) else {
            return Ok(None);
        };
        let mut probs = self.visits.map_or(search.visit_probs, |counts| {
            counts.into_iter().map(|n| n as f32).collect()
        });
        let (state, actions) = if let Some(features) = self.features {
            features.into_inputs()?
        } else {
            let view = self.view.ok_or("expected view or features")?;
            let legal = self.legal_actions.as_deref().unwrap_or(&view.legal_actions);
            let chosen = self.executed_index.or(self.chosen_index);
            if chosen.is_some_and(|i| i >= legal.len()) {
                return Err("chosen or executed index is out of range".into());
            }
            let mut scores = self.rule_scores.unwrap_or_else(|| vec![0; legal.len()]);
            if scores.len() != legal.len() {
                return Err("rule scores must align with legal actions".into());
            }
            let indices = if probs.is_empty() {
                let Some(chosen) = chosen else { return Ok(None) };
                if self.supervision.as_deref() == Some("behavior") {
                    probs = vec![0.0; legal.len()];
                    probs[chosen] = 1.0;
                } else if legal.len() < 2 {
                    return Ok(None);
                } else if target_value > 0.0 {
                    probs = vec![0.25 / (legal.len() - 1) as f32; legal.len()];
                    probs[chosen] = 0.75;
                } else {
                    // shortcut: unscored source rows get neutral priors until they include rule scores.
                    let top = *scores.iter().max().unwrap() as f32;
                    probs = scores.iter().map(|&s| ((s as f32 - top) / 32.0).exp()).collect();
                }
                (0..legal.len()).collect()
            } else {
                let indices = search.candidate_indices;
                if indices.iter().any(|&i| i >= legal.len())
                    || indices.iter().collect::<HashSet<_>>().len() != indices.len()
                {
                    return Err("search candidates must identify distinct legal actions".into());
                }
                if let Some(ranked_scores) = search.rule_scores {
                    if ranked_scores.len() != indices.len() {
                        return Err("search scores must align with candidates".into());
                    }
                    for (&i, score) in indices.iter().zip(ranked_scores) {
                        scores[i] = score;
                    }
                }
                indices
            };
            let actions = indices.into_iter()
                .map(|i| nn::extract_action(&view, &legal[i].action, scores[i])).collect();
            (nn::extract_state(&view), actions)
        };
        let sum: f32 = probs.iter().sum();
        if probs.len() != actions.len() || !sum.is_finite() || sum <= 0.0
            || probs.iter().any(|&p| p < 0.0)
        {
            return Err("visits must have positive total and align with actions".into());
        }
        probs.iter_mut().for_each(|p| *p /= sum);
        Ok(Some(nn_train::Sample { state, actions, target_probs: probs, target_value }))
    }
}

fn read_decisions(
    reader: impl BufRead,
    seen: &mut HashSet<(String, String, String, usize)>,
) -> Result<Vec<nn_train::Sample>> {
    let mut out = Vec::new();
    for (i, line) in reader.lines().enumerate() {
        let location = |e| format!("line {}: {e}", i + 1);
        let line = line.map_err(|e| location(e.to_string()))?;
        if line.trim().is_empty() {
            continue;
        }
        let row: ExternalDecision = serde_json::from_str(&line).map_err(|e| location(e.to_string()))?;
        let key = row.room_id.clone().zip(row.seat).and_then(|(room, seat)| {
            let version = row.revision.as_ref().or(row.version.as_ref()).map(|v| v.as_str().map_or_else(|| v.to_string(), str::to_owned))
                .or_else(|| row.view.as_ref().map(|v| v.version.to_string()))?;
            Some((row.source.clone().unwrap_or_default(), room, version, seat))
        });
        if key.as_ref().is_some_and(|key| seen.contains(key)) {
            continue;
        }
        if let Some(sample) = row.sample().map_err(location)? {
            seen.extend(key);
            out.push(sample);
        }
    }
    Ok(out)
}

fn load_decisions(paths: &[&str]) -> Result<Vec<nn_train::Sample>> {
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    for &path in paths {
        let rows = if path.ends_with(".gz") {
            let mut gzip = Command::new("gzip").args(["-dc", "--", path])
                .stdout(Stdio::piped()).spawn().map_err(|e| format!("gzip: {e}"))?;
            let rows = read_decisions(BufReader::new(gzip.stdout.take().unwrap()), &mut seen);
            let status = gzip.wait().map_err(|e| format!("gzip: {e}"))?;
            if rows.is_ok() && !status.success() {
                return Err(format!("{path}: gzip exited with {status}"));
            }
            rows
        } else {
            let file = File::open(path).map_err(|e| format!("{path}: {e}"))?;
            read_decisions(BufReader::new(file), &mut seen)
        }.map_err(|e| format!("{path}: {e}"))?;
        println!("Loaded {} decisions from {path}", rows.len());
        out.extend(rows);
    }
    Ok(out)
}

pub(super) fn run_inspect_decisions(args: impl Iterator<Item = String>) -> Result<()> {
    let paths: Vec<_> = args.collect();
    if paths.is_empty() {
        return Err("inspect-decisions <jsonl[.gz]>...".into());
    }
    let paths: Vec<_> = paths.iter().map(String::as_str).collect();
    println!("Usable distinct training samples: {}", load_decisions(&paths)?.len());
    Ok(())
}

struct Decision {
    team: usize,
    state: nn::StateInput,
    actions: Vec<nn::ActionInput>,
    visit_probs: Vec<f32>,
    root_q: f32,
}

fn decision_features(d: &Decision) -> Value {
    json!({
        "state_base": &d.state.base[..],
        "state_ids": [&d.state.hand_ids, &d.state.my_board_ids, &d.state.op_board_ids],
        "action_bases": d.actions.iter().map(|a| &a.base[..]).collect::<Vec<_>>(),
        "action_ids": d.actions.iter().map(|a| [a.card_id, a.target_id]).collect::<Vec<_>>(),
    })
}

fn decision_row(
    game: &Game, seat: usize, action: &Action, search: Option<&SearchTrace>,
    sample: Option<&Decision>, run: &str, generation: usize, gid: u64, difficulty: Difficulty,
) -> Value {
    let mut view = game.view(seat);
    let executed = view.legal_actions.iter().position(|a| a.action == *action);
    let decision_type = if view.pending_choice.is_some() {
        "choice"
    } else if !view.stack.is_empty() {
        "response"
    } else {
        "action"
    };
    let supervision = match (search, executed, decision_type) {
        (Some(_), _, _) => "search",
        (None, Some(_), "action" | "response") => "behavior",
        _ => "menu",
    };
    let menu_index = view.legal_actions.iter().position(|a| {
        a.action.kind == "choose" && a.action.choice_id == action.choice_id
    });
    view.room_id = format!("{run}:{}", view.room_id);
    view.invite_code.clear();
    view.log.clear();
    view.chronicle = None;
    view.your_deck = None;
    for player in &mut view.players {
        player.name = player.id.clone();
        player.deck_name.clear();
    }
    json!({
        "source": "selfplay", "run": run, "generation": generation, "gameIndex": gid,
        "roomId": view.room_id, "version": view.version, "mode": view.mode, "seat": seat,
        "team": game.team(seat), "difficulty": difficulty, "decisionType": decision_type,
        "supervision": supervision, "executedIndex": executed, "menuIndex": menu_index,
        "chosenAction": action, "search_performed": search.is_some(), "search": search,
        "root_q": search.map(|s| s.root_q),
        "visits": search.map(|s| s.visit_probs.iter().map(|p| (p * s.visits as f32).round() as u32).collect::<Vec<_>>()),
        "features": sample.map(decision_features), "view": view,
    })
}

fn write_game_decisions(
    game: &Game, rows: Vec<(usize, Value)>, writer: &Mutex<impl Write>,
) -> Result<()> {
    let mut writer = writer.lock().unwrap();
    for (team, mut row) in rows {
        row["outcome"] = json!(2.0 * Outcome::of(game, team).score().unwrap() - 1.0);
        row["winnerTeam"] = json!(game.winner_team);
        serde_json::to_writer(&mut *writer, &row).map_err(|e| e.to_string())?;
        writer.write_all(b"\n").map_err(|e| e.to_string())?;
    }
    Ok(())
}

fn generate_selfplay(
    start_id: u64,
    games: u64,
    train_mode: &str,
    model: &NnModel,
    pool: &[DeckDraft],
    export: Option<(&Mutex<impl Write + Send>, &str, usize)>,
) -> Result<Vec<nn_train::Sample>> {
    let ids: Vec<u64> = (0..games).map(|i| start_id + i).collect();
    let chunk_size = ids.len().div_ceil(THREADS);
    thread::scope(|scope| {
        let mut handles = Vec::new();
        for chunk in ids.chunks(chunk_size) {
            handles.push(scope.spawn(move || -> Result<Vec<nn_train::Sample>> {
                let mut out = Vec::new();
                for &gid in chunk {
                    let mode = match train_mode {
                        "duel" => "duel",
                        "teams" => "teams",
                        _ => if gid % 8 < 3 { "teams" } else { "duel" },
                    };
                    let vs_standard = gid % 20 < 7;
                    let master_team = (gid as usize) % 2;
                    let seed = Rng(gid.wrapping_mul(0xbf58_476d1ce4_e5b9) ^ 0xfeed_face).next();
                    let mut game = opening_pool(mode, gid, seed, pool, true)?;
                    let budget = MasterBudget::selfplay(mode == "teams");
                    let mut trace = Vec::new();
                    let mut rows = Vec::new();
                    for _ in 0..3500 {
                        if game.status != "playing" {
                            break;
                        }
                        let seat = next_seat(&game);
                        let team = game.team(seat);
                        let difficulty = if vs_standard && team != master_team { Difficulty::Standard } else { Difficulty::Master };
                        let (action, search, sample) = match difficulty {
                            Difficulty::Standard => (bot::action_with_difficulty(&game, seat, difficulty).unwrap(), None, None),
                            Difficulty::Master => {
                                let res = bot::master_search(&game, seat, Some(model), budget, search_seed(&game, seat)).unwrap();
                                let sample = res.state_feat.map(|state| Decision {
                                    team, state, actions: res.action_feats, visit_probs: res.visit_probs, root_q: res.root_q,
                                });
                                (res.action, res.trace, sample)
                            }
                        };
                        if let Some((_, run, generation)) = export {
                            rows.push((team, decision_row(&game, seat, &action, search.as_ref(), sample.as_ref(), run, generation, gid, difficulty)));
                        }
                        trace.extend(sample);
                        game.apply(seat, action)?;
                    }
                    if game.status == "finished" {
                        if let Some((writer, _, _)) = export {
                            write_game_decisions(&game, rows, writer)?;
                        }
                        out.extend(trace.into_iter().map(|d| nn_train::Sample {
                            target_value: td_target((2.0 * Outcome::of(&game, d.team).score().unwrap() - 1.0) as f32, Some(d.root_q)),
                            state: d.state, actions: d.actions, target_probs: d.visit_probs,
                        }));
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

fn generate_shard(
    start: u64, games: u64, train_mode: &str, model: &NnModel, pool: &[DeckDraft], export: Option<(&File, &str, usize)>,
) -> Result<Vec<nn_train::Sample>> {
    let Some((file, run, generation)) = export else {
        return generate_selfplay(start, games, train_mode, model, pool, None::<(&Mutex<io::Sink>, &str, usize)>);
    };
    let mut gzip = Command::new("gzip").arg("-c")
        .stdin(Stdio::piped()).stdout(file.try_clone().map_err(|e| e.to_string())?)
        .spawn().map_err(|e| format!("gzip: {e}"))?;
    let writer = Mutex::new(BufWriter::new(gzip.stdin.take().unwrap()));
    let samples = generate_selfplay(start, games, train_mode, model, pool, Some((&writer, run, generation)));
    let flushed = writer.into_inner().unwrap().flush().map_err(|e| e.to_string());
    let status = gzip.wait().map_err(|e| format!("gzip: {e}"))?;
    flushed?;
    if !status.success() {
        return Err(format!("decision export: gzip exited with {status}"));
    }
    samples
}

pub(super) fn run_eval(args: impl Iterator<Item = String>) -> Result<()> {
    let args: Vec<_> = args.collect();
    let usage = "train-eval <duel|teams> <start-pair> <pairs> [weights-path]";
    let [mode, start, pairs, weights @ ..] = args.as_slice() else {
        return Err(usage.into());
    };
    let start: u64 = start.parse().map_err(|_| usage)?;
    let pairs: u64 = pairs.parse().map_err(|_| usage)?;
    if !matches!(mode.as_str(), "duel" | "teams") || pairs == 0 || start.checked_add(pairs).is_none() || weights.len() > 1 {
        return Err(usage.into());
    }
    let model = weights.first().map(|path| read_model(Path::new(path))).transpose()?;
    let schedule = schedule(mode, start, pairs, &deck_evolve::load_seeds(None)?)?;
    let stats = eval_vs_standard(&schedule, model.as_deref(), MasterBudget::live(mode == "teams"), EVAL_STEPS)?;
    print_eval(&format!("Master({mode}) vs Standard"), &stats, None);
    Ok(())
}

pub(super) fn run_frozen_eval(mut args: impl Iterator<Item = String>) -> Result<()> {
    let usage = "frozen-eval <weights.bin> [pairs-per-mode] [--reference <weights.bin>] [--max-steps <n>]";
    let weights = args.next().ok_or(usage)?;
    let mut args = args.peekable();
    let pairs: u64 = if args.peek().is_some_and(|s| !s.starts_with("--")) {
        args.next().unwrap().parse().map_err(|_| usage)?
    } else {
        32
    };
    let mut reference = None;
    let mut max_steps = EVAL_STEPS;
    while let Some(flag) = args.next() {
        let value = args.next().ok_or(usage)?;
        match flag.as_str() {
            "--reference" => reference = Some(value),
            "--max-steps" => max_steps = value.parse().map_err(|_| usage)?,
            _ => return Err(usage.into()),
        }
    }
    if pairs == 0 || pairs > u64::MAX - 20_000_000 || max_steps == 0 {
        return Err(usage.into());
    }
    println!("Frozen release vs Standard: weights={weights} reference={} pairs/mode={pairs} max_steps={max_steps}",
        reference.as_deref().unwrap_or("50% neutral score"));
    let model = read_model(Path::new(&weights))?;
    let reference = reference.as_ref().map(|path| read_model(Path::new(path))).transpose()?;
    let catalog = frozen_catalog()?;
    for (mode, start) in [("duel", 10_000_000), ("teams", 20_000_000)] {
        let schedule = schedule(mode, start, pairs, &catalog)?;
        let stats = evaluate_frozen(&schedule, &model, max_steps)?;
        let baseline = reference.as_deref().map(|m| evaluate_frozen(&schedule, m, max_steps)).transpose()?;
        if let Some(st) = &baseline {
            print_eval(&format!("{mode} reference"), st, None);
        }
        print_eval(mode, &stats, baseline.as_ref());
    }
    Ok(())
}

fn copy_champion(source: &Path, target: &Path) -> Result<()> {
    let tmp = target.with_extension(format!("bin.{}.tmp", std::process::id()));
    fs::copy(source, &tmp).and_then(|_| fs::rename(tmp, target))
        .map_err(|e| format!("{}: {e}", target.display()))
}

fn promotion_delta(candidate: &EvalStats, champion: &EvalStats) -> Option<f64> {
    if candidate.truncations() > champion.truncations() {
        return None;
    }
    candidate.paired_delta(Some(champion)).0
}

fn promote_combined(deltas: [Option<f64>; 2]) -> bool {
    matches!(deltas, [Some(duel), Some(teams)] if duel >= 0.0 && teams >= 0.0 && (duel > 0.0 || teams > 0.0))
}

pub(super) fn run_loop(args: impl Iterator<Item = String>) -> Result<()> {
    let args: Vec<_> = args.collect();
    let usage = "train-loop <out-dir> <generations> <games-per-gen> <epochs> [extra-decks-json] [init-weights] [start-gen] [--mode duel|teams|mixed] [--decision-shard <jsonl[.gz]>]... [--export-decisions <jsonl.gz>] [--export-run <id>] (use 0 epochs for export only)";
    let end = args.iter().position(|s| s.starts_with("--")).unwrap_or(args.len());
    let [out_dir, gens, games, epochs, positional @ ..] = &args[..end] else {
        return Err(usage.into());
    };
    if positional.len() > 3 {
        return Err(usage.into());
    }
    let gens: usize = gens.parse().map_err(|_| usage)?;
    let games: u64 = games.parse().map_err(|_| usage)?;
    let epochs: usize = epochs.parse().map_err(|_| usage)?;
    let mut train_mode = "mixed";
    let mut shards = Vec::new();
    let mut export = None;
    let mut export_run = "local";
    let mut flags = args[end..].iter();
    while let Some(flag) = flags.next() {
        let value = flags.next().ok_or(usage)?;
        match flag.as_str() {
            "--mode" if matches!(value.as_str(), "duel" | "teams" | "mixed") => train_mode = value.as_str(),
            "--decision-shard" => shards.push(value.as_str()),
            "--export-decisions" if export.is_none() && value.ends_with(".jsonl.gz") => export = Some(value),
            "--export-run" if !value.is_empty() && value.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-') => export_run = value,
            _ => return Err(usage.into()),
        }
    }
    let extra_decks = positional.first().map(String::as_str).filter(|s| !s.is_empty());
    let init = positional.get(1).filter(|s| !s.is_empty()).map(Path::new);
    let start_gen: usize = positional.get(2).map_or(Ok(1), |s| s.parse().map_err(|_| usage))?;
    if start_gen == 0 || gens < start_gen || (epochs == 0 && export.is_none())
        || (export.is_some() && games == 0)
    {
        return Err(usage.into());
    }

    let external = load_decisions(&shards)?;
    if games == 0 && external.is_empty() {
        return Err("training needs self-play games or external decisions".into());
    }
    let seeds = deck_evolve::load_seeds(extra_decks)?;
    let size = seeds.len() + 3 * setup::starting_societies().len();
    let mut pool = distinct_pool(deck_evolve::population(&seeds, size, &mut Rng(0x2026_dec4_0001))?);
    let out_dir = Path::new(out_dir);
    fs::create_dir_all(out_dir).map_err(|e| e.to_string())?;
    let best_path = out_dir.join("best.bin");
    let have_best = best_path.try_exists().map_err(|e| e.to_string())?;
    let initial = if have_best { Some(best_path.as_path()) } else { init };
    let resumed = initial.is_some();
    let export = export.map(|path| File::create_new(path).map_err(|e| format!("{path}: {e}"))).transpose()?;
    let game_id = |gen| 4_000_000 + (gen as u64) * 10_000;

    if epochs == 0 {
        let path = initial.unwrap_or_else(|| Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/src/bot/master_weights.bin")));
        let model = read_model(path)?;
        for gen in start_gen..=gens {
            let samples = generate_shard(game_id(gen), games, train_mode, &model, &pool, export.as_ref().map(|file| (file, export_run, gen)))?;
            println!("Gen {gen}: exported completed games with {} searched training rows", samples.len());
        }
        return Ok(());
    }

    let mut current = match initial {
        Some(path) => {
            let model = read_model(path)?;
            if !have_best {
                copy_champion(path, &best_path)?;
            }
            model
        }
        None => {
            let initial = NnModel::random_init(0x2026_1225_0004 + start_gen as u64);
            fs::write(&best_path, initial.to_bytes()).map_err(|e| e.to_string())?;
            read_model(&best_path)?
        }
    };
    println!("HWN4 train: mode={train_mode} threads={THREADS} deck_pool={} start_gen={start_gen} end_gen={gens} resumed={resumed}", pool.len());
    let t0 = Instant::now();
    let catalog = frozen_catalog()?;
    let active: Vec<(&str, Vec<Game>, std::path::PathBuf)> = match train_mode {
        "duel" => vec![("duel", schedule("duel", 1000, 50, &catalog)?, out_dir.join("best-duel.bin"))],
        "teams" => vec![("teams", schedule("teams", 2000, 20, &catalog)?, out_dir.join("best-teams.bin"))],
        _ => vec![
            ("duel", schedule("duel", 1000, 32, &catalog)?, out_dir.join("best-duel.bin")),
            ("teams", schedule("teams", 2000, 18, &catalog)?, out_dir.join("best-teams.bin")),
        ],
    };
    let mut champion: Vec<EvalStats> = active
        .iter()
        .map(|(_, sched, _)| evaluate_frozen(sched, &current, EVAL_STEPS))
        .collect::<Result<_>>()?;
    let mut mode_best = champion.clone();
    for (i, (m, sched, mp)) in active.iter().enumerate() {
        print_eval(&format!("Baseline {m} vs Standard"), &champion[i], None);
        if mp.try_exists().map_err(|e| e.to_string())? {
            let model = read_model(mp)?;
            mode_best[i] = evaluate_frozen(sched, &model, EVAL_STEPS)?;
        } else {
            copy_champion(&best_path, mp)?;
        }
    }
    let mut replay = Vec::new();

    for gen in start_gen..=gens {
        if gen > 1 && gen % 3 == 1 && games > 0 {
            let co_dir = out_dir.join(format!("co-decks-g{gen}"));
            let champs = deck_evolve::run_for_pool(co_dir.to_str().unwrap(), 4, 2 * size, 6,
                &seeds, gen as u64 * 997, Some(current.clone()))?;
            pool = distinct_pool(seeds.iter().cloned().chain(champs));
            println!("Co-evolved training deck pool: {} decks", pool.len());
        }
        let gt = Instant::now();
        let fresh = if games == 0 { Vec::new() } else {
            generate_shard(game_id(gen), games, train_mode, &current, &pool, export.as_ref().map(|file| (file, export_run, gen)))?
        };
        let fresh_n = fresh.len();
        replay.extend(fresh);
        let replay_n = replay.len();
        replay.extend(external.iter().map(|s| nn_train::Sample {
            state: s.state.clone(), actions: s.actions.clone(),
            target_probs: s.target_probs.clone(), target_value: s.target_value,
        }));

        let mut candidate = (*current).clone();
        let lr = if resumed {
            if gen - start_gen < 5 { 3.5e-4 } else { 2.0e-4 }
        } else if gen == 1 {
            1.4e-3
        } else if gen <= 6 {
            9e-4
        } else {
            5e-4
        };
        let report = nn_train::fit(&mut candidate, &replay, epochs, lr, 256, 0xdead_0000 + gen as u64);
        let gen_path = out_dir.join(format!("gen-{gen}.bin"));
        fs::write(&gen_path, candidate.to_bytes()).map_err(|e| e.to_string())?;
        println!("Gen {gen}/{gens} ({:.1}s, fresh={fresh_n}, buf={}, lr={lr:.2e}, vmse={:.4}, pce={:.4})",
            gt.elapsed().as_secs_f64(), replay.len(), report.value_mse, report.policy_ce);
        let serialized = read_model(&gen_path)?;
        let results: Vec<EvalStats> = active
            .iter()
            .map(|(_, sched, _)| evaluate_frozen(sched, &serialized, EVAL_STEPS))
            .collect::<Result<_>>()?;
        let mut deltas = Vec::with_capacity(active.len());
        for (i, (m, _, mp)) in active.iter().enumerate() {
            print_eval(&format!("Gen{gen} {m} vs Standard"), &results[i], Some(&champion[i]));
            deltas.push(promotion_delta(&results[i], &champion[i]));
            if promotion_delta(&results[i], &mode_best[i]).is_some_and(|d| d > 0.0) {
                copy_champion(&gen_path, mp)?;
                mode_best[i] = results[i].clone();
                println!("Promoted {}", mp.display());
            }
        }
        let promoted = match deltas.as_slice() {
            [d] => d.is_some_and(|v| v > 0.0),
            [d0, d1] => promote_combined([*d0, *d1]),
            _ => false,
        };
        if promoted {
            copy_champion(&gen_path, &best_path)?;
            champion = results;
            current = serialized;
            println!("Promoted {}", best_path.display());
        } else {
            println!("Kept {}", best_path.display());
        }

        replay.truncate(replay_n);
        let keep_from = replay.len().saturating_sub((fresh_n * 4).min(220_000));
        replay = replay.split_off(keep_from);
    }
    println!("HWN4 training complete in {:.1}s", t0.elapsed().as_secs_f64());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use hegemony_server::deck;

    #[test]
    fn frozen_prefix_matches_openings_and_keeps_both_seat_assignments() {
        let catalog = frozen_catalog().unwrap();
        for (mode, start) in [("duel", 1000), ("teams", 2000)] {
            let short = schedule(mode, start, 2, &catalog).unwrap();
            let long = schedule(mode, start, 3, &frozen_catalog().unwrap()).unwrap();
            assert_eq!(serde_json::to_vec(&short).unwrap(), serde_json::to_vec(&long[..2]).unwrap());
            assert!(short.iter().all(|g| g.players.len() == if mode == "duel" { 2 } else { 4 }));
            let stats = eval_vs_standard(&short, None, MasterBudget::fast_eval(mode == "teams"), 1).unwrap();
            assert_eq!(stats.truncations(), 4);
            assert_eq!(stats.micros.len(), 2);
        }
    }

    #[test]
    fn paired_deltas_use_complete_pairs_and_gate_each_mode() {
        use Outcome::*;
        let stats = |outcomes| EvalStats { outcomes, ..EvalStats::default() };
        let champion = stats(vec![Win, Loss, Win, Loss, Draw, Truncated]);
        let better = stats(vec![Win, Win, Loss, Draw, Win, Loss]);
        assert_eq!(better.paired_delta(Some(&champion)), (Some(0.125), 2));
        assert_eq!(promotion_delta(&better, &champion), Some(0.125));
        assert_eq!(promotion_delta(&champion, &better), None);
        assert!(promote_combined([Some(0.125), Some(0.0)]));
        assert!(!promote_combined([Some(0.125), Some(-0.01)]));
        assert!(!promote_combined([Some(0.0), Some(0.0)]));
        assert_eq!(wilson(0, 0), None);
        let (lo, hi) = wilson(64, 100).unwrap();
        assert!((0.54..0.55).contains(&lo) && (0.72..0.73).contains(&hi));
    }

    #[test]
    fn rust_feature_export_round_trips_through_gzip_without_duplicate_samples() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("decisions.jsonl.gz");
        let plain_path = dir.path().join("decisions.jsonl");
        let view = opening_pool("duel", 1, 100, &frozen_catalog().unwrap(), false).unwrap().view(0);
        let action = nn::extract_action(&view, &Action::new("pass"), 0);
        let sample = Decision {
            team: 0, state: nn::extract_state(&view), actions: vec![action.clone(), action],
            visit_probs: vec![0.75, 0.25], root_q: -0.5,
        };
        let plain = format!("{}\n", json!({
            "roomId": view.room_id, "seat": 0, "version": view.version,
            "view": view, "visits": [6, 2], "root_q": -0.5, "outcome": 1,
            "features": decision_features(&sample),
        })).into_bytes();
        fs::write(&plain_path, &plain).unwrap();
        let status = Command::new("gzip").arg("-c").arg(&plain_path)
            .stdout(File::create(&path).unwrap()).status().unwrap();
        assert!(status.success());
        let other_source = dir.path().join("other-source.jsonl");
        let mut row: Value = serde_json::from_slice(&plain).unwrap();
        row["revision"] = json!(row["version"].to_string());
        fs::write(&other_source, format!("{row}\n")).unwrap();
        let files = [path.to_str().unwrap(), plain_path.to_str().unwrap(), other_source.to_str().unwrap()];
        assert_eq!(load_decisions(&files).unwrap().len(), 1);
        row["source"] = json!("sites");
        fs::write(&other_source, format!("{row}\n")).unwrap();
        let loaded = load_decisions(&files).unwrap();
        assert_eq!(loaded.len(), 2);
        assert_eq!(loaded[0].target_probs, sample.visit_probs);
        assert!((loaded[0].target_value - 0.4).abs() < 1e-6);
        assert_eq!(loaded[0].state.base, sample.state.base);
        assert_eq!(loaded[0].actions[0].base, sample.actions[0].base);
    }

    #[test]
    fn pending_menu_keeps_the_applied_choice_without_search_labels() {
        let mut game = opening_pool("duel", 1, 100, &frozen_catalog().unwrap(), false).unwrap();
        let seat = next_seat(&game);
        let action = bot::action_with_difficulty(&game, seat, Difficulty::Standard).unwrap();
        let row = decision_row(&game, seat, &action, None, None, "test", 1, 1, Difficulty::Standard);
        game.apply(seat, action.clone()).unwrap();
        assert_eq!(row["view"]["pendingChoice"]["kind"], "mulligan");
        assert_eq!(row["chosenAction"], json!(action));
        assert_eq!(row["menuIndex"], 0);
        assert!(row["search"].is_null() && row["root_q"].is_null() && row["visits"].is_null());
        assert_eq!(row["search_performed"], false);
        assert!(serde_json::from_value::<ExternalDecision>(row).unwrap().sample().unwrap().is_none());
    }

    #[test]
    fn mobility_menu_retains_the_move_context_and_catalogued_options() {
        let mut game = opening_pool("duel", 1, 100, &frozen_catalog().unwrap(), false).unwrap();
        while let Some(choice) = &game.pending {
            game.apply(choice.seat, Action {
                choice_id: Some(choice.choice.id.clone()), selected: Some(vec![]), ..Action::new("choose")
            }).unwrap();
        }
        let card = game.make_card("BQ026", 0);
        game.regions[0].cards.push(card);
        for _ in 0..24 {
            let seat = next_seat(&game);
            if game.pending.is_some() {
                let action = bot::action_with_difficulty(&game, seat, Difficulty::Standard).unwrap();
                let row = decision_row(&game, seat, &action, None, None, "test", 1, 1, Difficulty::Standard);
                game.apply(seat, action.clone()).unwrap();
                if row["view"]["choiceContext"]["kind"] == "move" {
                    assert_eq!(row["view"]["step"], "mobility");
                    assert!(!row["view"]["pendingChoice"]["options"].as_array().unwrap().is_empty());
                    assert_eq!(row["chosenAction"], json!(action));
                    assert_eq!(row["supervision"], "menu");
                    return;
                }
            } else {
                game.apply(seat, Action::new("pass")).unwrap();
            }
        }
        panic!("the mobility window did not offer its move");
    }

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
