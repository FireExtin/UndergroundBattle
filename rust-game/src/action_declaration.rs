//! Collect play and activation choices before committing the ordinary command.
use crate::{effect_plan::PlanCost, engine::RuleResult, model::*, rules::*};
use serde::{Deserialize, Serialize};

pub(crate) const ENTRY: &str = "declare-entry";

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ActionDeclaration {
    source: SourceSnapshot,
    pub(crate) action: Action,
    free: bool,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub enum ActionField {
    Mode,
    Region,
    Target,
    Selected,
    NextTarget,
    Payment,
    NextCost,
}

impl ActionField {
    fn fill(self, a: &mut Action, ids: Vec<String>) {
        match self {
            Self::Mode => a.option = ids.into_iter().next(),
            Self::Region => a.region = Some(ids[0]["region:".len()..].parse().unwrap()),
            Self::Target => a.target_id = ids.into_iter().next(),
            Self::Selected => a.selected = Some(ids),
            Self::NextTarget => a.selected.get_or_insert_with(Vec::new).extend(ids),
            Self::Payment => a.cost_selected = Some(ids),
            Self::NextCost => a.cost_selected.get_or_insert_with(Vec::new).extend(ids),
        }
    }
}

struct Pick {
    field: ActionField,
    title: String,
    options: Vec<ChoiceOption>,
    min: usize,
    max: usize,
}

fn destination(ops: &[Op]) -> bool {
    ops.iter().any(|op| matches!(op, Op::Move(_, Destination::HiddenInChosenRegion) | Op::MSJC16Revive))
}

fn group_cost(cost: &Cost) -> bool {
    match cost {
        Cost::MSJC12ExhaustTrio | Cost::BQ052SacrificeThree | Cost::TK008SacrificeThree | Cost::MSWM03Payment => true,
        Cost::Plan(r) => {
            matches!(r.cost(), PlanCost::SealCards { count: 2, .. } | PlanCost::BottomSeals { count: 2, .. } | PlanCost::RemoveTime { source: false, count: Some(_) } | PlanCost::ExhaustAttachment { name: None })
        }
        _ => false,
    }
}

pub(crate) fn needs_declaration(c: &Card, spec: &AbilitySpec) -> bool {
    let slots = crate::plan_exec::active_targets(c, &spec.key, &spec.targets);
    (spec.key == "attach" && crate::batch4_plans::is_plan(c))
        || !spec.modes.is_empty()
        || slots.len() > 1
        || slots.first().is_some_and(|s| s.max > 1 || s.range == Range::ShooterRegion)
        || !slots.is_empty() && destination(&spec.ops)
        || spec.costs.iter().any(group_cost)
}

pub(crate) fn opening(c: &Card, a: &Action) -> Option<&'static AbilitySpec> {
    if *a != (Action { card_id: a.card_id.clone(), ability_id: a.ability_id.clone(), ..Action::new(&a.kind) }) {
        return None;
    }
    let mut abilities = crate::rules::definition(&c.definition).abilities.iter().filter(|s| {
        s.event.is_none()
            && !(a.kind == "play" && s.activation_only || a.kind == "activate" && s.play_only)
            && a.ability_id.as_ref().is_none_or(|key| key == &s.key)
    });
    let spec = abilities.next()?;
    (abilities.next().is_none() && needs_declaration(c, spec)).then_some(spec)
}

fn mode_pick(title: &str, modes: &[(&str, &str)]) -> Pick {
    Pick {
        field: ActionField::Mode,
        title: title.into(),
        min: 1,
        max: 1,
        options: modes
            .iter()
            .map(|&(id, label)| ChoiceOption { id: id.into(), label: label.into(), card: None })
            .collect(),
    }
}

