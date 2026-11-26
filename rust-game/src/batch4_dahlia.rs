//! WM060 observes personal, other face-up Criminal entries. Its draw/discard
//! chain resumes in the normal frame; Repress removes board influence markers.
use crate::{catalog, engine::RuleResult, model::*, rules::*};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
pub(crate) const REVEAL: &str = "batch4-wm060-reveal";
pub(crate) const ENTRY: &str = "batch4-wm060-criminal";
use crate::rules::same;
#[derive(Clone,Debug,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CriminalEntry { pub event_id:String, pub turn:u32, pub entered:SourceSnapshot }
pub(crate) fn definition()->Definition {
    let mut d=with_abilities(vec![
        ability(REVEAL,"现身：按其他本方罪犯放置本方势力",Timing::Fast,vec![],vec![],vec![Op::WM060RevealInfluence],Some(Event::Reveal)),
        ability(ENTRY,"其他本方罪犯进场：抓1，弃1，遏制2",Timing::Fast,vec![],vec![],vec![
            Op::WM060CriminalObservation{observation:None},
            Op::Draw{player:PlayerRef::Actor,count:1,end:DeckEnd::Top},
            Op::Discard{player:PlayerRef::Actor,count:Some(1),redraw:false,optional:false},Op::WM060RepressTwo,
        ],Some(Event::WM060CriminalEntered)),
    ]);d.modifiers.push(StaticModifier::WM060ConditionalPublic);d
}
pub(crate) fn canonical(a:&AbilitySpec)->Option<AbilitySpec> {
    let mut expected=definition().abilities.into_iter().find(|b|b.key==a.key)?;
    if a.key==ENTRY {if let Some(Op::WM060CriminalObservation{observation})=a.ops.first(){expected.ops[0]=Op::WM060CriminalObservation{observation:observation.clone()};}}
    Some(expected)
}
pub(crate) fn validate_action(a:&Action)->RuleResult<()> {
    let expected=match a.kind.as_str(){
        "deploy"|"conceal"=>Action{card_id:a.card_id.clone(),region:a.region,..Action::new(&a.kind)},
        "reveal"=>Action{card_id:a.card_id.clone(),..Action::new("reveal")},
        _=>return Err("多情达莉娅只有普通派遣、秘密派遣和现身操作".into()),
    };if *a!=expected{return Err("多情达莉娅操作不能附带其他载荷".into());}Ok(())
}
impl Game {
    pub(crate) fn wm060_observe_entry(&mut self,id:&str) {
        let Some((r,c))=self.board(id).filter(|(_,c)|!c.face_down&&catalog::card(&c.definition).kind=="character"&&self.current_subtypes(c).iter().any(|s|s=="罪犯"))else{return;};
        let sources=self.regions.iter().enumerate().filter(|(_,r)|!r.vacant).flat_map(|(r,region)|region.cards.iter().map(move|c|(r,c)))
            .filter(|(_,s)|s.definition=="WM060"&&!s.face_down&&s.controller==c.controller&&s.id!=c.id&&!self.players[s.controller].eliminated)
            .map(|(r,s)|self.source_snapshot(s,Some(r))).collect::<Vec<_>>();
        if sources.is_empty(){return;}
        let mut entered=self.source_snapshot(c,Some(r));entered.source_region_instance=Some(self.regions[r].card.id.clone());
        let observation=CriminalEntry{event_id:self.id(),turn:self.turn,entered};
        for source in sources {let mut a=definition().abilities.remove(1);a.ops[0]=Op::WM060CriminalObservation{observation:Some(Box::new(observation.clone()))};
            self.effects.push_back(Effect::Declare{declaration:Declaration{actor:source.card.controller,source,ability:a}});
        }
    }
    pub(crate) fn wm060_reveal_influence(&mut self,f:&ResolutionFrame) {
        if let Some(r)=self.original_region(&f.source){let n=self.region_characters(r).filter(|c|!c.face_down&&c.id!=f.source.card.id&&c.controller==f.actor&&catalog::card(&c.definition).kind=="character"&&self.current_subtypes(c).iter().any(|t|t=="罪犯")).count() as u32;
            let team=self.team(f.actor);self.regions[r].influence[team]=self.regions[r].influence[team].saturating_add(n);
        }
    }
    pub(crate) fn wm060_repress_start(&mut self,f:ResolutionFrame)->RuleResult<()> {
if self.players[f.actor].eliminated{return Ok(());}
        let regions=self.batch20_repress_regions(f.actor);let n=2usize.min(regions.iter().map(|(_,_,n)|*n as usize).sum());
        if n>0 {self.choice(f.actor,"influence",format!("遏制{n}：选择并移除本方势力标志"),self.batch20_repress_options(&regions,n),n,n,Some(n as u32),ChoiceResolution::Frame{frame:Box::new(f),choice:FrameChoice::WM060Repress{regions}});}Ok(())
    }
    pub(crate) fn wm060_repress_complete(&mut self,f:&ResolutionFrame,chooser:usize,a:&Action,regions:&[(usize,String,u32)],selected:&[String])->RuleResult<()> {
let n=2usize.min(regions.iter().map(|(_,_,n)|*n as usize).sum());let options=self.batch20_repress_options(regions,n);
        self.wm060_choice_payload(f,chooser,a)?;
        if f.ability_key!=ENTRY||f.cursor!=4||!matches!(f.guard,GuardState::Accepted)||!same(&regions.to_vec(),&self.batch20_repress_regions(f.actor))||n==0
            ||selected.len()!=n||selected.iter().collect::<BTreeSet<_>>().len()!=n||selected.iter().any(|id|!options.iter().any(|o|o.id==*id)){return Err("达莉娅遏制须选择原地区上的指定数量不同标志".into());}
        self.wm040_repress_complete(f.actor,regions,selected)
    }
    pub(crate) fn wm060_choice_payload(&self,f:&ResolutionFrame,chooser:usize,a:&Action)->RuleResult<()> {
        if f.source.card.definition!="WM060"{return Ok(());}
        if chooser!=f.actor||*a!=(Action{choice_id:a.choice_id.clone(),selected:a.selected.clone(),..Action::new("choose")}){return Err("达莉娅待选只能由原玩家提交原选择".into());}Ok(())
    }
}
