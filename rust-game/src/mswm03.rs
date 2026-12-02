//! Closed Cold Mountain society: private pre-hand search and paid exact-criminal continuation.
use crate::{catalog,engine::RuleResult,model::*,rules::*,society::{SocietyDefinition,SocietyDeckConstraint}};
use serde::{Serialize,Deserialize};
pub(crate) const ID:&str="MSWM03";
pub(crate) const KEY:&str="mswm03-criminal-draw";
const OPEN:&str="mswm03-opening";
const DONE:&str="mswm03-opening-done";
const TITLE:&str="冷山帮：寻找并展示一张黑市入手，然后洗牌并抓5张";
#[derive(Clone,Debug,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Payment{pub discarded:Card,pub discarded_subtypes:Vec<String>,pub criminal:crate::msjc12::ExhaustedCharacter}
pub(crate) fn definition()->Definition{let mut a=ability(KEY,"弃牌并横置本方罪犯：抓1；若弃罪犯，令原支付角色潜伏",Timing::Standard,vec![Cost::Assets(2),Cost::ExhaustSource,Cost::MSWM03Payment],vec![],vec![Op::MSWM03Resolve],None);a.activation_only=true;with_abilities(vec![a])}
pub(crate) fn society()->SocietyDefinition{let mut card:catalog::CardDefinition=serde_json::from_value(serde_json::json!({"id":ID,"name":"冷山帮","kind":"society","type":"秘社/黑帮","subtypes":["黑帮"],"color":"黑","society":"冷山帮","unique":true,"supported":false,"text":"构筑时非黑且非中立牌不能超过12张。抓起始手牌前，从牌库寻找一张名为黑市的附属牌，展示后置于手中，然后洗牌。行动2、横置秘社、弃一张牌、横置一个本方罪犯角色：抓一张牌。若所弃的是罪犯牌，则令因发动该能力而横置的罪犯角色潜伏。"})).unwrap();card.abilities=definition().abilities.iter().map(|a|catalog::AbilitySummary{key:a.key.clone(),label:a.label.clone(),timing:"standard".into(),costs:a.costs.clone(),triggered:false}).collect();SocietyDefinition{card,subtitle:"菜鸟,滑头".into(),printed_cost:None,starting_hand:5,deck_constraints:vec![SocietyDeckConstraint::ColdMountainOffColorMaximum],unresolved_abilities:Default::default()}}
impl Game{
 fn mswm03_live(&self,s:usize)->bool{self.players.get(s).is_some_and(|p|!p.eliminated&&p.society_zone.card.as_ref().is_some_and(|c|c.definition==ID&&c.owner==s&&c.controller==s&&!c.face_down))}
 pub(crate) fn mswm03_defer_hand(&mut self,s:usize)->bool{if !self.mswm03_live(s){return false;}self.players[s].society_zone.used_once_per_game.insert(OPEN.into());self.effects.push_back(Effect::MSWM03Opening{seat:s});true}
 fn mswm03_open_options(&self,s:usize)->Vec<ChoiceOption>{self.players[s].deck.iter().filter(|c|{let d=catalog::card(&c.definition);d.name=="黑市"&&catalog::has_kind(d,"attachment")}).map(|c|self.option(c,s,None,None)).collect()}
 pub(crate) fn mswm03_open(&mut self,s:usize)->RuleResult<()>{let options=self.mswm03_open_options(s);if options.is_empty(){return self.mswm03_open_finish(s,&[]);}self.choice(s,OPEN,TITLE.into(),options,1,1,None,ChoiceResolution::MSWM03Opening{seat:s});Ok(())}
 pub(crate) fn mswm03_open_finish(&mut self,s:usize,ids:&[String])->RuleResult<()>{let options=self.mswm03_open_options(s);if ids.len()!=usize::from(!options.is_empty())||ids.iter().any(|id|!options.iter().any(|o|o.id==*id)){return Err("须选本人牌库一张黑市附属；无合法牌才零张".into());}if let Some(id)=ids.first(){let i=self.players[s].deck.iter().position(|c|c.id==*id).unwrap();let c=self.players[s].deck.remove(i);self.note(format!("{} 展示检索的 {}",self.players[s].name,catalog::card(&c.definition).name));let c=self.fresh(c);self.players[s].hand.push(c);}let mut deck=std::mem::take(&mut self.players[s].deck);self.shuffle(&mut deck);self.players[s].deck=deck;self.players[s].society_zone.used_once_per_game.insert(DONE.into());self.draw(s,5)}
 fn mswm03_criminals(&self,actor:usize)->Vec<&Card>{self.in_play_cards().into_iter().filter(|(r,c)|r.is_some_and(|r|self.region_live(r))&&c.controller==actor&&!c.face_down&&!c.exhausted&&catalog::has_kind(catalog::card(&c.definition),"character")&&self.current_subtypes(c).iter().any(|s|s=="罪犯")).map(|(_,c)|c).collect()}
 pub(crate) fn mswm03_cost_candidates(&self,actor:usize)->Vec<Vec<String>>{self.players[actor].hand.iter().flat_map(|h|self.mswm03_criminals(actor).into_iter().map(move|c|vec![h.id.clone(),c.id.clone()])).collect()}
 pub(crate) fn mswm03_pay(&mut self,actor:usize,s:&SourceSnapshot,input:&Action)->RuleResult<PaidCost>{if *input!=(Action{card_id:Some(s.card.id.clone()),ability_id:Some(KEY.into()),cost_selected:input.cost_selected.clone(),..Action::new("activate")}){return Err("冷山帮行动只声明原弃牌及横置角色".into());}let ids=input.cost_selected.as_ref().filter(|v|v.len()==2&&v[0]!=v[1]).ok_or("依次选择一张手牌和一个本方未横置罪犯角色")?;let discarded=self.players[actor].hand.iter().find(|c|c.id==ids[0]&&!c.face_down).ok_or("须弃本方手牌")?.clone();let criminal=(*self.mswm03_criminals(actor).iter().find(|c|c.id==ids[1]).ok_or("须横置本方未横置明置罪犯角色")?).clone();let paid=Payment{discarded_subtypes:self.current_subtypes(&discarded),discarded,criminal:crate::msjc12::ExhaustedCharacter{subtypes:self.current_subtypes(&criminal),card:criminal}};self.discard_hand_card(actor,&ids[0])?;self.set_exhausted(&ids[1],true);Ok(PaidCost::MSWM03Payment(Box::new(paid)))}
 pub(crate) fn mswm03_resolve(&mut self,f:ResolutionFrame)->RuleResult<()>{
    if !self.draw_before(f.actor,1,false,|| Some(Effect::MSWM03AfterDraw { frame: Box::new(f.clone()) })) {
        self.mswm03_after_draw(&f);
    }
    Ok(())
 }
 pub(crate) fn mswm03_after_draw(&mut self,f:&ResolutionFrame) {
    if let PaidCost::MSWM03Payment(p) = &f.already_paid[2] {
        if p.discarded_subtypes.iter().any(|s|s=="罪犯") && self.board(&p.criminal.card.id).is_some_and(|(_,c)|!c.face_down&&catalog::has_kind(catalog::card(&c.definition),"character")) {
            self.hide_in_place(&p.criminal.card.id);
        }
    }
 }
}
