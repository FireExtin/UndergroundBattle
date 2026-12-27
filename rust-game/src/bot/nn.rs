//! Large pure-Rust Card-Embedding + Value/Policy MLP v4 (`HWN4`, ~344 KiB f16) for Master bot.
//! Reads `&View` + public catalog only (strictly zero cheating). Zero external runtime dependencies.
use crate::{
    catalog::{card, catalog, CardDefinition},
    model::{Action, CardView, View},
};
use std::{collections::HashMap, sync::OnceLock};

pub const MAX_CARDS: usize = 1024;
pub const EMB_DIM: usize = 16;
pub const TAG_DIM: usize = 16;
pub const COLOR_DIM: usize = 8;
pub const STACK_SUMMARY_DIM: usize = 8;
pub const STATE_BASE: usize = 58 + TAG_DIM + 12 + TAG_DIM + 2 * COLOR_DIM + STACK_SUMMARY_DIM; // 126
pub const STATE_DIM: usize = STATE_BASE + 3 * EMB_DIM; // 174
pub const ACTION_BASE: usize = 24 + TAG_DIM + 6; // 46
pub const ACTION_DIM: usize = ACTION_BASE + 2 * EMB_DIM; // 78

pub const VAL_H1: usize = 256;
pub const VAL_H2: usize = 128;
pub const POL_CTX: usize = 160;
pub const POL_ACT: usize = 160;
pub const POL_H: usize = 128;

pub const VAL_WEIGHTS: usize =
    STATE_DIM * VAL_H1 + VAL_H1 + VAL_H1 * VAL_H2 + VAL_H2 + VAL_H2 + 1;
pub const POL_WEIGHTS: usize = STATE_DIM * POL_CTX
    + POL_CTX
    + ACTION_DIM * POL_ACT
    + POL_ACT
    + (POL_CTX + POL_ACT) * POL_H
    + POL_H
    + POL_H
    + 1;
pub const EMB_OFFSET: usize = VAL_WEIGHTS + POL_WEIGHTS;
pub const WEIGHT_COUNT: usize = EMB_OFFSET + MAX_CARDS * EMB_DIM;

const MAGIC: &[u8; 4] = b"HWN4";
const SLOT_MANIFEST: &str = include_str!("../../data/nn-card-slots.json");

#[derive(Clone)]
pub struct StateInput {
    pub base: [f32; STATE_BASE],
    pub hand_ids: Vec<u16>,
    pub my_board_ids: Vec<u16>,
    pub op_board_ids: Vec<u16>,
}

