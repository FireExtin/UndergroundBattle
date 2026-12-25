//! Non-cheating determinized IS-MCTS lookahead + Neural Value/Policy evaluator for Master bot.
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
                worlds: 2,
                sims_per_world: if teams { 3 } else { 4 },
                max_candidates: 6,
                rollout_steps: if teams { 10 } else { 14 },
                c_puct: 1.15,
                nn_value_weight: 0.55,
                nn_policy_weight: 0.85,
                explore_noise: 0.0,
            }
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            Self {
                worlds: if teams { 2 } else { 4 },
                sims_per_world: if teams { 6 } else { 7 },
                max_candidates: 7,
                rollout_steps: if teams { 20 } else { 16 },
                c_puct: 1.15,
                nn_value_weight: 0.55,
                nn_policy_weight: 0.85,
                explore_noise: 0.0,
            }
        }
    }

    #[cfg(feature = "bot-eval")]
    pub fn selfplay(teams: bool) -> Self {
        Self {
            worlds: if teams { 2 } else { 3 },
            sims_per_world: if teams { 6 } else { 8 },
            max_candidates: 7,
            rollout_steps: if teams { 20 } else { 16 },
            c_puct: 1.25,
            nn_value_weight: 0.55,
            nn_policy_weight: 0.85,
            explore_noise: 0.18,
        }
    }
}

pub struct SearchResult {
    pub action: Action,
    #[cfg(feature = "bot-eval")]
    pub state_feat: [f32; nn::STATE_DIM],
    #[cfg(feature = "bot-eval")]
    pub action_feats: Vec<[f32; nn::ACTION_DIM]>,
    #[cfg(feature = "bot-eval")]
    pub visit_probs: Vec<f32>,
    #[cfg(feature = "bot-eval")]
    pub root_q: f32,
}