impl Game {
    pub(crate) fn entry_action(&self, c: &Card, kind: &str) -> Option<(Action, String)> {
        let staged = match kind {
            "deploy" => {
                matches!(c.definition.as_str(), "BQ029" | "CQ24" | "BQ033")
                    || self.core_zones.iter().any(|z| z.rest > 0 && z.card.as_ref().is_some_and(|core| core.id == c.id))
            }
            "reveal" => c.definition == "BQ033",
            _ => false,
        };
        staged.then(|| {
            (
                Action { card_id: Some(c.id.clone()), ability_id: Some(ENTRY.into()), ..Action::new(kind) },
                format!("{} {}", if kind == "deploy" { "派遣" } else { "现身" }, c.name()),
            )
        })
    }

    pub(crate) fn begin_entry(&mut self, seat: usize, source: SourceSnapshot, action: Action) -> RuleResult<()> {
        if self.entry_action(&source.card, &action.kind).is_none_or(|(entry, _)| entry != action) {
            return Err("请选择当前派遣或现身行动".into());
        }
        self.advance_action_declaration(seat, ActionDeclaration { source, action, free: false })
    }

    fn next_entry_pick(&self, seat: usize, d: &ActionDeclaration) -> Option<Pick> {
        let c = &d.source.card;
        if d.action.kind == "deploy" && !self.enters_with_chaos(c) && d.action.region.is_none() {
            let options = self
                .regions
                .iter()
                .enumerate()
                .map(|(r, tile)| ChoiceOption {
                    id: format!("region:{r}"),
                    label: format!("地区{} · {}", r + 1, tile.card.name()),
                    card: None,
                })
                .collect();
            return Some(Pick {
                field: ActionField::Region, title: "选择派遣地区".into(), options, min: 1, max: 1
            });
        }
        if c.definition == "BQ033" {
            return d.action.cost_selected.is_none().then(|| {
                let options = self.anchor_payment_options(seat);
                Pick {
                    field: ActionField::Payment, title: "选择要洗回的精神锚点".into(), min: 1, max: 1, options
                }
            });
        }
        d.action.option.is_none().then(|| {
            let extra = match c.definition.as_str() {
                "BQ029" => ("pay-extra-1", "额外支付1"),
                "CQ24" => ("pay-extra-3", "额外支付3"),
                _ => ("honor-rest", "以名誉支付全部休整"),
            };
            mode_pick("选择支付方式", &[("normal", "正常支付"), extra])
        })
    }

    fn commit_declaration(&mut self, seat: usize, d: ActionDeclaration) -> RuleResult<()> {
        let mut a = d.action;
        if a.ability_id.as_deref() == Some(ENTRY) {
            a.ability_id = None;
        }
        if a.kind == "play" && crate::batch4_plans::is_plan(&d.source.card) {
            a.target_id = Some(format!("society:p{seat}"));
        }
        if a.option.as_deref() == Some("normal") {
            a.option = None;
        }
        self.apply_command(seat, a, d.free.then_some(&d.source.card), None, None)
    }

    pub(crate) fn begin_action_declaration(
        &mut self,
        seat: usize,
        source: SourceSnapshot,
        mut action: Action,
        spec: &AbilitySpec,
        free: bool,
    ) -> RuleResult<()> {
        action.ability_id = Some(spec.key.clone());
        self.advance_action_declaration(seat, ActionDeclaration { source, action, free })
    }

