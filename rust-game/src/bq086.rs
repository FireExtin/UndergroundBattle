//! BQ086: existing death waves, complete pre-response targets, real sacrifice/sealing.
use crate::{catalog,engine::RuleResult,model::*,rules::*,black_next20::BlackDeathObservation};
pub(crate) const ID:&str="BQ086";
pub(crate) const DEATH:&str="bq086-friendly-death";
pub(crate) const ENTRY:&str="bq086-entry-seal-corpse";
const SACRIFICE:&str="bq086-sacrifice";
use crate::rules::same;
fn owns(ops:&[Op])->bool{ops.iter().any(|o|match o{Op::BQ086Death{..}|Op::BQ086Seal=>true,Op::ForEachLivingPlayer(v)|Op::ForEachLivingPlayerFromActor(v)=>owns(v),Op::IfTargetExhausted{exhausted,ready,..}=>owns(std::slice::from_ref(exhausted))||owns(std::slice::from_ref(ready)),_=>false})}
pub(crate) fn related(a:&AbilitySpec)->bool{a.key.starts_with("bq086-")||a.event==Some(Event::BQ086Death)||owns(&a.ops)||a.modes.iter().any(|m|owns(&m.ops))||a.targets.iter().any(|t|t.predicate==Some(TargetPredicate::BQ086Corpse))}
pub(crate) fn frame_related(f:&ResolutionFrame)->bool{f.ability_key.starts_with("bq086-")||f.steps.iter().any(|s|owns(std::slice::from_ref(&s.op)))}
pub(crate) fn definition()->Definition{
 let enemy=target(Zone::Player,EntityKind::Any,Relation::EnemyTeam,Range::Anywhere);
 let mut corpse=target(Zone::Graveyard,EntityKind::Any,Relation::OwnedByActor,Range::Anywhere);corpse.predicate=Some(TargetPredicate::BQ086Corpse);
 let mut host=target(Zone::Board,EntityKind::Attachment,Relation::ControlledByActor,Range::Anywhere);host.subtype=Some("研究".into());
 let mut d=with_abilities(vec![ability(DEATH,"本方角色死亡：目标敌方玩家牺牲角色或暗藏者",Timing::Fast,vec![],vec![enemy],vec![Op::BQ086Death{observation:None}],Some(Event::BQ086Death)),ability(ENTRY,"进场：将本人墓地目标无名尸体封印在目标本方研究附属上",Timing::Fast,vec![],vec![corpse,host],vec![Op::BQ086Seal],Some(Event::Enter))]);d.traits.wound=1;d
}
pub(crate) fn validate_action(id:&str,a:&Action)->RuleResult<()>{if id!=ID{return Ok(());}let expected=match a.kind.as_str(){"deploy"|"conceal"=>Action{card_id:a.card_id.clone(),region:a.region,..Action::new(&a.kind)},"reveal"=>Action{card_id:a.card_id.clone(),..Action::new("reveal")},_=>return Err("BQ086没有主动发动印刷触发的入口".into())};if *a!=expected{return Err("BQ086角色操作不能夹带目标或额外载荷".into());}Ok(())}
impl Game{
 pub(crate) fn bq086_sources(&self)->Vec<SourceSnapshot>{self.regions.iter().enumerate().filter(|(_,r)|!r.vacant).flat_map(|(r,v)|v.cards.iter().map(move|c|(r,c))).filter(|(_,c)|c.definition==ID&&!c.face_down&&!self.players[c.controller].eliminated).map(|(r,c)|self.source_snapshot(c,Some(r))).collect()}
 pub(crate) fn bq086_observe(&mut self,sources:&[SourceSnapshot],o:&BlackDeathObservation){for source in sources{if source.card.controller!=o.dead.controller{continue;}let mut a=definition().abilities.remove(0);a.ops=vec![Op::BQ086Death{observation:Some(o.clone())}];self.effects.push_back(Effect::Declare{declaration:Declaration{actor:source.card.controller,source:source.clone(),ability:a}});}}
 pub(crate) fn bq086_corpse(&self,actor:usize,source:&SourceSnapshot,c:&Card)->bool{source.card.definition==ID&&!c.face_down&&c.owner==self.bq095_reference_seat(&source.card)&&catalog::card(&c.definition).name=="无名尸体"&&self.bq095_reference_cards(&source.card).iter().any(|v|v==c)}
 fn bq086_enemy(&self,f:&ResolutionFrame) -> usize { f.targets[0].id.strip_prefix('p').unwrap().parse().unwrap() }
 pub(crate) fn bq086_entry_available(&self,d:&Declaration)->bool{d.source.card.definition!=ID||d.ability.key!=ENTRY||!self.binding_options(d.actor,&d.source,&d.ability.targets[1]).is_empty()}
 pub(crate) fn bq086_choose_entry(&mut self,d:Declaration,stage:DeclareChoice,selected:Vec<String>)->RuleResult<()>{if d.ability.key!=ENTRY{return Err("BQ086双目标选择来源无效".into());}let Some(id)=selected.first()else{return Ok(());};match stage{
  DeclareChoice::Target=>{let slot=&d.ability.targets[0];if !self.valid_binding(d.actor,&d.source,slot,id){return Err("BQ086原本人墓地尸体失效".into());}let corpse=BoundTarget{id:id.clone(),spec:slot.clone(),public:self.public_target(d.actor,&d.source,slot,id),region_instance:None};let options=self.binding_options(d.actor,&d.source,&d.ability.targets[1]);if !options.is_empty(){self.choice(d.actor,"bq086-host","选择目标本方研究附属（响应前）".into(),options,0,1,None,ChoiceResolution::Declare{declaration:d,stage:DeclareChoice::BQ086Host{corpse:Box::new(corpse)}});}Ok(())},
  DeclareChoice::BQ086Host{corpse}=>{let slot=&d.ability.targets[1];if !self.valid_bound_target(d.actor,&d.source,&corpse)||!self.valid_binding(d.actor,&d.source,slot,id){return Err("BQ086双目标声明已失效".into());}let host=BoundTarget{id:id.clone(),spec:slot.clone(),public:self.public_target(d.actor,&d.source,slot,id),region_instance:None};let label=format!("{}：{}",catalog::card(ID).name,d.ability.label);let f=self.make_frame(d.actor,d.source,&d.ability,vec![*corpse,host],vec![],None);self.dispatch_frame(f,label,None,d.ability.response_policy);Ok(())},_=>Err("BQ086双目标声明阶段无效".into())}}
 fn bq086_sacrifice_options(&self,seat:usize)->Vec<ChoiceOption>{if self.players[seat].eliminated{return vec![];}self.regions.iter().enumerate().filter(|(_,r)|!r.vacant).flat_map(|(r,v)|v.cards.iter().map(move|c|(r,c))).filter(|(_,c)|c.controller==seat&&(c.face_down||catalog::card(&c.definition).kind=="character")).map(|(r,c)|self.option(c,seat,Some(r),None)).collect()}
 pub(crate) fn bq086_sacrifice(&mut self,f:ResolutionFrame)->RuleResult<()>{let seat=self.bq086_enemy(&f);let options=self.bq086_sacrifice_options(seat);if !options.is_empty(){self.choice(seat,SACRIFICE,"选择自己操控的一个角色或暗藏者牺牲".into(),options,1,1,None,ChoiceResolution::Frame{frame:Box::new(f),choice:FrameChoice::BQ086Sacrifice});}Ok(())}
 pub(crate) fn bq086_finish_sacrifice(&mut self,f:ResolutionFrame,seat:usize,ids:&[String])->RuleResult<()>{if seat!=self.bq086_enemy(&f)||ids.len()!=1||!self.bq086_sacrifice_options(seat).iter().any(|o|o.id==ids[0]){return Err("BQ086只能由原敌方玩家牺牲自己的实际角色或暗藏者".into());}self.remove_dead(&ids[0],RemovalCause::Sacrifice);Ok(())}
 pub(crate) fn bq086_seal(&mut self,f:&ResolutionFrame)->RuleResult<()>{let corpse=&f.targets[0];let host=&f.targets[1];if !self.valid_bound_target(f.actor,&f.source,corpse)||!self.valid_bound_target(f.actor,&f.source,host)||!self.seal_host_valid(&host.id){return Ok(());}let c=self.bq095_take_reference(&f.source.card,&corpse.id)?;self.seal_card_on_valid_host(c,f.actor,&host.id);Ok(())}

}
