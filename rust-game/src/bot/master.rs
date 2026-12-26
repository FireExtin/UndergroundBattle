//! Non-cheating determinized cross-turn IS-MCTS lookahead + HWN3 Card-Embedding Value/Policy for Master bot.
use super::{nn, policy, Rng};
use crate::{
    catalog,
    model::{Action, Game, View},
};

#[derive(Clone, Copy)]
pub struct Budget {
    pub worlds: usize,
    pub sims_per_world: usize,
    pub max_candidates: usize,
    pub rollout_steps: usize,
    pub turn_horizon: u32,
    pub c_puct: f32,
    pub nn_value_weight: f32,
    pub nn_policy_weight: f32,
    pub explore_noise: f32,
}

impl Budget {
    pub fn live(teams: bool) -> Self {
        #[cfg(target_arch = "wasm32")]
        {
            Self {
                worlds: if teams { 2 } else { 3 },
                sims_per_world: if teams { 4 } else { 5 },
                max_candidates: 7,
                rollout_steps: 16,
                turn_horizon: 1,
                c_puct: 1.25,
                nn_value_weight: 0.65,
                nn_policy_weight: 1.05,
                explore_noise: 0.0,
            }
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            // ~0.4-1.6s on real multi-choice strategic turns, <1ms on trivial turns (well within 3s budget).
            Self {
                worlds: if teams { 10 } else { 12 },
                sims_per_world: if teams { 16 } else { 20 },
                max_candidates: if teams { 9 } else { 10 },
                rollout_steps: if teams { 20 } else { 16 },
                turn_horizon: 0,
                c_puct: 1.25,
                nn_value_weight: 0.65,
                nn_policy_weight: 1.05,
                explore_noise: 0.0,
            }
        }
    }

    #[cfg(feature = "bot-eval")]
    pub fn selfplay(teams: bool) -> Self {
        Self {
            worlds: if teams { 3 } else { 5 },
            sims_per_world: if teams { 8 } else { 10 },
            max_candidates: if teams { 8 } else { 10 },
            rollout_steps: if teams { 18 } else { 16 },
            turn_horizon: 0,
            c_puct: 1.30,
            nn_value_weight: 0.65,
            nn_policy_weight: 1.05,
            explore_noise: 0.22,
        }
    }

    #[cfg(feature = "bot-eval")]
    pub fn fast_eval(teams: bool) -> Self {
        Self {
            worlds: if teams { 3 } else { 4 },
            sims_per_world: if teams { 8 } else { 10 },
            max_candidates: if teams { 8 } else { 9 },
            rollout_steps: if teams { 18 } else { 15 },
            turn_horizon: 0,
            c_puct: 1.25,
            nn_value_weight: 0.65,
            nn_policy_weight: 1.05,
            explore_noise: 0.0,
        }
    }
}

#[derive(Clone, Debug, serde::Serialize)]
pub struct SearchTrace {
    pub candidate_indices: Vec<usize>,
    pub visit_probs: Vec<f32>,
    pub root_q: f32,
    pub visits: u32,
    pub value_team: usize,
    pub rule_scores: Vec<i32>,
}

pub struct SearchResult {
    pub action: Action,
    pub trace: Option<SearchTrace>,
    #[cfg(feature = "bot-eval")]
    pub state_feat: Option<nn::StateInput>,
    #[cfg(feature = "bot-eval")]
    pub action_feats: Vec<nn::ActionInput>,
    #[cfg(feature = "bot-eval")]
    pub visit_probs: Vec<f32>,
    #[cfg(feature = "bot-eval")]
    pub root_q: f32,
}

