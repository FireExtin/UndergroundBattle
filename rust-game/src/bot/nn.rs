//! Compact pure-Rust Value + Policy MLP for Master bot (reads `&View` only, zero cheating).
//! Architecture inspired by UnderWorldPro's Action Ranker + Value MLP (`bot_nn_train.py`).
use crate::{
    catalog::{card, CardDefinition},
    model::{Action, CardView, View},
};

pub const STATE_DIM: usize = 58;
pub const ACTION_DIM: usize = 24;
pub const VAL_H1: usize = 96;
pub const VAL_H2: usize = 48;
pub const POL_CTX: usize = 64;
pub const POL_ACT: usize = 64;
pub const POL_H: usize = 48;

pub const WEIGHT_COUNT: usize =
    // Value net: 56->96->48->1
    STATE_DIM * VAL_H1 + VAL_H1 + VAL_H1 * VAL_H2 + VAL_H2 + VAL_H2 + 1
    // Policy net: ctx 56->64, act 24->64, head 128->48->1
    + STATE_DIM * POL_CTX + POL_CTX
    + ACTION_DIM * POL_ACT + POL_ACT
    + (POL_CTX + POL_ACT) * POL_H + POL_H + POL_H + 1;

const MAGIC: &[u8; 4] = b"HWN1";

#[derive(Clone)]
pub struct Model {
    pub w: Vec<f32>,
}

impl Model {
    pub fn from_bytes(bytes: &[u8]) -> Option<Self> {
        if bytes.len() < 8 || &bytes[..4] != MAGIC {
            return None;
        }
        let count = u32::from_le_bytes(bytes[4..8].try_into().ok()?) as usize;
        if count != WEIGHT_COUNT || bytes.len() != 8 + count * 2 {
            return None;
        }
        let mut w = Vec::with_capacity(count);
        for chunk in bytes[8..].chunks_exact(2) {
            let bits = u16::from_le_bytes([chunk[0], chunk[1]]);
            w.push(f16_to_f32(bits));
        }
        Some(Self { w })
    }

