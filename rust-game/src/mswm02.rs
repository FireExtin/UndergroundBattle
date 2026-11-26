//! Closed PSC society. Costs, once-per-game use and hidden contest share existing machinery.
use crate::{catalog,engine::RuleResult,model::*,rules::*,society::{SocietyDefinition,SocietyDeckConstraint},mystic_contest::MysticBonus};
pub(crate) const ID:&str="MSWM02";
pub(crate) const CLEAR:&str="mswm02-clear";
pub(crate) const CONTEST:&str="mswm02-media-contest";
use crate::rules::same;
fn society_target()->TargetSlotSpec{target(Zone::Society,EntityKind::Any,Relation::Any,Range::Anywhere)}
pub(crate) fn definition()->Definition{
 let mut clear=ability(CLEAR,"每局一次：移除目标秘社的一类全部标志",Timing::Standard,vec![Cost::ExhaustSource],vec![],vec![],None);clear.activation_only=true;clear.once_per_game=true;
 clear.modes=[("exposure","移除全部暴露",true),("secrecy","移除全部隐秘",false)].into_iter().map(|(key,label,exposure)|Mode{key:key.into(),label:label.into(),targets:vec![society_target()],ops:vec![Op::MSWM02Clear{exposure}]}).collect();
 let mut contest=ability(CONTEST,"弃媒体或互联网：隐秘对抗，按印刷费用加值",Timing::Standard,vec![Cost::Assets(2),Cost::ExhaustSource,Cost::MSWM02MediaDiscard],vec![],vec![Op::MysticContest{actor_bonus:0}],None);contest.activation_only=true;with_abilities(vec![clear,contest])
}
pub(crate) fn society()->SocietyDefinition{
 let mut card:catalog::CardDefinition=serde_json::from_value(serde_json::json!({"id":ID,"name":"公众安全委员会","kind":"society","type":"秘社/机构","subtypes":["机构"],"color":"灰","society":"公众安全委员会","unique":true,"supported":false,"text":"构筑只允许灰、黄、中立及其他派系特工、媒体、互联网牌。行动横置：移除目标秘社全部暴露或隐秘，每局限一次。行动2、横置、弃一张媒体或互联网牌：隐秘对抗，本人加值等于弃牌印刷费用。"})).unwrap();
 card.abilities=definition().abilities.iter().map(|a|catalog::AbilitySummary{key:a.key.clone(),label:a.label.clone(),timing:"standard".into(),costs:a.costs.clone(),triggered:false}).collect();SocietyDefinition{card,subtitle:"P.S.C".into(),printed_cost:None,starting_hand:6,deck_constraints:vec![SocietyDeckConstraint::GrayYellowNeutralOrPrintedAgentMediaInternet],unresolved_abilities:Default::default()}
}
pub(crate) fn validate_ability(id:&str,a:&AbilitySpec)->RuleResult<()>{let d=definition();let mut programs=d.abilities.clone();for base in d.abilities{for mode in &base.modes{let mut selected=base.clone();selected.targets=mode.targets.clone();selected.ops=mode.ops.clone();selected.modes.clear();programs.push(selected);}}if id!=ID||!programs.iter().any(|b|same(a,b)){return Err("公众安全委员会须保留原费用、限次、模式与对抗程序".into());}Ok(())}
impl Game {
 pub(crate) fn mswm02_media(&self,c:&Card)->bool{!c.face_down&&self.current_subtypes(c).iter().any(|s|matches!(s.as_str(),"媒体"|"互联网"))}
 pub(crate) fn mswm02_pay(&mut self,actor:usize,s:&SourceSnapshot,a:&AbilitySpec,input:&Action)->RuleResult<PaidCost>{validate_ability(&s.card.definition,a)?;if a.key!=CONTEST{return Err("弃牌仅供原隐秘行动".into());}let ids=input.cost_selected.as_ref().filter(|v|v.len()==1).ok_or("请选择一张媒体或互联网手牌支付")?;let c=self.players[actor].hand.iter().find(|c|c.id==ids[0]&&self.mswm02_media(c)).ok_or("须弃本人媒体或互联网手牌")?.clone();let subtypes=self.current_subtypes(&c);self.discard_hand_card(actor,&c.id)?;Ok(PaidCost::MSWM02Discard{card:c,subtypes})}
 pub(crate) fn mswm02_clear(&mut self,f:&ResolutionFrame,exposure:bool)->RuleResult<()>{if f.ability_key!=CLEAR||f.cursor!=1{return Err("清标志须消费原第一步".into());}if let Some(seat)=self.society_host_seat(&f.targets[0].id){if exposure{self.players[seat].society_zone.exposure=0;}else{self.players[seat].society_zone.secrecy=0;}}Ok(())}
 pub(crate) fn mswm02_start(&mut self,f:ResolutionFrame)->RuleResult<()>{if f.ability_key!=CONTEST||f.cursor!=1{return Err("隐秘行动须来自原第一步".into());}let PaidCost::MSWM02Discard{card,..}=&f.already_paid[2]else{unreachable!()};let amount=catalog::card(&card.definition).cost;self.mystic_contest_start(f.clone(),0)?;self.mystic_add_bonus(f,amount)}
 pub(crate) fn mswm02_bonus(&self,b:&MysticBonus)->RuleResult<()>{if b.frame.ability_key!=CONTEST||b.frame.cursor!=1||!self.mystic_instance_valid(&b.contest_id){return Err("媒体加值缺原已结算对抗行动".into());}let PaidCost::MSWM02Discard{card,..}=&b.frame.already_paid[2]else{return Err("缺支付卡".into());};if b.amount!=catalog::card(&card.definition).cost{return Err("媒体加值只能等于原弃牌印刷费".into());}Ok(())}
}
