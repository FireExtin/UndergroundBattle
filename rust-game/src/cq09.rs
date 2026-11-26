//! CQ09 uses the shared contest history and the existing once-per-turn end boundary.
use crate::{catalog,engine::RuleResult,model::*,rules::*};
use serde::{Serialize,Deserialize};
use std::collections::BTreeSet;
pub(crate) const ID:&str="CQ09";
pub(crate) const REVEAL:&str="cq09-reveal-contest";
pub(crate) const END:&str="cq09-end-grave-return";
#[derive(Clone,Debug,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EndObservation{pub turn:u32,pub event_id:String,pub winning_contest:String}
use crate::rules::same;
fn owns(ops:&[Op])->bool{ops.iter().any(|o|match o{Op::CQ09EndReturn{..}=>true,Op::ForEachLivingPlayer(v)|Op::ForEachLivingPlayerFromActor(v)=>owns(v),Op::IfTargetExhausted{exhausted,ready,..}=>owns(std::slice::from_ref(exhausted))||owns(std::slice::from_ref(ready)),_=>false})}
pub(crate) fn related(a:&AbilitySpec)->bool{a.key.starts_with("cq09-")||a.event==Some(Event::CQ09EndStep)||owns(&a.ops)||a.modes.iter().any(|m|owns(&m.ops))||a.targets.iter().any(|t|t.predicate==Some(TargetPredicate::CQ09OwnGraveCharacter))}
pub(crate) fn frame_related(f:&ResolutionFrame)->bool{f.ability_key.starts_with("cq09-")||f.steps.iter().any(|s|owns(std::slice::from_ref(&s.op)))}
pub(crate) fn declaration_event(d:&Declaration)->Option<&str>{match d.ability.ops.as_slice(){[Op::CQ09EndReturn{observation:Some(o)}]=>Some(&o.event_id),_=>None}}
pub(crate) fn definition()->Definition{
 let mut t=target(Zone::Graveyard,EntityKind::Character,Relation::OwnedByActor,Range::Anywhere);t.predicate=Some(TargetPredicate::CQ09OwnGraveCharacter);
 with_abilities(vec![ability(REVEAL,"现身：隐秘对抗，本人展示吸血鬼、法师或魔宠+3",Timing::Fast,vec![],vec![],vec![Op::MysticContest{actor_bonus:0}],Some(Event::Reveal)),
  ability(END,"结束：本回合曾获胜，将本人墓地费用不超过3的吸血鬼、法师或魔宠置于本地区",Timing::Fast,vec![],vec![t],vec![Op::CQ09EndReturn{observation:None}],Some(Event::CQ09EndStep))])
}
pub(crate) fn validate_ability(id:&str,a:&AbilitySpec)->RuleResult<()>{
 let mut expected=definition().abilities.into_iter().find(|v|v.key==a.key).ok_or("CQ09没有该印刷能力")?;
 if let [Op::CQ09EndReturn{observation}]=a.ops.as_slice(){expected.ops=vec![Op::CQ09EndReturn{observation:observation.clone()}];}
 if id!=ID||!same(a,&expected){return Err("CQ09只能保留完整原规则和范围".into());}Ok(())
}
pub(crate) fn validate_action(id:&str,a:&Action)->RuleResult<()>{if id!=ID{return Ok(());}let expected=match a.kind.as_str(){"deploy"|"conceal"=>Action{card_id:a.card_id.clone(),region:a.region,..Action::new(&a.kind)},"reveal"=>Action{card_id:a.card_id.clone(),..Action::new("reveal")},_=>return Err("CQ09不能主动发动印刷触发".into())};if *a!=expected{return Err("CQ09角色操作不能夹带目标或对抗加值".into());}Ok(())}
pub(crate) fn validate_choice(p:&Pending,a:&Action)->RuleResult<()>{let ours=match &p.resolution{ChoiceResolution::Declare{declaration,..}=>related(&declaration.ability),ChoiceResolution::Frame{frame,..}=>frame_related(frame),_=>false};if ours&&*a!=(Action{choice_id:a.choice_id.clone(),selected:a.selected.clone(),..Action::new("choose")}){return Err("CQ09选择不能夹带额外规则载荷".into());}Ok(())}
impl Game{
 pub(crate) fn validate_cq09_play(&self,item:&StackItem)->RuleResult<()>{
  if !item.card.as_ref().is_some_and(|c|c.definition==ID)&&!item.frame.as_ref().is_some_and(|f|f.source.card.definition==ID&&matches!(f.ability_key.as_str(),"deploy"|"reveal")){return Ok(());}
  let f=item.frame.as_ref().ok_or("CQ09角色事务缺少原帧")?;let c=&f.source.card;
  if c.definition!=ID||f.actor>=self.players.len()||c.owner>=self.players.len()||c.controller!=f.actor||!self.mystic_instance_valid(&c.id)||!self.mystic_instance_valid(&f.frame_id)
   ||f.source.region.is_none_or(|r|r>=self.regions.len())||f.source.source_region_instance.as_deref().is_none_or(|id|!self.mystic_instance_valid(id))
   ||f.source.attachment_host_instance.is_some()||f.source.death_echo.is_some()||f.source.observed_death.is_some()||f.source.observed_exposure.is_some()||f.source.observed_mobility_grant.is_some()
   ||f.cursor!=0||!matches!(f.guard,GuardState::Unchecked)||!f.steps.is_empty()||!f.targets.is_empty()||f.chosen_region!=f.source.region
   ||!matches!(f.ability_key.as_str(),"deploy"|"reveal")||f.ability_key=="deploy"&&(c.face_down||!f.source.valid_character_play())||f.ability_key=="reveal"&&(!c.face_down||f.source.play_source.is_some())
   ||!matches!(f.already_paid.as_slice(),[PaidCost::Assets(ids)] if f.money_units(0)<=6&&ids.iter().all(|id|self.mystic_instance_valid(id)&&*id!=c.id)&&ids.iter().collect::<BTreeSet<_>>().len()==ids.len())
   ||item.id!=f.frame_id||item.controller!=f.actor||item.target.is_some()||item.reveal!=(f.ability_key=="reveal")||item.deploy_region!=f.source.region
   ||item.card.as_ref().is_none_or(|c|!self.pack_a_transaction_matches(f,c)){return Err("CQ09角色事务、原帧或实际牌面不符".into());}self.mobility_immutable_identity(c)
 }

