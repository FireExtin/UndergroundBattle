//! Scarab Industry: exact subtitle costs, actual entry/sealing observations,
//! and one-step monetary credits. No synthetic asset or second payment engine.
use crate::{catalog, engine::RuleResult, model::*, rules::*};
use serde::{Deserialize, Serialize};
pub(crate) const CARDS: &[&str] = &["BQ092", "BQ093"];
pub(crate) const FUND: &str = "import20-bq092-step-resource";
pub(crate) const HAND: &str = "import20-bq092-hand-contest";
pub(crate) const MILL: &str = "import20-bq093-entry-mill";
pub(crate) const SEALED: &str = "import20-bq093-sealed-investigation";
const SUBTITLE: &str = "圣甲虫产业";
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct IndustryEvent {
    pub event_id: String,
    pub turn: u32,
    pub subject: Card,
    pub host: Option<SourceSnapshot>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct IndustryBonus {
    pub target_instance: String,
    pub turn: u32,
    pub source: Box<ResolutionFrame>,
}
use crate::rules::same;
fn industry(c: &Card) -> bool {
    !c.face_down
        && catalog::card(&c.definition).subtitle.as_deref() == Some(SUBTITLE)
        && catalog::has_kind(catalog::card(&c.definition), "attachment")
}
pub(crate) fn definition(id: &str) -> Option<Definition> {
    if !CARDS.contains(&id) {
        return None;
    }
    let mut d = attachment_definition(target(
        Zone::Region,
        EntityKind::Any,
        Relation::Any,
        Range::Anywhere,
    ));
    if id == "BQ092" {
        let mut a = ability(
            FUND,
            "快速行动：横置本牌及另一个本方产业附属，获得本步骤费用1",
            Timing::Fast,
            vec![Cost::ExhaustSource, Cost::IndustryExhaustOther],
            vec![],
            vec![Op::IndustryStepResource],
            None,
        );
        a.activation_only = true;
        d.abilities.push(a);
        d.abilities
            .push(crate::import20_contest::hand_ability(id).unwrap());
    } else {
        d.abilities.push(ability(
            MILL,
            "本方圣甲虫产业附属进场：将本人牌库顶置于墓地",
            Timing::Fast,
            vec![],
            vec![],
            vec![Op::IndustryMill { observation: None }],
            Some(Event::IndustryAttachmentEntered),
        ));
        d.abilities.push(ability(
            SEALED,
            "角色牌封印到本方产业附属：该附属本回合获得调查1",
            Timing::Fast,
            vec![],
            vec![],
            vec![Op::IndustryInvestigation { observation: None }],
            Some(Event::IndustryCharacterSealed),
        ));
    }
    Some(d)
}
fn canonical(id: &str, a: &AbilitySpec) -> Option<AbilitySpec> {
    let mut expected = definition(id)?
        .abilities
        .into_iter()
        .find(|b| b.key == a.key)?;
    if matches!(a.key.as_str(), MILL | SEALED) {
        expected.ops = a.ops.clone();
        match a.ops.as_slice() {
            [Op::IndustryMill { .. }] if a.key == MILL => {}
            [Op::IndustryInvestigation { .. }] if a.key == SEALED => {}
            _ => return None,
        }
    }
    Some(expected)
}
pub(crate) fn validate_ability(id: &str, a: &AbilitySpec) -> RuleResult<()> {
    if canonical(id, a).is_none_or(|b| !same(a, &b)) {
        return Err("产业能力须保留完整原费用、事件和操作".into());
    }
    Ok(())
}
pub(crate) fn validate_action(id: &str, a: &Action) -> RuleResult<()> {
    if !CARDS.contains(&id) {
        return Ok(());
    }
    let expected = match a.kind.as_str() {
        "play" if a.ability_id.as_deref().is_none_or(|k| k == "attach") => Action {
            card_id: a.card_id.clone(),
            region: a.region,
            ability_id: a.ability_id.clone(),
            ..Action::new("play")
        },
        "activate" if id == "BQ092" && a.ability_id.as_deref() == Some(FUND) => Action {
            card_id: a.card_id.clone(),
            ability_id: a.ability_id.clone(),
            cost_selected: a.cost_selected.clone(),
            ..Action::new("activate")
        },
        "activate" if id == "BQ092" && a.ability_id.as_deref() == Some(HAND) => Action {
            card_id: a.card_id.clone(),
            ability_id: a.ability_id.clone(),
            ..Action::new("activate")
        },
        _ => return Err("产业只接受原结附、快速费用或神秘学博弈行动".into()),
    };
    if *a != expected {
        return Err("产业行动不可夹带额外载荷".into());
    }
    Ok(())
}
impl Game {
    pub(crate) fn industry_cost_candidates(&self, actor: usize, source: &str) -> Vec<String> {
        self.attachments
            .iter()
            .filter(|a| {
                a.card.id != source
                    && a.card.controller == actor
                    && !a.card.exhausted
                    && industry(&a.card)
                    && self.attachment_host_valid(a)
            })
            .map(|a| a.card.id.clone())
            .collect()
    }
    pub(crate) fn industry_pay_other(
        &mut self,
        actor: usize,
        source: &SourceSnapshot,
        a: &Action,
    ) -> RuleResult<PaidCost> {
        let ids = a
            .cost_selected
            .as_ref()
            .filter(|v| v.len() == 1)
            .ok_or("须横置另一个本方圣甲虫产业附属")?;
        let (_, c) = self
            .in_play(&ids[0])
            .filter(|(_, c)| {
                c.id != source.card.id
                    && c.controller == actor
                    && !c.exhausted
                    && industry(c)
                    && self
                        .attachments
                        .iter()
                        .any(|att| att.card.id == c.id && self.attachment_host_valid(att))
            })
            .ok_or("产业横置费用须为另一个未横置本方产业附属")?;
        let receipt = self.source_snapshot(c, self.in_play(&c.id).and_then(|(r, _)| r));
        self.board_mut(&ids[0]).unwrap().exhausted = true;
        Ok(PaidCost::IndustryExhausted(Box::new(receipt)))
    }
    fn industry_sources(&self, actor: usize) -> Vec<SourceSnapshot> {
        self.attachments
            .iter()
            .filter(|a| {
                a.card.definition == "BQ093"
                    && a.card.controller == actor
                    && !a.card.face_down
                    && self.attachment_host_valid(a)
            })
            .map(|a| self.source_snapshot(&a.card, self.attachment_region(a)))
            .collect()
    }
    pub(crate) fn observe_industry_entry(&mut self, subject: &SourceSnapshot) {
        if !industry(&subject.card) {
            return;
        }
        let sources = self.industry_sources(subject.card.controller);
        if sources.is_empty() {
            return;
        }
        let event = IndustryEvent {
            event_id: self.id(),
            turn: self.turn,
            subject: subject.card.clone(),
            host: None,
        };
        self.industry_declare(sources, event, false);
    }
    pub(crate) fn observe_industry_sealed(&mut self, sealed: &Card, host_id: &str) {
        if catalog::card(&sealed.definition).kind != "character" {
            return;
        }
        let Some(a) = self
            .attachments
            .iter()
            .find(|a| a.card.id == host_id && industry(&a.card) && self.attachment_host_valid(a))
        else {
            return;
        };
        let host = self.source_snapshot(&a.card, self.attachment_region(a));
        let sources = self.industry_sources(a.card.controller);
        if sources.is_empty() {
            return;
        }
        let event = IndustryEvent {
            event_id: self.id(),
            turn: self.turn,
            subject: sealed.clone(),
            host: Some(host),
        };
        self.industry_declare(sources, event, true);
    }
    fn industry_declare(
        &mut self,
        sources: Vec<SourceSnapshot>,
        event: IndustryEvent,
        sealed: bool,
    ) {
        for source in sources {
            let key = if sealed { SEALED } else { MILL };
            let mut ability = definition("BQ093")
                .unwrap()
                .abilities
                .into_iter()
                .find(|a| a.key == key)
                .unwrap();
            ability.ops = vec![if sealed {
                Op::IndustryInvestigation {
                    observation: Some(Box::new(event.clone())),
                }
            } else {
                Op::IndustryMill {
                    observation: Some(Box::new(event.clone())),
                }
            }];
            self.effects.push_back(Effect::Declare {
                declaration: Declaration {
                    actor: source.card.controller,
                    source,
                    ability,
                },
            });
        }
    }
    pub(crate) fn industry_gain_resource(&mut self, f: &ResolutionFrame) -> RuleResult<()> {
        if f.ability_key != FUND {
            return Err("非基金中心费用效果".into());
        }
        let step = self.resource_step().ok_or("当前没有有效步骤")?;
        let credit = crate::step_resources::StepCredit {
            id: self.id(),
            actor: f.actor,
            turn: self.turn,
            step,
            source: Box::new(f.clone()),
        };
        self.step_resources.push(credit);
        Ok(())
    }
    pub(crate) fn industry_resolve_bonus(&mut self, f: &ResolutionFrame) -> RuleResult<()> {
        let [Step {
            op: Op::IndustryInvestigation {
                observation: Some(e),
            },
            ..
        }] = f.steps.as_slice()
        else {
            return Err("产业调查缺少原封印事件".into());
        };
        let h = e.host.as_ref().unwrap();
        if self.in_play(&h.card.id).is_some_and(|(_, c)| industry(c)) {
            self.industry_bonuses.push(IndustryBonus {
                target_instance: h.card.id.clone(),
                turn: self.turn,
                source: Box::new(f.clone()),
            });
        }
        Ok(())
    }
    pub(crate) fn industry_investigation(&self, c: &Card) -> u32 {
        if !industry(c) {
            return 0;
        }
        self.industry_bonuses
            .iter()
            .filter(|b| b.target_instance == c.id && b.turn == self.turn)
            .count() as u32
    }
}
