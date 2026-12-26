//! BQ079 observes actual arrival in the owner's graveyard, not character death.
//! A removal wave freezes all observers before any simultaneous source leaves.
use crate::{catalog,engine::RuleResult,model::*,rules::*};
use serde::{Serialize,Deserialize};

const KEY:&str="batch3-bq079-corpse";
const UPKEEP:&str="亡嚎食尸鬼：将一张本方墓地牌置于牌库底";
#[derive(Clone,Debug,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CorpseGraveObservation { pub event_id:String,pub turn:u32,pub arrived:Card }
pub(crate) fn definition()->Definition {
    with_abilities(vec![
        ability("batch3-bq079-prepare",UPKEEP,Timing::Fast,vec![],vec![],vec![Op::Batch3Prepare{event_id:None}],Some(Event::Prepare)),
        ability(KEY,"无名尸体进入本方墓地：自身获得永久战斗1和防御+1标志",Timing::Fast,vec![],vec![],vec![Op::BQ079CorpseIcons{observation:None}],Some(Event::BQ079CorpseGrave)),
    ])
}
impl Game {
    pub(crate) fn bq079_sources(&self)->Vec<SourceSnapshot>{
        self.regions.iter().enumerate().filter(|(_,r)|!r.vacant).flat_map(|(r,region)|region.cards.iter()
            .filter(|c|self.printed_as(c, "BQ079") && !c.face_down && !self.players[c.controller].eliminated)
            .map(move |c|self.source_snapshot(c,Some(r)))).collect()
    }
    /// The caller has performed its original zone reset. This is the single
    /// physical graveyard commit; callers keep their own death/discard events.
    pub(crate) fn commit_owner_grave(&mut self,c:Card,frozen:Option<&[SourceSnapshot]>){
        if self.grave_seal_subtype(&c).is_some() { self.effects.push_back(Effect::GraveSeal { card: c }); }
        else { self.commit_grave_destination(c, frozen); }
    }
    pub(crate) fn commit_grave_destination(&mut self,c:Card,frozen:Option<&[SourceSnapshot]>){
        if self.generated_disappears(&c) { return; }
        let owner=c.owner;
        let observes=catalog::card(&c.definition).name=="无名尸体" && !self.players[owner].eliminated;
        let sources=if observes{frozen.map(<[SourceSnapshot]>::to_vec).unwrap_or_else(||self.bq079_sources())}else{vec![]};
        let destination=self.bq095_destination(owner);
        let sources=sources.into_iter().filter(|s|self.bq095_own_reference(&s.card)==destination).collect::<Vec<_>>();
        if sources.is_empty(){self.bq095_commit_destination(c);return;}
        let observation=CorpseGraveObservation{event_id:self.id(),turn:self.turn,arrived:c.clone()};
        self.bq095_commit_destination(c);
        for source in sources{
            let mut a=definition().abilities.remove(1);
            a.ops=vec![Op::BQ079CorpseIcons{observation:Some(observation.clone())}];
            self.effects.push_back(Effect::Declare{declaration:Declaration{actor:source.card.controller,source,ability:a}});
        }
    }
    #[cfg(test)]
    pub(crate) fn batch3_physical_cards(&self)->impl Iterator<Item=&Card>{
        self.regions.iter().flat_map(|r|std::iter::once(&r.card).chain(&r.cards))
            .chain(self.bq095_headquarters.iter().flat_map(|z|z.cards.iter()))
            .chain(self.core_zones.iter().filter_map(|z|z.card.as_ref()))
            .chain(self.effects.iter().filter_map(|e|if let Effect::CoreReturn{departure}=e{Some(&departure.card)}else{None}))
            .chain(self.pending.iter().filter_map(|p| match &p.resolution {
                ChoiceResolution::CoreReturn{departure} => Some(&departure.card),
                ChoiceResolution::GraveSeal{card} | ChoiceResolution::PaidRumor{card} => Some(card),
                _ => None,
            }))
            .chain(self.players.iter().flat_map(|p|p.hand.iter().chain(&p.deck).chain(&p.assets).chain(&p.graveyard).chain(&p.score_cards).chain(p.society_zone.card.iter())))
            .chain(self.death_replacements.iter().filter_map(|d| d.card.as_ref()))
            .chain(&self.world).chain(self.attachments.iter().map(|a|&a.card)).chain(self.sealed_cards.iter().map(|s|&s.card))
            .chain(self.stack.iter().filter_map(|s|s.card.as_ref())).chain(self.effects.iter().filter_map(|e| match e {
                Effect::Bury{card} | Effect::FinishRumor{card: Some(card), ..} => Some(card),
                _ => None,
            }))
    }
    pub(crate) fn bq079_reward(&mut self,source:&SourceSnapshot){
        if self.in_play(&source.card.id).is_some_and(|(_,c)|c.definition=="BQ079"&&!c.face_down) {
            self.place_board_markers(&source.card.id,crate::batch4_markers::MarkerKind::PermanentCombat,1);
            self.place_board_markers(&source.card.id,crate::batch4_markers::MarkerKind::PermanentDefense,1);
        }
    }
    pub(crate) fn bq079_upkeep_start(&mut self,f:&ResolutionFrame) {
        if self.bq095_reference_cards(&f.source.card).is_empty(){self.remove_dead(&f.source.card.id,RemovalCause::Sacrifice);}
        else{let options=self.bq095_reference_cards(&f.source.card).iter().map(|c|self.option(c,f.actor,None,None)).collect();self.choice(f.actor,"batch3-bq079-bottom",UPKEEP.into(),options,1,1,None,ChoiceResolution::Frame{frame:Box::new(f.clone()),choice:FrameChoice::BQ079Upkeep});}
    }
    pub(crate) fn bq079_upkeep_complete(&mut self,f:&ResolutionFrame,chooser:usize,a:&Action,selected:&[String])->RuleResult<()> {
        if chooser!=f.actor || selected.len()!=1 || *a!=(Action{choice_id:a.choice_id.clone(),selected:a.selected.clone(),..Action::new("choose")}){return Err("食尸鬼准备确认包含非准入载荷".into());}
        let c=self.bq095_take_reference(&f.source.card,&selected[0])?;let c=self.reset_zone_card(c);self.players[f.actor].deck.push(c);Ok(())
    }
}
