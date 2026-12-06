//! Printed Shoggoth command: region sweep or two sequential core invocations, then repress one.
use crate::{engine::RuleResult, model::*, rules::*};
pub(crate) const ID: &str = "BQ063";
pub(crate) const KEY: &str = "bq063-command";
pub(crate) fn definition() -> Definition {
    let mut a = ability(KEY, "神话威严：选择模式", Timing::Standard, vec![], vec![], vec![], None);
    a.play_only = true;
    a.modes = vec![
        Mode { key: "hide".into(), label: "核心或触手所在地区角色翻暗，然后遏制1".into(), targets: vec![], ops: vec![Op::BQ063Sweep { hide: true }, Op::BQ063Repress] },
        Mode { key: "return".into(), label: "核心或触手所在地区暗藏者回手，然后遏制1".into(), targets: vec![], ops: vec![Op::BQ063Sweep { hide: false }, Op::BQ063Repress] },
        Mode { key: "core".into(), label: "发动两次核心能力，然后遏制1".into(), targets: vec![], ops: vec![Op::InvokeCore, Op::InvokeCore, Op::BQ063Repress] },
    ];
    with_abilities(vec![a])
}
impl Game {
    pub(crate) fn bq063_action(&self, actor: usize, c: &Card, a: &Action) -> RuleResult<()> {
        if c.definition != ID { return Ok(()); }
        if *a == (Action { card_id: a.card_id.clone(), ..Action::new("asset") }) { return Ok(()); }
        if !self.has_shoggoth(actor) { return Err("神话威严为修格斯秘社限定".into()); }
        if !matches!(a.option.as_deref(),Some("hide"|"return"|"core")) || a.ability_id.as_deref().is_some_and(|k|k!=KEY)
            || *a != (Action { card_id:a.card_id.clone(), ability_id:a.ability_id.clone(), option:a.option.clone(), ..Action::new("play") }) {
            return Err("神话威严须选择一个原模式，不带目标或额外载荷".into());
        } Ok(())
    }
    pub(crate) fn bq063_sweep(&mut self, f:&ResolutionFrame, hide:bool) {
        // Snapshot eligible regions before the sweep hides its own core. Read the actual board after responses.
        let regions=(0..self.regions.len()).filter(|&r|self.region_live(r)&&self.region_characters(r).any(|c|
            !c.face_down&&c.controller==f.actor&&(crate::tentacle::character(c)
                || (c.owner == f.actor && self.selected_core_card(c))))).collect::<Vec<_>>();
        let ids=self.in_play_cards().into_iter().filter(|(r,c)|r.is_some_and(|r|regions.contains(&r))
            && if hide { !c.face_down&&c.is_character() } else { c.face_down&&!crate::batch4_plans::is_plan(c) })
            .map(|(_,c)|c.id.clone()).collect::<Vec<_>>();
        for id in ids { if hide { self.hide_in_place(&id); } else { self.return_hand(&id); } }
    }
    fn bq063_opponents(&self,actor:usize)->Vec<ChoiceOption> {
        self.players.iter().filter(|p|!p.eliminated&&self.team(p.seat)!=self.team(actor)).map(|p|ChoiceOption{id:player_id(p.seat),label:p.name.clone(),card:None}).collect()
    }
    pub(crate) fn bq063_repress(&mut self,f:ResolutionFrame) {
        let options=self.bq063_opponents(f.actor);
        if !options.is_empty() {self.choice(f.actor,"bq063-opponent","神话威严：选择遏制的敌方玩家".into(),options,1,1,None,ChoiceResolution::Frame{frame:Box::new(f),choice:FrameChoice::BQ063Opponent});}
    }
    pub(crate) fn bq063_choose_opponent(&mut self,f:&ResolutionFrame,chooser:usize,a:&Action,selected:&[String])->RuleResult<()> {
        if chooser!=f.actor||*a!=(Action{choice_id:a.choice_id.clone(),selected:a.selected.clone(),..Action::new("choose")})||selected.len()!=1||!self.bq063_opponents(f.actor).iter().any(|o|o.id==selected[0]) {return Err("神话威严遏制对象无效".into());}
        let seat=selected[0].strip_prefix('p').and_then(|s|s.parse().ok()).ok_or("敌方玩家无效")?;
        let regions=self.batch20_repress_regions(seat);
        if !regions.is_empty() {self.choice(seat,"bq063-repress","神话威严：移除1个本方势力".into(),self.batch20_repress_options(&regions,1),1,1,Some(1),ChoiceResolution::Frame{frame:Box::new(f.clone()),choice:FrameChoice::BQ063Repress{seat,regions}});}
        Ok(())
    }
    pub(crate) fn bq063_finish(&mut self,chooser:usize,a:&Action,selected:&[String],seat:usize,regions:&[(usize,String,u32)])->RuleResult<()> {
        if chooser!=seat||*a!=(Action{choice_id:a.choice_id.clone(),selected:a.selected.clone(),..Action::new("choose")})||selected.len()!=1||!self.batch20_repress_options(regions,1).iter().any(|o|o.id==selected[0]) {return Err("神话威严遏制确认无效".into());}
        self.wm040_repress_complete(seat,regions,selected)
    }
}