#[derive(Clone)]
pub struct ActionInput {
    pub base: [f32; ACTION_BASE],
    pub card_id: Option<u16>,
    pub target_id: Option<u16>,
}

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
        let mut fill = |off: usize, len: usize, scale: f32| {
            for x in &mut w[off..off + len] {
                let u = ((rng.next() >> 11) as f64) / ((1u64 << 53) as f64);
                *x = ((u as f32) * 2.0 - 1.0) * scale;
            }
        };
        let he = |fan: usize| (2.0 / fan.max(1) as f32).sqrt() * 0.5;
        let mut o = 0;
        fill(o, STATE_DIM * VAL_H1, he(STATE_DIM)); o += STATE_DIM * VAL_H1 + VAL_H1;
        fill(o, VAL_H1 * VAL_H2, he(VAL_H1)); o += VAL_H1 * VAL_H2 + VAL_H2;
        fill(o, VAL_H2, he(VAL_H2)); o += VAL_H2 + 1;
        fill(o, STATE_DIM * POL_CTX, he(STATE_DIM)); o += STATE_DIM * POL_CTX + POL_CTX;
        fill(o, ACTION_DIM * POL_ACT, he(ACTION_DIM)); o += ACTION_DIM * POL_ACT + POL_ACT;
        fill(o, (POL_CTX + POL_ACT) * POL_H, he(POL_CTX + POL_ACT)); o += (POL_CTX + POL_ACT) * POL_H + POL_H;
        fill(o, POL_H, he(POL_H));
        // Small symmetric init for learned card embeddings.
        fill(EMB_OFFSET, MAX_CARDS * EMB_DIM, 0.15);
        Self { w }
    }

    #[inline]
    fn emb(&self, id: u16) -> &[f32] {
        let off = EMB_OFFSET + id as usize * EMB_DIM;
        &self.w[off..off + EMB_DIM]
    }

    fn materialize_state(&self, inp: &StateInput) -> [f32; STATE_DIM] {
        let mut out = [0.0f32; STATE_DIM];
        out[..STATE_BASE].copy_from_slice(&inp.base);
        let mut pool = |dst_off: usize, ids: &[u16]| {
            if ids.is_empty() {
                return;
            }
            let inv = 1.0 / ids.len() as f32;
            for &id in ids {
                let e = self.emb(id);
                for k in 0..EMB_DIM {
                    out[dst_off + k] += e[k] * inv;
                }
            }
        };
        pool(STATE_BASE, &inp.hand_ids);
        pool(STATE_BASE + EMB_DIM, &inp.my_board_ids);
        pool(STATE_BASE + 2 * EMB_DIM, &inp.op_board_ids);
        out
    }

    fn materialize_action(&self, inp: &ActionInput) -> [f32; ACTION_DIM] {
        let mut out = [0.0f32; ACTION_DIM];
        out[..ACTION_BASE].copy_from_slice(&inp.base);
        if let Some(id) = inp.card_id {
            out[ACTION_BASE..ACTION_BASE + EMB_DIM].copy_from_slice(self.emb(id));
        }
        if let Some(id) = inp.target_id {
            out[ACTION_BASE + EMB_DIM..ACTION_BASE + 2 * EMB_DIM].copy_from_slice(self.emb(id));
        }
        out
    }

    pub fn value(&self, state_inp: &StateInput) -> f32 {
        let state = self.materialize_state(state_inp);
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

    pub fn policy_logits(&self, state_inp: &StateInput, action_inps: &[ActionInput]) -> Vec<f32> {
        let state = self.materialize_state(state_inp);
        let mut o = VAL_WEIGHTS;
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
        let mut logits = Vec::with_capacity(action_inps.len());
        for ainp in action_inps {
            let a = self.materialize_action(ainp);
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
static EMBEDDED_TEAMS_BYTES: &[u8] = include_bytes!("master_weights_teams.bin");

pub fn embedded() -> Option<&'static Model> {
    static MODEL: OnceLock<Option<Model>> = OnceLock::new();
    MODEL.get_or_init(|| Model::from_bytes(EMBEDDED_BYTES)).as_ref()
}

pub fn embedded_teams() -> Option<&'static Model> {
    static MODEL: OnceLock<Option<Model>> = OnceLock::new();
    MODEL.get_or_init(|| Model::from_bytes(EMBEDDED_TEAMS_BYTES)).as_ref()
}

pub fn embedded_for_mode(teams: bool) -> Option<&'static Model> {
    if teams { embedded_teams().or_else(embedded) } else { embedded() }
}

fn card_slot(id: &str) -> Option<u16> {
    #[derive(serde::Deserialize)]
    struct Manifest<'a> {
        #[serde(borrow)]
        slots: HashMap<&'a str, u16>,
    }

    static SLOTS: OnceLock<HashMap<&'static str, u16>> = OnceLock::new();
    SLOTS
        .get_or_init(|| serde_json::from_str::<Manifest<'_>>(SLOT_MANIFEST).unwrap().slots)
        .get(id)
        .copied()
}

fn compute_tags(d: &CardDefinition) -> [f32; TAG_DIM] {
    let t = d.text.as_str();
    let has = |keys: &[&str]| keys.iter().any(|k| t.contains(k));
    let sub = |keys: &[&str]| d.subtypes.iter().any(|s| keys.iter().any(|k| s.contains(k)));
    [
        f32::from(has(&["快速", "响应"])),
        f32::from(has(&["终止", "无效", "取消", "防止"])),
        f32::from(has(&["消灭", "伤害", "创伤", "牺牲"])),
        f32::from(has(&["抽", "检视", "检索", "预测", "搜寻"])),
        f32::from(has(&["弃", "碾磨"])),
        f32::from(has(&["暗藏", "翻面", "隐蔽", "背面"])),
        f32::from(has(&["移动", "压制", "横置", "锁定", "冻结"])),
        f32::from(has(&["护盾", "屏障", "保护", "免疫", "不能成为"])),
        f32::from(has(&["势力标志", "得分", "阈值", "名望", "对抗"])),
        f32::from(has(&["费用减少", "资产", "重置", "免费", "额外"])),
        f32::from(sub(&["徽章"])),
        f32::from(d.unique),
        f32::from(has(&["进场触发", "进场时"])),
        f32::from(has(&["离场", "死亡", "被消灭"])),
        f32::from(d.kind == "attachment" || has(&["持续", "结附"])),
        f32::from(sub(&["吸血鬼", "邪教徒", "猎人", "异类", "异域"]) || has(&["吸血鬼", "邪教徒", "猎人", "异类", "秘社"])),
    ]
}

