//! JZ51: private top-eight corpse search and a separate, paid graveyard action.
//! Grave entry is placement, never a discounted printed-cost play.
use crate::{catalog, engine::RuleResult, model::*, rules::*};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

pub(crate) const GRAVE: &str = "batch4-jz51-grave-action";
const PAYMENT: &str = "jz51-seal-payment";
const REGION: &str = "jz51-entry-region";
const PAYMENT_TITLE:&str="选择本人墓地三张无名尸体，封印在本方秘社区以支付";
const REGION_TITLE:&str="选择温迪戈放置进场的地区";
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GraveDraft { pub source: SourceSnapshot, pub turn: u32 }
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CorpsePayment { pub turn: u32, pub host_id: String, pub corpses: Vec<Card> }
use crate::rules::same;
fn corpse(c: &Card) -> bool { let d = catalog::card(&c.definition); d.kind == "character" && d.name == "无名尸体" }
pub(crate) fn definition() -> Definition {
    let mut grave = ability(GRAVE, "墓地行动：封印本人墓地三张无名尸体，温迪戈放置进场", Timing::Standard,
        vec![Cost::JZ51SealThreeCorpses], vec![], vec![Op::JZ51GraveEntry], None);
    grave.activation_only = true;
    with_abilities(vec![grave])
}
pub(crate) fn validate_action(a: &Action) -> RuleResult<()> {
    let expected = match a.kind.as_str() {
        "deploy" | "conceal" => Action { card_id:a.card_id.clone(), region:a.region, ..Action::new(&a.kind) },
        "reveal" => Action { card_id:a.card_id.clone(), ..Action::new("reveal") },
        "activate" if a.ability_id.as_deref() == Some(GRAVE) => Action {card_id:a.card_id.clone(), ability_id:a.ability_id.clone(), ..Action::new("activate")},
        _ => return Err("温迪戈只有派遣、现身与固定墓地行动".into()),
    };
    if *a != expected { return Err("温迪戈不能追加费用、目标或数量载荷".into()); } Ok(())
}
impl Game {
    fn jz51_source(&self, actor:usize, s:&SourceSnapshot) -> RuleResult<()> {
        let c=&s.card;
        if actor>=self.players.len() || c.definition!="JZ51" || c.controller!=actor || c.owner>=self.players.len()
            || c.face_down || c.id.is_empty() || s.play_source.is_some() || s.death_echo.is_some() || s.observed_death.is_some()
            || s.observed_exposure.is_some() || s.observed_mobility_grant.is_some() || s.attachment_host_instance.is_some() {
            return Err("温迪戈能力必须保留完整来源与个人操控者".into());
        }
        self.mobility_immutable_identity(c)
    }
    fn jz51_payment_options(&self, actor:usize,source:&Card)->Vec<ChoiceOption> {
        self.bq095_reference_cards(source).iter().filter(|c|corpse(c)).map(|c|self.option(c,actor,None,None)).collect()
    }
    fn validate_jz51_draft(&self,d:&GraveDraft)->RuleResult<()> {
        let actor=d.source.card.controller; self.jz51_source(actor,&d.source)?;
        if d.turn!=self.turn || d.source.region.is_some() || d.source.source_region_instance.is_some() || d.source.card.owner!=actor
            || self.status!="playing" || self.players[actor].eliminated || !self.stack.is_empty()
            || self.priority_team!=self.team(actor) || self.window!=Some(Window::Action(self.team(actor)))
            || !self.bq095_reference_cards(&d.source.card).iter().any(|c|c.id==d.source.card.id && same(c,&d.source.card))
            || self.jz51_payment_options(actor,&d.source.card).len()<3 || !self.seal_host_valid(&format!("society:p{actor}")) {
            return Err("温迪戈墓地行动须保留原墓地实体、标准窗口及三张费用".into());
        } Ok(())
    }
    pub(crate) fn jz51_begin_grave(&mut self,actor:usize,a:&Action)->RuleResult<()> {
        validate_action(a)?;
        if !self.can_standard(actor) {return Err("墓地行动需要本方标准行动窗口".into());}
        let c=self.bq095_self_grave_sources(actor).into_iter().find(|c|Some(c.id.as_str())==a.card_id.as_deref() && c.definition=="JZ51").ok_or("温迪戈不在本人墓地")?;
        let draft=GraveDraft {source:self.source_snapshot(c,None),turn:self.turn}; self.validate_jz51_draft(&draft)?;
        let options=self.jz51_payment_options(actor,&draft.source.card);
        self.choice(actor,PAYMENT,PAYMENT_TITLE.into(),options,3,3,None,ChoiceResolution::JZ51Payment{draft:Box::new(draft)});
        Ok(())
    }
    pub(crate) fn jz51_finish_payment(&mut self,draft:GraveDraft,selected:&[String])->RuleResult<()> {
        self.validate_jz51_draft(&draft)?;
        let actor=draft.source.card.controller;
        if selected.len()!=3 || selected.iter().collect::<BTreeSet<_>>().len()!=3 {return Err("须支付三张不同的无名尸体".into());}
        let mut corpses=vec![];
        for id in selected {corpses.push(self.bq095_reference_cards(&draft.source.card).iter().find(|c|c.id==*id && corpse(c)).ok_or("尸体费用实例已失效")?.clone());}
        let host_id=format!("society:p{actor}");
        // Validate the whole batch before removing any corpse or allocating IDs.
        for id in selected {self.bq095_take_reference(&draft.source.card,id)?;}
        for c in &corpses { self.seal_card_on_valid_host(c.clone(),actor,&host_id); }
        let a=&crate::rules::definition("JZ51").abilities[1];
        let f=self.make_frame(actor,draft.source,a,vec![],vec![PaidCost::JZ51Corpses(CorpsePayment{turn:self.turn,host_id,corpses})],None);
        self.note(format!("{} 发动温迪戈墓地行动，已封印三张无名尸体",self.players[actor].name));
        self.dispatch_frame(f,a.label.clone(),None,ResponsePolicy::Respondable); Ok(())
    }
    fn jz51_regions(&self,f:&ResolutionFrame)->Vec<(usize,String)> {
        if !self.bq095_reference_cards(&f.source.card).iter().any(|c|c.id==f.source.card.id && c.definition=="JZ51") {return vec![];}
        (0..self.regions.len()).filter(|r|self.region_live(*r)).map(|r|(r,self.regions[r].card.id.clone())).collect()
    }
    fn jz51_region_options(&self,regions:&[(usize,String)])->Vec<ChoiceOption> {
        regions.iter().map(|(r,_)|ChoiceOption{id:format!("region:{r}"),label:format!("地区{}：{}",r+1,catalog::card(&self.regions[*r].card.definition).name),card:None}).collect()
    }
    pub(crate) fn jz51_grave_entry(&mut self,f:ResolutionFrame)->RuleResult<()> {
        let regions=self.jz51_regions(&f);if regions.is_empty(){return Ok(());}
        let options=self.jz51_region_options(&regions);
        self.choice(f.actor,REGION,REGION_TITLE.into(),options,1,1,None,ChoiceResolution::Frame{frame:Box::new(f),choice:FrameChoice::JZ51EntryRegion{regions}}); Ok(())
    }
    pub(crate) fn jz51_region_finish(&mut self,f:&ResolutionFrame,regions:&[(usize,String)],selected:&[String])->RuleResult<()> {
        if selected.len()!=1 || self.jz51_regions(f)!=regions {return Err("温迪戈原墓地实体或地区快照已失效".into());}
        let (r,_)=regions.iter().find(|(r,_)|selected[0]==format!("region:{r}")).ok_or("请选择当前可进场地区")?;
        self.own_graveyard_entry(&f.source.card,f.actor,*r,&f.source.card.id)
    }
}
