//! Pack A: five finite printed programs and their shared hidden-contest hooks.
use crate::{catalog, engine::RuleResult, model::*, mystic_contest::ContestOutcome, rules::*};

pub(crate) const CARDS: &[&str] = &["WM021", "WM022", "WM032", "WM061", "BQ082"];
pub(crate) const SHADOW_REVEAL: &str = "pack-a-wm022-reveal";
pub(crate) const SHADOW_WIN: &str = "pack-a-wm022-first-win";
pub(crate) const PREACHER_WIN: &str = "pack-a-wm032-win";
pub(crate) const EARTH_SHOWN: &str = "pack-a-wm061-shown";
pub(crate) const EARTH: &str = "pack-a-wm061-mill";
pub(crate) const POISON: &str = "pack-a-bq082-enter";
use crate::rules::same;

pub(crate) fn definition(id: &str) -> Option<Definition> {
    let abilities = match id {
        "WM021" => vec![],
        "WM022" => vec![
            ability(SHADOW_REVEAL, "现身强制触发：进行隐秘对抗", Timing::Fast,vec![],vec![],vec![Op::MysticContest { actor_bonus: 0 }],Some(Event::Reveal)),
            ability(SHADOW_WIN, "本回合首次赢得隐秘对抗：目标玩家弃1", Timing::Fast,vec![],
                vec![target(Zone::Player,EntityKind::Any,Relation::Any,Range::Anywhere)],
                vec![Op::MysticWin { contest_id: None },Op::Discard { player: PlayerRef::Target(0),count:Some(1),redraw:false,optional:false }],Some(Event::MysticContestWon)),
        ],
        "WM032" => vec![ability(PREACHER_WIN,"赢得隐秘对抗：所有已毁灭地区放本方势力1",Timing::Fast,vec![],vec![],
            vec![Op::MysticWin { contest_id: None },Op::MysticDestroyedInfluence],Some(Event::MysticContestWon))],
        "WM061" => {
            let mut a = ability(EARTH,"行动：每位玩家顶五张牌置于其墓地",Timing::Standard,vec![],vec![],
                vec![Op::ForEachLivingPlayer(vec![Op::MoveDeckTopToGraveyard { player:PlayerRef::Context,count:5 }])],None);
            a.play_only = true; vec![a]
        },
        "BQ082" => {
            let mut t = target(Zone::Graveyard,EntityKind::Character,Relation::OwnedByActor,Range::Anywhere);
            t.predicate = Some(TargetPredicate::PackAOwnGraveCharacter);
            vec![ability(POISON,"进场：隐秘对抗本人+2，获胜则原墓地目标横置进原地区",Timing::Fast,vec![],vec![t],
                vec![Op::MysticContest { actor_bonus:2 }],Some(Event::Enter))]
        },
        _ => return None,
    };
    Some(with_abilities(abilities))
}
pub(crate) fn canonical(id: &str, a: &AbilitySpec) -> Option<AbilitySpec> {
    if id=="WM037" { return crate::batch4_clock_spell::definition().abilities.into_iter().find(|b|b.key==a.key); }
    let mut expected = definition(id)?.abilities.into_iter().find(|b| b.key == a.key)?;
    if let Some(Op::MysticWin { contest_id }) = a.ops.first() {
        if matches!(a.key.as_str(),SHADOW_WIN|PREACHER_WIN) { expected.ops[0] = Op::MysticWin { contest_id:contest_id.clone() }; }
    }
    Some(expected)
}
fn owns(ops: &[Op]) -> bool {
    ops.iter().any(|op| match op {
        Op::MysticContest { .. } | Op::MysticWin { .. } | Op::MysticDestroyedInfluence => true,
        Op::ForEachLivingPlayer(body) | Op::ForEachLivingPlayerFromActor(body) => owns(body),
        Op::IfTargetExhausted { exhausted, ready, .. } => owns(std::slice::from_ref(exhausted)) || owns(std::slice::from_ref(ready)),
        _ => false,
    })
}
pub(crate) fn related(a: &AbilitySpec) -> bool {
    a.key.starts_with("pack-a-") || a.event == Some(Event::MysticContestWon)
        || owns(&a.ops) || a.modes.iter().any(|m| owns(&m.ops))
        || a.targets.iter().any(|t| t.predicate == Some(TargetPredicate::PackAOwnGraveCharacter))
}
pub(crate) fn validate_ability(id: &str, a: &AbilitySpec) -> RuleResult<()> {
    if related(a) && canonical(id,a).is_none_or(|expected| !same(a,&expected)) {
        return Err("隐秘对抗能力只能保留已核对的完整原程序".into());
    }
    Ok(())
}
pub(crate) fn validate_action(id: &str, a: &Action) -> RuleResult<()> {
    let expected = match (id,a.kind.as_str()) {
        ("WM061","play") => Action { card_id:a.card_id.clone(),ability_id:a.ability_id.clone(),..Action::new("play") },
        (_,"deploy"|"conceal") if id != "WM061" => Action { card_id:a.card_id.clone(),region:a.region,..Action::new(&a.kind) },
        (_,"reveal") if id != "WM061" => Action { card_id:a.card_id.clone(),..Action::new("reveal") },
        _ => return Err("本卡没有该行动程序".into()),
    };
    if *a != expected || id == "WM061" && a.ability_id.as_deref().is_some_and(|key| key != EARTH) {
        return Err("本卡行动不可追加目标、数量或费用载荷".into());
    }
    Ok(())
}
pub(crate) fn validate_choice_action(p: &Pending, a: &Action) -> RuleResult<()> {
    let related = match &p.resolution {
        ChoiceResolution::Declare { declaration:d,.. } => CARDS.contains(&d.source.card.definition.as_str()),
        ChoiceResolution::Frame { frame:f,.. } => CARDS.contains(&f.source.card.definition.as_str()), _ => false,
    };
    if related && *a != (Action { choice_id:a.choice_id.clone(),selected:a.selected.clone(),..Action::new("choose") }) {
        return Err("隐秘卡待选只能提交当前选择，不能夹带其他行动字段".into());
    }
    Ok(())
}

