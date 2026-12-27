//! Shoggoth core selection, deployment and departure under the printed p20 rules.
use crate::{engine::RuleResult,model::*};
use serde::{Serialize,Deserialize};
#[derive(Clone,Debug,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CoreZone {
    pub owner:usize,
    pub definition:String,
    pub card:Option<Card>,
    #[serde(default)]
    pub rest:u32,
}
#[derive(Clone,Debug,Serialize,Deserialize)]
#[serde(rename_all="camelCase")]
pub struct CoreZoneView {
    pub player_id:String,
    pub definition:String,
    pub card:Option<CardView>,
    pub rest:u32,
}
pub(crate) fn eligible_core(card: &crate::catalog::CardDefinition) -> bool {
    crate::deck::is_player_card(card) && card.kind == "character" && card.subtitle.as_deref() == Some("修格斯")
}
pub(crate) fn is_core(id: &str) -> bool { eligible_core(crate::catalog::card(id)) }
impl Game {
    pub(crate) fn make_core(&mut self, definition: &str, owner: usize) -> Card {
        Card { chosen_core: true, ..self.make_card(definition, owner) }
    }

    pub(crate) fn selected_core_source(&self,seat:usize)->RuleResult<SourceSnapshot> {
        if self.players.get(seat).is_none_or(|p|p.eliminated) {return Err("核心拥有者无效".into());}
        let z=self.core_zones.iter().find(|z|z.owner==seat).ok_or("未选择核心角色")?;
        if let Some(c)=&z.card {return Ok(self.source_snapshot(c,None));}
        let (region, c) = self.field_core(seat).ok_or("所选核心不在核心区或本人操控的正面场上")?;
        Ok(self.source_snapshot(c, Some(region)))
    }
    /// Internal resolved-effect hook, not a declaration or player action.
    /// Future command producers must retain their own paid frame/provenance.
    #[allow(dead_code)]
    pub(crate) fn resolve_selected_bq046_core(&mut self,seat:usize)->RuleResult<()> {
        let (_,amount)=self.selected_bq046_core_program(seat)?;
        if self.pending.is_some() {return Err("不能覆盖尚未完成的选择".into());}
        self.effects.push_front(Effect::Forecast{seat,amount,draw:false});
        Ok(())
    }
    pub(crate) fn selected_bq046_core_program(&self,seat:usize)->RuleResult<(SourceSnapshot,usize)> {
        let s=self.selected_core_source(seat)?;
        if s.card.definition!=crate::bq046::ID {return Err("仅实现莫佳娜核心预测3".into());}
        Ok((s,3))
    }
    pub(crate) fn core_zone_views(&self,viewer:usize)->Vec<CoreZoneView> {
        self.core_zones.iter().map(|z|CoreZoneView{player_id:player_id(z.owner),definition:z.definition.clone(),rest:z.rest,
            card:z.card.as_ref().map(|c|self.card_view(c,viewer,None,Some("core")))}).collect()
    }
}

#[derive(Clone,Debug,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Departure {pub source:SourceSnapshot,pub card:Card,pub destination:Destination,pub turn:u32}
#[derive(Clone,Debug,Serialize,Deserialize)]
pub enum Destination {Hand,Top,Bottom,Shuffle,ShuffleWithOthers,Grave}
fn options()->Vec<ChoiceOption>{vec![ChoiceOption{id:"core".into(),label:"回核心区并增加1休整标志".into(),card:None},ChoiceOption{id:"destination".into(),label:"保留原离场去向".into(),card:None}]}
impl Game {
 pub(crate) fn selected_core_card(&self,c:&Card)->bool {c.copy_original.is_none() && self.msbq02_core(c.owner, c)}
 pub(crate) fn defer_core_departure(&mut self,source:SourceSnapshot,card:Card,destination:Destination){
  self.effects.push_back(Effect::CoreReturn{departure:Box::new(Departure{source,card,destination,turn:self.turn})});
 }
 pub(crate) fn core_departure_choice(&mut self,d:Departure) {
  if self.players[d.card.owner].eliminated {return;}
  self.choice(d.card.owner,"core-return","核心离场：选择去向".into(),options(),1,1,None,ChoiceResolution::CoreReturn{departure:Box::new(d)});
 }
 pub(crate) fn finish_core_departure(&mut self,d:Departure,a:&Action,selected:&[String])->RuleResult<()> {
  if *a!=(Action{choice_id:a.choice_id.clone(),selected:a.selected.clone(),..Action::new("choose")})||selected.len()!=1{return Err("核心离场选择载荷无效".into());}
  let owner=d.card.owner;
  match selected[0].as_str(){
   "core"=>{let z=self.core_zones.iter_mut().find(|z|z.owner==owner).unwrap();z.rest+=1;z.card=Some(d.card);if matches!(d.destination,Destination::ShuffleWithOthers){self.shuffle_player(owner);}},
   "destination"=>match d.destination{Destination::Hand=>self.players[owner].hand.push(d.card),Destination::Top=>self.players[owner].deck.insert(0,d.card),Destination::Bottom=>self.players[owner].deck.push(d.card),Destination::Shuffle|Destination::ShuffleWithOthers=>{self.players[owner].deck.push(d.card);self.shuffle_player(owner);},Destination::Grave=>{self.grave_returns(&d.source,&d.card.id);self.commit_owner_grave(d.card,None);}},
   _=>return Err("核心离场选项无效".into())
  }Ok(())
 }
}

