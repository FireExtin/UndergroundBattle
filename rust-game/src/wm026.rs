//! Closed WM026 transformation, using the ordinary declaration/response frame.
use crate::{engine::RuleResult,model::*,rules::*};
pub(crate) const ID:&str="WM026";
pub(crate) const FORM:&str="ZHWM026";
pub(crate) const KEY:&str="wm026-transform";
pub(crate) fn definition(mist:bool)->Definition{let mut d=with_abilities(vec![if mist{ability("wm026-prepare","准备步骤：古妮薇尔转回",Timing::Fast,vec![],vec![],vec![Op::WM026Prepare{event_id:None}],Some(Event::Prepare))}else{ability(KEY,"古妮薇尔死亡转变（保留伤害及标志）",Timing::Fast,vec![],vec![],vec![Op::WM026Transform],Some(Event::Death))}]);d.traits.spirit=mist;d}
pub(crate) fn related(a:&AbilitySpec)->bool{a.key==KEY||a.ops.iter().any(|o|matches!(o,Op::WM026Transform))}
impl Game{
 pub(crate) fn wm026_waiting(&self,id:&str)->bool{self.wm026_pending.iter().any(|s|s.card.id==id&&s.card.definition==ID)}
 pub(crate) fn wm026_capture(&mut self,s:SourceSnapshot){if self.wm026_pending.iter().any(|p|p.card.id==s.card.id){return;}self.wm026_pending.push(s.clone());self.effects.push_back(Effect::Declare{declaration:Declaration{actor:s.card.controller,ability:definition(s.card.definition==FORM).abilities.remove(0),source:s}});}
 pub(crate) fn wm026_prepare_resolve(&mut self,f:&ResolutionFrame)->RuleResult<()>{if let Some(c)=self.board_mut(&f.source.card.id){if c.definition==FORM&&!c.face_down{c.definition=ID.into();}}self.settle_deaths();Ok(())}
 pub(crate) fn wm026_forced(&mut self,d:&Declaration)->RuleResult<bool>{if !related(&d.ability){return Ok(false)}if self.players[d.actor].eliminated{self.wm026_pending.retain(|s|s.card.id!=d.source.card.id);return Ok(true)}let f=self.make_frame(d.actor,d.source.clone(),&d.ability,vec![],vec![],None);self.dispatch_frame(f,d.ability.label.clone(),None,ResponsePolicy::Respondable);Ok(true)}
 pub(crate) fn wm026_transform(&mut self,f:&ResolutionFrame)->RuleResult<()>{if f.cursor!=1{return Err("古妮薇尔转变阶段无效".into())}let s=&f.source;self.wm026_pending.retain(|p|p.card.id!=s.card.id);if self.players[f.actor].eliminated{return Ok(())}if let Some(c)=self.board_mut(&s.card.id){if !c.face_down&&c.definition==s.card.definition{c.definition=if c.definition==ID{FORM}else{ID}.into();}}self.settle_deaths();Ok(())}
}

pub(crate) fn printed_id(id:&str)->&str{if id==FORM{ID}else{id}}
