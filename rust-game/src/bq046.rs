//! BQ046 printed ordinary action. Core invocation is a separate program;
//! it must not borrow this action's honor cost or become a free player action.
use crate::{engine::RuleResult, model::*, rules::*};
pub(crate) const ID:&str="BQ046";
pub(crate) const ACTION:&str="bq046-bottom-hand";
pub(crate) const CORE:&str="bq046-core-forecast";
use crate::rules::same;
pub(crate) fn definition()->Definition {
    let mut a=ability(ACTION,"支付1名誉：牌库底一张置于手中（每回合一次）",Timing::Standard,
        vec![Cost::BQ046Honor],vec![],vec![Op::MoveBottomToHand{player:PlayerRef::Actor,count:1}],None);
    a.activation_only=true; a.per_turn_limit=Some(1);
    with_abilities(vec![a])
}
// Not inserted in ordinary abilities: only a verified external core invocation
// may dispatch this printed program once core-zone/provenance integration lands.
#[allow(dead_code)]
pub(crate) fn core_program()->Vec<Op> { vec![Op::Forecast{player:PlayerRef::Actor,count:3}] }
pub(crate) fn validate_ability(id:&str,a:&AbilitySpec)->RuleResult<()> {
    if id!=ID || !same(a,&definition().abilities[0]) {return Err("BQ046普通行动须保留名誉1、标准时序、每回合一次及取底程序；核心不可冒充普通行动".into());} Ok(())
}
pub(crate) fn validate_action(id:&str,a:&Action)->RuleResult<()> {
    if id!=ID {return Ok(());}
    if matches!(a.kind.as_str(),"deploy"|"conceal"|"reveal"|"asset") {
        let expected=Action{card_id:a.card_id.clone(),option:if a.kind=="deploy"&&a.option.as_deref()==Some("honor-rest"){a.option.clone()}else{None},region:if matches!(a.kind.as_str(),"deploy"|"conceal"){a.region}else{None},..Action::new(&a.kind)};
        if *a!=expected {return Err("核心角色区域操作不能夹带额外载荷".into());}
        return Ok(());
    }
    let expected=Action{card_id:a.card_id.clone(),ability_id:a.ability_id.clone(),..Action::new("activate")};
    if *a!=expected||a.ability_id.as_deref()!=Some(ACTION) {return Err("BQ046普通行动须使用印刷行动键；不能直接免费发动核心".into());}
    Ok(())
}
impl Game {
    pub(crate) fn bq046_pay_honor(&mut self,actor:usize,s:&SourceSnapshot,a:&AbilitySpec,n:u32)->RuleResult<PaidCost>{
        validate_ability(&s.card.definition,a)?;
        if n!=1||actor!=s.card.controller||actor>=self.players.len()||s.card.face_down
            ||!self.board(&s.card.id).is_some_and(|(_,c)|c==&s.card) {return Err("BQ046名誉费用须来自本方实际正面在场角色".into());}
        let before=self.players[actor].honor;
        self.players[actor].honor=before.checked_sub(1).ok_or("BQ046名誉不足；货币和分数不能代替")?;
        Ok(PaidCost::BQ046Honor{before})
    }
}
