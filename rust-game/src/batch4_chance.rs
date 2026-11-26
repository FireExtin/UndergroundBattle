//! WM058 watches card transactions, never an activated/triggered ability.
//! Every distinct personal Criminal target is observed once at declaration.
use crate::{catalog, engine::RuleResult, model::*, rules::*};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
pub(crate) const TAX: &str = "batch4-wm058-target-tax";
pub(crate) const REVEAL: &str = "batch4-wm058-reveal";
const PAY_TITLE: &str = "钱斯：支付1，否则终止原卡牌";
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TargetedCard { pub event_id: String, pub turn: u32, pub card: SourceSnapshot, pub ability_key: String, pub target: SourceSnapshot, pub subtypes: Vec<String> }
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "kind", deny_unknown_fields)]
pub enum TaxOutcome { Declined, Paid { frame_id: String }, Countered { frame_id: String }, NoCard { frame_id: String } }
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TaxReceipt { pub source: SourceSnapshot, pub observation: TargetedCard, pub outcome: TaxOutcome }
fn receipt_key(s: &SourceSnapshot, o: &TargetedCard) -> (String, String, String) { (s.card.id.clone(), o.event_id.clone(), o.target.card.id.clone()) }
pub(crate) fn definition() -> Definition { with_abilities(vec![
    ability(TAX, "本方罪犯成为敌方卡牌目标：其操控者支付1或终止该卡牌", Timing::Fast, vec![], vec![], vec![Op::WM058Tax { observation: None }], Some(Event::WM058CardTargeted)),
    ability(REVEAL, "现身：移除原地区全部敌方势力", Timing::Fast, vec![], vec![], vec![Op::WM058RemoveEnemyInfluence], Some(Event::Reveal)),
]) }
pub(crate) fn canonical(a: &AbilitySpec) -> Option<AbilitySpec> {
    let mut expected = definition().abilities.into_iter().find(|b| b.key == a.key)?;
    if a.key == TAX { if let [Op::WM058Tax { observation }] = a.ops.as_slice() { expected.ops = vec![Op::WM058Tax { observation: observation.clone() }]; } } Some(expected)
}
pub(crate) fn validate_action(a: &Action) -> RuleResult<()> {
    let expected = match a.kind.as_str() { "deploy" | "conceal" => Action { card_id: a.card_id.clone(), region: a.region, ..Action::new(&a.kind) },
        "reveal" => Action { card_id: a.card_id.clone(), ..Action::new("reveal") }, _ => return Err("钱斯只有正常派遣与现身操作".into()) };
    if *a != expected { return Err("钱斯不能预选额外费用或添加载荷".into()); } Ok(())
}
pub(crate) fn validate_choice_action(p: &Pending, a: &Action) -> RuleResult<()> {
    if matches!(&p.resolution, ChoiceResolution::Declare { declaration: d, .. } if d.source.card.definition == "WM058")
        && *a != (Action { choice_id: a.choice_id.clone(), selected: a.selected.clone(), ..Action::new("choose") }) { return Err("钱斯触发待选只接受原选择".into()); } Ok(())
}
impl Game {
    pub(crate) fn wm058_observe_card(&mut self, f: &ResolutionFrame) {
        if f.targets.is_empty() || !matches!(catalog::card(&f.source.card.definition).kind.as_str(), "spell" | "attachment") { return; }
        let mut sources = self.regions.iter().enumerate().filter(|(_, r)| !r.vacant).flat_map(|(r, region)| region.cards.iter().map(move |c| (r, c)))
            .filter(|(_, c)| c.definition == "WM058" && !c.face_down && !self.players[c.controller].eliminated).map(|(r, c)| self.source_snapshot(c, Some(r))).collect::<Vec<_>>();
        if sources.is_empty() { return; } sources.sort_by_key(|s| (self.team(s.card.controller) != self.first_team, s.card.controller));
        let mut seen = BTreeSet::new();
        let targets = f.targets.iter().filter(|t| t.spec.zone == Zone::Board && seen.insert(t.id.clone())).filter_map(|t| self.board(&t.id))
            .filter(|(_, c)| !c.face_down && catalog::card(&c.definition).kind == "character")
            .filter_map(|(r, c)| { let subtypes = self.current_subtypes(c); subtypes.iter().any(|t| t == "罪犯").then(|| {
                let mut source = self.source_snapshot(c, Some(r)); source.source_region_instance = Some(self.regions[r].card.id.clone()); (source, subtypes)
            }) }).collect::<Vec<_>>();
        for s in sources { for (target, subtypes) in &targets {
            if target.card.controller != s.card.controller || !self.is_enemy(f.actor, &target.card) { continue; }
            let o = TargetedCard { event_id: f.frame_id.clone(), turn: self.turn, card: f.source.clone(), ability_key: f.ability_key.clone(), target: target.clone(), subtypes: subtypes.clone() };
            let mut a = definition().abilities.remove(0); a.ops = vec![Op::WM058Tax { observation: Some(Box::new(o)) }];
            self.effects.push_back(Effect::Declare { declaration: Declaration { actor: s.card.controller, source: s.clone(), ability: a } });
        } }
    }
    fn wm058_tax<'a>(&self, f: &'a ResolutionFrame) -> RuleResult<&'a TargetedCard> { match f.steps.as_slice() { [Step { op: Op::WM058Tax { observation: Some(o) }, .. }] if f.ability_key == TAX => Ok(o), _ => Err("钱斯支付缺少原卡牌目标观察".into()) } }
    pub(crate) fn wm058_check_unused_tax(&self, d: &Declaration) -> RuleResult<()> {
        if let [Op::WM058Tax { observation: Some(o) }] = d.ability.ops.as_slice() {
            let key = receipt_key(&d.source, o);
            if self.wm058_receipts.iter().any(|r| receipt_key(&r.source, &r.observation) == key) {
                return Err("钱斯的原卡牌目标触发已经消费".into());
            }
        }
        Ok(())
    }

    pub(crate) fn wm058_decline(&mut self, d: &Declaration) -> RuleResult<()> {
        if d.source.card.definition == "WM058" && d.ability.key == TAX {  let [Op::WM058Tax { observation: Some(o) }] = d.ability.ops.as_slice() else { unreachable!() };
            self.wm058_receipts.push(TaxReceipt { source: d.source.clone(), observation: *o.clone(), outcome: TaxOutcome::Declined });
        } Ok(())
    }
    fn wm058_card_present(&self, o: &TargetedCard) -> bool { self.stack.iter().any(|item| item.id == o.event_id && item.card.is_some()) }
    fn wm058_pay_options(&self, seat: usize) -> Vec<ChoiceOption> { let mut options = vec![]; if self.resources(seat) >= 1 { options.push(ChoiceOption { id: "pay".into(), label: "支付1".into(), card: None }); } options.push(ChoiceOption { id: "decline".into(), label: "不支付，终止原卡牌".into(), card: None }); options }
    fn wm058_finish_tax(&mut self, f: &ResolutionFrame, pay: bool) -> RuleResult<()> {
 let o = self.wm058_tax(f)?.clone();
        if f.cursor != 1 || !matches!(f.guard, GuardState::Accepted) || self.wm058_receipts.iter().any(|r| receipt_key(&r.source, &r.observation) == receipt_key(&f.source, &o)) { return Err("同一钱斯不能重复消费同次目标事件".into()); }
        let outcome = if let Some(index) = self.stack.iter().position(|item| item.id == o.event_id && item.card.is_some()) {
            if pay { self.pay(o.card.card.controller, 1)?; TaxOutcome::Paid { frame_id: f.frame_id.clone() } }
            else { let item = self.stack.remove(index); let card = item.card.unwrap(); let name = catalog::card(&card.definition).name.clone();
                // A countered transaction follows the existing Bury path,
                // including its owner and recorded caster, rather than a
                // board-character death/controller reset.
                if !self.players[card.owner].eliminated { let card = self.fresh(card); self.commit_owner_grave(card, None); }
                self.note(format!("钱斯：不支付额外1，终止{name}")); TaxOutcome::Countered { frame_id: f.frame_id.clone() } }
        } else { TaxOutcome::NoCard { frame_id: f.frame_id.clone() } };
        self.wm058_receipts.push(TaxReceipt { source: f.source.clone(), observation: o, outcome }); Ok(())
    }
    pub(crate) fn wm058_demand(&mut self, f: ResolutionFrame) -> RuleResult<()> {
 let o = self.wm058_tax(&f)?; let seat = o.card.card.controller;
        if !self.wm058_card_present(o) || self.resources(seat) == 0 || self.players[seat].eliminated { return self.wm058_finish_tax(&f, false); }
        self.choice(seat, "wm058-payment", PAY_TITLE.into(), self.wm058_pay_options(seat), 1, 1, None, ChoiceResolution::Frame { frame: Box::new(f), choice: FrameChoice::WM058Payment }); Ok(())
    }
    pub(crate) fn wm058_payment(&mut self, f: ResolutionFrame, actor: usize, a: &Action, selected: &[String]) -> RuleResult<()> {
 let o = self.wm058_tax(&f)?;
        if actor != o.card.card.controller || selected.len() != 1 || !self.wm058_pay_options(actor).iter().any(|v| v.id == selected[0])
            || *a != (Action { choice_id: a.choice_id.clone(), selected: a.selected.clone(), ..Action::new("choose") }) { return Err("钱斯额外费用只能由原卡牌操控者按原选项支付或拒绝".into()); }
        self.wm058_finish_tax(&f, selected[0] == "pay")
    }
    pub(crate) fn wm058_reveal(&mut self, f: &ResolutionFrame) {
        if let Some(r) = f.source.region.filter(|r| !self.regions[*r].vacant && f.source.source_region_instance.as_ref() == Some(&self.regions[*r].card.id)) { let enemy = 1 - self.team(f.actor); self.remove_influence_recorded(r,enemy,u32::MAX); }
    }
}
