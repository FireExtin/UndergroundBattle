//! Closed BQ061. Project ruling: recover exactly one eligible card, if any.
use crate::{catalog, engine::RuleResult, model::*, rules::*};
use std::collections::BTreeSet;
pub(crate) const ID: &str = "BQ061";
pub(crate) const KEY: &str = "bq061-recover-one";
const TITLE: &str = "钻研故纸堆：选择一张计划、任务或命令牌回手";
use crate::rules::same;
pub(crate) fn definition() -> Definition {
    let mut a = ability(KEY, TITLE, Timing::Standard, vec![], vec![], vec![Op::BQ061Recover], None);
    a.play_only = true;
    with_abilities(vec![a])
}
fn frame_related(f: &ResolutionFrame) -> bool { f.source.card.definition == ID || f.ability_key.starts_with("bq061-") || f.steps.iter().any(|s| matches!(s.op, Op::BQ061Recover)) }
pub(crate) fn validate_action(c: &Card, a: &Action) -> RuleResult<()> {
    if c.definition != ID { return Ok(()); }
    let expected = if a.kind == "asset" { Action { card_id:a.card_id.clone(), ..Action::new("asset") } }
        else { Action { card_id:a.card_id.clone(), ability_id:a.ability_id.clone(), ..Action::new("play") } };
    if *a != expected || a.ability_id.as_deref().is_some_and(|k| k != KEY) { return Err("钻研故纸堆不接受预选目标、模式或额外载荷".into()); } Ok(())
}
impl Game {
    fn bq061_options(&self, f:&ResolutionFrame)->Vec<ChoiceOption> {
        self.bq095_reference_cards(&f.source.card).iter().filter(|c|catalog::catalog().cards.iter().find(|d|d.id==c.definition)
            .is_some_and(|d|d.subtypes.iter().any(|s|matches!(s.as_str(),"计划"|"任务"|"命令"))))
            .map(|c|self.option(c,f.actor,None,None)).collect()
    }
    pub(crate) fn bq061_start(&mut self,f:ResolutionFrame)->RuleResult<()> {
        if f.cursor!=1 {return Err("钻研故纸堆回收阶段无效".into());}
        if self.players[f.actor].eliminated {return Ok(());}
        let options=self.bq061_options(&f);
        if !options.is_empty() {self.choice(f.actor,"graveyard",TITLE.into(),options,1,1,None,ChoiceResolution::Frame{frame:Box::new(f),choice:FrameChoice::BQ061Recover});}
        Ok(())
    }
    pub(crate) fn bq061_finish(&mut self,f:&ResolutionFrame,seat:usize,a:&Action,selected:&[String])->RuleResult<()> {
        if f.cursor!=1 || seat!=f.actor || self.players[f.actor].eliminated || selected.len()!=1
            || *a!=(Action{choice_id:a.choice_id.clone(),selected:Some(selected.to_vec()),..Action::new("choose")})
            || !self.bq061_options(f).iter().any(|o|o.id==selected[0]) {return Err("钻研故纸堆须选择自己墓地中的一张合法牌".into());}
        let c=self.bq095_take_reference(&f.source.card,&selected[0])?;let c=self.reset_zone_card(c);self.players[f.actor].hand.push(c);Ok(())
    }
    pub(crate) fn validate_bq061_play(&self,i:&StackItem)->RuleResult<()> {
        if i.card.as_ref().is_some_and(|c|c.definition==ID)||i.frame.as_ref().is_some_and(frame_related) {
            let f=i.frame.as_ref().ok_or("钻研故纸堆实际事务缺帧")?;
            if f.source.card.definition!=ID || f.cursor!=0 || i.id!=f.frame_id || i.controller!=f.actor || i.reveal || i.deploy_region.is_some() || i.target.is_some() || i.card.as_ref().is_none_or(|c|!self.pack_a_transaction_matches(f,c)) {return Err("钻研故纸堆实际事务与原帧不符".into());}
        }Ok(())
    }
}
