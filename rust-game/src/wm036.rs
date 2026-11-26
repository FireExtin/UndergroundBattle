//! Closed Ashes to Ashes. Reuses the existing per-player sacrifice and death caller.
use crate::{catalog,engine::RuleResult,model::*,rules::*};
pub(crate) const ID:&str="WM036";
pub(crate) const PLAY:&str="wm036-each-sacrifice";
pub(crate) const SHOWN:&str="clock-wm036-shown";
pub(crate) const TIME_KIND:&str="wm036-shown-time-target";
pub(crate) const TIME_TITLE:&str="烬归烬：计时者可以在目标角色或附属放置时间1";
pub(crate) fn definition()->Definition{
 let mut a=ability(PLAY,"行动：每位玩家牺牲一个角色",Timing::Standard,vec![],vec![],vec![Op::ForEachLivingPlayer(vec![Op::SacrificeChosen(PlayerRef::Context)])],None);
 a.play_only=true;with_abilities(vec![a])
}
pub(crate) fn validate_action(a:&Action)->RuleResult<()>{if *a!=(Action{card_id:a.card_id.clone(),ability_id:a.ability_id.clone(),..Action::new("play")})||a.ability_id.as_deref().is_some_and(|k|k!=PLAY){return Err("烬归烬打出不预选目标或牺牲牌".into())}Ok(())}
pub(crate) fn related(f:&ResolutionFrame)->bool{f.source.card.definition==ID||matches!(f.ability_key.as_str(),PLAY|SHOWN)}
impl Game{
 fn wm036_options(&self,seat:usize)->Vec<ChoiceOption>{self.regions.iter().enumerate().filter(|(_,r)|!r.vacant).flat_map(|(r,v)|v.cards.iter().map(move|c|(r,c))).filter(|(_,c)|c.controller==seat&&!c.face_down&&catalog::card(&c.definition).kind=="character").map(|(r,c)|self.option(c,seat,Some(r),None)).collect()}
 pub(crate) fn validate_wm036_choice(&self,f:&ResolutionFrame,choice:&FrameChoice,seat:usize,a:&Action,selected:&[String])->RuleResult<()>{
  if !related(f)||f.ability_key==SHOWN{return Ok(())}
  if f.cursor==0||!matches!(choice,FrameChoice::Sacrifice{seat:s}if *s==seat&&*s==f.steps[f.cursor-1].context)||!matches!(f.guard,GuardState::Accepted)
   ||*a!=(Action{choice_id:a.choice_id.clone(),selected:a.selected.clone(),..Action::new("choose")})||selected.len()!=1||!self.wm036_options(seat).iter().any(|o|o.id==selected[0]){return Err("烬归烬须由当前玩家选择其实际操控的一个明置角色".into())}Ok(())
 }
}
