//! Three closed producers reuse real sealing, graveyard entry, preparation,
//! source payment and the existing four-seat RNG/state stream.
use crate::{catalog, engine::RuleResult, model::*};

pub(crate) fn validate_action(id: &str, a: &Action) -> RuleResult<()> {
    let expected = match (id, a.kind.as_str()) {
        ("BQ089", "play") => Action { card_id: a.card_id.clone(), ability_id: a.ability_id.clone(),
            target_id: a.target_id.clone(), region: a.region, ..Action::new("play") },
        ("XQ26", "play") => Action { card_id: a.card_id.clone(), ability_id: a.ability_id.clone(), target_id: a.target_id.clone(), ..Action::new("play") },
        ("XG28" | "JC064", "play") => Action { card_id: a.card_id.clone(), ability_id: a.ability_id.clone(),
            region: a.region, ..Action::new("play") },
        ("XG28", "activate") => Action { card_id: a.card_id.clone(), ability_id: a.ability_id.clone(),
            target_id: a.target_id.clone(), ..Action::new("activate") },
        _ => return Err("第三批回收牌操作种类不符".into()),
    };
    if *a != expected { return Err("第三批回收声明含无关载荷".into()); }
    Ok(())
}
pub(crate) fn validate_choice_action(p: &Pending, a: &Action) -> RuleResult<()> {
    if matches!(&p.resolution, ChoiceResolution::Declare { declaration, .. } if matches!(declaration.source.card.definition.as_str(),"JZ25"|"BQ029"|"BQ026"|"JZ26"|"CQ07"|"XG14"))
        && *a != (Action { choice_id: a.choice_id.clone(), selected: a.selected.clone(), ..Action::new("choose") }) {
        return Err("第三批声明只接受原待选选择，不能附加其他载荷".into());
    }
    Ok(())
}

impl Game {
    pub(crate) fn batch3_own_grave_character(&self, actor: usize, source: &SourceSnapshot, c: &Card) -> bool {
        matches!(source.card.definition.as_str(), "XG28" | "BQ089" | "BQ087")
            && self.bq095_reference_cards(&source.card).iter().any(|live| live == c)
            && c.owner == self.bq095_reference_seat(&source.card) && !c.face_down
            && catalog::card(&c.definition).kind == "character"
            && (source.card.definition != "BQ089" || catalog::card(&c.definition).cost <=
                if self.players[actor].society_zone.secrecy > 0 { 5 } else { 3 })
    }
    pub(crate) fn bq089_action_candidates(&self, actor: usize, c: &Card) -> Vec<(Action, String)> {
        let d = crate::batch3::definition("BQ089").unwrap(); let a = &d.abilities[0];
        let source = self.source_snapshot(c, None);
        let mut out = vec![];
        for target in self.binding_options(actor, &source, &a.targets[0]) {
            for region in self.binding_options(actor, &source, &a.targets[1]) {
                out.push((Action { card_id: Some(c.id.clone()), ability_id: Some(a.key.clone()),
                    target_id: Some(target.id.clone()), region: region.id.strip_prefix("region:").and_then(|r| r.parse().ok()),
                    ..Action::new("play") }, format!("生化改造手术：{} → {}", target.label, region.label)));
            }
        }
        out
    }
    pub(crate) fn jz25_seal_random_hand(&mut self, f: &ResolutionFrame) -> RuleResult<()> {
        let seat = f.targets[0].id.strip_prefix('p').and_then(|s| s.parse::<usize>().ok()).ok_or("封印目标玩家无效")?;
        if !self.seal_host_valid(&f.source.card.id) || self.players[seat].eliminated || self.players[seat].hand.is_empty() { return Ok(()); }
        let index = self.random_below(self.players[seat].hand.len());
        let card = self.players[seat].hand.remove(index);
        self.seal_card_on_valid_host(card, seat, &f.source.card.id);
        Ok(())
    }
    pub(crate) fn xg28_return(&mut self, f: &ResolutionFrame) -> RuleResult<()> {
        if self.bq095_reference_cards(&f.source.card).iter().any(|c| c.id == f.targets[0].id) {
            let c = self.bq095_take_reference(&f.source.card,&f.targets[0].id)?;
            let c = self.reset_zone_card(c); self.players[f.actor].hand.push(c);
        }
        if self.players[f.actor].society_zone.secrecy > 0 {
            if let Some(a) = self.attachments.iter_mut().find(|a| a.card.id == f.source.card.id && !a.card.face_down) { a.card.exhausted = false; }
        }
        Ok(())
    }
    pub(crate) fn bq089_reanimate(&mut self, f: &ResolutionFrame) -> RuleResult<()> {
        self.own_graveyard_entry(&f.source.card,f.actor, f.chosen_region.ok_or("改造手术缺少目标地区")?, &f.targets[0].id)
    }
}