impl Game {
    pub(crate) fn pack_a_grave_target(&self, actor: usize, source: &SourceSnapshot, c: &Card) -> bool {
        source.card.definition == "BQ082" && c.owner == self.bq095_reference_seat(&source.card) && !c.face_down
            && catalog::card(&c.definition).kind == "character"
            && self.bq095_reference_cards(&source.card).iter().any(|live| live == c)
    }
    pub(crate) fn pack_a_forced_declare(&mut self, d: &Declaration) -> RuleResult<bool> {
        if d.source.card.definition != "WM022" || d.ability.key != SHADOW_REVEAL { return Ok(false); }
        if !self.players[d.actor].eliminated {
            let f = self.make_frame(d.actor,d.source.clone(),&d.ability,vec![],vec![],None);
            self.dispatch_frame(f,d.ability.label.clone(),None,ResponsePolicy::Respondable);
        }
        Ok(true)
    }
    pub(crate) fn pack_a_observe_mystic_win(&mut self, outcome: &ContestOutcome) {
        let Some(team) = outcome.winner_team else { return; };
        let mut sources = vec![];
        for (r, region) in self.regions.iter().enumerate().filter(|(_,r)| !r.vacant) {
            for c in &region.cards {
                if !c.face_down && self.team(c.controller) == team && outcome.participants.contains(&c.controller)
                    && (c.definition == "WM032" || c.definition == "WM022" && outcome.first_winners.contains(&c.controller)) {
                    sources.push(self.source_snapshot(c,Some(r)));
                }
            }
        }
        for source in sources {
            let key = if source.card.definition == "WM022" { SHADOW_WIN } else { PREACHER_WIN };
            let mut a = definition(&source.card.definition).unwrap().abilities.into_iter().find(|a| a.key == key).unwrap();
            a.ops[0] = Op::MysticWin { contest_id:Some(outcome.contest_id.clone()) };
            self.effects.push_back(Effect::Declare { declaration:Declaration { actor:source.card.controller,source,ability:a } });
        }
    }
    pub(crate) fn pack_a_destroyed_influence(&mut self, f: &ResolutionFrame) {
        let regions = self.regions.iter().enumerate().filter(|(_,r)| !r.vacant && r.destroyed).map(|(r,_)| r).collect::<Vec<_>>();
        for region in regions { self.place_influence(f.actor,region,1); }
    }
    pub(crate) fn pack_a_mystic_after(&mut self, f: &ResolutionFrame, outcome: &ContestOutcome) -> RuleResult<()> {
        if f.ability_key == POISON && outcome.winner_team == Some(self.team(f.actor)) {
            let Some(region) = self.original_region(&f.source) else { return Ok(()); };
            let Some(target) = f.targets.first().filter(|t| self.valid_bound_target(f.actor,&f.source,t)) else { return Ok(()); };
            let c = self.bq095_take_reference(&f.source.card,&target.id)?; let mut c = self.reset_zone_card(c); c.controller=f.actor; c.exhausted = true;
            let id = c.id.clone(); let definition = c.definition.clone();
            self.regions[region].cards.push(c);
            self.enter_triggers(f.actor,&definition,&id,false);
        }
        Ok(())
    }
    pub(crate) fn pack_a_transaction_matches(&self, f: &ResolutionFrame, c: &Card) -> bool {
        let mut expected = f.source.card.clone();
        // Mirror existing fresh() card fields without allocating identities or
        // changing payment, RNG, modifiers, or the transaction itself.
        expected.id = c.id.clone(); expected.face_down = false;
        expected.advancement_markers = 0; expected.named_character = None; expected.chosen_number = None; expected.chosen_subtype = None;
        expected.time_markers = 0; expected.charge_markers = 0; expected.permanent_combat_markers = 0; expected.permanent_investigation_markers = 0;
        expected.permanent_defense_markers = 0; expected.lock_markers = 0;
        // fresh() allocates the transaction after its original source, and
        // push_stack() allocates the immediately following frame UID. Checking
        // only the interval would still admit a retired UID after the source.
        self.mystic_instance_number(&f.source.card.id).zip(self.mystic_instance_number(&c.id))
            .zip(self.mystic_instance_number(&f.frame_id))
            .is_some_and(|((source, transaction), frame)| source < transaction && transaction.checked_add(1) == Some(frame))
            && *c == expected
    }
}
