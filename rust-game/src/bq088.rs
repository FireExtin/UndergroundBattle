//! BQ088: bounded, optional repetitions of the original targeted process.
use crate::{catalog,engine::RuleResult,model::*,rules::*};
use serde::{Serialize,Deserialize};
#[cfg(test)]
pub(crate) const ID:&str="BQ088";
pub(crate) const TOKEN:&str="TK001";
pub(crate) const KEY:&str="bq088-leak";
#[derive(Clone,Debug,Serialize,Deserialize)]
pub enum Program {Start{limit:Option<u32>,round:u32},Mill,Generate,Seal,Repeat}
#[derive(Clone,Debug,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Continuation {pub turn:u32,pub frame:ResolutionFrame}
fn region()->TargetSlotSpec{target(Zone::Region,EntityKind::Any,Relation::Any,Range::Anywhere)}
fn host()->TargetSlotSpec{let mut t=target(Zone::Board,EntityKind::Attachment,Relation::FriendlyTeam,Range::Anywhere);t.predicate=Some(TargetPredicate::BQ088Industry);t}
fn program(limit:Option<u32>,round:u32)->Vec<Op>{vec![Op::BQ088(Program::Start{limit,round}),Op::BQ088(Program::Mill),Op::BQ088(Program::Generate),Op::BQ088(Program::Seal),Op::BQ088(Program::Repeat)]}
pub(crate) fn definition(id:&str)->Definition{if id==TOKEN{let mut d=with_abilities(vec![]);d.traits.slow=true;return d;}let mut a=ability(KEY,"生化泄露：置顶入墓、生成行尸，可选封印及重复",Timing::Standard,vec![],vec![],vec![],None);a.play_only=true;a.modes=[("generate","生成行尸，不选择封印宿主",vec![region()]),("seal","生成行尸，可选封印至目标产业",vec![region(),host()])].into_iter().map(|(key,label,targets)|Mode{key:key.into(),label:label.into(),targets,ops:program(None,0)}).collect();with_abilities(vec![a])}
impl Game {
 pub(crate) fn bq088_host(&self,actor:usize,c:&Card)->bool{!c.face_down&&self.team(actor)==self.team(c.controller)&&catalog::card(&c.definition).subtitle.as_deref()==Some("圣甲虫产业")&&self.attachments.iter().any(|a|a.card.id==c.id&&self.attachment_host_valid(a))&&self.seal_host_valid(&c.id)}
 pub(crate) fn bq088_bind(&self,actor:usize,s:&SourceSnapshot,a:&Action)->RuleResult<Vec<BoundTarget>>{let seal=a.option.as_deref()==Some("seal");let expected=Action{card_id:a.card_id.clone(),ability_id:a.ability_id.clone(),region:a.region,option:a.option.clone(),target_id:if seal{a.target_id.clone()}else{None},..Action::new("play")};if *a!=expected||!matches!(a.option.as_deref(),Some("generate"|"seal"))||a.ability_id.as_deref().is_some_and(|k|k!=KEY){return Err("生化泄露须在支付前声明原地区和可选宿主".into());}let r=a.region.filter(|r|*r<self.regions.len()).ok_or("缺少目标地区")?;let mut out=vec![];for (t,id) in std::iter::once((region(),format!("region:{r}"))).chain(if seal{vec![(host(),a.target_id.clone().ok_or("缺少产业目标")?)]}else{vec![]}){if !self.valid_binding(actor,s,&t,&id){return Err("生化泄露目标不合法".into());}out.push(BoundTarget{public:self.public_target(actor,s,&t,&id),region_instance:if t.zone==Zone::Region{Some(self.regions[r].card.id.clone())}else{None},id,spec:t});}Ok(out)}
 fn bq088_update(&mut self,f:&ResolutionFrame) {let r=self.bq088_continuations.iter_mut().find(|r|r.frame.frame_id==f.frame_id).unwrap();r.frame=f.clone();}
 fn bq088_done(&mut self,f:&ResolutionFrame){self.bq088_continuations.retain(|r|r.frame.frame_id!=f.frame_id);}
 pub(crate) fn bq088_start(&mut self,mut f:ResolutionFrame)->RuleResult<()>{f.steps[0].op=Op::BQ088(Program::Start{limit:Some(self.players[f.actor].society_zone.secrecy),round:0});self.bq088_continuations.push(Continuation{turn:self.turn,frame:f.clone()});self.resolve_frame(f)}
 pub(crate) fn bq088_step(&mut self,f:&ResolutionFrame)->RuleResult<()>{self.bq088_update(f);if f.cursor==2{self.mill_cards_with_cause(f.actor,1,Some(f))?;}else{let r=f.chosen_region.unwrap();if !self.players[f.actor].eliminated&&self.region_live(r)&&f.targets[0].region_instance.as_ref()==Some(&self.regions[r].card.id){let c=self.make_generated(crate::generated::GeneratedKind::Walker,f.actor);let id=c.id.clone();self.regions[r].cards.push(c);self.enter_triggers(f.actor,TOKEN,&id,false);}}Ok(())}
 fn bq088_options(&self,f:&ResolutionFrame)->Vec<ChoiceOption>{if f.cursor==5{return vec![ChoiceOption{id:"repeat".into(),label:"再执行一次生化泄露".into(),card:None}];}let Some(h)=f.targets.get(1)else{return vec![];};if !self.valid_bound_target(f.actor,&f.source,h){return vec![];}self.players.iter().filter(|p|self.team(p.seat)==self.team(f.actor)).flat_map(|p|p.graveyard.iter().filter(|c|catalog::card(&c.definition).name=="无名尸体").map(|c|self.option(c,p.seat,None,None))).collect()}
 pub(crate) fn bq088_wait(&mut self,f:ResolutionFrame)->RuleResult<()>{self.bq088_update(&f);let (limit,round)=f.steps.iter().find_map(|s| match s.op {
   Op::BQ088(Program::Start{limit,round}) => Some((limit.unwrap(),round)),
   _ => None,
  }).unwrap();if self.players[f.actor].eliminated||f.cursor==5&&round>=limit{self.bq088_done(&f);return Ok(());}let options=self.bq088_options(&f);if options.is_empty(){return self.resolve_frame(f);}let repeat=f.cursor==5;self.choice(f.actor,if repeat{"bq088-repeat"}else{"bq088-seal"},if repeat{"生化泄露：可以再执行一次"}else{"生化泄露：可以封印一张本方无名尸体"}.into(),options,0,1,None,ChoiceResolution::Frame{frame:Box::new(f),choice:FrameChoice::BQ088{repeat}});Ok(())}
 pub(crate) fn bq088_choose(&mut self,mut f:ResolutionFrame,repeat:bool,seat:usize,a:&Action,selected:&[String])->RuleResult<()>{if seat!=f.actor||selected.len()>1||*a!=(Action{choice_id:a.choice_id.clone(),selected:a.selected.clone(),..Action::new("choose")})||selected.iter().any(|id|!self.bq088_options(&f).iter().any(|o|&o.id==id)){return Err("生化泄露选择或原阶段不符".into());}if repeat{let (limit,round)=f.steps.iter().find_map(|s| match s.op {
   Op::BQ088(Program::Start{limit,round}) => Some((limit.unwrap(),round)),
   _ => None,
  }).unwrap();if selected.is_empty()||round>=limit||f.targets.iter().any(|t|!self.valid_bound_target(f.actor,&f.source,t)){self.bq088_done(&f);return Ok(());}f.steps[0].op=Op::BQ088(Program::Start{limit:Some(limit),round:round+1});f.cursor=1;self.bq088_continuations.iter_mut().find(|r|r.frame.frame_id==f.frame_id).unwrap().frame=f.clone();}else if let Some(id)=selected.first(){let p=self.players.iter().position(|p|p.graveyard.iter().any(|c|&c.id==id)).ok_or("尸体已离开墓地")?;let i=self.players[p].graveyard.iter().position(|c|&c.id==id).unwrap();let c=self.take_grave_observed(p,i);self.seal_card_on_valid_host(c,f.actor,&f.targets[1].id);}self.resolve_frame(f)}
}