    #[cfg(feature = "bot-eval")]
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(8 + self.w.len() * 2);
        out.extend_from_slice(MAGIC);
        out.extend_from_slice(&(self.w.len() as u32).to_le_bytes());
        for &v in &self.w {
            out.extend_from_slice(&f32_to_f16(v).to_le_bytes());
        }
        out
    }

    #[cfg(feature = "bot-eval")]
    pub fn random_init(seed: u64) -> Self {
        let mut rng = crate::bot::Rng(seed);
        let mut w = vec![0.0f32; WEIGHT_COUNT];
        let mut fill = |off: usize, len: usize, fan_in: usize| {
            let scale = (2.0 / fan_in.max(1) as f32).sqrt() * 0.5;
            for x in &mut w[off..off + len] {
                let u = ((rng.next() >> 11) as f64) / ((1u64 << 53) as f64);
                *x = ((u as f32) * 2.0 - 1.0) * scale;
            }
        };
        let mut o = 0;
        fill(o, STATE_DIM * VAL_H1, STATE_DIM); o += STATE_DIM * VAL_H1 + VAL_H1;
        fill(o, VAL_H1 * VAL_H2, VAL_H1); o += VAL_H1 * VAL_H2 + VAL_H2;
        fill(o, VAL_H2, VAL_H2); o += VAL_H2 + 1;
        fill(o, STATE_DIM * POL_CTX, STATE_DIM); o += STATE_DIM * POL_CTX + POL_CTX;
        fill(o, ACTION_DIM * POL_ACT, ACTION_DIM); o += ACTION_DIM * POL_ACT + POL_ACT;
        fill(o, (POL_CTX + POL_ACT) * POL_H, POL_CTX + POL_ACT); o += (POL_CTX + POL_ACT) * POL_H + POL_H;
        fill(o, POL_H, POL_H);
        Self { w }
    }

    pub fn value(&self, state: &[f32; STATE_DIM]) -> f32 {
        let mut o = 0;
        let w1 = &self.w[o..o + STATE_DIM * VAL_H1]; o += STATE_DIM * VAL_H1;
        let b1 = &self.w[o..o + VAL_H1]; o += VAL_H1;
        let w2 = &self.w[o..o + VAL_H1 * VAL_H2]; o += VAL_H1 * VAL_H2;
        let b2 = &self.w[o..o + VAL_H2]; o += VAL_H2;
        let w3 = &self.w[o..o + VAL_H2]; o += VAL_H2;
        let b3 = self.w[o];

        let mut h1 = [0.0f32; VAL_H1];
        for i in 0..VAL_H1 {
            let mut sum = b1[i];
            let row = &w1[i * STATE_DIM..(i + 1) * STATE_DIM];
            for j in 0..STATE_DIM {
                sum += row[j] * state[j];
            }
            h1[i] = silu(sum);
        }
        let mut h2 = [0.0f32; VAL_H2];
        for i in 0..VAL_H2 {
            let mut sum = b2[i];
            let row = &w2[i * VAL_H1..(i + 1) * VAL_H1];
            for j in 0..VAL_H1 {
                sum += row[j] * h1[j];
            }
            h2[i] = silu(sum);
        }
        let mut out = b3;
        for i in 0..VAL_H2 {
            out += w3[i] * h2[i];
        }
        out.tanh()
    }

    pub fn policy_logits(&self, state: &[f32; STATE_DIM], actions: &[[f32; ACTION_DIM]]) -> Vec<f32> {
        let mut o = STATE_DIM * VAL_H1 + VAL_H1 + VAL_H1 * VAL_H2 + VAL_H2 + VAL_H2 + 1;
        let wc = &self.w[o..o + STATE_DIM * POL_CTX]; o += STATE_DIM * POL_CTX;
        let bc = &self.w[o..o + POL_CTX]; o += POL_CTX;
        let wa = &self.w[o..o + ACTION_DIM * POL_ACT]; o += ACTION_DIM * POL_ACT;
        let ba = &self.w[o..o + POL_ACT]; o += POL_ACT;
        let wh = &self.w[o..o + (POL_CTX + POL_ACT) * POL_H]; o += (POL_CTX + POL_ACT) * POL_H;
        let bh = &self.w[o..o + POL_H]; o += POL_H;
        let wo = &self.w[o..o + POL_H]; o += POL_H;
        let bo = self.w[o];

        let mut ctx = [0.0f32; POL_CTX];
        for i in 0..POL_CTX {
            let mut sum = bc[i];
            let row = &wc[i * STATE_DIM..(i + 1) * STATE_DIM];
            for j in 0..STATE_DIM {
                sum += row[j] * state[j];
            }
            ctx[i] = silu(sum);
        }
        let mut ctx_proj = [0.0f32; POL_H];
        let stride = POL_CTX + POL_ACT;
        for i in 0..POL_H {
            let mut sum = bh[i];
            let row = &wh[i * stride..i * stride + POL_CTX];
            for j in 0..POL_CTX {
                sum += row[j] * ctx[j];
            }
            ctx_proj[i] = sum;
        }
        let mut logits = Vec::with_capacity(actions.len());
        for a in actions {
            let mut act = [0.0f32; POL_ACT];
            for i in 0..POL_ACT {
                let mut sum = ba[i];
                let row = &wa[i * ACTION_DIM..(i + 1) * ACTION_DIM];
                for j in 0..ACTION_DIM {
                    sum += row[j] * a[j];
                }
                act[i] = silu(sum);
            }
            let mut out = bo;
            for i in 0..POL_H {
                let mut sum = ctx_proj[i];
                let row = &wh[i * stride + POL_CTX..(i + 1) * stride];
                for j in 0..POL_ACT {
                    sum += row[j] * act[j];
                }
                out += wo[i] * silu(sum);
            }
            logits.push(out);
        }
        logits
    }
}

#[inline]
fn silu(x: f32) -> f32 {
    x / (1.0 + (-x).exp())
}

// IEEE-754 binary16 decode (zero dependencies, works identically on native & wasm32).
fn f16_to_f32(bits: u16) -> f32 {
    let sign = ((bits & 0x8000) as u32) << 16;
    let exp = ((bits >> 10) & 0x1f) as i32;
    let frac = (bits & 0x03ff) as u32;
    let fbits = if exp == 0 {
        if frac == 0 {
            sign
        } else {
            let mut m = frac;
            let mut e = -14i32;
            while (m & 0x0400) == 0 {
                m <<= 1;
                e -= 1;
            }
            m &= 0x03ff;
            sign | (((e + 127) as u32) << 23) | (m << 13)
        }
    } else if exp == 31 {
        sign | 0x7f80_0000 | (frac << 13)
    } else {
        sign | (((exp - 15 + 127) as u32) << 23) | (frac << 13)
    };
    f32::from_bits(fbits)
}