/// Strictly non-cheating determinization: randomizes all hidden information unseen by `seat`.
pub fn determinize(g: &Game, seat: usize, rng: &mut Rng) -> Game {
    let mut sim = g.clone();
    sim.log.clear();
    sim.chronicle.clear();
    sim.random = rng.next();
    rng.shuffle(&mut sim.world);
    let knows_top = !sim.players[seat].eliminated
        && sim.regions.iter().flat_map(|r| &r.cards).any(|c| {
            c.controller == seat
                && !c.face_down
                && crate::rules::definition(&c.definition)
                    .modifiers
                    .iter()
                    .any(|m| matches!(m, crate::rules::StaticModifier::PeekOwnDeckTop))
        });
    if knows_top {
        if sim.players[seat].deck.len() > 1 {
            rng.shuffle(&mut sim.players[seat].deck[1..]);
        }
    } else {
        rng.shuffle(&mut sim.players[seat].deck);
    }
    // Keep already-committed mystic contest card IDs in each opponent's hand
    // while still randomizing their definitions so determinize() stays strictly
    // non-cheating and mystic_reveal_all() never panics on missing IDs.
    let mut pinned_committed: Vec<(usize, String)> = Vec::new();
    for state in sim.mystic_states() {
        if let crate::mystic_contest::MysticPhase::Selecting { committed } = &state.phase {
            for (s, id) in committed {
                if *s != seat {
                    pinned_committed.push((*s, id.clone()));
                }
            }
        }
    }
    if let Some(crate::model::Pending {
        resolution:
            crate::model::ChoiceResolution::Frame {
                choice: crate::model::FrameChoice::ShownWeights { committed, .. },
                ..
            },
        ..
    }) = &sim.pending
    {
        for (s, id) in committed {
            if *s != seat {
                pinned_committed.push((*s, id.clone()));
            }
        }
    }
    for other in 0..sim.players.len() {
        if other == seat {
            continue;
        }
        let hand_len = sim.players[other].hand.len();
        let has_pinned = pinned_committed.iter().any(|(s, _)| *s == other);
        if !has_pinned {
            let mut pool = std::mem::take(&mut sim.players[other].hand);
            pool.extend(sim.players[other].deck.drain(..));
            rng.shuffle(&mut pool);
            sim.players[other].hand = pool.drain(..hand_len).collect();
            sim.players[other].deck = pool;
        } else {
            let mut pinned = Vec::new();
            let mut pool = Vec::new();
            for c in std::mem::take(&mut sim.players[other].hand) {
                if pinned_committed.iter().any(|(s, id)| *s == other && *id == c.id) {
                    pinned.push(c);
                } else {
                    pool.push(c);
                }
            }
            pool.extend(sim.players[other].deck.drain(..));
            let mut defs: Vec<String> = pinned
                .iter()
                .chain(pool.iter())
                .map(|c| c.definition.clone())
                .collect();
            rng.shuffle(&mut defs);
            let mut di = defs.into_iter();
            for c in &mut pinned {
                c.definition = di.next().unwrap();
            }
            for c in &mut pool {
                c.definition = di.next().unwrap();
            }
            rng.shuffle(&mut pool);
            let rest_hand = hand_len.saturating_sub(pinned.len()).min(pool.len());
            pinned.extend(pool.drain(..rest_hand));
            sim.players[other].hand = pinned;
            sim.players[other].deck = pool;
        }
    }
    for r in &mut sim.regions {
        for c in &mut r.cards {
            if c.face_down && c.controller != seat {
                let owner = c.owner;
                let candidates: Vec<usize> = sim.players[owner]
                    .deck
                    .iter()
                    .enumerate()
                    .filter(|(_, d)| catalog::card(&d.definition).kind == "character")
                    .map(|(i, _)| i)
                    .collect();
                if !candidates.is_empty() {
                    let pick = candidates[rng.index(candidates.len())];
                    std::mem::swap(&mut c.definition, &mut sim.players[owner].deck[pick].definition);
                }
            }
        }
    }
    sim
}

pub fn eval_leaf(g: &Game, seat: usize, model: Option<&nn::Model>, budget: Budget) -> f32 {
    let my_team = g.team(seat);
    if g.status == "finished" {
        return match g.winner_team {
            Some(w) if w == my_team => 1.0,
            Some(_) => -1.0,
            None => 0.0,
        };
    }
    let v = g.view(seat);
    let heur = policy::state_value(&v);
    if let Some(m) = model {
        let feat = nn::extract_state(&v);
        let nn_v = m.value(&feat);
        (1.0 - budget.nn_value_weight) * heur + budget.nn_value_weight * nn_v
    } else {
        heur
    }
}

fn rollout_action(g: &Game, seat: usize, _model: Option<&nn::Model>, _budget: Budget) -> Option<Action> {
    // Fast AlphaZero inner rollout: keep NN focused on root PUCT priors + leaf value evaluation (10x faster).
    let v = g.view(seat);
    policy::choose(&v)
}

