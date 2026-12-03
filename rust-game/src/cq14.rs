//! Closed candidate CQ14: total at most three cultists, at most three regions.
use crate::{catalog,engine::RuleResult,model::*,rules::*};
use serde::{Serialize,Deserialize};
use crate::bq095::Destination;
use std::collections::{BTreeMap,BTreeSet};
pub(crate) const ID:&str="CQ14";pub(crate) const KEY:&str="cq14-summon";
#[derive(Clone,Debug,Serialize,Deserialize)]#[serde(deny_unknown_fields)]
pub struct Draft{#[serde(default,skip_serializing_if="std::ops::Not::not")] pub free:bool,pub actor:usize,pub turn:u32,pub card:Card,pub(crate) grave:Option<Destination>,pub regions:Option<Vec<(usize,String,u32)>>}
#[derive(Clone,Debug,Serialize,Deserialize)]#[serde(deny_unknown_fields)]
pub struct GravePayment{pub(crate) zone:Destination,pub character:Card,pub discarded:Card}
fn region()->TargetSlotSpec{target(Zone::Region,EntityKind::Any,Relation::Any,Range::Anywhere)}
pub(crate) fn definition()->Definition{let mut a=ability(KEY,"盖罗涅的召令：至多三个地区生成总计至多三个横置邪教徒",Timing::Standard,vec![],vec![],vec![Op::CQ14Summon{counts:vec![],grave:false}],None);a.play_only=true;with_abilities(vec![a])}
impl Game{
 fn cq14_character(&self,actor:usize)->Option<Card>{self.regions.iter().filter(|r|!r.vacant).flat_map(|r|&r.cards).find(|c|c.controller==actor&&!c.face_down&&catalog::card(&c.definition).kind=="character"&&matches!(catalog::card(&c.definition).name.as_str(),"盖罗涅"|"深渊惧影盖罗涅")).cloned()}
 fn cq14_red(&self,actor:usize)->Vec<Card>{self.players[actor].hand.iter().filter(|c|catalog::card(&c.definition).color=="红").cloned().collect()}
 fn cq14_options(&self,d:&Draft)->Vec<ChoiceOption>{if d.regions.is_some(){return self.cq14_red(d.actor).into_iter().map(|c|ChoiceOption{id:c.id.clone(),label:catalog::card(&c.definition).name.clone(),card:Some(self.card_view(&c,d.actor,None,Some("hand")))}).collect()}(0..self.regions.len()).filter(|r|self.region_live(*r)).flat_map(|r|(0..3).map(move|n|ChoiceOption{id:format!("{r}:{n}"),label:format!("地区{}生成邪教徒{}",r+1,n+1),card:None})).collect()}
 fn cq14_prompt(&mut self,d:Draft)->RuleResult<()>{let red=d.regions.is_some();let opts=self.cq14_options(&d);self.choice(d.actor,if red{"cq14-red"}else{"cq14-regions"},if red{"召令：弃一张红色手牌"}else{"召令：分配至多三个邪教徒"}.into(),opts,if red{1}else{0},if red{1}else{3},None,ChoiceResolution::CQ14Draft{draft:Box::new(d)});Ok(())}
    pub(crate) fn cq14_begin(
        &mut self,
        actor: usize,
        c: Card,
        grave: bool,
        free: bool,
        a: &Action,
    ) -> RuleResult<()> {
        if *a
            != (Action {
                card_id: Some(c.id.clone()),
                ability_id: a.ability_id.clone(),
                ..Action::new("play")
            })
            || a.ability_id.as_deref().is_some_and(|k| k != KEY)
        {
            return Err("召令须经原地区及额外费用选择".into());
        }
        let waived = self.free_printed_play(actor, &c);
        if waived { self.msjz03_allow_play(actor, &c)?; }
        if !free && !self.can_standard(actor)
            || !waived && (!self.loyalty(actor, ID) || !free && self.resources(actor) < self.effective_cost(actor, &c))
            || self.xq22_spell_banned()
        {
            return Err("召令原标准行动或费用资格已变化".into());
        }
        self.msbq02_allow_play(actor, &c)?;
        if grave && (self.cq14_character(actor).is_none() || !waived && self.cq14_red(actor).is_empty()) {
            return Err("墓地召令需要实际盖罗涅及红色手牌".into());
        }
        let zone = grave.then(|| self.bq095_own_reference(&c));
        self.cq14_prompt(Draft {
            free: free || waived,
            actor,
            turn: self.turn,
            card: c,
            grave: zone,
            regions: None,
        })
    }
 pub(crate) fn cq14_choose(&mut self,mut d:Draft,seat:usize,a:&Action,ids:&[String])->RuleResult<()>{let opts=self.cq14_options(&d);if seat!=d.actor||*a!=(Action{choice_id:a.choice_id.clone(),selected:a.selected.clone(),..Action::new("choose")})||ids.iter().collect::<BTreeSet<_>>().len()!=ids.len()||ids.iter().any(|id|!opts.iter().any(|o|o.id==*id)){return Err("召令只接受原玩家合法分配或弃牌".into())}if d.regions.is_none(){if ids.len()>3{return Err("召令总计最多三个邪教徒".into())}let mut counts=BTreeMap::new();for id in ids{let r=id.split(':').next().unwrap().parse::<usize>().map_err(|_|"地区无效")?;*counts.entry(r).or_insert(0u32)+=1;}let rs=counts.into_iter().map(|(r,n)|(r,self.regions[r].card.id.clone(),n)).collect();if d.grave.is_some() && !d.free {d.regions=Some(rs);return self.cq14_prompt(d)}return self.cq14_cast(d,rs,None)}if ids.len()!=1{return Err("墓地召令必须弃一张红色牌".into())}let discarded=self.cq14_red(seat).into_iter().find(|c|c.id==ids[0]).ok_or("原红牌已离手")?;let rs=d.regions.take().unwrap();self.cq14_cast(d,rs,Some(discarded))}
    fn cq14_cast(
        &mut self,
        d: Draft,
        rs: Vec<(usize, String, u32)>,
        discarded: Option<Card>,
    ) -> RuleResult<()> {
        let source = self.source_snapshot(&d.card, None);
        let mut paid = if d.free {
            vec![]
        } else {
            self.pay_printed(d.actor, &d.card, true)?
        };
        if let (Some(zone), Some(discarded)) = (&d.grave, discarded) {
            let character = self.cq14_character(d.actor).ok_or("原盖罗涅已离场")?;
            self.discard_hand_card(d.actor, &discarded.id)?;
            paid.push(PaidCost::CQ14Grave(Box::new(GravePayment {
                zone: zone.clone(),
                character,
                discarded,
            })));
        }
        let from_hand = self.players[d.actor].hand.iter().any(|c| c.id == d.card.id);
        let c = if d.grave.is_some() {
            self.bq095_take_reference(&d.card, &d.card.id)?
        } else if d.free {
            self.take_free_play(d.actor, &d.card.id)
        } else {
            self.remove_hand(d.actor, &d.card.id)?
        };
        let c = self.fresh(c);
        let spec = definition().abilities.remove(0);
        let targets = rs
            .iter()
            .map(|(r, id, _)| {
                let name = format!("region:{r}");
                BoundTarget {
                    region_instance: Some(id.clone()),
                    public: self.public_target(d.actor, &source, &region(), &name),
                    id: name,
                    spec: region(),
                }
            })
            .collect();
        let mut f = self.make_frame(d.actor, source, &spec, targets, paid, None);
        f.steps = vec![Step {
            context: d.actor,
            op: Op::CQ14Summon {
                counts: rs.iter().map(|r| r.2).collect(),
                grave: d.grave.is_some(),
            },
        }];
        self.dispatch_played_card(f, spec.label, c, spec.response_policy, from_hand);
        Ok(())
    }
 pub(crate) fn cq14_step(&mut self,f:&ResolutionFrame,counts:&[u32]) {for(t,n)in f.targets.iter().zip(counts){if self.valid_bound_target(f.actor,&f.source,t){let r=t.public.region.unwrap();for _ in 0..*n{let mut c=self.make_generated(crate::generated::GeneratedKind::Cultist,f.actor);c.exhausted=true;let id=c.id.clone();self.regions[r].cards.push(c);self.enter_triggers(f.actor,"TK008",&id,false);}}}}
}
