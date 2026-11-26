//! Closed BQ030 attachment observation and optional simultaneous declarations.
//!
//! The caller records a successful attachment after continuous control changes
//! and before any departure cleanup. The immutable event survives removal of
//! its attachment, host, or observers; only declaration order is mutable.
use crate::{
    catalog,
    engine::RuleResult,
    model::*,
    rules::{self, *},
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

pub(crate) const ABILITY_KEY: &str = "attachment-observer-draw-one";
const ORDER_KIND: &str = "bq030-attachment-order";
const ORDER_TITLE: &str = "裁定官：选择下一项结附触发入栈";
const ORDER_DESCRIPTION: &str =
    "选择下一位裁定官的触发能力入栈；后入栈的先结算。跳过会放弃本次结附剩余的触发能力。";
const ACCEPT_DESCRIPTION: &str = "选择符合数量限制的选项，然后确认。";

/// A finite historical attachment event, carried by the admitted atomic Op.
/// `observers` never changes. `remaining` belongs to a declaration carrier, or
/// contains exactly the selected observer in an already declared draw frame.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AttachmentEvent {
    pub event_id: String,
    pub attachment: Card,
    pub host: SourceSnapshot,
    pub observers: Vec<SourceSnapshot>,
    pub remaining: Vec<String>,
}
/// A declined participant remains accounted for while sibling declarations or
/// frames of the same event are active. It never executes a draw.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DeclinedObserver { pub turn: u32, pub event: AttachmentEvent }

use crate::rules::same;

/// Construct directly: registry initialization must not re-enter its OnceLock.
pub(crate) fn definition() -> Definition {
    rules::with_abilities(vec![rules::ability(
        ABILITY_KEY,
        "结附触发：抓一张牌",
        Timing::Fast,
        vec![],
        vec![],
        vec![Op::BQ030AttachmentDraw { observation: None }],
        Some(Event::AttachmentCommittedObserved),
    )])
}

pub(crate) fn contains_op(ops: &[Op]) -> bool {
    ops.iter().any(|op| match op {
        Op::BQ030AttachmentDraw { .. } => true,
        Op::ForEachLivingPlayer(body) | Op::ForEachLivingPlayerFromActor(body) => contains_op(body),
        Op::IfTargetExhausted {
            exhausted, ready, ..
        } => {
            contains_op(std::slice::from_ref(exhausted)) || contains_op(std::slice::from_ref(ready))
        }
        _ => false,
    })
}

pub(crate) fn is_attachment_declaration(d: &Declaration) -> bool {
    d.ability.key == ABILITY_KEY
        || d.ability.event == Some(Event::AttachmentCommittedObserved)
        || contains_op(&d.ability.ops)
        || d.ability.modes.iter().any(|m| contains_op(&m.ops))
}

/// Permit only the exact static program or its finite historical payload.
/// The Game validators below require Some for every runtime declaration/frame.
pub(crate) fn validate_ability(card_id: &str, a: &AbilitySpec) -> RuleResult<()> {
    let relevant = card_id == "BQ030"
        || a.key == ABILITY_KEY
        || a.event == Some(Event::AttachmentCommittedObserved)
        || contains_op(&a.ops)
        || a.modes.iter().any(|m| contains_op(&m.ops));
    if !relevant {
        return Ok(());
    }
    if card_id == "BQ030" && crate::jz22::runtime_ability_is_admitted(a) {
        return Ok(());
    }
    let mut normalized = a.clone();
    if let [Op::BQ030AttachmentDraw { observation }] = normalized.ops.as_mut_slice() {
        *observation = None;
    }
    if card_id != "BQ030" || !same(&normalized, &definition().abilities[0]) {
        return Err("裁定官仅准入完整印刷结附触发和既有获授奖励程序".into());
    }
    Ok(())
}

fn event_in_ability(a: &AbilitySpec) -> RuleResult<&AttachmentEvent> {
    let [Op::BQ030AttachmentDraw {
        observation: Some(event),
    }] = a.ops.as_slice()
    else {
        return Err("裁定官运行触发缺少完整结附事件".into());
    };
    Ok(event)
}