impl Game {
    pub(crate) fn parked_core(&self, actor: usize) -> Option<&Card> {
        self.core_zones.iter().find(|z| z.owner == actor)?.card.as_ref()
    }

    pub(crate) fn take_parked_core(&mut self, actor: usize) -> Option<Card> {
        self.core_zones.iter_mut().find(|z| z.owner == actor)?.card.take()
    }

    pub(crate) fn field_core(&self, actor: usize) -> Option<(usize, &Card)> {
        self.regions.iter().enumerate().filter(|(_, r)| !r.vacant)
            .find_map(|(r, district)| district.cards.iter().find(|c| c.owner == actor && c.controller == actor
                && !c.face_down && self.selected_core_card(c)).map(|c| (r, c)))
    }

    pub(crate) fn scored_grants(&self, actor: usize) -> impl Iterator<Item = &'static crate::effect_plan::Grant> + '_ {
        self.players[actor].score_cards.iter().flat_map(crate::plan_continuous::grants)
    }

    pub(crate) fn scored_core_stats(&self, c: &Card) -> (Icons, u32) {
        if c.face_down || c.controller != c.owner || !self.selected_core_card(c) || self.board(&c.id).is_none() { return Default::default(); }
        let mut icons = Icons::default();
        let mut bonus = 0;
        for grant in self.scored_grants(c.controller) {
            if let crate::effect_plan::Grant::ScoredCoreStats { permanent, defense, combat_per_loss } = grant {
                icons = icons.add((*permanent).into());
                icons.combat += combat_per_loss * self.players[c.controller].society_zone.loss_control;
                bonus += defense;
            }
        }
        (icons, bonus)
    }

    pub(crate) fn scored_core_discount(&self, actor: usize, card: &Card) -> u32 {
        if card.copy_original.is_some() || !self.msbq02_core(actor, card) { return 0; }
        self.scored_grants(actor).map(|g| match g {
            crate::effect_plan::Grant::ScoredCorePlay { discount } => *discount, _ => 0,
        }).sum()
    }

    pub(crate) fn resolve_unanswerable_core(&mut self, actor: usize, c: &Card) -> RuleResult<()> {
        if self.scored_core_discount(actor, c) > 0 {
            let item = self.stack.pop().unwrap();
            self.resolve_stack(item)?;
        }
        Ok(())
    }

    pub(crate) fn invoke_core(&mut self, frame: ResolutionFrame) -> RuleResult<()> {
        let actor = frame.actor;
        let Ok(core) = self.selected_core_source(actor) else { return self.resolve_frame(frame); };
        if core.card.text_was_blank { return self.resolve_frame(frame); }
        let previous = self.effects.len();
        self.emit_plan_step(crate::effect_plan::Activation::CoreInvoked, crate::rules::Event::CoreInvoked, None, |s| s == actor);
        if crate::plan_exec::event_plan(&core.card.definition, crate::effect_plan::Activation::SelectedCore).is_some() {
            self.emit_event(actor, core.clone(), crate::rules::Event::SelectedCore);
        }
        self.batch3_register_entry_order(&format!("{}:{}", frame.frame_id, frame.cursor), previous);
        match core.card.definition.as_str() {
            crate::bq044::ID => self.bq044_core_start(frame, Box::new(core)),
            crate::bq045::ID => self.bq045_core_start(frame, Box::new(core)),
            crate::bq046::ID => return self.forecast_frame(frame, actor, 3),
            _ => {
                for grant in crate::plan_continuous::grants(&core.card) {
                    if let crate::effect_plan::Grant::RandomCoreToken { token } = grant {
                        if let Some(region) = self.chaos_region() { self.generate_in_region(*token, actor, region); }
                    }
                }
                return self.resolve_frame(frame);
            }
        }
        Ok(())
    }

