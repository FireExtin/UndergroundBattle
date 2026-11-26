//! WM037's normal spell and personal shown-card continuation. No new contest,
//! draw, payment or persistence kernel: all continue existing shared frames.
use crate::{engine::RuleResult, model::*, mystic_contest::{ContestOutcome,MysticPhase}, rules::*};
pub(crate) const PLAY:&str="clock-wm037-play";
pub(crate) const SHOWN:&str="clock-wm037-shown";
const MAY_KIND:&str="wm037-optional-contest";
const MAY_TITLE:&str="戴森的计谋：是否进行一次隐秘对抗？";
const TARGET_KIND:&str="wm037-shown-time-target";
const TARGET_TITLE:&str="戴森的计谋：计时者在目标角色或附属放置时间1";
pub(crate) fn definition()->Definition {
    let mut a=ability(PLAY,"行动：弃1，牌库底两张入手；场上时间至少4可隐秘对抗",Timing::Standard,vec![],vec![],
        vec![Op::Discard{player:PlayerRef::Actor,count:Some(1),redraw:false,optional:false},
            Op::MoveBottomToHand{player:PlayerRef::Actor,count:2},Op::MysticContest{actor_bonus:0}],None);
    a.play_only=true;with_abilities(vec![a])
}
pub(crate) fn validate_action(a:&Action)->RuleResult<()> {
    if *a!=(Action{card_id:a.card_id.clone(),ability_id:a.ability_id.clone(),..Action::new("play")})
        || a.ability_id.as_deref().is_some_and(|key|key!=PLAY) {return Err("戴森的计谋打出不指定目标或额外弃牌费用".into());}
    Ok(())
}
impl Game {
    fn wm037_has_four_time(&self)->bool {
        // Physical markers are counted once. A host's inherited projection must
        // not count the same attached counter again toward the global threshold.
        self.in_play_cards().into_iter().map(|(_,c)|u64::from(c.time_markers))
            .chain(self.regions.iter().filter(|r|!r.vacant).map(|r|u64::from(r.card.time_markers)))
            .chain(self.players.iter().filter(|p|!p.eliminated).filter_map(|p|p.society_zone.card.as_ref()).map(|c|u64::from(c.time_markers)))
            .sum::<u64>()>=4
    }
    pub(crate) fn wm037_offer_contest(&mut self,f:ResolutionFrame)->RuleResult<()> {
        if f.cursor!=3 {return Err("戴森的计谋只能在弃牌及牌库底入手后询问对抗".into());}
        if !self.wm037_has_four_time()||self.players[f.actor].eliminated {return Ok(());}
        self.choice(f.actor,MAY_KIND,MAY_TITLE.into(),vec![ChoiceOption{id:"contest".into(),label:"进行一次隐秘对抗".into(),card:None}],0,1,None,
            ChoiceResolution::Frame{frame:Box::new(f),choice:FrameChoice::WM037Contest});Ok(())
    }
    pub(crate) fn wm037_choose_contest(&mut self,f:ResolutionFrame,seat:usize,a:&Action,selected:&[String])->RuleResult<()> {
        if seat!=f.actor||f.cursor!=3||!self.wm037_has_four_time()||selected.len()>1
            || selected.first().is_some_and(|s|s!="contest")
            || *a!=(Action{choice_id:a.choice_id.clone(),selected:a.selected.clone(),..Action::new("choose")}) {
            return Err("戴森的计谋只能由原玩家决定此次可选对抗".into());
        }
        if selected.is_empty(){Ok(())}else{self.mystic_contest_start(f,0)}
    }
    pub(crate) fn wm037_shown(&mut self,o:&ContestOutcome,index:usize)->RuleResult<()> {
        let shown=o.shown.get(index).ok_or("戴森展示后置索引无效")?;
        if !matches!(shown.card.definition.as_str(),"WM037"|"WM036")||self.players[shown.seat].eliminated
            || !self.players[shown.seat].society_zone.card.as_ref().is_some_and(|c|c.definition=="MSJC13"&&!c.face_down) {return Ok(());}
        let f=ResolutionFrame{ resource_payments: vec![],frame_id:self.id(),ability_key:if shown.card.definition=="WM036"{crate::wm036::SHOWN.into()}else{SHOWN.into()},actor:shown.seat,source:self.source_snapshot(&shown.card,None),
            targets:vec![],already_paid:vec![],guard:GuardState::Accepted,cursor:1,
            steps:vec![Step{context:shown.seat,op:Op::WM037ShownTime{contest_id:o.contest_id.clone(),index}}],chosen_region:None};
        let Some(state)=&mut self.mystic_contest else{return Err("戴森展示后置缺少原对抗".into());};
        let MysticPhase::After{post_frame,..}=&mut state.phase else{return Err("戴森展示后置阶段无效".into());};
        *post_frame=Some(Box::new(f.clone()));
        let options=self.binding_options(f.actor,&f.source,&crate::batch4_clock::time_target());
        if options.is_empty(){return Ok(());}
        let optional=f.source.card.definition=="WM036";
        self.choice(f.actor,if optional{crate::wm036::TIME_KIND}else{TARGET_KIND},if optional{crate::wm036::TIME_TITLE.into()}else{TARGET_TITLE.into()},options,usize::from(!optional),1,None,
            ChoiceResolution::Frame{frame:Box::new(f),choice:FrameChoice::WM037TimeTarget});Ok(())
    }
    pub(crate) fn wm037_choose_time(&mut self,f:&ResolutionFrame,seat:usize,a:&Action,selected:&[String])->RuleResult<()> {
        let optional=f.source.card.definition=="WM036";
        if seat!=f.actor||!matches!(f.ability_key.as_str(),SHOWN|crate::wm036::SHOWN)||selected.len()>1||(!optional&&selected.len()!=1)
            || *a!=(Action{choice_id:a.choice_id.clone(),selected:a.selected.clone(),..Action::new("choose")}) {
            return Err("戴森展示后置须由原本人选择一个合法角色或附属".into());
        }
        if selected.is_empty(){return Ok(());}
        let spec=crate::batch4_clock::time_target();
        if !self.valid_binding(f.actor,&f.source,&spec,&selected[0]) {return Err("戴森展示后置目标无效".into());}
        if !self.shield_stops(f.actor,&selected[0]) {
            let c=self.board_mut(&selected[0]).ok_or("原时间目标已离场")?;let placement_before = c.time_markers; let placement_id = c.id.clone(); c.time_markers=c.time_markers.saturating_add(1); self.record_board_marker_write(&placement_id, crate::batch4_markers::MarkerKind::Time, placement_before);
        }
        Ok(())
    }
}
