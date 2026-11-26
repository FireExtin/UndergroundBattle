//! LC16: one normal preparation receipt, private subtype search, shuffle, then
//! influence on the region chosen before responses. No second search engine.
use crate::{catalog, engine::RuleResult, model::*, rules::*};
pub(crate) const KEY: &str = "batch4-lc16-prepare-search";
pub(crate) const KIND: &str = "lc16-prepare-search";
const TITLE: &str = "江月：检索零或一张法术牌或阴牌置墓，然后洗牌";
pub(crate) fn definition() -> Definition {
    let a = ability(KEY, "准备：检索法术或阴牌置墓并洗牌，原目标地区放本方势力1", Timing::Fast,
        vec![], vec![target(Zone::Region, EntityKind::Any, Relation::Any, Range::Anywhere)],
        vec![Op::LC16PrepareSearch { event_id: None }], Some(Event::Prepare));
    let mut d = with_abilities(vec![a]); d.traits.wound = 2; d
}
pub(crate) fn canonical(a: &AbilitySpec) -> Option<AbilitySpec> {
    let mut expected = definition().abilities.remove(0);
    if a.key != KEY { return None; }
    if let [Op::LC16PrepareSearch { event_id }] = a.ops.as_slice() { expected.ops = vec![Op::LC16PrepareSearch { event_id: event_id.clone() }]; }
    Some(expected)
}
pub(crate) fn validate_action(a: &Action) -> RuleResult<()> {
    let expected = match a.kind.as_str() {
        "deploy" | "conceal" => Action { card_id:a.card_id.clone(),region:a.region,..Action::new(&a.kind) },
        "reveal" => Action { card_id:a.card_id.clone(),..Action::new("reveal") },
        _ => return Err("江月只有正常派遣、秘密派遣及现身，准备能力须从实际队列发动".into()),
    };
    if *a != expected { return Err("江月派遣不能夹带检索、目标或额外费用载荷".into()); } Ok(())
}
impl Game {
    fn lc16_candidates(&self, actor:usize) -> Vec<ChoiceOption> {
        self.players[actor].deck.iter().filter(|c|catalog::catalog().cards.iter().find(|d|d.id==c.definition)
            .is_some_and(|d|d.subtypes.iter().any(|s|s=="法术"||s=="阴")))
            .map(|c|self.option(c,actor,None,None)).collect()
    }
    pub(crate) fn lc16_search_start(&mut self,f:&ResolutionFrame)->RuleResult<()> {
        let options=self.lc16_candidates(f.actor);
        // Even zero hits uses an actor-private prompt: other seats do not learn
        // library composition from whether a search prompt was skipped.
        self.choice(f.actor,KIND,TITLE.into(),options,0,1,None,
            ChoiceResolution::Frame{frame:Box::new(f.clone()),choice:FrameChoice::LC16Search});
        self.pending.as_mut().unwrap().choice.allow_decline=Some(false); Ok(())
    }
    pub(crate) fn lc16_search_complete(&mut self,f:&ResolutionFrame,chooser:usize,a:&Action,selected:&[String])->RuleResult<()> {
        if chooser!=f.actor || f.source.card.definition!="LC16" || f.cursor!=1 || !matches!(f.guard,GuardState::Accepted)
            || selected.len()>1 || *a!=(Action{choice_id:a.choice_id.clone(),selected:a.selected.clone(),..Action::new("choose")}) {
            return Err("江月只能继续原准备检索一次".into());
        }
        if let Some(id)=selected.first() {
            if !self.lc16_candidates(f.actor).iter().any(|o|o.id==*id) {return Err("江月须选择自己牌库中的法术牌或阴牌".into());}
            let i=self.players[f.actor].deck.iter().position(|c|c.id==*id).unwrap();
            let card=self.players[f.actor].deck.remove(i);let card=self.reset_zone_card(card);
            self.note(format!("{} 将检索的 {} 置于墓地",self.players[f.actor].name,catalog::card(&card.definition).name));
            self.commit_owner_grave(card.clone(),None);
            self.observe_black_deck_to_graveyard(f.actor,&[card]);
        }
        self.shuffle_player(f.actor);
        if let Some(t)=f.targets.first().filter(|t|self.valid_bound_target(f.actor,&f.source,t)) {
            let r=t.id.strip_prefix("region:").and_then(|s|s.parse::<usize>().ok()).ok_or("江月原地区无效")?;
            self.place_influence(f.actor,r,1);
        }
        // One fixed operation has finished. Do not insert a second frame or
        // reopen the already-resolved preparation receipt after the private choice.
        Ok(())
    }
}