    fn next_action_pick(&self, seat: usize, d: &ActionDeclaration) -> Option<Pick> {
        use ActionField::*;
        let a = &d.action;
        let c = &d.source.card;
        if a.ability_id.as_deref() == Some(ENTRY) {
            return self.next_entry_pick(seat, d);
        }
        if a.kind == "play" && crate::batch4_plans::is_plan(c) {
            return a
                .option
                .is_none()
                .then(|| mode_pick("选择计划的打出方式", &[("normal", "正面打出"), ("secret-plan", "秘密打出")]));
        }
        let spec = crate::rules::definition(&c.definition)
            .abilities
            .iter()
            .find(|s| Some(&s.key) == a.ability_id.as_ref())
            .unwrap();
        let mode = spec.modes.iter().find(|m| Some(&m.key) == a.option.as_ref());
        let maximum_modes = crate::plan_exec::ability_plan(&c.definition, &spec.key).and_then(|p| p.maximum_modes);
        if !spec.modes.is_empty() && mode.is_none() && (maximum_modes.is_none() || a.selected.is_none()) {
            return Some(Pick {
                field: if maximum_modes.is_some() { Selected } else { Mode },
                title: "选择模式".into(),
                min: usize::from(maximum_modes.is_none()),
                max: maximum_modes.unwrap_or(1),
                options: spec
                    .modes
                    .iter()
                    .map(|m| ChoiceOption { id: m.key.clone(), label: m.label.clone(), card: None })
                    .collect(),
            });
        }
        let slots = mode
            .map_or_else(|| crate::plan_exec::active_targets(c, &spec.key, &spec.targets), |m| m.targets.as_slice());
        let mut source = d.source.clone();
        if slots.first().is_some_and(|s| s.range == Range::ShooterRegion) {
            if let Some(shooter) = &a.selected {
                source.observed_instance = Some(shooter[0].clone());
            } else {
                let slot = target(Zone::Board, EntityKind::Character, Relation::ControlledByActor, Range::Anywhere);
                return Some(Pick {
                    field: Selected,
                    title: "选择本方射手".into(),
                    options: self.binding_options(seat, &source, &slot),
                    min: 1,
                    max: 1,
                });
            }
        }
        for (i, slot) in slots.iter().enumerate() {
            let field = match (c.definition.as_str(), i) {
                ("JC062", _) | ("XG19" | "MSJC14", 1) | ("JC065", 2) => Selected,
                ("XQ20", _) | ("BQ050", _) if slots.len() > 1 => NextTarget,
                _ if slots.len() > 1
                    && (slots[0].zone == Zone::SourceSeals
                        || crate::plan_exec::ability_plan(&c.definition, &spec.key).is_some()) =>
                {
                    NextTarget
                }
                _ if slot.zone == Zone::Region => Region,
                _ => Target,
            };
            let missing = match field {
                Region => a.region.is_none(),
                Target => a.target_id.is_none(),
                NextTarget => a.selected.as_ref().map_or(0, Vec::len) == i,
                _ => a.selected.is_none(),
            };
            if missing {
                let mut options = self.binding_options(seat, &source, slot);
                if c.definition == "XG19" && i == 1 {
                    options.retain(|o| self.board(&o.id).map(|(r, _)| r) == a.region);
                }
                let title = match (c.definition.as_str(), i) {
                    ("JC062", _) | ("XG19", 1) => "选择零至两个暗藏者".into(),
                    ("JC065", 1) => "选择牺牲暗藏者的对手".into(),
                    ("JC065", 2) => "选择被遏制的玩家".into(),
                    ("XQ20", 0) => "选择移出指示物的角色或附属".into(),
                    ("XQ20", 1) => "选择接收指示物的角色或附属".into(),
                    _ if slot.zone == Zone::Region => "选择目标地区".into(),
                    _ => format!("选择第{}个目标", i + 1),
                };
                return Some(Pick { field, title, options, min: slot.min, max: slot.max });
            }
        }
        if a.region.is_none() && destination(mode.map_or(&spec.ops, |m| &m.ops)) {
            let slot = target(Zone::Region, EntityKind::Any, Relation::Any, Range::Anywhere);
            return Some(Pick {
                field: Region,
                title: "选择目的地区".into(),
                options: self.binding_options(seat, &source, &slot),
                min: 1,
                max: 1,
            });
        }
        if d.free {
            return None;
        }
        let cost = spec.costs.iter().find(|c| group_cost(c))?;
        if let Cost::Plan(reference) = cost {
            if let PlanCost::RemoveTime { count: Some(count), .. } = reference.cost() {
                return a.cost_selected.is_none().then(|| Pick {
                    field: Payment, title: "选择移除的时间标志".into(), options: self.time_cost_options(seat, true),
                    min: *count, max: *count,
                });
            }
        }
        let (field, cards, n, title) = match cost {
            Cost::MSWM03Payment => match a.cost_selected.as_deref().unwrap_or_default().len() {
                0 => (NextCost, self.players[seat].hand.iter().collect(), 1, "选择要弃的手牌"),
                1 => (NextCost, self.mswm03_criminals(seat), 1, "选择要横置的本方罪犯"),
                _ => return None,
            },
            _ if a.cost_selected.is_some() => return None,
            Cost::MSJC12ExhaustTrio => (Payment, self.msjc12_candidates(seat, &spec.key), 3, "选择要横置的三个角色"),
            Cost::BQ052SacrificeThree => (Payment, self.bq052_tentacles(seat), 3, "选择要牺牲的三个触手"),
            Cost::TK008SacrificeThree => (Payment, self.cq11_cultists(seat), 3, "选择要牺牲的三个邪教徒"),
            Cost::Plan(r) if matches!(r.cost(), PlanCost::ExhaustAttachment { .. }) =>
                (Payment, self.plan_cost_cards(r.cost(), seat, &source), 1, "选择要横置的附属"),
            Cost::Plan(r) => (Payment, self.plan_cost_cards(r.cost(), seat, &source), 2, "选择两张支付费用的牌"),
            _ => return None,
        };
        let options =
            cards.into_iter().map(|c| self.option(c, seat, self.in_play(&c.id).and_then(|(r, _)| r), None)).collect();
        Some(Pick { field, title: title.into(), options, min: n, max: n })
    }

