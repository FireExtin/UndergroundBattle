//! One frozen preparation event and controller-ordered queue for the admitted preparation cards.
use crate::{catalog, engine::RuleResult, model::*, rules::*};
use serde::{Deserialize, Serialize};
use crate::{effect_plan::Activation, plan_exec};

pub(crate) const KEY: &str = "jc035-preparation-influence";
const ORDER_KIND: &str = "jc035-preparation-order";
const ORDER_TITLE: &str = "选择下一项准备触发";
const ORDER_DESCRIPTION: &str = "选择下一项发动并入栈；强制触发必须入栈，可放弃剩余可选触发。后入栈的先结算。";

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PreparationHand {
    pub seat: usize,
    pub count: usize,
    pub eliminated: bool,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum PreparationDecision {
    Declined,
    Accepted { frame_id: String },
    Resolved { frame_id: String },
    Cancelled { frame_id: String },
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PreparationEntry {
    pub source: SourceSnapshot,
    pub decision: Option<PreparationDecision>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PreparationObservation {
    pub turn: u32,
    pub first_team: usize,
    pub event_id: Option<String>,
    pub hands: Vec<PreparationHand>,
    pub entries: Vec<PreparationEntry>,
}

fn uses(ops: &[Op]) -> bool {
    ops.iter().any(|op| match op {
        Op::BQ095Prepare { .. } | Op::WM026Prepare { .. } | Op::CQ27Prepare { .. } | Op::MSJC16Prepare { .. } | Op::BQ052Prepare { .. } | Op::WM028Prepare { .. } | Op::LC16PrepareSearch { .. } | Op::XG16PrepareTime { .. } | Op::Batch3Prepare { .. } | Op::JC035PreparedInfluence { .. } | Op::Batch20Prepare { .. } | Op::BQ085Prepare { .. } | Op::JC055PrepareTime { .. } | Op::CQ10Prepare { .. } => true,
        Op::ForEachLivingPlayer(body) | Op::ForEachLivingPlayerFromActor(body) => uses(body),
        Op::IfTargetExhausted { exhausted, ready, .. } =>
            uses(std::slice::from_ref(exhausted)) || uses(std::slice::from_ref(ready)),
        _ => false,
    })
}
fn own(a: &AbilitySpec) -> bool {
    a.key == KEY || a.event == Some(Event::Prepare) || uses(&a.ops)
        || a.modes.iter().any(|m| uses(&m.ops))
}
pub(crate) fn definition() -> Definition {
    let host = target(Zone::Region, EntityKind::Any, Relation::Any, Range::Anywhere);
    let mut attach = ability("attach", "结附目标地区", Timing::Standard,
        vec![], vec![host.clone()], vec![], None);
    attach.play_only = true;
    Definition {
        abilities: vec![attach, ability(KEY, "准备步骤触发：本地区放置1本方势力", Timing::Fast,
            vec![], vec![], vec![Op::JC035PreparedInfluence { event_id: None }], Some(Event::Prepare))],
        attachment: Some(AttachmentSpec {
            controls_host: false, host_subtype_change: SubtypeChange::None, host,
            host_icons: Icons::default(), host_temporary_icons: None, host_barrier: false,
            host_defense_bonus: 0, host_leaves: HostLeaveDestination::OwnerGraveyard,
        }),
        ..Default::default()
    }
}
fn native_preparation(id: &str) -> bool { matches!(id, "BQ095" | "ZHWM026" | "CQ27" | "MSJC16" | "BQ052" | "WM028" | "LC16" | "XG16" | "BQ079" | "BQ087" | "JC064" | "XG28" | "JC035" | "JC048" | "WM034" | "BQ091" | "JC068" | "BQ085" | "JC055" | "CQ10") }
pub(crate) fn preparation_forced(id: &str) -> bool { crate::plan_exec::event_plan(id, crate::effect_plan::Activation::Prepare).is_some_and(|a| a.mandatory) || matches!(id, "WM028" | "BQ079" | "JC064" | "JC048" | "WM034" | "JC068" | "BQ085") }
pub(crate) fn preparation_frame(f: &ResolutionFrame) -> bool { matches!(f.source.search_event.as_deref(), Some(SearchEvent::Prepare(_))) || f.ability_key == KEY || f.ability_key.starts_with("batch20-prepare-") || f.steps.iter().any(|s| uses(std::slice::from_ref(&s.op))) }
fn program(source: &mut SourceSnapshot, event_id: Option<String>) -> AbilitySpec {
    let id = source.card.definition.as_str();
    let mut a = crate::rules::definition(id).abilities.iter()
        .find(|a| a.event == Some(Event::Prepare)).unwrap().clone();
    if plan_exec::event_plan(id, crate::effect_plan::Activation::Prepare).is_some() {
        source.search_event = Some(Box::new(SearchEvent::Prepare(event_id.unwrap())));
        return a;
    }
    if id == "CQ27" {
        a.ops[0] = Op::CQ27Prepare { event_id };
        return a;
    }
    a.ops = if id == "BQ095" {vec![Op::BQ095Prepare{event_id}]} else if id == "ZHWM026" {vec![Op::WM026Prepare{event_id}]} else if id == "MSJC16" {vec![Op::MSJC16Prepare{event_id}]} else if id == "BQ052" { vec![Op::BQ052Prepare { event_id }] } else if id == "WM028" { vec![Op::WM028Prepare { event_id }] } else if id == "LC16" { vec![Op::LC16PrepareSearch { event_id }] } else if id == "XG16" { vec![Op::XG16PrepareTime { event_id }] } else if matches!(id, "XG28" | "JC064" | "BQ087" | "BQ079") { vec![Op::Batch3Prepare { event_id }] } else if id == "JC035" { vec![Op::JC035PreparedInfluence { event_id }] } else if id == "BQ085" { vec![Op::BQ085Prepare { event_id }] } else if id == "JC055" { vec![Op::JC055PrepareTime { event_id }] } else if id == "CQ10" { vec![Op::CQ10Prepare { event_id }] } else { vec![Op::Batch20Prepare { event_id }] };
    a
}
pub(crate) fn validate_play_action(id: &str, a: &Action) -> RuleResult<()> {
    if id == "JC035" && (*a != (Action {
        card_id: a.card_id.clone(), ability_id: a.ability_id.clone(), region: a.region,
        ..Action::new("play")
    }) || a.ability_id.as_deref().is_some_and(|key| key != "attach")) {
        return Err("JC035只声明本牌和结附地区，不声明准备触发或额外载荷".into());
    }
    Ok(())
}

impl Game {
    pub(crate) fn jc035_begin_preparation(&mut self) {
        if self.jc035_preparation.as_ref().is_some_and(|o| o.turn == self.turn) { return; }
        let hands = self.players.iter().map(|p| PreparationHand {
            seat: p.seat, count: p.hand.len(), eliminated: p.eliminated,
        }).collect::<Vec<_>>();
        let mut sources = self.in_play_cards().into_iter().chain(self.players.iter().filter_map(|p|p.society_zone.card.as_ref().filter(|c|c.definition=="MSJC16" || plan_exec::event_plan(&c.definition, Activation::Prepare).is_some()).map(|c|(None,c))))
            .filter(|(_, c)| !c.face_down && !self.text_blanked(c) && self.players.get(c.controller).is_some_and(|p| !p.eliminated))
            .filter(|(_, c)| !matches!(c.definition.as_str(),"JC035"|"ZHWM026") || hands.iter().any(|h|
                !h.eliminated && self.team(h.seat) != self.team(c.controller) && h.count <= 3))
            .filter(|(_,c)|c.definition!="MSJC16"||self.turn==1)
            .filter(|(_, c)| c.definition != "WM028" || self.team(c.controller) == self.first_team)
            .filter(|(_, c)| c.definition != "BQ087" || self.bq095_reference_cards(c).iter().any(|grave| grave.owner==self.bq095_reference_seat(c) && catalog::catalog().cards.iter().any(|d|d.id==grave.definition && d.kind=="character")))
            .filter_map(|(region, c)| {
                let plan = plan_exec::event_plan(&c.definition, Activation::Prepare);
                if plan.is_none() && !native_preparation(&c.definition) { return None; }
                let source = self.source_snapshot(c, region);
                plan.and_then(|a| a.condition.as_ref())
                    .is_none_or(|cond| self.plan_condition(cond, c.controller, &source, None)).then_some(source)
            }).collect::<Vec<_>>();
        // Seat ordering between teammates is the existing project contract;
        // each controller explicitly chooses its own simultaneous order.
        sources.sort_by_key(|s| (self.team(s.card.controller) != self.first_team, s.card.controller, s.card.id.clone()));
        let event_id = (!sources.is_empty()).then(|| self.id());
        self.jc035_preparation = Some(PreparationObservation {
            turn: self.turn, first_team: self.first_team, event_id: event_id.clone(), hands,
            entries: sources.iter().cloned().map(|source| PreparationEntry { source, decision: None }).collect(),
        });
        for mut source in sources {
            let ability = program(&mut source, event_id.clone());
            self.effects.push_back(Effect::Declare { declaration: Declaration {
                actor: source.card.controller, source, ability,
            }});
        }
    }
    fn jc035_options(&self, ds: &[Declaration]) -> Vec<ChoiceOption> {
        ds.iter().map(|d| {
            let mut o = self.option(&d.source.card, d.actor, d.source.region, None);
            o.label = format!("{}：{}", catalog::card(&d.source.card.definition).name, d.ability.label);
            o
        }).collect()
    }
    fn jc035_offer_order(&mut self, ds: Vec<Declaration>) {
        self.choice(ds[0].actor, ORDER_KIND, ORDER_TITLE.into(), self.jc035_options(&ds), usize::from(ds.iter().any(|d| preparation_forced(&d.source.card.definition))), 1, None,
            ChoiceResolution::JC035PreparationOrder { declarations: ds });
        self.pending.as_mut().unwrap().choice.description = ORDER_DESCRIPTION.into();
    }
    pub(crate) fn jc035_declare(&mut self, d: Declaration) -> bool {
        if !own(&d.ability) { return false; }
        let mut ds = vec![d];
        while self.effects.front().is_some_and(|e| matches!(e, Effect::Declare { declaration: next }
            if next.actor == ds[0].actor && own(&next.ability))) {
            if let Some(Effect::Declare { declaration: next }) = self.effects.pop_front() {
                ds.push(next);
            }
        }
        if self.players[ds[0].actor].eliminated {
            self.jc035_decline(&ds);
        } else { self.jc035_offer_order(ds); }
        true
    }
    fn jc035_decline(&mut self, ds: &[Declaration]) {
        if let Some(o) = &mut self.jc035_preparation {
            for entry in &mut o.entries {
                if ds.iter().any(|d| d.source.card.id == entry.source.card.id) {
                    entry.decision = Some(PreparationDecision::Declined);
                }
            }
        }
    }
    pub(crate) fn jc035_choose_order(&mut self, mut ds: Vec<Declaration>, a: &Action, selected: &[String]) -> RuleResult<()> {
        if *a != (Action { choice_id: a.choice_id.clone(), selected: Some(selected.to_vec()), ..Action::new("choose") })
            || selected.len() > 1 || ds.is_empty() {
            return Err("JC035准备选择只可发动一项或放弃剩余项".into());
        }
        if selected.is_empty() {
            if ds.iter().any(|d| preparation_forced(&d.source.card.definition)) { return Err("剩余强制准备触发不能放弃".into()); }
            self.jc035_decline(&ds); return Ok(());
        }
        let index = ds.iter().position(|d| d.source.card.id == selected[0]).ok_or("JC035准备来源不在待选列表")?;
        let d = ds.remove(index);
        if plan_exec::ability_plan(&d.source.card.definition, &d.ability.key).is_some_and(|a| a.shared_by_name) {
            let name = d.source.card.name();
            let (siblings, remaining): (Vec<_>, _) = ds.into_iter().partition(|other|
                other.actor == d.actor && other.source.card.name() == name);
            self.jc035_decline(&siblings);
            ds = remaining;
        }
        let optional = plan_exec::ability_plan(&d.source.card.definition, &d.ability.key)
            .and_then(|p| p.targets.first()?.optional_unless.as_ref());
        if !d.ability.targets.is_empty() && !optional.is_some_and(|c| self.plan_condition(c, d.actor, &d.source, None)) {
            let options = self.binding_options(d.actor, &d.source, &d.ability.targets[0]);
            if options.is_empty() && optional.is_none() {
                self.jc035_decline(&[d]); if !ds.is_empty() { self.jc035_offer_order(ds); }
                return Ok(());
            } else if !options.is_empty() {
                let (kind,title)=if optional.is_some() { ("prepare-target","可指定一个本方角色") } else if d.ability.targets[0].zone == Zone::Player {("prepare-target","选择准备触发的目标玩家")} else if d.source.card.definition=="CQ08" {("prepare-target","选择独有吸血鬼进场的目标地区")} else if d.source.card.definition=="CQ10" {("cq10-preparation-target","选择朱苏德拉准备效果的目标地区")} else if d.source.card.definition=="BQ087" {("batch3-bq087-target","选择本方墓地角色，结算时进入随机地区")} else if d.source.card.definition=="LC16" {("lc16-preparation-target","选择江月准备效果的目标地区")} else {("jc055-preparation-target","选择放置时间标志的角色或附属")};
                self.choice(d.actor, kind, title.into(), options, usize::from(optional.is_none()), 1, None,
                    ChoiceResolution::JC055PreparationTarget { declaration: d, remaining: ds });
                return Ok(());
            }
        }
        self.finish_preparation_declaration(d, ds, vec![], None);
        Ok(())
    }

    fn finish_preparation_declaration(&mut self, d: Declaration, ds: Vec<Declaration>, targets: Vec<BoundTarget>, region: Option<usize>) {
        let frame = self.make_frame(d.actor, d.source.clone(), &d.ability, targets, vec![], region);
        self.dispatch_frame(frame, format!("{}：{}", catalog::card(&d.source.card.definition).name, d.ability.label), None, ResponsePolicy::Respondable);
        let frame_id = self.stack.last().unwrap().id.clone();
        self.jc035_preparation.as_mut().unwrap().entries.iter_mut().find(|e| e.source.card.id == d.source.card.id)
            .unwrap().decision = Some(PreparationDecision::Accepted { frame_id });
        if !ds.is_empty() { self.jc035_offer_order(ds); }
    }
    pub(crate) fn jc055_preparation_target(&mut self, d: Declaration, ds: Vec<Declaration>, a: &Action, selected: &[String]) -> RuleResult<()> {
        if *a != (Action { choice_id: a.choice_id.clone(), selected: Some(selected.to_vec()), ..Action::new("choose") }) {
            return Err("准备目标不能夹带额外声明".into());
        }
        let spec = &d.ability.targets[0];
        let mut region = None;
        let mut targets = vec![];
        if let Some(id) = selected.first() {
            if !self.valid_binding(d.actor, &d.source, spec, id) { return Err("准备目标失效".into()); }
            let public = self.public_target(d.actor, &d.source, spec, id);
            if spec.zone == Zone::Region { region = public.region; }
            targets.push(BoundTarget { id: id.clone(), spec: spec.clone(), public, region_instance: region.map(|r|self.regions[r].card.id.clone()) });
        }
        self.finish_preparation_declaration(d, ds, targets, region);
        Ok(())
    }
    pub(crate) fn jc035_cancel_guarded_frame(&mut self,f:&ResolutionFrame) {
        if !preparation_frame(f) { return; }
        let entry=self.jc035_preparation.as_mut().and_then(|o|o.entries.iter_mut().find(|e|e.source.card.id==f.source.card.id)).unwrap();
        entry.decision=Some(PreparationDecision::Cancelled{frame_id:f.frame_id.clone()});
    }
    pub(crate) fn mark_preparation_resolved(&mut self, f: &ResolutionFrame) {
        let entry = self.jc035_preparation.as_mut().unwrap().entries.iter_mut()
            .find(|e| e.source.card.id == f.source.card.id).unwrap();
        entry.decision = Some(PreparationDecision::Resolved { frame_id: f.frame_id.clone() });
    }
    pub(crate) fn jc035_resolve(&mut self, f: &ResolutionFrame) -> RuleResult<()> {
        self.mark_preparation_resolved(f);
        if f.source.card.definition == "WM028" { return Ok(()); }
        if f.source.card.definition=="MSJC16" {return self.mill_cards_with_cause(f.actor,3,Some(f));}
        if f.source.card.definition == "ZHWM026" {self.wm026_prepare_resolve(f); return Ok(());}
        if f.source.card.definition == "BQ095" {self.effects.push_front(Effect::Discard{seat:f.actor,amount:1,redraw:false,optional:false});self.effects.push_front(Effect::Draw{seat:f.actor,count:2});return Ok(());}
        if f.source.card.definition == "BQ052" { self.bq052_generate(f.actor); return Ok(()); }
        if f.source.card.definition == "LC16" { self.lc16_search_start(f); return Ok(()); }
        if f.source.card.definition == "CQ10" { self.cq10_prepare(f); return Ok(()); }
        if f.source.card.definition == "XG28" { return self.mill_cards_with_cause(f.actor, 1, Some(f)); }
        if f.source.card.definition == "JC064" { self.jc064_upkeep_start(f); return Ok(()); }
        if f.source.card.definition == "BQ079" { self.bq079_upkeep_start(f); return Ok(()); }
        if f.source.card.definition == "BQ087" {
            let regions=self.regions.iter().enumerate().filter(|(_,r)|!r.vacant).map(|(i,_)|i).collect::<Vec<_>>();
            if !regions.is_empty() { let region=regions[self.random_below(regions.len())]; self.own_graveyard_entry(&f.source.card,f.actor,region,&f.targets[0].id)?; }
            return Ok(());
        }
        if f.source.card.definition == "BQ085" { return self.bq085_upkeep_start(f.clone()); }
        if f.source.card.definition == "JC055" { self.jc055_prepare_time(f); return Ok(()); }
        if f.source.card.definition == "XG16" { self.xg16_prepare_time(f); return Ok(()); }
        if f.source.card.definition != "JC035" { return self.batch20_prepare_resolve(f); }
        if let Some(r) = f.source.region.filter(|r| self.regions.get(*r).is_some_and(|region|
            !region.vacant && f.source.source_region_instance.as_ref() == Some(&region.card.id))) {
            self.place_influence(f.actor, r, 1);
        }
        Ok(())
    }
}