    pub(crate) fn core_option(&mut self, frame: ResolutionFrame, kind: &str, label: &str, choice: FrameChoice) -> RuleResult<()> {
        self.choice(frame.actor, kind, label.into(), vec![ChoiceOption { id: "accept".into(), label: label.into(), card: None }],
            0, 1, None, ChoiceResolution::Frame { frame: Box::new(frame), choice });
        Ok(())
    }

    pub(crate) fn offer_core_replacement(&mut self, frame: ResolutionFrame) -> RuleResult<()> {
        let Some(old) = self.parked_core(frame.actor).filter(|c| Some(&c.id) == frame.source.observed_instance.as_ref()) else {
            return self.resolve_frame(frame);
        };
        let options = crate::catalog::catalog().cards.iter().filter(|c| eligible_core(c) && c.id != old.definition)
            .map(|c| ChoiceOption { id: c.id.clone(), label: c.name.clone(), card: None }).collect();
        self.choice(frame.actor, "replaceCore", "选择另一张修格斯作为新核心".into(), options, 1, 1, None,
            ChoiceResolution::Frame { frame: Box::new(frame), choice: FrameChoice::ReplaceCore });
        Ok(())
    }

    pub(crate) fn move_mission_core(&mut self, frame: ResolutionFrame, target: Option<usize>, ready: bool) -> RuleResult<()> {
        if let Some((from, core)) = self.field_core(frame.actor) {
            let id = core.id.clone();
            if ready { self.orient_card(frame.actor, &id, false); }
            if let Some(slot) = target {
                self.move_on_board_instance(&id, frame.targets[slot].public.region.unwrap());
            } else if let Some(region) = self.original_region(&frame.source) {
                let core = self.board(&id).unwrap().1;
                if self.may_move_to(core, from, region) {
                    self.choice(frame.actor, "moveCore", "可以将本方核心移动至此任务地区".into(),
                        vec![self.option(core, frame.actor, Some(from), None)], 0, 1, None,
                        ChoiceResolution::Frame { frame: Box::new(frame), choice: FrameChoice::MoveCore { region } });
                    return Ok(());
                }
            }
        }
        self.resolve_frame(frame)
    }

    pub(crate) fn offer_core_entry(&mut self, frame: ResolutionFrame, region: usize) -> RuleResult<()> {
        if self.region_live(region) && self.parked_core(frame.actor).is_some() {
            return self.core_option(frame, "deployCore", "可以将核心从核心区放置进场", FrameChoice::DeployCore { region });
        }
        self.resolve_frame(frame)
    }

    pub(crate) fn shield_core(&mut self, actor: usize) {
        if let Some((_, core)) = self.field_core(actor) {
            let id = core.id.clone();
            self.place_board_markers(&id, crate::batch4_markers::MarkerKind::Shield, 1);
        } else if let Some(core) = self.core_zones.iter_mut().find(|z| z.owner == actor).and_then(|z| z.card.as_mut()) {
            core.shield += 1;
        }
    }

    pub(crate) fn exhaust_for_tokens(&mut self, frame: ResolutionFrame, subtype: &str, target: usize,
        token: crate::generated::GeneratedKind) -> RuleResult<()> {
        let options: Vec<_> = self.attachments.iter().filter(|a| a.card.controller == frame.actor && !a.card.face_down
            && !a.card.exhausted && self.attachment_host_valid(a) && self.current_subtypes(&a.card).iter().any(|s| s == subtype))
            .map(|a| self.option(&a.card, frame.actor, self.attachment_region(a), None)).collect();
        let n = options.len();
        if n == 0 { return self.resolve_frame(frame); }
        let region = frame.targets[target].public.region.unwrap();
        self.choice(frame.actor, "exhaustForTokens", format!("选择要横置的本方{subtype}附属"), options, 0, n, None,
            ChoiceResolution::Frame { frame: Box::new(frame), choice: FrameChoice::ExhaustForTokens { region, token } });
        Ok(())
    }
}
