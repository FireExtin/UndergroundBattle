//! XQ35: the printed graveyard action, with an actual sealed payment and a
//! respondable frame. Public deck admission remains closed pending review.
use crate::{catalog, engine::RuleResult, model::*, rules::*};
use serde::{Deserialize, Serialize};
pub(crate) const ID: &str = "XQ35";
pub(crate) const KEY: &str = "xq35-grave-return";
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Payment { pub turn: u32, pub host: String, pub card: Card }
use crate::rules::same;
pub(crate) fn definition() -> Definition {
    let mut a=ability(KEY,"墓地行动：支付1并封印另一张墓地角色，横置回到地区一",Timing::Standard,
        vec![Cost::Assets(1),Cost::XQ35SealCharacter],vec![],vec![Op::XQ35GraveReturn],None);
    a.activation_only=true; a.per_turn_limit=Some(1); with_abilities(vec![a])
}
impl Game {
    pub(crate) fn xq35_begin(&mut self,actor:usize,a:&Action)->RuleResult<()> {
        if *a!=(Action{card_id:a.card_id.clone(),ability_id:Some(KEY.into()),cost_selected:a.cost_selected.clone(),..Action::new("activate")}) {
            return Err("白骨仆人墓地行动只接受来源和一张封印费用".into());
        }
        let c=self.bq095_self_grave_sources(actor).into_iter().find(|c|Some(c.id.as_str())==a.card_id.as_deref() && c.definition==ID)
            .ok_or("白骨仆人必须在本人墓地")?;
        let source=self.source_snapshot(c,None); let spec=definition().abilities.remove(0);
        self.check_timing(actor,&spec)?;
        let paid=self.pay_ability_costs(actor,&source,&spec,a)?;
        let frame=self.make_frame(actor,source,&spec,vec![],paid,None);
        self.dispatch_frame(frame,spec.label,None,spec.response_policy); Ok(())
    }
    pub(crate) fn xq35_pay(&mut self,actor:usize,source:&SourceSnapshot,a:&Action)->RuleResult<PaidCost> {
        let selected=a.cost_selected.as_deref().ok_or("请选择另一张墓地角色作为费用")?;
        if source.card.definition!=ID || source.card.owner!=actor || source.card.controller!=actor || selected.len()!=1
            || selected[0]==source.card.id || !self.bq095_reference_cards(&source.card).iter().any(|c|same(c,&source.card)) {
            return Err("白骨仆人须封印本人墓地另一张真实角色".into());
        }
        let host=format!("society:p{actor}");
        if !self.seal_host_valid(&host) {return Err("本方秘社封印载体无效".into());}
        if !self.bq095_reference_cards(&source.card).iter().any(|c|c.id==selected[0] && c.owner==actor && catalog::card(&c.definition).kind=="character") {return Err("封印费用不是本人墓地角色".into());}
        let card=self.bq095_take_reference(&source.card,&selected[0])?;
        self.seal_card_on_valid_host(card.clone(),actor,&host);
        Ok(PaidCost::XQ35Sealed(Payment{turn:self.turn,host,card}))
    }
    pub(crate) fn xq35_actions(&self,actor:usize)->Vec<(Action,String)> {
        let mut out=vec![];
        for source in self.bq095_self_grave_sources(actor).into_iter().filter(|c|c.definition==ID) {
            for c in self.bq095_reference_cards(source).iter().filter(|c|c.id!=source.id && catalog::card(&c.definition).kind=="character") {
                out.push((Action{card_id:Some(source.id.clone()),ability_id:Some(KEY.into()),cost_selected:Some(vec![c.id.clone()]),..Action::new("activate")},
                    format!("白骨仆人：支付1，封印{}，横置回到地区一",catalog::card(&c.definition).name)));
            }
        } out
    }
    pub(crate) fn xq35_return(&mut self,f:&ResolutionFrame)->RuleResult<()> {
        // A departed source or unavailable first region does not refund costs.
        if !self.region_live(0) {return Ok(());}
        if !self.bq095_reference_cards(&f.source.card).iter().any(|c|c.id==f.source.card.id && same(c,&f.source.card)) {return Ok(());}
        let c=self.bq095_take_reference(&f.source.card,&f.source.card.id)?;
        let mut c=self.reset_zone_card(c); c.exhausted=true;
        let id=c.id.clone(); self.regions[0].cards.push(c);
        self.enter_triggers(f.actor,ID,&id,false); Ok(())
    }
}
