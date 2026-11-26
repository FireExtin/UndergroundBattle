//! Closed XQ18 / JZ30 time programs. XQ18 carrier selection follows the explicit
//! user ruling; zone/reset ownership stays in the
//! shared engine; no generic marker interpreter or configurable X is admitted.
use crate::{catalog, engine::RuleResult, model::*, rules::{self, *}};
use std::{collections::BTreeSet, sync::OnceLock};

const XQ18_KEY: &str = "reveal-time-marker";
const XQ18_CARRIER_TITLE: &str = "选择移除时间标志的载体";
const JZ30_ENTRY: &str = "entry-one-time";
const JZ30_DEATH: &str = "death-frozen-time-forecast";


fn admitted_card(c: &Card) -> RuleResult<()> {
    static IDS: OnceLock<BTreeSet<&'static str>> = OnceLock::new();
    let ids = IDS.get_or_init(|| catalog::catalog().cards.iter().map(|d| d.id.as_str())
        .chain(catalog::catalog().societies.iter().map(|d| d.card.id.as_str())).chain(std::iter::once(crate::jc028::FORM)).collect());
    if !ids.contains(c.definition.as_str()) {
        return Err("时间程序投影前发现非准入卡牌定义".into());
    }
    Ok(())
}

fn admitted_source(source: &SourceSnapshot) -> RuleResult<()> {
    admitted_card(&source.card)?;
    if let Some(dead) = &source.observed_death { admitted_card(&dead.card)?; }
    Ok(())
}

pub(crate) fn definition(id: &str) -> Option<Definition> {
    match id {
        "XQ18" => {
            let mut slot = rules::target(Zone::Board, EntityKind::Any, Relation::Any, Range::Anywhere);
            slot.predicate = Some(TargetPredicate::XQ18CharacterOrAttachment);
            let mut a = rules::ability(XQ18_KEY, "现身触发：放置或移除一个时间标志", Timing::Fast,
                vec![], vec![], vec![], Some(Event::Reveal));
            a.modes = vec![
                Mode { key: "add-time".into(), label: "放置一个时间标志".into(),
                    targets: vec![slot.clone()], ops: vec![Op::XQ18AddOneTimeToTarget] },
                Mode { key: "remove-time".into(), label: "移除一个时间标志".into(),
                    targets: vec![slot], ops: vec![Op::XQ18ChooseTimeCarrier] },
            ];
            Some(rules::with_abilities(vec![a]))
        }
        "JZ30" => {
            let mut d = rules::with_abilities(vec![
                rules::ability(JZ30_ENTRY, "进场触发：放置一个时间标志", Timing::Fast,
                    vec![], vec![], vec![Op::JZ30AddOneTimeToOriginalSource], Some(Event::Enter)),
                rules::ability(JZ30_DEATH, "死亡触发：预测死亡时的时间标志数量", Timing::Fast,
                    vec![], vec![], vec![Op::JZ30ForecastFrozenTime], Some(Event::Death)),
            ]);
            d.traits.public = true;
            Some(d)
        }
        _ => None,
    }
}

// The shared declaration reducer flattens a selected mode before target choice.
// Admit exactly its resulting shape as well as the original printed program.

impl Game {
    // from_persisted deserializes first. Check definitions before binding_options
    // or option can call catalog::card while projecting attacker-supplied state.
    fn validate_red_time_catalogue(&self) -> RuleResult<()> {
        for c in self.regions.iter().flat_map(|r| &r.cards).chain(self.regions.iter().map(|r| &r.card))
            .chain(&self.world).chain(self.players.iter().flat_map(|p| p.hand.iter().chain(&p.deck)
                .chain(&p.assets).chain(&p.graveyard).chain(self.bq095_headquarters.iter().filter(|z|z.seat==p.seat).flat_map(|z|&z.cards)).chain(&p.score_cards).chain(p.society_zone.card.iter())))
            .chain(self.attachments.iter().map(|a| &a.card)).chain(self.sealed_cards.iter().map(|s| &s.card))
            .chain(self.stack.iter().filter_map(|s| s.card.as_ref())) { admitted_card(c)?; }
        for item in &self.stack { if let Some(f) = &item.frame { admitted_source(&f.source)?; } }
        for e in &self.effects {
            match e {
                Effect::Bury { card } => admitted_card(card)?,
                Effect::Declare { declaration: d } => admitted_source(&d.source)?,
                Effect::Frame { frame: f } => admitted_source(&f.source)?,
                _ => {}
            }
        }
        if let Some(p) = &self.pending {
            match &p.resolution {
                ChoiceResolution::Declare { declaration: d, .. } => admitted_source(&d.source)?,
                ChoiceResolution::Frame { frame: f, .. } => admitted_source(&f.source)?,
                _ => {}
            }
        }
        Ok(())
    }

    pub(crate) fn effective_time_markers(&self, c: &Card) -> u32 {
        self.effective_marker_count(c, crate::batch4_markers::MarkerKind::Time)
    }


