//! BQ041 freezes a successful Blood attachment to a personal character in its
//! region. The targeted enemy, rather than the observer, pays or discards.
use crate::{catalog, engine::RuleResult, model::*, rules::*};
use serde::{Deserialize, Serialize};

pub(crate) const KEY: &str = "batch4-bq041-blood-demand";
const PAY_TITLE: &str = "欢宴：支付2，否则弃一张手牌";
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BloodAttachment { pub event_id: String, pub turn: u32, pub attachment: Attachment, pub host: SourceSnapshot }

pub(crate) fn definition() -> Definition {
    let mut d = crate::rules::attachment_definition(target(Zone::Region, EntityKind::Any, Relation::Any, Range::Anywhere));
    d.traits.retreat = true;
    d.abilities.push(ability(KEY, "鲜血结附本地区本方角色：目标敌方支付2或弃1", Timing::Fast, vec![],
        vec![target(Zone::Player, EntityKind::Any, Relation::EnemyTeam, Range::Anywhere)],
        vec![Op::BQ041BloodDemand { observation: None }], Some(Event::BQ041BloodAttached)));
    d
}
pub(crate) fn canonical(a: &AbilitySpec) -> Option<AbilitySpec> {
    let mut expected = definition().abilities.into_iter().find(|b| b.key == a.key)?;
    if let [Op::BQ041BloodDemand { observation }] = a.ops.as_slice() {
        if a.key == KEY { expected.ops = vec![Op::BQ041BloodDemand { observation: observation.clone() }]; }
    }
    Some(expected)
}
pub(crate) fn validate_action(a: &Action) -> RuleResult<()> {
    if a.kind != "play" || a.ability_id.as_deref().is_some_and(|k| k != "attach")
        || *a != (Action { card_id: a.card_id.clone(), ability_id: a.ability_id.clone(), region: a.region, ..Action::new("play") }) {
        return Err("欢宴只可按原地区目标打出结附".into());
    }
    Ok(())
}
pub(crate) fn validate_choice_action(p: &Pending, a: &Action) -> RuleResult<()> {
    if matches!(&p.resolution, ChoiceResolution::Declare { declaration: d, .. } if d.source.card.definition == "BQ041")
        && *a != (Action { choice_id: a.choice_id.clone(), selected: a.selected.clone(), ..Action::new("choose") }) {
        return Err("欢宴声明只能提交原目标选择，不能附带费用或其他载荷".into());
    }
    Ok(())
}
impl Game {
    pub(crate) fn bq041_observe_attachment(&mut self, id: &str) -> usize {
        let Some(blood) = self.attachments.iter().find(|a| a.card.id == id && !a.card.face_down
            && catalog::card(&a.card.definition).name == "鲜血" && self.attachment_host_valid(a)).cloned() else { return 0; };
        let Some((Some(r), host)) = self.in_play(&blood.host_id).filter(|(_, c)| !c.face_down && catalog::card(&c.definition).kind == "character") else { return 0; };
        let actor = host.controller;
        if self.players[actor].eliminated { return 0; }
        let mut host = self.source_snapshot(host, Some(r));
        host.source_region_instance = Some(self.regions[r].card.id.clone());
        let sources = self.attachments.iter().filter(|a| a.card.definition == "BQ041" && !a.card.face_down
            && a.card.controller == actor && self.attachment_host_valid(a) && a.host_id == self.regions[r].card.id)
            .map(|a| self.source_snapshot(&a.card, Some(r))).collect::<Vec<_>>();
        let count = sources.len();
        if count == 0 { return 0; }
        let observation = BloodAttachment { event_id: self.id(), turn: self.turn, attachment: blood, host };
        for source in sources {
            let mut a = definition().abilities.remove(1);
            a.ops = vec![Op::BQ041BloodDemand { observation: Some(Box::new(observation.clone())) }];
            self.effects.push_back(Effect::Declare { declaration: Declaration { actor, source, ability: a } });
        }
        count
    }
    fn bq041_enemy(&self, f: &ResolutionFrame) -> RuleResult<usize> {
        if f.ability_key != KEY || f.cursor != 1 || !matches!(f.guard, GuardState::Accepted) { return Err("欢宴支付只可来自原触发结算".into()); }
        f.targets[0].id.strip_prefix('p').and_then(|s| s.parse().ok()).ok_or("欢宴目标不存在".into())
    }
    fn bq041_pay_options(&self, seat: usize) -> Vec<ChoiceOption> {
        let mut options = vec![];
        if self.resources(seat) >= 2 { options.push(ChoiceOption { id: "pay".into(), label: "支付2".into(), card: None }); }
        options.push(ChoiceOption { id: "decline".into(), label: "不支付，弃一张手牌".into(), card: None }); options
    }
    fn bq041_discard_start(&mut self, f: ResolutionFrame) -> RuleResult<()> {
        let seat = self.bq041_enemy(&f)?;
        if !self.players[seat].eliminated && !self.players[seat].hand.is_empty() {
            let options = self.players[seat].hand.iter().map(|c| self.option(c, seat, None, None)).collect();
            self.choice(seat, "discard", "弃 1 张手牌".into(), options, 1, 1, None,
                ChoiceResolution::Frame { frame: Box::new(f), choice: FrameChoice::Discard { seat, redraw: false } });
        }
        Ok(())
    }
    pub(crate) fn bq041_demand(&mut self, f: ResolutionFrame) -> RuleResult<()> {
        let seat = self.bq041_enemy(&f)?;
        if self.players[seat].eliminated { return Ok(()); }
        if self.resources(seat) < 2 { return self.bq041_discard_start(f); }
        self.choice(seat, "bq041-payment", PAY_TITLE.into(), self.bq041_pay_options(seat), 1, 1, None,
            ChoiceResolution::Frame { frame: Box::new(f), choice: FrameChoice::BQ041Payment }); Ok(())
    }
    pub(crate) fn bq041_choice_payload(&self, f: &ResolutionFrame, chooser: usize, a: &Action) -> RuleResult<()> {
        if f.source.card.definition != "BQ041" { return Ok(()); }
        if chooser != self.bq041_enemy(f)? || *a != (Action { choice_id: a.choice_id.clone(), selected: a.selected.clone(), ..Action::new("choose") }) {
            return Err("欢宴支付或私有弃牌须由原敌方玩家提交原选项".into());
        }
        Ok(())
    }
    pub(crate) fn bq041_pay_complete(&mut self, f: ResolutionFrame, chooser: usize, a: &Action, selected: &[String]) -> RuleResult<()> {
        self.bq041_choice_payload(&f, chooser, a)?;
        if selected.len() != 1 || !self.bq041_pay_options(chooser).iter().any(|o| o.id == selected[0]) { return Err("欢宴支付选项无效".into()); }
        if selected[0] == "pay" { self.pay(chooser, 2) } else { self.bq041_discard_start(f) }
    }
}
