//! Frozen combat participation and whole discard operations for JC034/JC040.
use crate::{batch20, catalog, engine::RuleResult, model::*, rules::*};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CombatWinObservation {
    pub event_id: String,
    pub turn: u32,
    pub region: usize,
    pub region_instance: String,
    pub participant: Card,
    pub vampire: bool,
    pub combat: u32,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DiscardObservation {
    pub event_id: String,
    pub turn: u32,
    pub holder: usize,
    pub cards: Vec<Card>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VampireRevealObservation {
    pub event_id: String,
    pub turn: u32,
    pub card: Card,
    pub vampire: bool,
}
impl Game {
    pub(crate) fn observe_jz29_vampire_reveal(&mut self, revealed: &SourceSnapshot) {
        let c = &revealed.card;
        if c.face_down || catalog::card(&c.definition).kind != "character" || !self.current_subtypes(c).iter().any(|s| s == "吸血鬼") { return; }
        let sources = self.attachments.iter().filter(|a| a.card.definition == "JZ29" && !a.card.face_down
            && a.card.controller == c.controller && self.attachment_host_valid(a))
            .map(|a| self.source_snapshot(&a.card, None)).collect::<Vec<_>>();
        if sources.is_empty() { return; }
        let observation = VampireRevealObservation { event_id: self.id(), turn: self.turn, card: c.clone(), vampire: true };
        for source in sources {
            let mut ability = batch20::definition("JZ29").unwrap().abilities[2].clone();
            ability.ops = vec![Op::JZ29ReturnOnVampireReveal { observation: Some(observation.clone()) }];
            self.effects.push_back(Effect::Declare { declaration: Declaration { actor: c.controller, source, ability } });
        }
    }
    pub(crate) fn jc034_combat_observers(&mut self, team: usize, region: usize) -> Vec<Declaration> {
        let sources = self.attachments.iter().filter(|a| a.card.definition == "JC034" && !a.card.face_down
            && self.team(a.card.controller) == team && self.attachment_host_valid(a)).filter_map(|a| {
                let c = self.regions[region].cards.iter().find(|c| !c.face_down && c.controller == a.card.controller
                    && catalog::card(&c.definition).kind == "character" && self.icons(c, region).combat > 0
                    && self.current_subtypes(c).iter().any(|s| s == "吸血鬼"))?;
                Some((self.source_snapshot(&a.card, None), c.clone(), self.icons(c, region).combat))
            }).collect::<Vec<_>>();
        if sources.is_empty() { return vec![]; }
        let event_id = self.id();
        sources.into_iter().map(|(source, participant, combat)| {
            let mut ability = batch20::definition("JC034").unwrap().abilities[1].clone();
            ability.ops = vec![Op::JC034CombatDiscard { observation: Some(CombatWinObservation {
                event_id: event_id.clone(), turn: self.turn, region, region_instance: self.regions[region].card.id.clone(),
                participant, vampire: true, combat,
            }) }];
            Declaration { actor: source.card.controller, source, ability }
        }).collect()
    }
    pub(crate) fn capture_discard_observers(&self, holder: usize) -> Vec<SourceSnapshot> {
        self.regions.iter().enumerate().flat_map(|(r, reg)| reg.cards.iter().map(move |c| (r,c)))
            .filter(|(_,c)| (c.definition == "JC040" || crate::plan_exec::event_plan(&c.definition, crate::effect_plan::Activation::DiscardObserved).is_some()) && !self.text_blanked(c) && !c.face_down && self.team(c.controller) != self.team(holder))
            .map(|(r,c)| self.source_snapshot(c, Some(r))).collect()
    }
    pub(crate) fn emit_discard_observed(&mut self, holder: usize, cards: Vec<Card>, observers: Vec<SourceSnapshot>) {
        if cards.is_empty() || observers.is_empty() { return; }
        let observation = DiscardObservation { event_id: self.id(), turn: self.turn, holder, cards };
        for mut source in observers {
            if source.card.definition == "JC040" {
                let mut ability = batch20::definition("JC040").unwrap().abilities.remove(0);
                ability.ops = vec![Op::JC040RepressDiscard { observation: Some(observation.clone()) }];
                self.effects.push_back(Effect::Declare { declaration: Declaration { actor: source.card.controller, source, ability } });
            } else {
                source.search_event = Some(Box::new(SearchEvent::Discard(observation.clone())));
                self.emit_event(source.card.controller, source, Event::DiscardObserved);
            }
        }
    }
    pub(crate) fn batch20_combat_discard_start(&mut self, f: ResolutionFrame) -> RuleResult<()> {
        let seat = f.targets[0].id.strip_prefix('p').and_then(|s| s.parse::<usize>().ok()).filter(|s| *s < self.players.len()).ok_or("弃牌玩家无效")?;
        if self.players[seat].eliminated || self.players[seat].hand.is_empty() { return Ok(()); }
        let options = self.players[seat].hand.iter().map(|c| self.option(c, seat, None, None)).collect();
        self.choice(seat, "discard", "弃 1 张手牌".into(), options, 1, 1, None,
            ChoiceResolution::Frame { frame: Box::new(f), choice: FrameChoice::Discard { seat, redraw: false } });
        Ok(())
    }
    fn batch20_repress_amount(f: &ResolutionFrame) -> RuleResult<usize> {
        match f.steps.first().map(|s| &s.op) {
            Some(Op::JC040RepressDiscard { observation: Some(o) }) => Ok(o.cards.len()),
            Some(Op::JC065SacrificeHidden) if f.ability_key == "batch20-jc065-interrogate" => Ok(1),
            _ => Err("未知遏制数量来源".into()),
        }
    }
    pub(crate) fn batch20_repress_regions(&self, seat: usize) -> Vec<(usize, String, u32)> {
        self.regions.iter().enumerate().filter(|(_,r)| !r.vacant && self.region_influence(r)[self.team(seat)] > 0)
            .map(|(r,reg)| (r, reg.card.id.clone(), self.region_influence(reg)[self.team(seat)])).collect()
    }
    pub(crate) fn batch20_repress_options(&self, regions: &[(usize,String,u32)], amount: usize) -> Vec<ChoiceOption> {
        regions.iter().flat_map(|(r,_,count)| (0..(*count as usize).min(amount)).map(move |marker| ChoiceOption {
            id: format!("region:{r}:marker:{marker}"),
            label: format!("地区{}：{} · 本方势力标志{}（共{}）", r + 1, catalog::card(&self.regions[*r].card.definition).name, marker + 1, count), card: None,
        })).collect()
    }
    pub(crate) fn batch20_repress_start(&mut self, f: ResolutionFrame) -> RuleResult<()> {
        let seat = f.targets[if f.ability_key == "batch20-jc065-interrogate" { 2 } else { 0 }].id.strip_prefix('p').and_then(|s| s.parse::<usize>().ok()).filter(|s| *s < self.players.len()).ok_or("遏制目标玩家无效")?;
        if self.players[seat].eliminated { return Ok(()); }
        let regions = self.batch20_repress_regions(seat);
        let n = Self::batch20_repress_amount(&f)?.min(regions.iter().map(|(_,_,n)| *n as usize).sum());
        if n == 0 { return Ok(()); }
        let options = self.batch20_repress_options(&regions, n);
        self.choice(seat, "influence", format!("遏制{n}：选择并移除本方势力标志"), options, n, n, Some(n as u32),
            ChoiceResolution::Frame { frame: Box::new(f), choice: FrameChoice::Batch20Repress { seat, regions } });
        Ok(())
    }
    pub(crate) fn batch20_repress_complete(&mut self, f: &ResolutionFrame, chooser: usize, seat: usize, regions: &[(usize,String,u32)], selected: &[String]) -> RuleResult<()> {
        let n = Self::batch20_repress_amount(f)?.min(regions.iter().map(|(_,_,n)| *n as usize).sum());
        let options = self.batch20_repress_options(regions, n);
        if chooser != seat || selected.len() != n || selected.iter().collect::<BTreeSet<_>>().len() != n
            || selected.iter().any(|id| !options.iter().any(|o| &o.id == id)) { return Err("遏制须选择指定数量的不同标志".into()); }
        let team = self.team(seat);
        for (r, uid, _) in regions {
            let count = selected.iter().filter(|id| id.starts_with(&format!("region:{r}:marker:"))).count() as u32;
            let _reg = self.regions.get(*r).filter(|r| !r.vacant && r.card.id == *uid && self.region_influence(r)[team] >= count).ok_or("遏制原地区已失效")?;
            self.remove_influence_recorded(*r,team,count,Some(seat));
        }
        Ok(())
    }
}