fn select_candidates(v: &View, max_candidates: usize, seed: u64) -> Vec<(i32, Action)> {
    let ranked = policy::ranked_actions(v);
    if ranked.len() <= max_candidates {
        return ranked;
    }
    let mut out: Vec<(i32, Action)> = ranked.iter().take(max_candidates).cloned().collect();
    // Always preserve tactical "pass" and best "asset" so NN can learn patience & ramp lines.
    for must_kind in ["pass", "asset"] {
        if !out.iter().any(|(_, a)| a.kind == must_kind) {
            if let Some(cand) = ranked.iter().find(|(_, a)| a.kind == must_kind) {
                out.pop();
                out.push(cand.clone());
            }
        }
    }
    // Include 1 lower-ranked exploration move so NN can discover lines the rule-bot underrates.
    if ranked.len() > max_candidates && out.len() >= 3 {
        let mut rng = Rng(seed ^ 0x9e37_79b9_7f4a_7c15);
        let extra = max_candidates + rng.index(ranked.len() - max_candidates);
        let cand = &ranked[extra];
        if !out.iter().any(|(_, a)| a == &cand.1) {
            out.pop();
            out.push(cand.clone());
        }
    }
    out
}

/// Cut 1: Let Master NN + determinized rollouts take over single-option `pending_choice`
/// (target selection, discard choice, trigger accept/decline, and opening mulligan).
fn search_pending_choice(
    g: &Game,
    seat: usize,
    v: &View,
    model: Option<&nn::Model>,
    budget: Budget,
    seed: u64,
) -> Option<Action> {
    let choice = v.pending_choice.as_ref()?;
    let rule_pick = policy::choose(v)?;
    // Skip complex multi-item orderings / damage splits.
    if matches!(choice.kind.as_str(), "order" | "investigation" | "damage" | "guessCost" | "import20-xg20-number") {
        return Some(rule_pick);
    }
    let mut cands: Vec<Action> = Vec::new();
    if choice.kind == "mulligan" {
        // Compare keeping all vs rule-bot suggested mulligan swap.
        let keep_all = Action {
            choice_id: Some(choice.id.clone()),
            selected: Some(vec![]),
            ..Action::new("choose")
        };
        cands.push(rule_pick.clone());
        if rule_pick != keep_all {
            cands.push(keep_all);
        }
    } else if choice.max.unwrap_or(1) == 1 && choice.options.len() >= 2 && choice.options.len() <= 8 {
        if choice.allow_decline.unwrap_or(false) {
            cands.push(Action {
                choice_id: Some(choice.id.clone()),
                selected: Some(vec![]),
                ..Action::new("choose")
            });
        }
        for opt in choice.options.iter().take(budget.max_candidates.min(6)) {
            cands.push(Action {
                choice_id: Some(choice.id.clone()),
                selected: Some(vec![opt.id.clone()]),
                ..Action::new("choose")
            });
        }
    } else {
        return Some(rule_pick);
    }
    if cands.len() <= 1 {
        return Some(rule_pick);
    }
    let mut rng = Rng(seed ^ 0x517c_c1b7_2722_0a95);
    let worlds = budget.worlds.clamp(2, 4);
    let mut scores = vec![0.0f32; cands.len()];
    let max_turn = g.turn + budget.turn_horizon;
    for _ in 0..worlds {
        let world = determinize(g, seat, &mut rng);
        for (i, act) in cands.iter().enumerate() {
            let mut sim = world.clone();
            if sim.apply(seat, act.clone()).is_ok() {
                run_rollout(&mut sim, model, budget, max_turn);
                scores[i] += eval_leaf(&sim, seat, model, budget);
            } else {
                scores[i] -= 1.0;
            }
        }
    }
    let best = (0..cands.len())
        .max_by(|&a, &b| scores[a].total_cmp(&scores[b]))
        .unwrap_or(0);
    Some(cands[best].clone())
}

fn next_actor(sim: &Game) -> Option<usize> {
    if let Some(p) = &sim.pending {
        return Some(p.seat);
    }
    (0..sim.players.len()).find(|&s| {
        sim.team(s) == sim.priority_team
            && !sim.players[s].eliminated
            && !sim.passed.contains(&s)
    })
}

fn run_rollout(sim: &mut Game, model: Option<&nn::Model>, budget: Budget, max_turn: u32) {
    for _ in 0..budget.rollout_steps {
        if sim.status != "playing" || sim.turn > max_turn {
            break;
        }
        let Some(ns) = next_actor(sim) else {
            break;
        };
        let Some(act) = rollout_action(sim, ns, model, budget) else {
            break;
        };
        if sim.apply(ns, act).is_err() {
            break;
        }
    }
}