 pub(crate) fn cq09_bonus(&self,origin:&SourceSnapshot,key:&str,actor:usize,seat:usize,shown:&Card,vampire:bool)->u32{
  let d=catalog::card(&shown.definition);
  u32::from(origin.card.definition==ID&&key==REVEAL&&actor==seat&&(vampire||d.subtypes.iter().any(|s|s=="法师"||s=="魔宠")))*3
 }
 pub(crate) fn cq09_grave_target(&self,actor:usize,source:&SourceSnapshot,c:&Card)->bool{
  let d=catalog::card(&c.definition);source.card.definition==ID&&c.owner==self.bq095_reference_seat(&source.card)&&!c.face_down&&d.kind=="character"&&d.cost<=3&&d.subtypes.iter().any(|s|matches!(s.as_str(),"吸血鬼"|"法师"|"魔宠"))&&self.bq095_reference_cards(&source.card).iter().any(|v|v==c)
 }
 fn cq09_win(&self,actor:usize)->Option<String>{self.mystic_history.iter().find(|o|o.turn==self.turn&&o.winner_team==Some(self.team(actor))&&o.participants.contains(&actor)).map(|o|o.contest_id.clone())}
 pub(crate) fn cq09_end_available(&self)->bool{self.regions.iter().filter(|r|!r.vacant).flat_map(|r|&r.cards).any(|c|c.definition==ID&&!c.face_down&&!self.players[c.controller].eliminated&&self.cq09_win(c.controller).is_some())}
 pub(crate) fn cq09_begin_end(&mut self,event_id:&str){
  let sources=self.regions.iter().enumerate().filter(|(_,r)|!r.vacant).flat_map(|(r,v)|v.cards.iter().map(move|c|(r,c))).filter(|(_,c)|c.definition==ID&&!c.face_down&&!self.players[c.controller].eliminated).filter_map(|(r,c)|self.cq09_win(c.controller).map(|win|(self.source_snapshot(c,Some(r)),win))).collect::<Vec<_>>();
  for(source,win)in sources{let mut a=definition().abilities.remove(1);a.ops=vec![Op::CQ09EndReturn{observation:Some(EndObservation{turn:self.turn,event_id:event_id.into(),winning_contest:win})}];self.effects.push_back(Effect::Declare{declaration:Declaration{actor:source.card.controller,source,ability:a}});}
 }
 pub(crate) fn cq09_return(&mut self,f:&ResolutionFrame)->RuleResult<()>{if f.cursor!=1||f.ability_key!=END{return Err("CQ09复归只能沿原结束帧".into());}let r=f.source.region.unwrap();if self.region_live(r)&&f.source.source_region_instance.as_ref()==Some(&self.regions[r].card.id)&&self.bq095_reference_cards(&f.source.card).iter().any(|c|c.id==f.targets[0].id){self.own_graveyard_entry(&f.source.card,f.actor,r,&f.targets[0].id)?;}Ok(())}
}
