//! JZ38 repeats the dead Host's own registered Death ability. Host is a subtype;
//! WM035's separate observer is not a Death ability granted to that character.
use crate::{catalog, engine::RuleResult, model::*, rules::*};
use serde::{Deserialize, Serialize};
pub(crate) const KEY: &str = "batch4-jz38-host-death";
const ECHO_TITLE: &str = "仪式雕像：为额外死亡触发选择目标";
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EchoProof {
    pub event_id: String,
    pub turn: u32,
    pub ritual: Attachment,
    pub region_instance: String,
    pub subtypes: Vec<String>,
    pub host_grants: Vec<Card>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HostDeath { pub dead: SourceSnapshot, pub proof: EchoProof }
pub(crate) fn definition() -> Definition {
    let mut d = crate::rules::attachment_definition(target(Zone::Society, EntityKind::Any, Relation::ControlledByActor, Range::Anywhere));
    d.abilities.push(ability(KEY, "本方宿主死亡：令其死亡触发额外发动一次", Timing::Fast, vec![], vec![],
        vec![Op::JZ38RepeatDeath { observation: None }], Some(Event::JZ38HostDied)));
    d
}
pub(crate) fn canonical(a: &AbilitySpec) -> Option<AbilitySpec> {
    let mut expected = definition().abilities.into_iter().find(|p| p.key == a.key)?;
    if a.key == KEY { if let [Op::JZ38RepeatDeath { observation }] = a.ops.as_slice() { expected.ops = vec![Op::JZ38RepeatDeath { observation: observation.clone() }]; } }
    Some(expected)
}
pub(crate) fn validate_action(a: &Action) -> RuleResult<()> {
    if a.kind != "play" || a.ability_id.as_deref().is_some_and(|k| k != "attach")
        || *a != (Action { card_id: a.card_id.clone(), ability_id: a.ability_id.clone(), target_id: a.target_id.clone(), ..Action::new("play") }) {
        return Err("仪式雕像只能结附于本方秘社".into());
    }
    Ok(())
}
fn death_ability(id: &str) -> RuleResult<Option<AbilitySpec>> {
    let abilities = crate::rules::definition(id).abilities.iter().filter(|a| a.event == Some(Event::Death)).cloned().collect::<Vec<_>>();
    if abilities.len() > 1 || abilities.iter().any(|a| !a.modes.is_empty() || a.targets.len() > 1 || !a.costs.is_empty()) {
        return Err("当前雕像有限程序须先补齐新增死亡能力的多项或付费处理".into());
    }
    Ok(abilities.into_iter().next())
}
impl Game {
    pub(crate) fn jz38_capture_death(&self, source: &SourceSnapshot) -> Vec<HostDeath> {
        let c = &source.card;
        if c.face_down || catalog::card(&c.definition).kind != "character" || self.players[c.controller].eliminated { return vec![]; }
        let subtypes = self.current_subtypes(c);
        if !subtypes.iter().any(|s| s == "宿主") { return vec![]; }
        let printed = catalog::card(&c.definition);
        let grants = if printed.subtypes.iter().any(|s| s == "宿主") { vec![] } else {
            self.regions.iter().flat_map(|r| &r.cards).filter(|g| g.definition == "WM035" && !g.face_down && g.controller == c.controller).cloned().collect()
        };
        let Some(r) = source.region else { return vec![]; };
        self.attachments.iter().filter(|a| a.card.definition == "JZ38" && !a.card.face_down && a.card.controller == c.controller && self.attachment_host_valid(a))
            .map(|ritual| HostDeath { dead: source.clone(), proof: EchoProof { event_id: String::new(), turn: self.turn,
                ritual: ritual.clone(), region_instance: self.regions[r].card.id.clone(), subtypes: subtypes.clone(), host_grants: grants.clone() } }).collect()
    }
    pub(crate) fn jz38_emit_death(&mut self, observations: Vec<HostDeath>) {
        if observations.is_empty() { return; }
        let event = self.id();
        for mut o in observations {
            o.proof.event_id = event.clone();
            let source = self.source_snapshot(&o.proof.ritual.card, None);
            // The source may have left in the same removal wave. Preserve its
            // captured personal Society host, without locating a replacement.
            let source = SourceSnapshot { attachment_host_instance: Some(o.proof.ritual.host_id.clone()), ..source };
            let mut a = definition().abilities.remove(1); a.ops = vec![Op::JZ38RepeatDeath { observation: Some(Box::new(o)) }];
            self.effects.push_back(Effect::Declare { declaration: Declaration { actor: source.card.controller, source, ability: a } });
        }
    }
    fn statue_echo_options(&self, d: &Declaration) -> Vec<ChoiceOption> {
        let Some(t)=d.ability.targets.first()else{return vec![];};
        if t.range==Range::SourceRegion && !d.source.region.is_some_and(|r|d.source.death_echo.as_ref().is_some_and(|p|self.regions[r].card.id==p.region_instance&&!self.regions[r].vacant)){return vec![];}
        self.binding_options(d.actor,&d.source,t)
    }
    pub(crate) fn statue_repeat_death(&mut self, f: &ResolutionFrame) -> RuleResult<()> {
        let [Step { op:Op::JZ38RepeatDeath{observation:Some(o)},.. }]=f.steps.as_slice()else{return Err("雕像结算缺少死亡观察".into());};
        if f.cursor!=1||!matches!(f.guard,GuardState::Accepted){return Err("雕像只能执行一次完整死亡触发".into());}
        let Some(a)=death_ability(&o.dead.card.definition)?else{return Ok(());};
        let mut source=o.dead.clone();source.death_echo=Some(Box::new(o.proof.clone()));
        let d=Declaration{actor:f.actor,source,ability:a};
        if d.ability.targets.is_empty(){return self.choose_declaration(d,DeclareChoice::Accept,vec!["accept".into()]);}
        let options=self.statue_echo_options(&d);
        if !options.is_empty(){self.choice(f.actor,"trigger",ECHO_TITLE.into(),options,1,1,None,ChoiceResolution::JZ38EchoTarget{declaration:Box::new(d)});}
        Ok(())
    }
    pub(crate) fn statue_echo_target(&mut self,d:Declaration,actor:usize,a:&Action,selected:Vec<String>)->RuleResult<()> {
        if actor!=d.actor||selected.len()!=1||!self.statue_echo_options(&d).iter().any(|o|o.id==selected[0])||*a!=(Action{choice_id:a.choice_id.clone(),selected:a.selected.clone(),..Action::new("choose")}) {return Err("额外死亡触发须由原操控者选择一个真实新目标".into());}
        self.choose_declaration(d,DeclareChoice::Target,selected)
    }
    pub(crate) fn statue_choice_payload(&self,f:&ResolutionFrame,choice:&FrameChoice,actor:usize,a:&Action)->RuleResult<()> {
        if f.source.death_echo.is_none(){return Ok(());}
        let expected=if matches!(choice,FrameChoice::Forecast{..}) {Action{choice_id:a.choice_id.clone(),top:a.top.clone(),bottom:a.bottom.clone(),..Action::new("choose")}}
            else{Action{choice_id:a.choice_id.clone(),selected:a.selected.clone(),..Action::new("choose")}};
        let correct_actor=match choice{FrameChoice::Discard{seat,..}|FrameChoice::Forecast{seat}|FrameChoice::Search{seat,..}=>*seat,_=>f.actor};
        if actor!=correct_actor||*a!=expected{return Err("额外死亡续体只能由原待选玩家提交原字段".into());}Ok(())
    }
}
