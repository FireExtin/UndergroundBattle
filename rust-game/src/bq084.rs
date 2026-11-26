//! BQ084: optional anchor return during resolution, never an activation cost.
use crate::{catalog, engine::RuleResult, model::*, rules::*};
pub(crate) const ID:&str="BQ084";
pub(crate) const KEY:&str="bq084-anchor-grave-entry";
const CHOICE:&str="bq084-return-anchor";
const TITLE:&str="可以将本方秘社上的一张精神锚点洗回其拥有者牌库";
fn owns(ops:&[Op])->bool{ops.iter().any(|op|match op{Op::BQ084AnchorEntry=>true,Op::ForEachLivingPlayer(v)|Op::ForEachLivingPlayerFromActor(v)=>owns(v),Op::IfTargetExhausted{exhausted,ready,..}=>owns(std::slice::from_ref(exhausted))||owns(std::slice::from_ref(ready)),_=>false})}
pub(crate) fn related(a:&AbilitySpec)->bool{a.key.starts_with("bq084-")||owns(&a.ops)||a.modes.iter().any(|m|owns(&m.ops))||a.targets.iter().any(|t|matches!(t.predicate,Some(TargetPredicate::BQ084OwnGraveCharacter)))}
fn frame_related(f:&ResolutionFrame)->bool{f.ability_key.starts_with("bq084-")||f.steps.iter().any(|s|owns(std::slice::from_ref(&s.op)))}
pub(crate) fn definition()->Definition{
 let mut t=target(Zone::Graveyard,EntityKind::Character,Relation::OwnedByActor,Range::Anywhere);t.predicate=Some(TargetPredicate::BQ084OwnGraveCharacter);
 let mut d=with_abilities(vec![ability(KEY,"进场：可以洗回一张精神锚点，将本人墓地目标角色放置本地区",Timing::Fast,vec![],vec![t],vec![Op::BQ084AnchorEntry],Some(Event::Enter))]);
 d.traits.spirit=true;d
}
pub(crate) fn validate_action(id:&str,a:&Action)->RuleResult<()>{
 if id!=ID{return Ok(());}let expected=match a.kind.as_str(){"deploy"|"conceal"=>Action{card_id:a.card_id.clone(),region:a.region,..Action::new(&a.kind)},"reveal"=>Action{card_id:a.card_id.clone(),..Action::new("reveal")},_=>return Err("战栗凶灵只有原角色派遣和现身操作".into())};
 if *a!=expected{return Err("战栗凶灵角色操作不能夹带锚点费用或额外载荷".into());}Ok(())
}
pub(crate) fn validate_choice(p:&Pending,a:&Action)->RuleResult<()>{
 let ours=match &p.resolution{ChoiceResolution::Declare{declaration,..}=>related(&declaration.ability),ChoiceResolution::Frame{frame,choice}=>frame_related(frame)||matches!(choice,FrameChoice::BQ084Anchor),_=>false};
 if ours&&*a!=(Action{choice_id:a.choice_id.clone(),selected:a.selected.clone(),..Action::new("choose")}){return Err("战栗凶灵选择不能夹带费用、数量或地区".into());}Ok(())
}
impl Game{
 pub(crate) fn bq084_grave_target(&self,actor:usize,source:&SourceSnapshot,c:&Card)->bool{
  source.card.definition==ID&&self.bq095_reference_cards(&source.card).iter().any(|v|v==c)&&c.owner==self.bq095_reference_seat(&source.card)&&!c.face_down&&catalog::card(&c.definition).kind=="character"
 }
 fn bq084_options(&self,actor:usize)->Vec<ChoiceOption>{
  self.bq033_anchor_options(actor).iter().filter_map(|id|self.sealed_cards.iter().find(|s|s.card.id==*id)).map(|s|self.option(&s.card,actor,None,None)).collect()
 }
 pub(crate) fn bq084_start(&mut self,f:ResolutionFrame)->RuleResult<()>{
let options=self.bq084_options(f.actor);
  if options.is_empty(){return self.resolve_frame(f);}
  self.choice(f.actor,CHOICE,TITLE.into(),options,0,1,None,ChoiceResolution::Frame{frame:Box::new(f),choice:FrameChoice::BQ084Anchor});Ok(())
 }
 pub(crate) fn bq084_finish(&mut self,f:ResolutionFrame,seat:usize,a:&Action,selected:&[String])->RuleResult<()>{
  if seat!=f.actor||f.cursor!=1||!matches!(f.guard,GuardState::Accepted)||selected.len()>1||*a!=(Action{choice_id:a.choice_id.clone(),selected:a.selected.clone(),..Action::new("choose")}){return Err("战栗凶灵只能放弃或选择一张真实锚点".into());}
  if let Some(id)=selected.first(){
   // Reuse the real unseal/reset/owner-deck/shuffle primitive. Its receipt is
   // deliberately NOT appended to already_paid: this is an optional effect.
   self.bq033_pay_anchor(f.actor,id)?;
   let r=f.source.region.unwrap();
   if self.region_live(r)&&Some(&self.regions[r].card.id)==f.source.source_region_instance.as_ref()
    &&self.bq095_reference_cards(&f.source.card).iter().any(|c|c.id==f.targets[0].id){self.own_graveyard_entry(&f.source.card,f.actor,r,&f.targets[0].id)?;}
  }
  self.resolve_frame(f)
 }
}