fn event_in_frame(f: &ResolutionFrame) -> RuleResult<&AttachmentEvent> {
    let [Step {
        op: Op::BQ030AttachmentDraw {
            observation: Some(event),
        },
        ..
    }] = f.steps.as_slice()
    else {
        return Err("裁定官运行帧缺少完整原子结附事件".into());
    };
    Ok(event)
}

fn runtime_ability(event: AttachmentEvent) -> AbilitySpec {
    let mut a = definition().abilities.remove(0);
    a.ops = vec![Op::BQ030AttachmentDraw {
        observation: Some(Box::new(event)),
    }];
    a
}

fn plain_snapshot(card: &Card, region: usize) -> SourceSnapshot {
    SourceSnapshot {
        death_echo: None,
        observed_exposure: None,
        card: card.clone(),
        region: Some(region),
        observed_death: None,
                                        observed_mobility_grant: None,        source_region_instance: None,
        attachment_host_instance: None,
        play_source: None,
    }
}

impl Game {
    /// Successful actual attachment only. No targeting attempt, entry of the
    /// observer itself, host movement, or unchanged reattachment calls this.
    pub(crate) fn observe_attachment_committed(&mut self, attachment_id: &str) {
        let feast = self.bq041_observe_attachment(attachment_id);
        let mixed = self.bq031_observe_attachment(attachment_id) + feast > 0;
        let Some(attachment) = self.attachments.iter().find(|a| a.card.id == attachment_id) else {
            return;
        };
        if attachment.card.face_down || !self.attachment_host_valid(attachment) {
            return;
        }
        let Some((region, host)) = self.board(&attachment.host_id) else {
            return;
        };
        if host.face_down || catalog::card(&host.definition).kind != "character" {
            return;
        }
        let actor = host.controller;
        if self.players.get(actor).is_none_or(|p| p.eliminated) {
            return;
        }
        let observers: Vec<_> = self
            .regions
            .iter()
            .enumerate()
            .flat_map(|(r, region)| {
                region
                    .cards
                    .iter()
                    .filter(move |c| {
                        c.definition == "BQ030" && !c.face_down && c.controller == actor
                    })
                    .map(move |c| plain_snapshot(c, r))
            })
            .collect();
        let Some(source) = observers.first().cloned() else {
            return;
        };
        let attachment = attachment.card.clone();
        let host = plain_snapshot(host, region);
        let remaining = observers.iter().map(|s| s.card.id.clone()).collect();
        let event = AttachmentEvent {
            event_id: self.id(),
            attachment,
            host,
            observers,
            remaining,
        };
        if mixed {
            // The entry-order queue can now interleave each optional draw with
            // the other card's optional, targeted trigger. Full facts stay shared.
            for source in &event.observers {
                let mut part=event.clone();part.remaining=vec![source.card.id.clone()];
                self.effects.push_back(Effect::Declare { declaration: Declaration {
                    actor,source:source.clone(),ability:runtime_ability(part),
                }});
            }
            return;
        }
        self.effects.push_back(Effect::Declare {
            declaration: Declaration {
                actor,
                source,
                ability: runtime_ability(event),
            },
        });
    }

    fn bq030_order_options(&self, event: &AttachmentEvent, actor: usize) -> Vec<ChoiceOption> {
        event
            .remaining
            .iter()
            .map(|id| {
                let source = event.observers.iter().find(|s| s.card.id == *id).unwrap();
                self.option(&source.card, actor, source.region, None)
            })
            .collect()
    }

    /// Return true only when this module owns the finite attachment declaration.
    pub(crate) fn bq030_declare(&mut self, declaration: Declaration) -> RuleResult<bool> {
        if !is_attachment_declaration(&declaration) {
            return Ok(false);
        }
        let actor = declaration.actor;
        if self.players[actor].eliminated {
            return Ok(true);
        }
        let event = event_in_ability(&declaration.ability)?;
        let multiple = event.remaining.len() > 1;
        let (options, stage, kind, title, description) = if multiple {
            (
                self.bq030_order_options(event, actor),
                DeclareChoice::AttachmentOrder,
                ORDER_KIND,
                ORDER_TITLE.to_owned(),
                ORDER_DESCRIPTION,
            )
        } else {
            (
                vec![ChoiceOption {
                    id: "accept".into(),
                    label: "发动触发能力".into(),
                    card: None,
                }],
                DeclareChoice::Accept,
                "trigger",
                format!("裁定官：{}", declaration.ability.label),
                ACCEPT_DESCRIPTION,
            )
        };
        self.choice(
            actor,
            kind,
            title,
            options,
            0,
            1,
            None,
            ChoiceResolution::Declare { declaration, stage },
        );
        self.pending.as_mut().unwrap().choice.description = description.into();
        Ok(true)
    }

