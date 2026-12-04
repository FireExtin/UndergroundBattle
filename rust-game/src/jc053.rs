//! Original JC053: historical removal at resolution, not a future listener.
use crate::{engine::RuleResult,model::*,rules::*};
use serde::{Serialize,Deserialize};
pub(crate) const ID:&str="JC053";
pub(crate) const DISCOUNT:&str="jc053-discount";
pub(crate) const DRAW:&str="jc053-draw";
#[derive(Clone,Debug,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InfluenceRemoval{pub event_id:String,pub turn:u32,pub region:usize,pub region_instance:String,pub team:usize,pub amount:u32}
pub(crate) fn definition()->Definition{let mut d=attachment_definition(target(Zone::Society,EntityKind::Any,Relation::ControlledByActor,Range::Anywhere));for mut a in [ability(DISCOUNT,"快速行动、横置：下一张鸣钟教派牌正面打出或付费翻面减1",Timing::Fast,vec![Cost::ExhaustSource],vec![],vec![Op::CostReductionOnFaceUpOrPaidReveal{filter:CardFilter::PrintedSociety("鸣钟教派".into()),amount:1}],None),ability(DRAW,"快速行动2、横置：本回合敌方势力曾被移除，可以抓一张",Timing::Fast,vec![Cost::Assets(2),Cost::ExhaustSource],vec![],vec![Op::JC053Draw],None)]{a.activation_only=true;d.abilities.push(a);}d}
impl Game{
    pub(crate) fn take_influence_from(&mut self, region: usize, team: usize, carrier: &str, count: u32) {
        if self.regions[region].card.id == carrier {
            self.regions[region].influence[team] -= count;
        } else {
            let c = self.board_mut(carrier).unwrap();
            let marks = c.team_influence.as_mut().unwrap();
            marks[team] -= count;
            if *marks == [0, 0] { c.team_influence = None; }
        }
    }

    pub(crate) fn remove_region_influence(&mut self, region: usize, team: usize, amount: u32, chooser: Option<usize>) -> u32 {
        if amount == 0 { return 0; }
        let district = &self.regions[region];
        let carriers: Vec<_> = std::iter::once((&district.card, district.influence[team]))
            .chain(self.attachments.iter().filter(|a| a.host_id == district.card.id)
                .filter_map(|a| a.card.team_influence.map(|marks| (&a.card, marks[team]))))
            .filter(|(_, n)| *n > 0).collect();
        let total = carriers.iter().map(|(_, n)| *n).sum::<u32>();
        let count = total.min(amount);
        if count < total && carriers.len() > 1 {
            let seat = chooser.unwrap_or_else(|| self.living(team)[0]);
            if self.pending.is_some() {
                self.effects.push_front(Effect::RemoveTeamInfluence { region, seat, count });
            } else {
                let options = carriers.iter().flat_map(|(c, n)| (0..count.min(*n)).map(move |i| ChoiceOption {
                    id: format!("{}#{i}",c.id), label:format!("{} · 第{}枚势力",c.name(),i+1), card:None
                })).collect();
                self.choice(seat, "influenceSource", "选择要从地区或附属移除的本队势力".into(), options,
                    count as usize, count as usize, Some(count), ChoiceResolution::InfluenceCarriers { region });
            }
        } else {
            let removals: Vec<_> = carriers.iter().map(|(c,n)| (c.id.clone(), count.min(*n))).collect();
            for (carrier,n) in removals { self.take_influence_from(region,team,&carrier,n); }
        }
        count
    }

    pub(crate) fn remove_influence_recorded(&mut self, region: usize, team: usize, amount: u32, chooser: Option<usize>) {
        let removed = self.remove_region_influence(region, team, amount, chooser);
        self.record_influence_removal(region, team, removed);
    }
 pub(crate) fn record_influence_removal(&mut self,region:usize,team:usize,amount:u32){if amount==0{return;}let r=InfluenceRemoval{event_id:self.id(),turn:self.turn,region,region_instance:self.regions[region].card.id.clone(),team,amount};self.influence_removals.push(r);}
 fn jc053_eligible(&self,actor:usize)->bool{self.influence_removals.iter().any(|r|r.turn==self.turn&&r.team!=self.team(actor))}
 pub(crate) fn jc053_draw_start(&mut self,f:ResolutionFrame) {if !self.players[f.actor].eliminated&&self.jc053_eligible(f.actor){self.choice(f.actor,"jc053-draw","鸣钟徽记：可以抓一张牌".into(),vec![ChoiceOption{id:"draw".into(),label:"抓一张牌".into(),card:None}],0,1,None,ChoiceResolution::Frame{frame:Box::new(f),choice:FrameChoice::JC053Draw});}}
 pub(crate) fn jc053_draw_finish(&mut self,f:&ResolutionFrame,seat:usize,a:&Action,ids:&[String])->RuleResult<()>{if seat!=f.actor||!self.jc053_eligible(seat)||ids.len()>1||ids.first().is_some_and(|s|s!="draw")||*a!=(Action{choice_id:a.choice_id.clone(),selected:a.selected.clone(),..Action::new("choose")}){return Err("鸣钟徽记仅接受本人原可选抓牌".into());}if !ids.is_empty(){self.draw(seat,1)?;}Ok(())}
}