/// Cut 2: True 2-ply minimax expansion on opponent's decision node —
/// tests the opponent's top-2 counter-moves and scores our candidate against the WORST case.
fn eval_with_2ply(
    world: &Game,
    seat: usize,
    action: &Action,
    model: Option<&nn::Model>,
    budget: Budget,
    max_turn: u32,
) -> f32 {
    let mut sim = world.clone();
    if sim.apply(seat, action.clone()).is_err() {
        return eval_leaf(&sim, seat, model, budget);
    }
    if sim.status != "playing" || sim.turn > max_turn {
        return eval_leaf(&sim, seat, model, budget);
    }
    let my_team = world.team(seat);
    if let Some(ns) = next_actor(&sim) {
        if sim.team(ns) != my_team {
            let ov = sim.view(ns);
            if ov.pending_choice.is_none() && ov.legal_actions.len() >= 2 {
                let opp_ranked = policy::ranked_actions(&ov);
                let expand = opp_ranked.len().min(2);
                let mut worst = f32::INFINITY;
                for (_, opp_act) in opp_ranked.into_iter().take(expand) {
                    let mut branch = sim.clone();
                    if branch.apply(ns, opp_act).is_ok() {
                        run_rollout(&mut branch, model, budget, max_turn);
                        let val = eval_leaf(&branch, seat, model, budget);
                        if val < worst {
                            worst = val;
                        }
                    }
                }
                if worst.is_finite() {
                    return worst;
                }
            }
        }
    }
    run_rollout(&mut sim, model, budget, max_turn);
    eval_leaf(&sim, seat, model, budget)
}