#[cfg(feature = "bot-eval")]
fn f32_to_f16(v: f32) -> u16 {
    let bits = v.to_bits();
    let sign = ((bits >> 16) & 0x8000) as u16;
    let exp = ((bits >> 23) & 0xff) as i32 - 127 + 15;
    let frac = bits & 0x007f_ffff;
    if exp <= 0 {
        if exp < -10 {
            return sign;
        }
        let m = (frac | 0x0080_0000) >> (1 - exp);
        return sign | ((m + 0x1000) >> 13) as u16;
    }
    if exp >= 31 {
        return sign | 0x7bff;
    }
    let rounded = frac + 0x1000;
    if (rounded & 0x0080_0000) != 0 {
        sign | (((exp + 1).min(30) as u16) << 10)
    } else {
        sign | ((exp as u16) << 10) | ((rounded >> 13) as u16)
    }
}

static EMBEDDED_BYTES: &[u8] = include_bytes!("master_weights.bin");

pub fn embedded() -> Option<&'static Model> {
    static MODEL: std::sync::OnceLock<Option<Model>> = std::sync::OnceLock::new();
    MODEL.get_or_init(|| Model::from_bytes(EMBEDDED_BYTES)).as_ref()
}

pub fn extract_state(v: &View) -> [f32; STATE_DIM] {
    let mut f = [0.0f32; STATE_DIM];
    let Some(me) = v.players.iter().find(|p| p.id == v.you) else {
        return f;
    };
    let team = me.team;
    let thresholds = v.team_win_scores.unwrap_or([v.win_score; 2]);
    let win_me = thresholds[team].max(1) as f32;
    let win_op = thresholds[1 - team].max(1) as f32;
    let mut scores = [0u32; 2];
    let mut enemy_hand = 0usize;
    let mut enemy_deck = 0usize;
    let mut enemy_cnt = 0usize;
    let mut mate_hand = 0usize;
    for p in &v.players {
        scores[p.team] += p.score;
        if p.team != team && !p.eliminated {
            enemy_hand += p.hand_count;
            enemy_deck += p.deck_count;
            enemy_cnt += 1;
        } else if p.team == team && p.id != v.you && !p.eliminated {
            mate_hand += p.hand_count;
        }
    }
    let assets: Vec<_> = v.assets.iter().filter(|c| c.controller == v.you).collect();
    let money = assets.iter().filter(|c| !c.exhausted).count() as f32 + me.step_resources as f32;
    let hand_limit = v
        .society_zones
        .iter()
        .find(|z| z.player_id == v.you)
        .map_or(7, |z| z.hand_limit);
    let my_emblems = v
        .attachments
        .iter()
        .filter(|a| {
            a.card.controller == v.you
                && a.card
                    .card_id
                    .as_deref()
                    .is_some_and(|id| card(id).subtypes.iter().any(|s| s == "徽章"))
        })
        .count();
    let ready_emblems = v
        .attachments
        .iter()
        .filter(|a| {
            a.card.controller == v.you
                && !a.card.exhausted
                && a.card
                    .card_id
                    .as_deref()
                    .is_some_and(|id| card(id).subtypes.iter().any(|s| s == "徽章"))
        })
        .count();
    let my_board = v
        .regions
        .iter()
        .flat_map(|r| &r.characters)
        .filter(|c| v.players.iter().any(|p| p.id == c.controller && p.team == team))
        .count();

    let enemy_assets = v
        .assets
        .iter()
        .filter(|c| v.players.iter().any(|p| p.id == c.controller && p.team != team))
        .count() as f32
        / enemy_cnt.max(1) as f32;
    let enemy_money = v
        .assets
        .iter()
        .filter(|c| !c.exhausted && v.players.iter().any(|p| p.id == c.controller && p.team != team))
        .count() as f32
        / enemy_cnt.max(1) as f32;

    f[0] = (v.turn as f32 / 12.0).min(2.0);
    match v.phase.as_str() {
        "start" => f[1] = 1.0,
        "action" => f[2] = 1.0,
        "confrontation" => f[3] = 1.0,
        _ => f[4] = 1.0,
    }
    f[5] = f32::from(team == v.first_team);
    f[6] = f32::from(team == v.active_team);
    f[7] = f32::from(v.players.len() > 2);
    f[8] = (v.stack.len() as f32 / 4.0).min(2.0);
    f[9] = (v.world_deck_count as f32 / 20.0).min(2.0);

    f[10] = scores[team] as f32 / win_me;
    f[11] = scores[1 - team] as f32 / win_op;
    f[12] = f[10] - f[11];
    f[13] = (assets.len() as f32 / 8.0).min(2.0);
    f[14] = (money / 8.0).min(2.0);
    f[15] = (v.hand.len() as f32 / 7.0).min(2.0);
    f[16] = (hand_limit.saturating_sub(v.hand.len()) as f32 / 7.0).min(2.0);
    f[17] = (me.deck_count as f32 / 40.0).min(1.5);
    f[18] = (my_emblems as f32 / 3.0).min(2.0);
    f[19] = (ready_emblems as f32 / 3.0).min(2.0);
    f[20] = if enemy_cnt > 0 {
        (enemy_hand as f32 / enemy_cnt as f32) / 7.0
    } else {
        0.0
    };
    f[21] = if enemy_cnt > 0 {
        (enemy_deck as f32 / enemy_cnt as f32) / 40.0
    } else {
        0.0
    };
    f[22] = (mate_hand as f32 / 7.0).min(2.0);
    f[23] = (my_board as f32 / 8.0).min(2.0);
    f[24] = (enemy_assets / 8.0).min(2.0);
    f[25] = (enemy_money / 8.0).min(2.0);

    let mut idx = 26;
    for r in v.regions.iter().filter(|r| !r.card_id.is_empty()).take(4) {
        let thr = r.threshold.max(1) as f32;
        let my_c = r
            .characters
            .iter()
            .filter(|c| v.players.iter().any(|p| p.id == c.controller && p.team == team))
            .count() as f32;
        let op_c = r
            .characters
            .iter()
            .filter(|c| v.players.iter().any(|p| p.id == c.controller && p.team != team))
            .count() as f32;
        f[idx] = r.points as f32 / 4.0;
        f[idx + 1] = thr / 6.0;
        f[idx + 2] = (r.influence[team] as f32 / thr).min(2.0);
        f[idx + 3] = (r.influence[1 - team] as f32 / thr).min(2.0);
        f[idx + 4] = ((r.icons_by_team[team].investigation as f32
            - r.icons_by_team[1 - team].investigation as f32)
            / 4.0)
            .clamp(-2.0, 2.0);
        f[idx + 5] = ((r.icons_by_team[team].combat as f32
            - r.icons_by_team[1 - team].combat as f32)
            / 4.0)
            .clamp(-2.0, 2.0);
        f[idx + 6] = ((r.icons_by_team[team].influence as f32
            - r.icons_by_team[1 - team].influence as f32)
            / 4.0)
            .clamp(-2.0, 2.0);
        f[idx + 7] = ((my_c - op_c) / 4.0).clamp(-2.0, 2.0);
        idx += 8;
    }
    f
}

