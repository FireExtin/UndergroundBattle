//! CQ18/CQ19: bounded Sentinel programs on the existing interpreter and grants.
use crate::{catalog, engine::RuleResult, model::*, rules::*};
use serde::{Deserialize, Serialize};
pub(crate) const ENTRY: &str = "import20-cq18-entry-locks";
pub(crate) const LEAVE: &str = "import20-cq18-locked-departure";
pub(crate) const CHARGE_ENTRY: &str = "import20-cq19-sentinel-entry";
pub(crate) const CHARGE: &str = "import20-cq19-charge";
pub(crate) const FIRE: &str = "import20-cq19-fire";
pub(crate) const SHOWN: &str = "import20-cq18-shown-lock";
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChargePayment {
    pub amount: u32,
    pub source: Card,
    pub attachments: Vec<Attachment>,
    pub taken: Vec<(String, u32)>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LockedDeparture {
    pub event_id: String,
    pub turn: u32,
    pub departed: SourceSnapshot,
    pub attachments: Vec<Attachment>,
}
pub(crate) fn definition(id: &str) -> Option<Definition> {
    if id == "CQ18" {
        return Some(with_abilities(vec![
            ability(
                ENTRY,
                "进场：本地区所有敌方角色与暗藏者各获得锁定1",
                Timing::Fast,
                vec![],
                vec![],
                vec![Op::CQ18EntryLocks],
                Some(Event::Enter),
            ),
            ability(
                LEAVE,
                "已锁定敌方角色或暗藏者离场：抓1",
                Timing::Fast,
                vec![],
                vec![],
                vec![Op::CQ18LeaveDraw { observation: None }],
                Some(Event::CQ18LockedEnemyLeft),
            ),
        ]));
    }
    if id != "CQ19" {
        return None;
    }
    let mut d = attachment_definition(target(
        Zone::Society,
        EntityKind::Any,
        Relation::ControlledByActor,
        Range::Anywhere,
    ));
    d.abilities.push(ability(
        CHARGE_ENTRY,
        "进场：若本方秘社是哨兵，充能1",
        Timing::Fast,
        vec![],
        vec![],
        vec![Op::CQ19AddCharge],
        Some(Event::Enter),
    ));
    for (key, label, costs, targets, ops) in [
        (
            CHARGE,
            "行动，横置：充能1",
            vec![Cost::ExhaustSource],
            vec![],
            vec![Op::CQ19AddCharge],
        ),
        (
            FIRE,
            "行动，横置并移除X充能：对目标角色造成X伤害",
            vec![Cost::ExhaustSource, Cost::RemoveChargeX],
            vec![target(
                Zone::Board,
                EntityKind::Character,
                Relation::Any,
                Range::Anywhere,
            )],
            vec![Op::CQ19Fire],
        ),
    ] {
        let mut a = ability(key, label, Timing::Standard, costs, targets, ops, None);
        a.activation_only = true;
        d.abilities.push(a);
    }
    Some(d)
}
pub(crate) fn validate_action(a: &AbilitySpec, x: &Action) -> RuleResult<()> {
    if x.kind != "activate" && x.kind != "play" {
        return Err("天基武器只按原结附或行动命令发动".into());
    }
    if x.amount.is_some() != (a.key == FIRE)
        || *x
            != (Action {
                card_id: x.card_id.clone(),
                ability_id: x.ability_id.clone(),
                target_id: x.target_id.clone(),
                amount: x.amount,
                ..Action::new(&x.kind)
            })
    {
        return Err("天基武器只接受原来源、目标及声明的X数量".into());
    }
    Ok(())
}
impl Game {
    pub(crate) fn sentinel_pair_trigger_available(&self, d: &Declaration) -> bool {
        d.source.card.definition != "CQ19"
            || d.ability.key != CHARGE_ENTRY
            || self.wm044_has_sentinel(d.actor)
    }
    pub(crate) fn activation_amount_range(&self, a: &Action) -> Option<AmountRange> {
        if a.kind == "play" {
            let target_id = a.target_id.as_deref()?;
            let id = a.card_id.as_deref()?;
            let c = self.players.iter().flat_map(|p| p.hand.iter().chain(&p.assets))
                .chain(self.sealed_cards.iter().map(|s| &s.card)).find(|c| c.id == id)?;
            let plan = crate::plan_exec::event_plan(&c.definition, crate::effect_plan::Activation::Play)?;
            if plan.targets.first().is_some_and(|t| t.cost_equals_x) {
                let (_, target) = self.in_play(target_id)?;
                let cost = catalog::card(&target.definition).cost;
                return Some(AmountRange { min: cost, max: cost });
            }
            return None;
        }
        if a.kind != "activate" { return None; }
        let (_, c) = self.in_play(a.card_id.as_deref()?)?;
        let key = a.ability_id.as_deref()?;
        if let Some(p) = crate::plan_exec::ability_plan(&c.definition, key) {
            for cost in &p.costs {
                match cost {
                    crate::effect_plan::PlanCost::AssetsX {} => return Some(AmountRange { min: 0, max: self.resources(c.controller) }),
                    crate::effect_plan::PlanCost::ScoreSource { remove, minimum } => return Some(AmountRange { min: *minimum, max: remove.count(c) }),
                    _ => {}
                }
            }
        }
        (c.definition == "CQ19" && key == FIRE).then(|| AmountRange {
            min: 0,
            max: self.effective_marker_count(c, crate::batch4_markers::MarkerKind::Charge),
        })
    }
    pub(crate) fn cq19_pay_charge(
        &mut self,
        source: &SourceSnapshot,
        a: &Action,
    ) -> RuleResult<PaidCost> {
        if source.card.definition != "CQ19" || a.ability_id.as_deref() != Some(FIRE) {
            return Err("充能支付只属于原天基武器".into());
        }
        let amount = a.amount.ok_or("请声明要移除的X个充能")?;
        let (_, c) = self.in_play(&source.card.id).ok_or("原天基武器已离场")?;
        if amount > self.effective_marker_count(c, crate::batch4_markers::MarkerKind::Charge) {
            return Err("充能数量不足".into());
        }
        let ids = self.marker_carriers(c);
        let attachments = self
            .attachments
            .iter()
            .filter(|a| a.card.id != source.card.id && ids.contains(&a.card.id))
            .cloned()
            .collect();
        let mut payment = ChargePayment {
            amount,
            source: source.card.clone(),
            attachments,
            taken: vec![],
        };
        let mut remaining = amount;
        for id in ids {
            let c = self.board_mut(&id).unwrap();
            let n = remaining.min(c.charge_markers);
            if n > 0 {
                payment.taken.push((id, n));
                c.charge_markers -= n;
                remaining -= n;
            }
        }
        if remaining != 0 {
            return Err("充能物理承载者改变".into());
        }
        Ok(PaidCost::CQ19ChargeRemoved(Box::new(payment)))
    }
    pub(crate) fn cq19_add_charge(&mut self, f: &ResolutionFrame) -> RuleResult<()> {
        if f.ability_key == CHARGE_ENTRY && !self.wm044_has_sentinel(f.actor) {
            return Ok(());
        }
        if let Some(c) = self
            .board_mut(&f.source.card.id)
            .filter(|c| c.definition == "CQ19" && !c.face_down)
        {
            let before=c.charge_markers;let id=c.id.clone();
            c.charge_markers = c
                .charge_markers
                .checked_add(1)
                .ok_or("充能标志超过当前表示范围")?;
            self.record_board_marker_write(&id,crate::batch4_markers::MarkerKind::Charge,before);
        }
        Ok(())
    }
    pub(crate) fn cq19_fire(&mut self, f: &ResolutionFrame) -> RuleResult<()> {
        let Some(PaidCost::CQ19ChargeRemoved(p)) = f.already_paid.get(1) else {
            return Err("缺少天基武器实际充能费用".into());
        };
        self.damage([(f.targets[0].id.clone(), p.amount)].into_iter().collect())
    }
    pub(crate) fn cq18_entry_locks(&mut self, f: &ResolutionFrame) -> RuleResult<()> {
        let Some(region) = self.original_region(&f.source) else {
            return Ok(());
        };
        let targets = self
            .in_play_cards()
            .into_iter()
            .filter(|(r, c)| {
                *r == Some(region)
                    && self.team(c.controller) != self.team(f.actor)
                    && (c.face_down || catalog::has_kind(catalog::card(&c.definition), "character"))
            })
            .map(|(_, c)| c.id.clone())
            .collect::<Vec<_>>();
        for id in targets {
            // This printed wave has no targets. Reuse the ordinary untargeted
            // effect contract; targeted post-contest locking still checks shields.
            if let Some(c) = self.board_mut(&id) {
                let placement_before = c.lock_markers; let placement_id = c.id.clone(); c.lock_markers = c.lock_markers.checked_add(1).ok_or("锁定标志溢出")?; self.record_board_marker_write(&placement_id, crate::batch4_markers::MarkerKind::Lock, placement_before);
            }
        }
        Ok(())
    }
    /// Freeze current enemy/control and inherited locks before any host cleanup.
    pub(crate) fn capture_cq18_departure(&mut self, id: &str) -> Vec<Declaration> {
        let sources = self
            .regions
            .iter()
            .enumerate()
            .flat_map(|(r, x)| x.cards.iter().map(move |c| (r, c)))
            .filter(|(_, c)| {
                self.printed_as(c, "CQ18") && !c.face_down && !self.players[c.controller].eliminated
            })
            .map(|(r, c)| self.source_snapshot(c, Some(r)))
            .collect::<Vec<_>>();
        if sources.is_empty() {
            return vec![];
        }
        let Some((region, c)) = self.in_play(id).filter(|(_, c)| {
            c.face_down || catalog::has_kind(catalog::card(&c.definition), "character")
        }) else {
            return vec![];
        };
        if !self.sentinel_has_effective_lock(c) {
            return vec![];
        }
        let departed = self.source_snapshot(c, region);
        let ids = self.marker_carriers(c);
        let attachments = self
            .attachments
            .iter()
            .filter(|a| a.card.id != id && ids.contains(&a.card.id))
            .cloned()
            .collect();
        let eligible = sources
            .into_iter()
            .filter(|s| self.team(s.card.controller) != self.team(c.controller))
            .collect::<Vec<_>>();
        if eligible.is_empty() {
            return vec![];
        }
        let observation = LockedDeparture {
            event_id: self.id(),
            turn: self.turn,
            departed,
            attachments,
        };
        eligible
            .into_iter()
            .map(|source| {
                let mut a = definition("CQ18").unwrap().abilities.remove(1);
                a.ops = vec![Op::CQ18LeaveDraw {
                    observation: Some(Box::new(observation.clone())),
                }];
                Declaration {
                    actor: source.card.controller,
                    source,
                    ability: a,
                }
            })
            .collect()
    }
    pub(crate) fn cq18_leave_draw(&mut self, f: &ResolutionFrame) -> RuleResult<()> {
        self.draw(f.actor, 1)
    }
}