pub fn search(
    g: &Game,
    seat: usize,
    model: Option<&nn::Model>,
    budget: Budget,
    seed: u64,
) -> Option<SearchResult> {
    let v = g.view(seat);
    if v.pending_choice.is_some() {
        let action = search_pending_choice(g, seat, &v, model, budget, seed)?;
        return Some(SearchResult {
            action,
            trace: None,
            #[cfg(feature = "bot-eval")]
            state_feat: None,
            #[cfg(feature = "bot-eval")]
            action_feats: vec![],
            #[cfg(feature = "bot-eval")]
            visit_probs: vec![],
            #[cfg(feature = "bot-eval")]
            root_q: 0.0,
        });
    }
    if v.legal_actions.len() <= 1 {
        let action = policy::choose(&v)?;
        return Some(SearchResult {
            action,
            trace: None,
            #[cfg(feature = "bot-eval")]
            state_feat: None,
            #[cfg(feature = "bot-eval")]
            action_feats: vec![],
            #[cfg(feature = "bot-eval")]
            visit_probs: vec![],
            #[cfg(feature = "bot-eval")]
            root_q: 0.0,
        });
    }
    let candidates = select_candidates(&v, budget.max_candidates, seed);
    if candidates.len() <= 1 {
        let action = candidates.into_iter().next()?.1;
        return Some(SearchResult {
            action,
            trace: None,
            #[cfg(feature = "bot-eval")]
            state_feat: None,
            #[cfg(feature = "bot-eval")]
            action_feats: vec![],
            #[cfg(feature = "bot-eval")]
            visit_probs: vec![],
            #[cfg(feature = "bot-eval")]
            root_q: 0.0,
        });
    }
    // Cut 3: Raise blowout skip threshold (180 -> 320) so the brain thinks on tactical turns.
    if candidates[0].0 - candidates[1].0 >= 320 {
        let action = candidates[0].1.clone();
        return Some(SearchResult {
            action,
            trace: None,
            #[cfg(feature = "bot-eval")]
            state_feat: None,
            #[cfg(feature = "bot-eval")]
            action_feats: vec![],
            #[cfg(feature = "bot-eval")]
            visit_probs: vec![],
            #[cfg(feature = "bot-eval")]
            root_q: 0.0,
        });
    }

    let state_feat = nn::extract_state(&v);
    let action_feats: Vec<_> = candidates
        .iter()
        .map(|(s, a)| nn::extract_action(&v, a, *s))
        .collect();
    let nn_logits = model
        .map(|m| m.policy_logits(&state_feat, &action_feats))
        .unwrap_or_else(|| vec![0.0; candidates.len()]);
    let raw_priors: Vec<f32> = candidates
        .iter()
        .zip(&nn_logits)
        .map(|((s, _), &nl)| *s as f32 / 32.0 + budget.nn_policy_weight * nl)
        .collect();
    let max_p = raw_priors.iter().copied().fold(f32::NEG_INFINITY, f32::max);
    let exps: Vec<f32> = raw_priors.iter().map(|&x| (x - max_p).exp()).collect();
    let sum_e: f32 = exps.iter().sum::<f32>().max(1e-6);
    let mut rng = Rng(seed);
    let mut priors: Vec<f32> = exps.iter().map(|&e| e / sum_e).collect();
    if budget.explore_noise > 0.0 && priors.len() > 1 {
        let mut noise = Vec::with_capacity(priors.len());
        let mut n_sum = 0.0f32;
        for _ in 0..priors.len() {
            let u = (((rng.next() >> 11) as f64 + 1.0) / ((1u64 << 53) as f64 + 1.0)) as f32;
            let g_sample = -u.ln();
            noise.push(g_sample);
            n_sum += g_sample;
        }
        let eps = budget.explore_noise;
        for (p, n) in priors.iter_mut().zip(noise) {
            *p = (1.0 - eps) * *p + eps * (n / n_sum.max(1e-6));
        }
    }

    let k = candidates.len();
    let mut visits = vec![0u32; k];
    let mut val_sum = vec![0.0f32; k];
    let mut total_visits = 0u32;
    let max_turn = g.turn + budget.turn_horizon;

    for _ in 0..budget.worlds {
        let world = determinize(g, seat, &mut rng);
        for _ in 0..budget.sims_per_world {
            let sqrt_n = ((total_visits + 1) as f32).sqrt();
            let chosen = (0..k)
                .max_by(|&a, &b| {
                    let qa = if visits[a] > 0 {
                        val_sum[a] / visits[a] as f32
                    } else {
                        0.0
                    };
                    let qb = if visits[b] > 0 {
                        val_sum[b] / visits[b] as f32
                    } else {
                        0.0
                    };
                    let ua = qa + budget.c_puct * priors[a] * sqrt_n / (1.0 + visits[a] as f32);
                    let ub = qb + budget.c_puct * priors[b] * sqrt_n / (1.0 + visits[b] as f32);
                    ua.total_cmp(&ub)
                })
                .unwrap();

            let leaf_v = eval_with_2ply(&world, seat, &candidates[chosen].1, model, budget, max_turn);
            visits[chosen] += 1;
            val_sum[chosen] += leaf_v;
            total_visits += 1;
        }
    }

    let best = (0..k)
        .max_by(|&a, &b| {
            let qa = if visits[a] > 0 {
                val_sum[a] / visits[a] as f32
            } else {
                -2.0
            };
            let qb = if visits[b] > 0 {
                val_sum[b] / visits[b] as f32
            } else {
                -2.0
            };
            visits[a].cmp(&visits[b]).then_with(|| qa.total_cmp(&qb))
        })
        .unwrap();

    let tot = total_visits.max(1) as f32;
    let visit_probs: Vec<f32> = visits.iter().map(|&n| n as f32 / tot).collect();
    let root_q = val_sum.iter().sum::<f32>() / tot;
    let candidate_indices: Vec<usize> = candidates
        .iter()
        .filter_map(|(_, a)| v.legal_actions.iter().position(|l| &l.action == a))
        .collect();
    let trace = (candidate_indices.len() == candidates.len()).then(|| SearchTrace {
        candidate_indices,
        visit_probs: visit_probs.clone(),
        root_q,
        visits: total_visits,
        value_team: g.team(seat),
        rule_scores: candidates.iter().map(|(s, _)| *s).collect(),
    });

    Some(SearchResult {
        action: candidates[best].1.clone(),
        trace,
        #[cfg(feature = "bot-eval")]
        state_feat: Some(state_feat),
        #[cfg(feature = "bot-eval")]
        action_feats,
        #[cfg(feature = "bot-eval")]
        visit_probs,
        #[cfg(feature = "bot-eval")]
        root_q,
    })
}

#[allow(dead_code)]
pub fn choose(g: &Game, seat: usize) -> Option<Action> {
    choose_with_trace(g, seat).map(|(a, _)| a)
}

pub fn choose_with_trace(g: &Game, seat: usize) -> Option<(Action, Option<SearchTrace>)> {
    let seed = g
        .seed
        .wrapping_mul(0x9e3779b97f4a7c15)
        .wrapping_add(g.version.wrapping_mul(0xbf58476d1ce4e5b9))
        ^ ((seat as u64 + 1).wrapping_mul(0x94d049bb133111eb));
    search(g, seat, nn::embedded(), Budget::live(g.players.len() > 2), seed)
        .map(|r| (r.action, r.trace))
}