fn find_card<'a>(v: &'a View, id: &str) -> Option<&'a CardView> {
    v.hand
        .iter()
        .chain(v.regions.iter().flat_map(|r| &r.characters))
        .chain(v.attachments.iter().map(|a| &a.card))
        .chain(&v.graveyard)
        .chain(&v.assets)
        .find(|c| c.instance_id == id)
}

pub fn extract_action(v: &View, a: &Action, rule_score: i32) -> [f32; ACTION_DIM] {
    let mut f = [0.0f32; ACTION_DIM];
    match a.kind.as_str() {
        "pass" => f[0] = 1.0,
        "asset" => f[1] = 1.0,
        "deploy" => f[2] = 1.0,
        "conceal" => f[3] = 1.0,
        "reveal" => f[4] = 1.0,
        "play" => f[5] = 1.0,
        "activate" => f[6] = 1.0,
        "privilege" => f[7] = 1.0,
        _ => {}
    }
    f[8] = (rule_score as f32 / 50.0).clamp(-3.0, 3.0);
    let me = v.players.iter().find(|p| p.id == v.you);
    let team = me.map_or(0, |p| p.team);
    let money = v
        .assets
        .iter()
        .filter(|c| c.controller == v.you && !c.exhausted)
        .count() as f32
        + me.map_or(0.0, |p| p.step_resources as f32);

    let card_view = a.card_id.as_deref().and_then(|id| find_card(v, id));
    let def: Option<&CardDefinition> = card_view.and_then(|c| c.card_id.as_deref().map(card));
    let cost = if a.kind == "conceal" {
        1.0
    } else if a.kind == "asset" || a.kind == "pass" {
        0.0
    } else {
        card_view
            .and_then(|c| c.effective_cost.or(c.cost))
            .or_else(|| def.map(|d| d.cost))
            .unwrap_or(0) as f32
    };
    f[9] = (cost / 6.0).min(2.0);
    if let Some(d) = def {
        f[10] = f32::from(d.kind == "character");
        f[11] = f32::from(d.kind == "spell");
        f[12] = f32::from(d.kind == "attachment");
        f[13] = f32::from(d.subtypes.iter().any(|s| s == "徽章"));
        let icons = if team == v.first_team {
            d.permanent_icons.add(d.temporary_icons)
        } else {
            d.permanent_icons
        };
        f[14] = icons.investigation as f32 / 3.0;
        f[15] = icons.combat as f32 / 3.0;
        f[16] = icons.influence as f32 / 3.0;
    }
    f[17] = ((money - cost) / 8.0).clamp(-1.0, 2.0);
    let r_idx = a.region.or_else(|| card_view.and_then(|c| c.region)).or_else(|| {
        a.target_id
            .as_deref()
            .and_then(|id| id.strip_prefix("region:"))
            .and_then(|s| s.parse().ok())
    });
    if let Some(r) = r_idx.and_then(|i| v.regions.get(i)) {
        let thr = r.threshold.max(1) as f32;
        f[18] = r.points as f32 / 4.0;
        f[19] = (r.influence[team] as f32 / thr).min(2.0);
        f[20] = (r.influence[1 - team] as f32 / thr).min(2.0);
        f[21] = ((r.icons_by_team[team].combat as f32
            - r.icons_by_team[1 - team].combat as f32)
            / 4.0)
            .clamp(-2.0, 2.0);
        f[22] = f32::from(r.characters.iter().any(|c| {
            c.controller != v.you
                && v.players
                    .iter()
                    .any(|p| p.id == c.controller && p.team == team)
        }));
    }
    f[23] = f32::from(!v.stack.is_empty());
    f
}

