//! Spendable monetary credits, never cards/assets or loyalty. One credit is
//! produced by the exact paid BQ092 frame and expires at its printed step end.
use crate::{engine::RuleResult, model::*};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ResourceStep {
    Prepare,
    Draw,
    Action(usize),
    Mobility,
    Confrontation(usize, usize),
    End,
}
impl ResourceStep {
    pub(crate) fn window(w: &Window) -> Option<Self> {
        Some(match w {
            Window::Prepare => Self::Prepare,
            Window::Draw => Self::Draw,
            Window::Action(t) => Self::Action(*t),
            Window::Mobility => Self::Mobility,
            Window::Before(r, k) | Window::After(r, k) => Self::Confrontation(*r, *k),
            Window::End => Self::End,
            Window::Win(..) => return None,
        })
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StepCredit {
    pub id: String,
    pub actor: usize,
    pub turn: u32,
    pub step: ResourceStep,
    pub source: Box<ResolutionFrame>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub response_to: Option<String>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ResourcePayment {
    pub paid_index: usize,
    pub credits: Vec<StepCredit>,
}

pub(crate) fn unpack_payments(paid: Vec<PaidCost>) -> (Vec<PaidCost>, Vec<ResourcePayment>) {
    let mut receipts = vec![];
    let mut resources = vec![];
    for receipt in paid {
        match receipt {
            PaidCost::CapturedResources { receipt, credits } => {
                resources.push(ResourcePayment {
                    paid_index: receipts.len(),
                    credits,
                });
                receipts.push(*receipt);
            }
            receipt => receipts.push(receipt),
        }
    }
    (receipts, resources)
}

#[cfg(test)]
impl ResolutionFrame {
    pub(crate) fn money_units(&self, index: usize) -> usize {
        let assets = match self.already_paid.get(index) {
            Some(
                PaidCost::Assets(ids)
                | PaidCost::BQ029ExtraAssets(ids)
                | PaidCost::CQ24ExtraAssets(ids),
            ) => ids.len(),
            _ => return usize::MAX,
        };
        assets.saturating_add(
            self.resource_payments
                .iter()
                .filter(|p| p.paid_index == index)
                .map(|p| p.credits.len())
                .sum::<usize>(),
        )
    }
}
impl Game {
    pub(crate) fn resource_step(&self) -> Option<ResourceStep> {
        self.extra_battles.first().map(|b| &b.resume).or(self.window.as_ref())
            .and_then(ResourceStep::window)
            .or_else(|| {
                self.win_contexts
                    .first()
                    .and_then(|c| ResourceStep::window(&c.resume_window))
            })
    }
    pub(crate) fn step_resource_count(&self, actor: usize) -> u32 {
        let step = self.resource_step();
        self.step_resources
            .iter()
            .filter(|c| c.actor == actor && c.turn == self.turn && step.as_ref() == Some(&c.step))
            .count() as u32
    }
    pub(crate) fn capture_money(&mut self, actor: usize, amount: u32, receipt: fn(Vec<String>) -> PaidCost) -> RuleResult<PaidCost> {
        if self.resources(actor) < amount {
            return Err("可用费用不足".into());
        }
        Ok(self.capture_available_money(actor, amount, receipt))
    }
    pub(crate) fn capture_available_money(&mut self, actor: usize, amount: u32, receipt: fn(Vec<String>) -> PaidCost) -> PaidCost {
        let step = self.resource_step();
        let mut remaining = amount;
        let mut credits = vec![];
        self.step_resources.retain(|c| {
            if remaining > 0
                && c.actor == actor
                && c.turn == self.turn
                && step.as_ref() == Some(&c.step)
            {
                credits.push(c.clone());
                remaining -= 1;
                false
            } else {
                true
            }
        });
        let ids = self.players[actor]
            .assets
            .iter_mut()
            .filter(|c| !c.exhausted)
            .take(remaining as usize)
            .map(|c| {
                c.exhausted = true;
                c.id.clone()
            })
            .collect();
        let paid = receipt(ids);
        if credits.is_empty() {
            paid
        } else {
            PaidCost::CapturedResources {
                receipt: Box::new(paid),
                credits,
            }
        }
    }
    pub(crate) fn gain_step_resource(&mut self, frame: &ResolutionFrame, response_window: bool) {
        let credit = StepCredit {
            id: self.id(),
            actor: frame.actor,
            turn: self.turn,
            step: self.resource_step().unwrap(),
            source: Box::new(frame.clone()),
            response_to: self.stack.last().filter(|_| response_window).map(|i| i.id.clone()),
        };
        self.step_resources.push(credit);
    }
    pub(crate) fn prune_step_resources(&mut self) {
        let step = self.resource_step();
        let turn = self.turn;
        self.step_resources
            .retain(|c| c.turn == turn && step.as_ref() == Some(&c.step));
    }
}
