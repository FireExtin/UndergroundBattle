//! Non-cheating determinized cross-turn IS-MCTS lookahead + HWN3 Card-Embedding Value/Policy for Master bot.
use super::{nn, policy, Rng};
use crate::{
    catalog,
    model::{Action, Choice, Game, View},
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

impl SearchResult {
    fn action_only(action: Action) -> Self {
        Self {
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
        }
    }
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

fn prune_candidates(actions: Vec<(i32, Action)>, max_candidates: usize, seed: u64) -> Vec<(i32, Action)> {
    let mut ranked = Vec::with_capacity(actions.len());
    for candidate in actions {
        if !ranked.iter().any(|(_, action)| action == &candidate.1) {
            ranked.push(candidate);
        }
    }
    if ranked.len() <= max_candidates || max_candidates <= 1 {
        ranked.truncate(max_candidates);
        return ranked;
    }
    let mut keep = vec![0];
    for kind in ["pass", "asset"] {
        if keep.len() < max_candidates {
            if let Some(i) = ranked.iter().position(|(_, a)| a.kind == kind) {
                if !keep.contains(&i) {
                    keep.push(i);
                }
            }
        }
    }
    if keep.len() < max_candidates && !keep.contains(&1) {
        keep.push(1);
    }
    if keep.len() < max_candidates {
        let tail: Vec<_> = (max_candidates..ranked.len()).filter(|i| !keep.contains(i)).collect();
        if !tail.is_empty() {
            let mut rng = Rng(seed ^ 0x9e37_79b9_7f4a_7c15);
            keep.push(tail[rng.index(tail.len())]);
        }
    }
    for i in 0..max_candidates {
        if keep.len() == max_candidates {
            break;
        }
        if !keep.contains(&i) {
            keep.push(i);
        }
    }
    ranked.into_iter().enumerate()
        .filter_map(|(i, candidate)| keep.contains(&i).then_some(candidate))
        .collect()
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
                run_rollout(&mut sim, budget.rollout_steps, max_turn);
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
    let mut eligible = sim.players.iter()
        .filter(|p| sim.team(p.seat) == sim.priority_team
            && !p.eliminated && !sim.passed.contains(&p.seat))
        .map(|p| p.seat);
    let first = eligible.next()?;
    if let Some(second) = eligible.next() {
        let mut rng = Rng(sim.seed ^ sim.version.wrapping_mul(0xd134_2543_de82_ef95));
        if rng.index(2) == 1 {
            return Some(second);
        }
    }
    Some(first)
}

fn run_rollout(sim: &mut Game, steps: usize, max_turn: u32) {
    for _ in 0..steps {
        if sim.status != "playing" || sim.turn > max_turn {
            break;
        }
        let Some((seat, action)) = next_actor(sim)
            .and_then(|seat| Some((seat, policy::choose(&sim.view(seat))?))) else {
            break;
        };
        if sim.apply(seat, action).is_err() {
            break;
        }
    }
}

fn single_choice_counters(choice: &Choice, rule_pick: &Action) -> Vec<Action> {
    // shortcut: complex payloads follow the rule policy until their alternatives can be ranked.
    if choice.max != Some(1)
        || matches!(choice.kind.as_str(), "order" | "investigation" | "damage" | "guessCost" | "import20-xg20-number")
    {
        return vec![rule_pick.clone()];
    }
    let selections = (choice.min.unwrap_or(0) == 0).then(Vec::new).into_iter()
        .chain(choice.options.iter().map(|opt| vec![opt.id.clone()]));
    std::iter::once(rule_pick.clone())
        .chain(selections.map(|selected| Action {
            choice_id: Some(choice.id.clone()),
            selected: Some(selected),
            ..Action::new("choose")
        }).filter(|a| a != rule_pick))
        .take(3)
        .collect()
}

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
    let my_team = world.team(seat);
    // shortcut: the rule policy plays intervening teammate turns; widen to teammate branches if needed.
    let scan = budget.rollout_steps.min(6);
    for step in 0..scan {
        if sim.status != "playing" || sim.turn > max_turn {
            return eval_leaf(&sim, seat, model, budget);
        }
        let Some(ns) = next_actor(&sim) else {
            return eval_leaf(&sim, seat, model, budget);
        };
        let view = sim.view(ns);
        let counters = if sim.team(ns) == my_team {
            policy::choose(&view).into_iter().collect()
        } else if let Some(choice) = &view.pending_choice {
            single_choice_counters(choice, &policy::choose(&view).unwrap())
        } else if view.legal_actions.len() <= 1 {
            policy::choose(&view).into_iter().collect()
        } else {
            policy::ranked_actions(&view).into_iter().take(3).map(|(_, a)| a).collect()
        };
        if counters.len() > 1 {
            let worst = counters.into_iter().filter_map(|counter| {
                let mut branch = sim.clone();
                branch.apply(ns, counter).ok()?;
                run_rollout(&mut branch, budget.rollout_steps - step - 1, max_turn);
                Some(eval_leaf(&branch, seat, model, budget))
            }).min_by(f32::total_cmp);
            return worst.unwrap_or_else(|| eval_leaf(&sim, seat, model, budget));
        }
        let Some(counter) = counters.into_iter().next() else {
            return eval_leaf(&sim, seat, model, budget);
        };
        if sim.apply(ns, counter).is_err() {
            return eval_leaf(&sim, seat, model, budget);
        }
    }
    run_rollout(&mut sim, budget.rollout_steps - scan, max_turn);
    eval_leaf(&sim, seat, model, budget)
}

fn rollout_batches(budget: Budget, candidates: usize) -> impl Iterator<Item = usize> {
    let shared = budget.sims_per_world.min(candidates);
    // Use one shared comparison, then leave room for PUCT to concentrate its visits.
    let first = budget.worlds.min(1);
    let rest = budget.worlds - first;
    let focused = shared.min(candidates.div_ceil(2));
    let extra = budget.worlds * budget.sims_per_world - first * shared - rest * focused;
    std::iter::repeat_n(shared, first)
        .chain(std::iter::repeat_n(focused, rest))
        .chain(std::iter::repeat_n(1, extra))
}

pub fn search(
    g: &Game,
    seat: usize,
    model: Option<&nn::Model>,
    budget: Budget,
    seed: u64,
) -> Option<SearchResult> {
    let v = g.view(seat);
    let prior_only = budget.worlds <= 1 && budget.sims_per_world <= 1;
    if v.pending_choice.is_some() {
        let action = if prior_only {
            policy::choose(&v)
        } else {
            search_pending_choice(g, seat, &v, model, budget, seed)
        };
        return action.map(SearchResult::action_only);
    }
    if v.legal_actions.len() <= 1 {
        return policy::choose(&v).map(SearchResult::action_only);
    }
    let candidates = prune_candidates(policy::ranked_actions(&v), budget.max_candidates, seed);
    if candidates.len() <= 1 {
        return candidates.into_iter().next().map(|(_, action)| SearchResult::action_only(action));
    }
    if !prior_only && candidates[0].0 - candidates[1].0 >= 320 {
        return Some(SearchResult::action_only(candidates[0].1.clone()));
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
    if prior_only {
        let best = (0..candidates.len())
            .max_by(|&a, &b| raw_priors[a].total_cmp(&raw_priors[b]))
            .unwrap();
        return Some(SearchResult::action_only(candidates[best].1.clone()));
    }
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

    // Spend overflow on fresh worlds, where PUCT can concentrate on promising moves.
    for batch in rollout_batches(budget, k) {
        let world = determinize(g, seat, &mut rng);
        let mut seen = vec![false; k];
        for _ in 0..batch {
            let sqrt_n = ((total_visits + 1) as f32).sqrt();
            let chosen = (0..k)
                .filter(|&i| !seen[i])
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
            seen[chosen] = true;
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
        .map(|(_, a)| v.legal_actions.iter().position(|l| &l.action == a).unwrap())
        .collect();
    let trace = Some(SearchTrace {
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
    let teams = g.players.len() > 2;
    search(g, seat, nn::embedded_for_mode(teams), Budget::live(teams), seed)
        .map(|r| (r.action, r.trace))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::unit_support::{fund, game, held};

    #[test]
    fn pruning_keeps_ranked_leaders_and_all_three_tail_reservations() {
        let ranked = ["deploy", "deploy", "play", "reveal", "activate", "pass", "asset", "conceal"]
            .into_iter().enumerate()
            .map(|(i, kind)| (10 - i as i32, Action::new(kind)))
            .collect::<Vec<_>>();
        let kept = prune_candidates(ranked.clone(), 5, 12);
        let kinds: Vec<_> = kept.iter().map(|(_, a)| a.kind.as_str()).collect();
        assert_eq!(kinds, ["deploy", "play", "pass", "asset", "conceal"]);
        let tight = prune_candidates(ranked, 3, 12);
        assert_eq!(tight.iter().map(|(_, a)| a.kind.as_str()).collect::<Vec<_>>(),
                   ["deploy", "pass", "asset"]);
    }

    #[test]
    fn pending_choices_and_unpassed_teammates_get_priority() {
        let mut g = game();
        let first = next_actor(&g).unwrap();
        assert!(first < 2);
        g.apply(first, Action::new("pass")).unwrap();
        assert_eq!(next_actor(&g), Some(1 - first));
        g.apply(1 - first, Action::new("pass")).unwrap();
        assert!(next_actor(&g).is_some_and(|seat| g.pending.as_ref()
            .map_or_else(|| g.team(seat) == g.priority_team, |p| seat == p.seat)));
    }

    #[test]
    fn each_candidate_is_visited_once_in_a_shared_world() {
        let mut g = game();
        held(&mut g, "JC065", 0);
        fund(&mut g, 0, "JC056", 2);
        let mut budget = Budget::live(true);
        budget.worlds = 1;
        budget.max_candidates = 6;
        budget.rollout_steps = 0;
        let k = prune_candidates(policy::ranked_actions(&g.view(0)), budget.max_candidates, 77).len();
        assert!(k > 1);
        budget.sims_per_world = k;
        let trace = search(&g, 0, None, budget, 77).unwrap().trace.unwrap();
        assert_eq!(trace.visits as usize, k);
        assert_eq!(trace.visit_probs, vec![1.0 / k as f32; k]);
        budget.sims_per_world += 2;
        assert_eq!(rollout_batches(budget, k).collect::<Vec<_>>(), [k, 1, 1]);
        let trace = search(&g, 0, None, budget, 77).unwrap().trace.unwrap();
        assert_eq!(trace.visits as usize, k + 2);
        assert!(trace.visit_probs.iter().all(|&p| p > 0.0));
        budget.worlds = 2;
        budget.sims_per_world = k;
        let batches = rollout_batches(budget, k).collect::<Vec<_>>();
        assert_eq!(batches.iter().sum::<usize>(), 2 * k);
        assert_eq!(&batches[..2], [k, k.div_ceil(2)]);

        budget.worlds = 1;
        budget.sims_per_world = 1;
        let prior = search(&g, 0, None, budget, 77).unwrap();
        assert!(prior.trace.is_none());
        assert_eq!(prior.action, policy::ranked_actions(&g.view(0))[0].1);
    }
}