fn card_tags(id: &str) -> &'static [f32; TAG_DIM] {
    static TABLE: OnceLock<HashMap<&'static str, [f32; TAG_DIM]>> = OnceLock::new();
    static ZERO: [f32; TAG_DIM] = [0.0; TAG_DIM];
    TABLE
        .get_or_init(|| {
            catalog()
                .cards
                .iter()
                .map(|c| (c.id.as_str(), compute_tags(c)))
                .collect()
        })
        .get(id)
        .unwrap_or(&ZERO)
}

pub fn extract_state(v: &View) -> StateInput {
    let mut f = [0.0f32; STATE_BASE];
    let mut hand_ids = Vec::with_capacity(v.hand.len());
    let mut my_board_ids = Vec::new();
    let mut op_board_ids = Vec::new();
    let Some(me) = v.players.iter().find(|p| p.id == v.you) else {
        return StateInput { base: f, hand_ids, my_board_ids, op_board_ids };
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
    let is_my_team = |pid: &str| v.players.iter().any(|p| p.id == pid && p.team == team);
    let is_enemy = |pid: &str| v.players.iter().any(|p| p.id == pid && p.team != team);

    let mut my_emblems = 0usize;
    let mut ready_emblems = 0usize;
    for a in &v.attachments {
        if let Some(cid) = a.card.card_id.as_deref() {
            if let Some(slot) = card_slot(cid) {
                if is_my_team(&a.card.controller) {
                    my_board_ids.push(slot);
                } else if is_enemy(&a.card.controller) {
                    op_board_ids.push(slot);
                }
            }
            if a.card.controller == v.you && card(cid).subtypes.iter().any(|s| s == "徽章") {
                my_emblems += 1;
                if !a.card.exhausted {
                    ready_emblems += 1;
                }
            }
        }
    }

    let mut my_board = 0usize;
    let mut my_hp = 0.0f32;
    let mut op_hp = 0.0f32;
    let mut my_hidden = 0.0f32;
    let mut op_hidden = 0.0f32;
    let mut my_icons = 0.0f32;
    let mut op_icons = 0.0f32;
    for r in &v.regions {
        my_icons += (r.icons_by_team[team].investigation
            + r.icons_by_team[team].combat
            + r.icons_by_team[team].influence) as f32;
        op_icons += (r.icons_by_team[1 - team].investigation
            + r.icons_by_team[1 - team].combat
            + r.icons_by_team[1 - team].influence) as f32;
        for c in &r.characters {
            let hp = c.defense.unwrap_or(1).saturating_sub(c.damage.unwrap_or(0)) as f32;
            if is_my_team(&c.controller) {
                my_board += 1;
                if c.face_down {
                    my_hidden += 1.0;
                } else {
                    my_hp += hp;
                    if let Some(slot) = c.card_id.as_deref().and_then(card_slot) {
                        my_board_ids.push(slot);
                    }
                }
            } else if is_enemy(&c.controller) {
                if c.face_down {
                    op_hidden += 1.0;
                } else {
                    op_hp += hp;
                    if let Some(slot) = c.card_id.as_deref().and_then(card_slot) {
                        op_board_ids.push(slot);
                    }
                }
            }
        }
    }
    for sz in &v.society_zones {
        if let Some(sc) = &sz.card {
            if let Some(slot) = sc.card_id.as_deref().and_then(card_slot) {
                if is_my_team(&sz.player_id) {
                    my_board_ids.push(slot);
                } else if is_enemy(&sz.player_id) {
                    op_board_ids.push(slot);
                }
            }
        }
    }

    let enemy_assets = v.assets.iter().filter(|c| is_enemy(&c.controller)).count() as f32
        / enemy_cnt.max(1) as f32;
    let enemy_money = v
        .assets
        .iter()
        .filter(|c| !c.exhausted && is_enemy(&c.controller))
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
        let my_c = r.characters.iter().filter(|c| is_my_team(&c.controller)).count() as f32;
        let op_c = r.characters.iter().filter(|c| is_enemy(&c.controller)).count() as f32;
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

    for c in &v.hand {
        if let Some(cid) = c.card_id.as_deref() {
            let tags = card_tags(cid);
            for t in 0..TAG_DIM {
                f[58 + t] += tags[t];
            }
            if let Some(slot) = card_slot(cid) {
                hand_ids.push(slot);
            }
        }
    }
    for t in 0..TAG_DIM {
        f[58 + t] = (f[58 + t] / 3.0).min(2.0);
    }

    let my_gy = v.graveyard.iter().filter(|c| is_my_team(&c.owner)).count() as f32;
    let op_gy = v.graveyard.iter().filter(|c| is_enemy(&c.owner)).count() as f32;
    f[74] = (my_hp / 16.0).min(2.0);
    f[75] = (op_hp / 16.0).min(2.0);
    f[76] = (my_hidden / 4.0).min(2.0);
    f[77] = (op_hidden / 4.0).min(2.0);
    f[78] = (my_gy / 12.0).min(2.0);
    f[79] = (op_gy / 12.0).min(2.0);

    if let Some(top) = v.stack.last() {
        f[80] = f32::from(is_enemy(&top.controller));
        if let Some(cid) = top.card_id.as_deref() {
            let tags = card_tags(cid);
            f[81] = tags[2];
            f[82] = tags[1];
            f[83] = tags[8];
        }
    }
    f[84] = (my_icons / 16.0).min(2.0);
    f[85] = (op_icons / 16.0).min(2.0);

    // Block 1 (86..102): Own remaining deck key-tag ratios (strictly from v.your_deck minus own seen cards).
    if let Some(deck) = &v.your_deck {
        let mut seen: HashMap<&str, usize> = HashMap::new();
        for c in v.hand.iter().chain(&v.assets).chain(&v.graveyard).chain(&v.score_cards)
            .chain(v.regions.iter().flat_map(|r| &r.characters))
            .chain(v.attachments.iter().map(|a| &a.card))
        {
            if c.owner == v.you {
                if let Some(id) = c.card_id.as_deref() {
                    *seen.entry(id).or_insert(0) += 1;
                }
            }
        }
        let mut rem_total = 0usize;
        let mut rem_tags = [0.0f32; TAG_DIM];
        for entry in &deck.cards {
            let used = seen.get(entry.card_id.as_str()).copied().unwrap_or(0);
            let rem = entry.count.saturating_sub(used);
            if rem > 0 {
                rem_total += rem;
                let tags = card_tags(&entry.card_id);
                let w = rem as f32;
                for t in 0..TAG_DIM {
                    rem_tags[t] += tags[t] * w;
                }
            }
        }
        if rem_total > 0 {
            let inv = 1.0 / rem_total as f32;
            for t in 0..TAG_DIM {
                f[86 + t] = rem_tags[t] * inv;
            }
        }
    }

    // Block 2 (102..118): Public color/faction distribution (8 mine + 8 enemy) to infer archetype.
    let color_idx = |c: &str| match c.trim().trim_end_matches('色') {
        "红" => Some(0),
        "黑" => Some(1),
        "蓝" => Some(2),
        "灰" => Some(3),
        "黄" => Some(4),
        "绿" => Some(5),
        "白" => Some(6),
        "紫" => Some(7),
        _ => None,
    };
    let mut add_pub = |cv: &CardView, off: usize| {
        if let Some(col) = cv.color.as_deref().and_then(color_idx) {
            f[off + col] += 1.0;
        }
    };
    let mut pub_mine_n = 0.0f32;
    let mut pub_op_n = 0.0f32;
    for cv in v.assets.iter().chain(&v.graveyard).chain(v.attachments.iter().map(|a| &a.card)).chain(v.regions.iter().flat_map(|r| r.characters.iter().filter(|c| !c.face_down))) {
        if is_my_team(&cv.owner) || is_my_team(&cv.controller) {
            add_pub(cv, 102);
            pub_mine_n += 1.0;
        } else if is_enemy(&cv.owner) || is_enemy(&cv.controller) {
            add_pub(cv, 110);
            pub_op_n += 1.0;
        }
    }
    if pub_mine_n > 0.0 {
        for c in 0..COLOR_DIM { f[102 + c] /= pub_mine_n; }
    }
    if pub_op_n > 0.0 {
        for c in 0..COLOR_DIM { f[110 + c] /= pub_op_n; }
    }

    // Block 3 (118..126): Full-stack threat summary across ALL layers of v.stack.
    let stack_len = v.stack.len();
    if stack_len > 0 {
        let mut enemy_layers = 0.0f32;
        let mut removal = 0.0f32;
        let mut counter = 0.0f32;
        let mut score_eff = 0.0f32;
        let mut draw_eff = 0.0f32;
        let mut control = 0.0f32;
        let mut targeting_us = 0.0f32;
        for se in &v.stack {
            let from_enemy = is_enemy(&se.controller);
            if from_enemy { enemy_layers += 1.0; }
            if let Some(cid) = se.card_id.as_deref() {
                let tags = card_tags(cid);
                let sign = if from_enemy { 1.0 } else { -0.5 };
                removal += sign * tags[2];
                counter += sign * tags[1];
                score_eff += sign * tags[8];
                draw_eff += sign * tags[3];
                control += sign * tags[6];
            }
            if from_enemy && se.target_summaries.iter().any(|t| t.valid && t.owner.as_deref().is_some_and(is_my_team)) {
                targeting_us += 1.0;
            }
        }
        f[118] = (stack_len as f32 / 4.0).min(2.0);
        f[119] = enemy_layers / stack_len as f32;
        f[120] = removal.clamp(-2.0, 2.0);
        f[121] = counter.clamp(-2.0, 2.0);
        f[122] = score_eff.clamp(-2.0, 2.0);
        f[123] = draw_eff.clamp(-2.0, 2.0);
        f[124] = control.clamp(-2.0, 2.0);
        f[125] = (targeting_us / 2.0).min(2.0);
    }

    StateInput { base: f, hand_ids, my_board_ids, op_board_ids }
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

pub fn extract_action(v: &View, a: &Action, rule_score: i32) -> ActionInput {
    let mut f = [0.0f32; ACTION_BASE];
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
    let card_emb = def.and_then(|d| card_slot(&d.id));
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
        let tags = card_tags(&d.id);
        f[24..24 + TAG_DIM].copy_from_slice(tags);
        f[40] = d.defense.unwrap_or(0) as f32 / 5.0;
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
    if let Some(cv) = card_view {
        f[41] = f32::from(cv.face_down);
    }
    let mut target_emb = None;
    if let Some(tid) = a.target_id.as_deref() {
        if let Some(tv) = find_card(v, tid) {
            f[42] = f32::from(v.players.iter().any(|p| p.id == tv.controller && p.team != team));
            f[43] = tv.defense.unwrap_or(0).saturating_sub(tv.damage.unwrap_or(0)) as f32 / 5.0;
            if let Some(tcid) = tv.card_id.as_deref() {
                target_emb = card_slot(tcid);
                let td = card(tcid);
                let ti = td.permanent_icons;
                f[44] = (ti.investigation + ti.combat + ti.influence) as f32 / 6.0;
                f[45] = f32::from(td.unique || td.kind == "attachment");
            }
        } else if let Some(se) = v.stack.iter().find(|s| s.id == tid) {
            f[42] = f32::from(v.players.iter().any(|p| p.id == se.controller && p.team != team));
            target_emb = se.card_id.as_deref().and_then(card_slot);
        }
    }
    ActionInput { base: f, card_id: card_emb, target_id: target_emb }
}

#[cfg(feature = "bot-eval")]
pub mod train {
    use super::*;
    use std::thread;

    pub struct Sample {
        pub state: StateInput,
        pub actions: Vec<ActionInput>,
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
        let mut order: Vec<usize> = (0..samples.len()).collect();
        let mut rng = crate::bot::Rng(seed);
        let mut step_t = 0i32;
        let wd = 5e-4f32;
        let mut last_vmse = 0.0f32;
        let mut last_pce = 0.0f32;
        let workers = 16usize;

        for ep in 0..epochs {
            rng.shuffle(&mut order);
            let cos = 0.5 * (1.0 + (std::f32::consts::PI * ep as f32 / epochs.max(1) as f32).cos());
            let cur_lr = lr * (0.1 + 0.9 * cos);
            let mut ep_vmse = 0.0f64;
            let mut ep_pce = 0.0f64;
            let mut ep_pcnt = 0usize;

            for chunk in order.chunks(batch_size.max(1)) {
                let sub_size = chunk.len().div_ceil(workers);
                let (grad, vmse_sum, pce_sum, pcnt_sum) = thread::scope(|scope| {
                    let mut handles = Vec::new();
                    let mref: &Model = model;
                    for sub in chunk.chunks(sub_size) {
                        handles.push(scope.spawn(move || {
                            let mut g = vec![0.0f32; n];
                            let mut vm = 0.0f64;
                            let mut pc = 0.0f64;
                            let mut pn = 0usize;
                            for &idx in sub {
                                let (a, b, has) = accum_sample(mref, &samples[idx], &mut g);
                                vm += a as f64;
                                if has {
                                    pc += b as f64;
                                    pn += 1;
                                }
                            }
                            (g, vm, pc, pn)
                        }));
                    }
                    let mut total_g = vec![0.0f32; n];
                    let mut total_vm = 0.0f64;
                    let mut total_pc = 0.0f64;
                    let mut total_pn = 0usize;
                    for h in handles {
                        let (g, vm, pc, pn) = h.join().unwrap();
                        for i in 0..n {
                            total_g[i] += g[i];
                        }
                        total_vm += vm;
                        total_pc += pc;
                        total_pn += pn;
                    }
                    (total_g, total_vm, total_pc, total_pn)
                });
                ep_vmse += vmse_sum;
                ep_pce += pce_sum;
                ep_pcnt += pcnt_sum;

                let inv_b = 1.0 / chunk.len() as f32;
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

    #[inline]
    fn scatter_pool(grad: &mut [f32], ids: &[u16], d_slice: &[f32]) {
        if ids.is_empty() {
            return;
        }
        let inv = 1.0 / ids.len() as f32;
        for &id in ids {
            let off = EMB_OFFSET + id as usize * EMB_DIM;
            for k in 0..EMB_DIM {
                grad[off + k] += d_slice[k] * inv;
            }
        }
    }

    fn accum_sample(model: &Model, s: &Sample, grad: &mut [f32]) -> (f32, f32, bool) {
        let state = model.materialize_state(&s.state);
        let mut d_state = [0.0f32; STATE_DIM];

        // ---- Value head ----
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
                sum += model.w[base + j] * state[j];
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
                grad[base + j] += dz1 * state[j];
                if j >= STATE_BASE {
                    d_state[j] += dz1 * model.w[base + j];
                }
            }
        }

        // ---- Policy head ----
        let mut pce = 0.0f32;
        let has_pol = s.actions.len() >= 2;
        if has_pol {
            let o_wc = VAL_WEIGHTS;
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
                    sum += model.w[base + j] * state[j];
                }
                zc[i] = sum;
                ctx[i] = silu(sum);
            }

            let k = s.actions.len();
            let mut acts_mat = Vec::with_capacity(k);
            let mut za_all = Vec::with_capacity(k);
            let mut act_all = Vec::with_capacity(k);
            let mut zh_all = Vec::with_capacity(k);
            let mut hh_all = Vec::with_capacity(k);
            let mut logits = Vec::with_capacity(k);
            for ainp in &s.actions {
                let a = model.materialize_action(ainp);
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
                acts_mat.push(a);
                za_all.push(za);
                act_all.push(act);
                zh_all.push(zh);
                hh_all.push(hh);
                logits.push(out);
            }
            let max_l = logits.iter().copied().fold(f32::NEG_INFINITY, f32::max);
            let exps: Vec<f32> = logits.iter().map(|&l| (l - max_l).exp()).collect();
            let sum_e: f32 = exps.iter().sum();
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
                let mut da_emb = [0.0f32; 2 * EMB_DIM];
                for i in 0..POL_ACT {
                    let dza = dact[i] * dsilu(za_all[idx][i]);
                    grad[o_ba + i] += dza;
                    let base = o_wa + i * ACTION_DIM;
                    for j in 0..ACTION_DIM {
                        grad[base + j] += dza * acts_mat[idx][j];
                        if j >= ACTION_BASE {
                            da_emb[j - ACTION_BASE] += dza * model.w[base + j];
                        }
                    }
                }
                if let Some(id) = s.actions[idx].card_id {
                    let off = EMB_OFFSET + id as usize * EMB_DIM;
                    for j in 0..EMB_DIM {
                        grad[off + j] += da_emb[j];
                    }
                }
                if let Some(id) = s.actions[idx].target_id {
                    let off = EMB_OFFSET + id as usize * EMB_DIM;
                    for j in 0..EMB_DIM {
                        grad[off + j] += da_emb[EMB_DIM + j];
                    }
                }
            }
            for i in 0..POL_CTX {
                let dzc = dctx[i] * dsilu(zc[i]);
                grad[o_bc + i] += dzc;
                let base = o_wc + i * STATE_DIM;
                for j in 0..STATE_DIM {
                    grad[base + j] += dzc * state[j];
                    if j >= STATE_BASE {
                        d_state[j] += dzc * model.w[base + j];
                    }
                }
            }
        }

        // Scatter state embedding gradients back to shared card embedding table.
        scatter_pool(grad, &s.state.hand_ids, &d_state[STATE_BASE..STATE_BASE + EMB_DIM]);
        scatter_pool(
            grad,
            &s.state.my_board_ids,
            &d_state[STATE_BASE + EMB_DIM..STATE_BASE + 2 * EMB_DIM],
        );
        scatter_pool(
            grad,
            &s.state.op_board_ids,
            &d_state[STATE_BASE + 2 * EMB_DIM..STATE_BASE + 3 * EMB_DIM],
        );
        (vmse, pce, has_pol)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manifest_slots_cover_catalog() {
        let manifest: serde_json::Value = serde_json::from_str(SLOT_MANIFEST).unwrap();
        assert_eq!(manifest["max_cards"], MAX_CARDS);
        let slots = manifest["slots"].as_object().unwrap();
        let mut indices: Vec<_> = slots.values().map(|slot| slot.as_u64().unwrap()).collect();
        indices.sort_unstable();
        assert!(indices.len() <= MAX_CARDS);
        assert!(indices.into_iter().eq(0..slots.len() as u64));

        let cat = catalog();
        for c in cat.cards.iter().chain(cat.societies.iter().map(|s| &s.card)) {
            assert!(card_slot(&c.id).is_some(), "missing NN slot for {}", c.id);
        }
        assert_eq!(card_slot("MSJC09"), Some(655));
        assert_eq!(card_slot("MSLC06"), Some(692));
        assert_eq!(card_slot("BH09"), Some(693));
        assert_eq!(card_slot("BH51"), Some(702));
    }

    #[test]
    fn embedded_accepts_only_current_hwn4_size() {
        assert_eq!(embedded().unwrap().w.len(), WEIGHT_COUNT);
        let old_count = EMB_OFFSET + 700 * EMB_DIM;
        let mut old = vec![0; 8 + old_count * 2];
        old[..4].copy_from_slice(MAGIC);
        old[4..8].copy_from_slice(&(old_count as u32).to_le_bytes());
        assert!(Model::from_bytes(&old).is_none());
        #[cfg(feature = "bot-eval")]
        assert_eq!(embedded().unwrap().to_bytes(), EMBEDDED_BYTES);
    }

    #[test]
    fn embedded_forward_fixture() {
        let state = StateInput {
            base: std::array::from_fn(|i| ((i as i32 + 16) % 17 - 8) as f32 / 256.0),
            hand_ids: vec![0, 14, 14, 655],
            my_board_ids: vec![],
            op_board_ids: vec![42, 692],
        };
        let actions = [
            ActionInput {
                base: std::array::from_fn(|i| ((i as i32 + 1) % 5 - 2) as f32 / 4.0),
                card_id: Some(42),
                target_id: None,
            },
            ActionInput {
                base: [0.0; ACTION_BASE],
                card_id: Some(702),
                target_id: Some(655),
            },
        ];
        // Deterministic synthetic HWN4 weights keep Rust/Python forward parity stable across champion updates.
        let synthetic = Model {
            w: (0..WEIGHT_COUNT)
                .map(|i| ((i % 29) as i32 - 14) as f32 / 128.0)
                .collect(),
        };
        let logits = synthetic.policy_logits(&state, &actions);
        assert_eq!(
            [synthetic.value(&state).to_bits(), logits[0].to_bits(), logits[1].to_bits()],
            [0x3cb698ce, 0x3e2aed6c, 0x3e397d79]
        );
        for model in [embedded().unwrap(), embedded_teams().unwrap()] {
            assert!(model.value(&state).is_finite());
            assert!(model.policy_logits(&state, &actions).iter().all(|v| v.is_finite()));
        }
    }
}