    pub(crate) fn jz30_add_one_time(&mut self, f: &ResolutionFrame) {
        if let Some(c) = self.board_mut(&f.source.card.id)
            .filter(|c| c.definition == "JZ30" && !c.face_down) {
            let placement_before = c.time_markers; let placement_id = c.id.clone(); c.time_markers = c.time_markers.saturating_add(1); self.record_board_marker_write(&placement_id, crate::batch4_markers::MarkerKind::Time, placement_before);
        }
    }

    pub(crate) fn xq18_character_or_attachment(&self, source: &SourceSnapshot, c: &Card) -> bool {
        source.card.definition == "XQ18" && (!c.face_down || crate::batch4_plans::secret(c))
            && (catalog::card(&c.definition).kind == "character"
                || self.attachments.iter().find(|a| a.card.id == c.id)
                    .is_some_and(|a| catalog::card(&a.card.definition).kind == "attachment"
                        && self.attachment_host_valid(a)))
    }

    pub(crate) fn xq18_add_one_time(&mut self, f: &ResolutionFrame) {
        if let Some(c) = f.targets.first().and_then(|t| self.board_mut(&t.id))
            .filter(|c| !c.face_down || crate::batch4_plans::secret(c)) {
            let placement_before = c.time_markers; let placement_id = c.id.clone(); c.time_markers = c.time_markers.saturating_add(1); self.record_board_marker_write(&placement_id, crate::batch4_markers::MarkerKind::Time, placement_before);
        }
    }


    fn xq18_carrier_options(&self, target_instance: &str) -> RuleResult<Vec<ChoiceOption>> {
        self.validate_red_time_catalogue()?;
        let (_, target) = self.in_play(target_instance).ok_or("计时人的原目标已离场")?;
        let mut carriers = vec![];
        if (!target.face_down || crate::batch4_plans::secret(target)) && target.time_markers > 0 {
            carriers.push((target, "原目标"));
        }
        if catalog::card(&target.definition).kind == "character" {
            carriers.extend(self.attachments.iter().filter(|a| a.host_id == target_instance
                && !a.card.face_down && a.card.time_markers > 0 && self.attachment_host_valid(a))
                .map(|a| (&a.card, "附属")));
        }
        // These are physical carrier choices, not additional declared targets.
        // No actor/team restriction or body-first automatic removal is added.
        Ok(carriers.into_iter().map(|(c, role)| ChoiceOption { id: c.id.clone(),
            label: format!("{}（{}，{}个时间标志，#{}，{}号席拥有）",
                crate::batch4_plans::label(c), role, c.time_markers, c.id, c.owner.saturating_add(1)),
            card: None }).collect())
    }

    pub(crate) fn xq18_choose_carrier(&mut self, f: ResolutionFrame) -> RuleResult<()> {
        let target_instance = f.targets.first().ok_or("计时人缺少原目标")?.id.clone();
        if !self.valid_bound_target(f.actor, &f.source, &f.targets[0]) { return Ok(()); }
        let options = self.xq18_carrier_options(&target_instance)?;
        if options.is_empty() { return Ok(()); }
        self.choice(f.actor, "xq18-time-carrier", XQ18_CARRIER_TITLE.into(), options, 1, 1, Some(1),
            ChoiceResolution::Frame { frame: Box::new(f), choice: FrameChoice::XQ18TimeCarrier { target_instance } });
        Ok(())
    }

    pub(crate) fn xq18_remove_from_carrier(&mut self, f: &ResolutionFrame, chooser: usize,
        target_instance: &str, selected: &[String]) -> RuleResult<()> {
        if !self.valid_bound_target(f.actor, &f.source, &f.targets[0]) { return Ok(()); }
        if chooser != f.actor || selected.len() != 1
            || !self.xq18_carrier_options(target_instance)?.iter().any(|o| o.id == selected[0]) {
            return Err("计时人的选择者或实际时间标志载体已失效".into());
        }
        let c = self.board_mut(&selected[0]).ok_or("实际时间标志载体已离场")?;
        let name = crate::batch4_plans::label(c).to_owned();
        c.time_markers = c.time_markers.checked_sub(1).ok_or("实际载体已无时间标志")?;
        self.note(format!("{} 从{}移除1个时间标志", self.players[chooser].name, name));
        Ok(())
    }

    // Called after the interpreter increments cursor and accepts the frame guard.
    // Returning true means the original frame is paused in the existing Forecast
    // continuation; returning false means X=0 or an empty deck completed at once.
    pub(crate) fn jz30_forecast_frozen_time(&mut self, f: &ResolutionFrame) -> RuleResult<bool> {
        self.validate_red_time_catalogue()?;
        let seat = f.actor;
        let count = f.source.card.time_markers as usize;
        let options = self.players[seat].deck.iter().take(count)
            .map(|c| self.option(c, seat, None, None)).collect::<Vec<_>>();
        if options.is_empty() { return Ok(false); }
        let n = options.len();
        self.choice(seat, "investigation", format!("预测 {n}"), options, n, n, Some(n as u32),
            ChoiceResolution::Frame { frame: Box::new(f.clone()), choice: FrameChoice::Forecast { seat } });
        Ok(true)
    }


}