/// Strictly non-cheating determinization: randomizes all hidden information unseen by `seat`
/// (future PRNG, world deck, own unseen deck, every other seat's hand+deck, and face-down enemy identities).
pub fn determinize(g: &Game, seat: usize, rng: &mut Rng) -> Game {
    let mut sim = g.clone();
    // Simulation never reads display logs or chronicle; dropping them makes inner clones 3-5x faster.
    sim.log.clear();
    sim.chronicle.clear();
    sim.random = rng.next();
    rng.shuffle(&mut sim.world);
    if sim.players[seat].deck.len() > 1 {
        rng.shuffle(&mut sim.players[seat].deck[1..]);
    }
    for other in 0..sim.players.len() {
        if other == seat {
            continue;
        }
        let hand_len = sim.players[other].hand.len();
        let mut pool = std::mem::take(&mut sim.players[other].hand);
        pool.extend(sim.players[other].deck.drain(..));
        rng.shuffle(&mut pool);
        sim.players[other].hand = pool.drain(..hand_len).collect();
        sim.players[other].deck = pool;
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

fn rollout_action(g: &Game, seat: usize, model: Option<&nn::Model>, budget: Budget) -> Option<Action> {
    let v = g.view(seat);
    if v.pending_choice.is_some() || v.legal_actions.len() <= 1 || model.is_none() {
        return policy::choose(&v);
    }
    let ranked = policy::ranked_actions(&v);
    if ranked.len() <= 1 {
        return ranked.into_iter().next().map(|(_, a)| a);
    }
    let top_n = ranked.len().min(5);
    let cands = &ranked[..top_n];
    let state_f = nn::extract_state(&v);
    let act_fs: Vec<_> = cands
        .iter()
        .map(|(s, a)| nn::extract_action(&v, a, *s))
        .collect();
    let logits = model.unwrap().policy_logits(&state_f, &act_fs);
    cands
        .iter()
        .zip(logits)
        .max_by(|((sa, _), la), ((sb, _), lb)| {
            let va = *sa as f32 + budget.nn_policy_weight * 20.0 * la;
            let vb = *sb as f32 + budget.nn_policy_weight * 20.0 * lb;
            va.total_cmp(&vb)
        })
        .map(|((_, a), _)| a.clone())
}

fn select_candidates(v: &View, max_candidates: usize) -> Vec<(i32, Action)> {
    let ranked = policy::ranked_actions(v);
    if ranked.len() <= max_candidates {
        return ranked;
    }
    let mut out: Vec<(i32, Action)> = ranked.iter().take(max_candidates).cloned().collect();
    if !out.iter().any(|(_, a)| a.kind == "pass") {
        if let Some(pass) = ranked.iter().find(|(_, a)| a.kind == "pass") {
            out.pop();
            out.push(pass.clone());
        }
    }
    out
}

pub fn search(
    g: &Game,
    seat: usize,
    model: Option<&nn::Model>,
    budget: Budget,
    seed: u64,
) -> Option<SearchResult> {
    let v = g.view(seat);
    if v.pending_choice.is_some() || v.legal_actions.len() <= 1 {
        let action = policy::choose(&v)?;
        return Some(SearchResult {
            action,
            #[cfg(feature = "bot-eval")]
            state_feat: [0.0; nn::STATE_DIM],
            #[cfg(feature = "bot-eval")]
            action_feats: vec![],
            #[cfg(feature = "bot-eval")]
            visit_probs: vec![],
            #[cfg(feature = "bot-eval")]
            root_q: 0.0,
        });
    }
    let candidates = select_candidates(&v, budget.max_candidates);
    if candidates.len() <= 1 {
        let action = candidates.into_iter().next()?.1;
        return Some(SearchResult {
            action,
            #[cfg(feature = "bot-eval")]
            state_feat: [0.0; nn::STATE_DIM],
            #[cfg(feature = "bot-eval")]
            action_feats: vec![],
            #[cfg(feature = "bot-eval")]
            visit_probs: vec![],
            #[cfg(feature = "bot-eval")]
            root_q: 0.0,
        });
    }
    // Clear tactical blowout (e.g. winning claim or forced huge play): skip expensive search.
    if candidates[0].0 - candidates[1].0 >= 140 {
        #[cfg(feature = "bot-eval")]
        let state_feat = nn::extract_state(&v);
        let action = candidates[0].1.clone();
        return Some(SearchResult {
            action,
            #[cfg(feature = "bot-eval")]
            state_feat,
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
        .map(|((s, _), &nl)| *s as f32 / 28.0 + budget.nn_policy_weight * nl)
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
    let start_turn = g.turn;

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

            let mut sim = world.clone();
            if sim.apply(seat, candidates[chosen].1.clone()).is_ok() {
                for _ in 0..budget.rollout_steps {
                    if sim.status != "playing" || sim.turn > start_turn {
                        break;
                    }
                    let next_seat = if let Some(p) = &sim.pending {
                        p.seat
                    } else {
                        let Some(s) = (0..sim.players.len()).find(|&s| {
                            sim.team(s) == sim.priority_team
                                && !sim.players[s].eliminated
                                && !sim.passed.contains(&s)
                        }) else {
                            break;
                        };
                        s
                    };
                    let Some(act) = rollout_action(&sim, next_seat, model, budget) else {
                        break;
                    };
                    if sim.apply(next_seat, act).is_err() {
                        break;
                    }
                }
            }
            let leaf_v = eval_leaf(&sim, seat, model, budget);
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

    #[cfg(feature = "bot-eval")]
    let (visit_probs, root_q) = {
        let tot = total_visits.max(1) as f32;
        let probs = visits.iter().map(|&n| n as f32 / tot).collect();
        let q = val_sum.iter().sum::<f32>() / tot;
        (probs, q)
    };

    Some(SearchResult {
        action: candidates[best].1.clone(),
        #[cfg(feature = "bot-eval")]
        state_feat,
        #[cfg(feature = "bot-eval")]
        action_feats,
        #[cfg(feature = "bot-eval")]
        visit_probs,
        #[cfg(feature = "bot-eval")]
        root_q,
    })
}

pub fn choose(g: &Game, seat: usize) -> Option<Action> {
    let seed = g
        .seed
        .wrapping_mul(0x9e3779b97f4a7c15)
        .wrapping_add(g.version.wrapping_mul(0xbf58476d1ce4e5b9))
        ^ ((seat as u64 + 1).wrapping_mul(0x94d049bb133111eb));
    search(g, seat, nn::embedded(), Budget::live(g.players.len() > 2), seed).map(|r| r.action)
}