#[cfg(feature = "bot-eval")]
pub mod train {
    use super::*;

    pub struct Sample {
        pub state: [f32; STATE_DIM],
        pub actions: Vec<[f32; ACTION_DIM]>,
        pub target_probs: Vec<f32>,
        pub target_value: f32,
    }

    pub struct TrainReport {
        pub value_mse: f32,
        pub policy_ce: f32,
    }

    #[inline]
    fn dsilu(x: f32) -> f32 {
        let s = 1.0 / (1.0 + (-x).exp());
        s * (1.0 + x * (1.0 - s))
    }

    pub fn fit(
        model: &mut Model,
        samples: &[Sample],
        epochs: usize,
        lr: f32,
        batch_size: usize,
        seed: u64,
    ) -> TrainReport {
        let n = model.w.len();
        let mut m = vec![0.0f32; n];
        let mut v = vec![0.0f32; n];
        let mut grad = vec![0.0f32; n];
        let mut order: Vec<usize> = (0..samples.len()).collect();
        let mut rng = crate::bot::Rng(seed);
        let mut step_t = 0i32;
        let wd = 1e-4f32;
        let mut last_vmse = 0.0f32;
        let mut last_pce = 0.0f32;

        for ep in 0..epochs {
            rng.shuffle(&mut order);
            let cos = 0.5 * (1.0 + (std::f32::consts::PI * ep as f32 / epochs.max(1) as f32).cos());
            let cur_lr = lr * (0.1 + 0.9 * cos);
            let mut ep_vmse = 0.0f64;
            let mut ep_pce = 0.0f64;
            let mut ep_pcnt = 0usize;

            for chunk in order.chunks(batch_size.max(1)) {
                grad.fill(0.0);
                let inv_b = 1.0 / chunk.len() as f32;
                for &idx in chunk {
                    let s = &samples[idx];
                    let (vmse, pce, has_pol) = accum_sample(model, s, &mut grad);
                    ep_vmse += vmse as f64;
                    if has_pol {
                        ep_pce += pce as f64;
                        ep_pcnt += 1;
                    }
                }
                step_t += 1;
                let b1 = 0.9f32;
                let b2 = 0.999f32;
                let bc1 = 1.0 - b1.powi(step_t);
                let bc2 = 1.0 - b2.powi(step_t);
                for i in 0..n {
                    let g = (grad[i] * inv_b).clamp(-5.0, 5.0);
                    m[i] = b1 * m[i] + (1.0 - b1) * g;
                    v[i] = b2 * v[i] + (1.0 - b2) * g * g;
                    let mh = m[i] / bc1;
                    let vh = v[i] / bc2;
                    model.w[i] -= cur_lr * (mh / (vh.sqrt() + 1e-8) + wd * model.w[i]);
                }
            }
            last_vmse = (ep_vmse / samples.len().max(1) as f64) as f32;
            last_pce = (ep_pce / ep_pcnt.max(1) as f64) as f32;
        }
        TrainReport {
            value_mse: last_vmse,
            policy_ce: last_pce,
        }
    }