    pub(crate) fn bq030_choose(
        &mut self,
        declaration: Declaration,
        stage: DeclareChoice,
        selected: Vec<String>,
    ) -> RuleResult<()> {
        let mut event = event_in_ability(&declaration.ability)?.clone();
        if selected.len() > 1
            || self.players[declaration.actor].eliminated
            || !(if event.remaining.len() == 1 {
                matches!(stage, DeclareChoice::Accept)
            } else {
                matches!(stage, DeclareChoice::AttachmentOrder)
            })
        {
            return Err("裁定官结附触发排序阶段或选择数量无效".into());
        }
        let Some(selected) = selected.first() else {
            for id in &event.remaining {
                let mut part=event.clone();part.remaining=vec![id.clone()];
                self.attachment_declines.push(DeclinedObserver {turn:self.turn,event:part});
            }
            return Ok(());
        };
        let selected_id = if event.remaining.len() == 1 {
            if selected != "accept" {
                return Err("裁定官单个触发只能选择发动或跳过".into());
            }
            event.remaining[0].clone()
        } else {
            if !event.remaining.contains(selected) {
                return Err("裁定官只能选择本次结附尚未入栈的来源".into());
            }
            selected.clone()
        };
        let source = event
            .observers
            .iter()
            .find(|s| s.card.id == selected_id)
            .unwrap()
            .clone();
        let mut frame_event = event.clone();
        frame_event.remaining = vec![selected_id.clone()];
        let ability = runtime_ability(frame_event);
        let frame = self.make_frame(declaration.actor, source, &ability, vec![], vec![], None);
        self.dispatch_frame(
            frame,
            format!("裁定官：{}", ability.label),
            None,
            ResponsePolicy::Respondable,
        );
        event.remaining.retain(|id| *id != selected_id);
        if let Some(next) = event.remaining.first() {
            let source = event
                .observers
                .iter()
                .find(|s| &s.card.id == next)
                .unwrap()
                .clone();
            // One simultaneous event is fully declared before its first response.
            self.effects.push_front(Effect::Declare {
                declaration: Declaration {
                    actor: declaration.actor,
                    source,
                    ability: runtime_ability(event),
                },
            });
        }
        Ok(())
    }


    pub(crate) fn bq030_draw_one(&mut self, frame: &ResolutionFrame) -> RuleResult<()> {
        if frame.ability_key != ABILITY_KEY
            || frame.cursor != 1
            || !matches!(frame.guard, GuardState::Accepted)
        {
            return Err("裁定官抓牌只能执行已通过守卫的完整原子触发".into());
        }
        self.draw(frame.actor, 1)
    }

    fn bq030_active_event_ids(&self)->BTreeSet<String> {
        self.stack.iter().filter_map(|s|s.frame.as_ref().and_then(|f|event_in_frame(f).ok()).map(|e|e.event_id.clone()))
            .chain(self.effects.iter().filter_map(|e|match e {
                Effect::Declare{declaration:d}=>event_in_ability(&d.ability).ok(),Effect::Frame{frame:f}=>event_in_frame(f).ok(),_=>None,
            }).map(|e|e.event_id.clone()))
            .chain(self.pending.iter().filter_map(|p|match &p.resolution {
                ChoiceResolution::Declare{declaration:d,..}=>event_in_ability(&d.ability).ok(),ChoiceResolution::Frame{frame:f,..}=>event_in_frame(f).ok(),_=>None,
            }).map(|e|e.event_id.clone())).collect()
    }
    pub(crate) fn prune_attachment_declines(&mut self) {
        let active=self.bq030_active_event_ids();self.attachment_declines.retain(|d|active.contains(&d.event.event_id));
    }
}