    // Check for one payable completion, so a choice never strands the player partway through a declaration.
    fn can_finish_declaration(&self, seat: usize, d: &ActionDeclaration) -> bool {
        let Some(pick) = self.next_action_pick(seat, d) else {
            return self.clone().commit_declaration(seat, d.clone()).is_ok();
        };
        let finish = |ids| {
            let mut next = d.clone();
            pick.field.fill(&mut next.action, ids);
            self.can_finish_declaration(seat, &next)
        };
        if pick.min == 1 && pick.max == 1 {
            pick.options.iter().any(|o| finish(vec![o.id.clone()]))
        } else {
            pick.options.len() >= pick.min && finish(pick.options.iter().take(pick.min).map(|o| o.id.clone()).collect())
        }
    }

    fn advance_action_declaration(&mut self, seat: usize, d: ActionDeclaration) -> RuleResult<()> {
        let Some(mut pick) = self.next_action_pick(seat, &d) else {
            return self.commit_declaration(seat, d);
        };
        if pick.min == 1 && pick.max == 1 {
            pick.options.retain(|o| {
                let mut next = d.clone();
                pick.field.fill(&mut next.action, vec![o.id.clone()]);
                self.can_finish_declaration(seat, &next)
            });
            if pick.options.is_empty() {
                return Err("没有可声明的合法选项".into());
            }
        } else if !self.can_finish_declaration(seat, &d) {
            return Err("当前无法支付费用或指定足够的合法目标".into());
        }
        self.choice(
            seat,
            "actionDeclaration",
            format!("{}：{}", crate::batch3_trap::source_label(&d.source), pick.title),
            pick.options,
            pick.min,
            pick.max,
            None,
            ChoiceResolution::ActionDeclaration { draft: Box::new(d), field: pick.field },
        );
        Ok(())
    }

    pub(crate) fn choose_action_declaration(
        &mut self,
        seat: usize,
        mut d: ActionDeclaration,
        field: ActionField,
        ids: Vec<String>,
    ) -> RuleResult<()> {
        field.fill(&mut d.action, ids);
        self.advance_action_declaration(seat, d)
    }
}