    fn accum_sample(model: &Model, s: &Sample, grad: &mut [f32]) -> (f32, f32, bool) {
        // ---- Value head forward + backward ----
        let o_w1 = 0;
        let o_b1 = o_w1 + STATE_DIM * VAL_H1;
        let o_w2 = o_b1 + VAL_H1;
        let o_b2 = o_w2 + VAL_H1 * VAL_H2;
        let o_w3 = o_b2 + VAL_H2;
        let o_b3 = o_w3 + VAL_H2;

        let mut z1 = [0.0f32; VAL_H1];
        let mut h1 = [0.0f32; VAL_H1];
        for i in 0..VAL_H1 {
            let mut sum = model.w[o_b1 + i];
            let base = o_w1 + i * STATE_DIM;
            for j in 0..STATE_DIM {
                sum += model.w[base + j] * s.state[j];
            }
            z1[i] = sum;
            h1[i] = silu(sum);
        }
        let mut z2 = [0.0f32; VAL_H2];
        let mut h2 = [0.0f32; VAL_H2];
        for i in 0..VAL_H2 {
            let mut sum = model.w[o_b2 + i];
            let base = o_w2 + i * VAL_H1;
            for j in 0..VAL_H1 {
                sum += model.w[base + j] * h1[j];
            }
            z2[i] = sum;
            h2[i] = silu(sum);
        }
        let mut raw_v = model.w[o_b3];
        for i in 0..VAL_H2 {
            raw_v += model.w[o_w3 + i] * h2[i];
        }
        let pred = raw_v.tanh();
        let diff = pred - s.target_value;
        let vmse = diff * diff;
        let d_raw = 2.0 * diff * (1.0 - pred * pred);
        grad[o_b3] += d_raw;
        let mut dh1 = [0.0f32; VAL_H1];
        for i in 0..VAL_H2 {
            grad[o_w3 + i] += d_raw * h2[i];
            let dz2 = d_raw * model.w[o_w3 + i] * dsilu(z2[i]);
            grad[o_b2 + i] += dz2;
            let base = o_w2 + i * VAL_H1;
            for j in 0..VAL_H1 {
                grad[base + j] += dz2 * h1[j];
                dh1[j] += dz2 * model.w[base + j];
            }
        }
        for i in 0..VAL_H1 {
            let dz1 = dh1[i] * dsilu(z1[i]);
            grad[o_b1 + i] += dz1;
            let base = o_w1 + i * STATE_DIM;
            for j in 0..STATE_DIM {
                grad[base + j] += dz1 * s.state[j];
            }
        }

        // ---- Policy head forward + backward ----
        if s.actions.len() < 2 {
            return (vmse, 0.0, false);
        }
        let o_wc = o_b3 + 1;
        let o_bc = o_wc + STATE_DIM * POL_CTX;
        let o_wa = o_bc + POL_CTX;
        let o_ba = o_wa + ACTION_DIM * POL_ACT;
        let o_wh = o_ba + POL_ACT;
        let o_bh = o_wh + (POL_CTX + POL_ACT) * POL_H;
        let o_wo = o_bh + POL_H;
        let o_bo = o_wo + POL_H;
        let stride = POL_CTX + POL_ACT;

        let mut zc = [0.0f32; POL_CTX];
        let mut ctx = [0.0f32; POL_CTX];
        for i in 0..POL_CTX {
            let mut sum = model.w[o_bc + i];
            let base = o_wc + i * STATE_DIM;
            for j in 0..STATE_DIM {
                sum += model.w[base + j] * s.state[j];
            }
            zc[i] = sum;
            ctx[i] = silu(sum);
        }

        let k = s.actions.len();
        let mut za_all = Vec::with_capacity(k);
        let mut act_all = Vec::with_capacity(k);
        let mut zh_all = Vec::with_capacity(k);
        let mut hh_all = Vec::with_capacity(k);
        let mut logits = Vec::with_capacity(k);
        for a in &s.actions {
            let mut za = [0.0f32; POL_ACT];
            let mut act = [0.0f32; POL_ACT];
            for i in 0..POL_ACT {
                let mut sum = model.w[o_ba + i];
                let base = o_wa + i * ACTION_DIM;
                for j in 0..ACTION_DIM {
                    sum += model.w[base + j] * a[j];
                }
                za[i] = sum;
                act[i] = silu(sum);
            }
            let mut zh = [0.0f32; POL_H];
            let mut hh = [0.0f32; POL_H];
            let mut out = model.w[o_bo];
            for i in 0..POL_H {
                let mut sum = model.w[o_bh + i];
                let row = o_wh + i * stride;
                for j in 0..POL_CTX {
                    sum += model.w[row + j] * ctx[j];
                }
                for j in 0..POL_ACT {
                    sum += model.w[row + POL_CTX + j] * act[j];
                }
                zh[i] = sum;
                hh[i] = silu(sum);
                out += model.w[o_wo + i] * hh[i];
            }
            za_all.push(za);
            act_all.push(act);
            zh_all.push(zh);
            hh_all.push(hh);
            logits.push(out);
        }
        let max_l = logits.iter().copied().fold(f32::NEG_INFINITY, f32::max);
        let exps: Vec<f32> = logits.iter().map(|&l| (l - max_l).exp()).collect();
        let sum_e: f32 = exps.iter().sum();
        let mut pce = 0.0f32;
        let mut dctx = [0.0f32; POL_CTX];
        for idx in 0..k {
            let prob = exps[idx] / sum_e;
            let tgt = s.target_probs[idx];
            if tgt > 0.0 {
                pce -= tgt * prob.max(1e-7).ln();
            }
            let dl = prob - tgt;
            grad[o_bo] += dl;
            let mut dact = [0.0f32; POL_ACT];
            for i in 0..POL_H {
                grad[o_wo + i] += dl * hh_all[idx][i];
                let dzh = dl * model.w[o_wo + i] * dsilu(zh_all[idx][i]);
                grad[o_bh + i] += dzh;
                let row = o_wh + i * stride;
                for j in 0..POL_CTX {
                    grad[row + j] += dzh * ctx[j];
                    dctx[j] += dzh * model.w[row + j];
                }
                for j in 0..POL_ACT {
                    grad[row + POL_CTX + j] += dzh * act_all[idx][j];
                    dact[j] += dzh * model.w[row + POL_CTX + j];
                }
            }
            for i in 0..POL_ACT {
                let dza = dact[i] * dsilu(za_all[idx][i]);
                grad[o_ba + i] += dza;
                let base = o_wa + i * ACTION_DIM;
                for j in 0..ACTION_DIM {
                    grad[base + j] += dza * s.actions[idx][j];
                }
            }
        }
        for i in 0..POL_CTX {
            let dzc = dctx[i] * dsilu(zc[i]);
            grad[o_bc + i] += dzc;
            let base = o_wc + i * STATE_DIM;
            for j in 0..STATE_DIM {
                grad[base + j] += dzc * s.state[j];
            }
        }
        (vmse, pce, true)
    }
}
