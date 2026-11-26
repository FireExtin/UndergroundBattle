//! WM029: marker/seal conditions remain live; its resolved death effect is a
//! turn-wide conditional rule, not a snapshot of the characters then present.
use crate::{catalog, engine::RuleResult, model::*, rules::*};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
pub(crate) const KEY: &str = "batch4-wm029-death-aura";
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PoliticianAura { pub source: SourceSnapshot, pub actor: usize, pub frame_id: String, pub expires_turn: u32 }
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MarkerRenown { pub attachments: Vec<Attachment>, pub aura: Option<Box<PoliticianAura>> }
pub(crate) fn marker_count(c: &Card) -> u32 {
    // Damage is a turn-local amount, not a marker. Wounds and shields are
    // explicitly markers in the Hegemony glossary (printed pages17/18).
    [c.advancement_markers, c.permanent_investigation_markers, c.permanent_combat_markers, c.permanent_defense_markers,
        c.time_markers, c.wounds, c.shield, c.lock_markers].into_iter().fold(0, u32::saturating_add)
}
pub(crate) fn definition() -> Definition {
    let mut d = with_abilities(vec![ability(KEY, "本回合：带标志角色获得声望，带封印角色获得屏障", Timing::Fast,
        vec![], vec![], vec![Op::WM029TurnAura], Some(Event::Death))]);
    d.traits.public = true; d
}
pub(crate) fn canonical(a: &AbilitySpec) -> Option<AbilitySpec> { definition().abilities.into_iter().find(|s| s.key == a.key) }
pub(crate) fn validate_action(a: &Action) -> RuleResult<()> {
    let expected = match a.kind.as_str() {
        "deploy" | "conceal" => Action { card_id: a.card_id.clone(), region: a.region, ..Action::new(&a.kind) },
        "reveal" => Action { card_id: a.card_id.clone(), ..Action::new("reveal") },
        _ => return Err("被胁迫的政要只有正常派遣及现身操作".into()),
    };
    if *a != expected { return Err("政要不能预选死亡效果或附加额外载荷".into()); } Ok(())
}
pub(crate) fn validate_choice_action(p: &Pending, a: &Action) -> RuleResult<()> {
    if matches!(&p.resolution, ChoiceResolution::Declare { declaration: d, .. } if d.source.card.definition == "WM029")
        && *a != (Action { choice_id: a.choice_id.clone(), selected: a.selected.clone(), ..Action::new("choose") }) {
        return Err("政要触发待选只接受原选择".into());
    } Ok(())
}
impl Game {
    fn wm029_marker_attachments(&self, c: &Card) -> Vec<Attachment> {
        // A dual-type attached character may itself carry an attachment. A
        // marker on that attachment is also on its host, then on that host's
        // host. Retain the complete path as the entry-time witness.
        let mut result = BTreeMap::new();
        for leaf in self.attachments.iter().filter(|a| marker_count(&a.card) > 0) {
            let mut path = vec![]; let mut visited = BTreeSet::new(); let mut current = leaf;
            loop {
                if current.card.face_down || !visited.insert(&current.card.id) || !self.attachment_host_valid(current) { break; }
                path.push(current.clone());
                if current.host_id == c.id { for a in path { result.insert(a.card.id.clone(), a); } break; }
                let Some(parent) = self.attachments.iter().find(|a| a.card.id == current.host_id) else { break; };
                current = parent;
            }
        } result.into_values().collect()
    }
    pub(crate) fn wm029_has_markers(&self, c: &Card) -> bool {
        marker_count(c) > 0 || !self.wm029_marker_attachments(c).is_empty()
    }
    fn wm029_eligible(&self, c: &Card) -> bool {
        !c.face_down && catalog::card(&c.definition).kind == "character"
            && (c.definition == "WM029" || self.politician_auras.iter().any(|a| a.expires_turn == self.turn))
    }
    pub(crate) fn wm029_renown(&self, c: &Card) -> bool { self.wm029_eligible(c) && self.wm029_has_markers(c) }
    pub(crate) fn wm029_barrier(&self, c: &Card) -> bool {
        self.wm029_eligible(c) && self.sealed_cards.iter().any(|s| s.host_id == c.id)
    }
    pub(crate) fn wm029_renown_basis(&self, c: &Card) -> Option<MarkerRenown> {
        if !self.wm029_renown(c) { return None; }
        Some(MarkerRenown { attachments: self.wm029_marker_attachments(c), aura: if c.definition == "WM029" { None }
            else { self.politician_auras.iter().find(|a| a.expires_turn == self.turn).cloned().map(Box::new) } })
    }
    fn wm029_instance(&self, id: &str) -> Option<u64> {
        id.strip_prefix('i').and_then(|s| s.parse::<u64>().ok()).filter(|n| *n > 0 && *n <= self.sequence && id == format!("i{n}"))
    }
    fn wm029_aura_valid(&self, a: &PoliticianAura) -> RuleResult<()> {
        let f = ResolutionFrame { resource_payments: vec![], frame_id: a.frame_id.clone(), actor: a.actor, source: a.source.clone(), ability_key: KEY.into(),
            targets: vec![], already_paid: vec![], chosen_region: None, steps: vec![Step { context: a.actor, op: Op::WM029TurnAura }], cursor: 1, guard: GuardState::Accepted };
        if a.expires_turn != self.turn { return Err("政要全场持续效果只能保留当前回合".into()); } Ok(())
    }
    pub(crate) fn validate_marker_renown(&self, c: &Card, witness: &MarkerRenown) -> RuleResult<()> {
        let mut ids = BTreeSet::new();
        if marker_count(c) == 0 && !witness.attachments.iter().any(|a| marker_count(&a.card) > 0) { return Err("声望进场缺少实际指示物标志".into()); }
        for a in &witness.attachments {
            let ac = &a.card;
            if ac.face_down || self.wm029_instance(&ac.id).is_none() || ac.id == c.id
                || ac.owner >= self.players.len() || ac.controller >= self.players.len() || !ids.insert(&ac.id)
                || self.batch3_physical_cards().any(|live| live.id == ac.id) && !self.attachments.iter().any(|live| live.card.id == ac.id)
                || !catalog::known_card(&ac.definition).is_some_and(|d|catalog::runtime_implemented(d) && (d.kind == "attachment" || d.id == "BQ026")) {
                return Err("附属指示物声望须保留原宿主及实际标志来源".into());
            } self.mobility_immutable_identity(ac)?;
        }
        for a in &witness.attachments {
            let mut current = a; let mut visited = BTreeSet::new();
            let spec = crate::rules::definition(&a.card.definition).attachment.as_ref().ok_or("标志宿主链缺少实际附属定义")?;
            let host = if a.host_id == c.id { c } else { &witness.attachments.iter().find(|other| other.card.id == a.host_id).ok_or("标志宿主链缺少中间角色")?.card };
            let relation = match spec.host.relation { Relation::Any => true, Relation::ControlledByActor => host.controller == a.card.controller,
                Relation::OwnedByActor => host.owner == a.card.controller, Relation::FriendlyTeam => self.team(host.controller) == self.team(a.card.controller), Relation::EnemyTeam => self.team(host.controller) != self.team(a.card.controller) };
            if spec.host.zone != Zone::Board || spec.host.kind != EntityKind::Character || host.face_down || catalog::card(&host.definition).kind != "character" || !relation {
                return Err("指示物只能沿原角色附属宿主关系继承".into());
            }
            while current.host_id != c.id {
                if !visited.insert(&current.card.id) { return Err("附属标志继承不能循环".into()); }
                current = witness.attachments.iter().find(|other| other.card.id == current.host_id).ok_or("附属标志声望缺少通向原角色的完整宿主链")?;
            }
        }
        match &witness.aura {
            None if c.definition == "WM029" => Ok(()),
            Some(a) => self.wm029_aura_valid(a),
            _ => Err("其他带标志角色缺少已结算政要死亡效果".into()),
        }
    }
    pub(crate) fn wm029_resolve(&mut self, f: &ResolutionFrame) -> RuleResult<()> {
        if f.cursor != 1 || !matches!(f.guard, GuardState::Accepted) || self.politician_auras.iter().any(|a| a.frame_id == f.frame_id) { return Err("政要死亡效果只能消费一次原完整帧".into()); }
        self.politician_auras.push(PoliticianAura { source: f.source.clone(), actor: f.actor, frame_id: f.frame_id.clone(), expires_turn: self.turn }); Ok(())
    }
}
