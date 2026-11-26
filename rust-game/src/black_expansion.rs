//! Closed WM059 entry-region destruction and BQ078 named graveyard recovery.
use crate::{
    catalog,
    engine::RuleResult,
    model::*,
    rules::{self, *},
};
use std::collections::BTreeSet;

pub(crate) fn definition(id: &str) -> Option<Definition> {
    match id {
        "JC094" => {
            let mut action = rules::ability(
                "jc094-local-sacrifice-destroy", "标准行动：牺牲本地区另一个本方角色，消灭目标角色或暗藏者",
                Timing::Standard, vec![Cost::SacrificeSelectedOtherLocalControlledCharacter],
                vec![rules::target(Zone::Board, EntityKind::CharacterOrHidden, Relation::Any, Range::Anywhere)],
                vec![Op::Destroy(EntityRef::Target(0))], None,
            );
            action.activation_only = true;
            Some(rules::with_abilities(vec![action]))
        }
        "JC087" => {
            let mut d = rules::with_abilities(vec![rules::ability(
                "jc087-enter-region-hide-influence",
                "进入地区触发：令本方角色潜伏，若如此做放置势力",
                Timing::Fast, vec![],
                vec![rules::target(Zone::Board, EntityKind::Character, Relation::ControlledByActor, Range::SourceRegion)],
                vec![Op::JC087HideTargetThenInfluence],
                Some(Event::EnterRegion),
            )]);
            d.traits.retreat = true;
            Some(d)
        }
        "WM059" => {
            let mut victim = rules::target(
                Zone::Board,
                EntityKind::Character,
                Relation::EnemyTeam,
                Range::SourceRegion,
            );
            victim.printed_cost_max = Some(1);
            let mut d = rules::with_abilities(vec![rules::ability(
                "wm059-enter-region-destroy",
                "进入地区触发：消灭印刷费用不超过一的目标敌方角色",
                Timing::Fast,
                vec![],
                vec![victim],
                vec![Op::Destroy(EntityRef::Target(0))],
                Some(Event::EnterRegion),
            )]);
            d.traits.kill = 1;
            Some(d)
        }
        "BQ078" => {
            let mut d = rules::with_abilities(vec![
                rules::ability(
                    "bq078-entry-mill-four",
                    "进场触发：目标玩家牌库顶四张置墓",
                    Timing::Fast,
                    vec![],
                    vec![rules::target(
                        Zone::Player,
                        EntityKind::Any,
                        Relation::Any,
                        Range::Anywhere,
                    )],
                    vec![Op::MoveDeckTopToGraveyard {
                        player: PlayerRef::Target(0),
                        count: 4,
                    }],
                    Some(Event::Enter),
                ),
                rules::ability(
                    "bq078-death-corpse-return",
                    "死亡触发：将你墓地中的一张无名尸体置于你的手中",
                    Timing::Fast,
                    vec![],
                    vec![],
                    vec![Op::BQ078ReturnNamelessCorpse],
                    Some(Event::Death),
                ),
            ]);
            d.traits.public = true;
            Some(d)
        }
        _ => None,
    }
}
pub(crate) fn contains_black_expansion_op(ops: &[Op]) -> bool {
    ops.iter().any(|op| match op {
        Op::BQ078ReturnNamelessCorpse | Op::JC087HideTargetThenInfluence => true,
        Op::ForEachLivingPlayer(body) | Op::ForEachLivingPlayerFromActor(body) => {
            contains_black_expansion_op(body)
        }
        Op::IfTargetExhausted {
            exhausted, ready, ..
        } => {
            contains_black_expansion_op(std::slice::from_ref(exhausted))
                || contains_black_expansion_op(std::slice::from_ref(ready))
        }
        _ => false,
    })
}
fn relevant_definition(id: &str) -> bool {
    matches!(id, "WM059" | "BQ078" | "JC087" | "JC094")
}
fn relevant_key(key: &str) -> bool {
    matches!(
        key,
        "wm059-enter-region-destroy" | "bq078-entry-mill-four" | "bq078-death-corpse-return" | "jc087-enter-region-hide-influence" | "jc094-local-sacrifice-destroy"
    )
}
use crate::rules::same;
fn relevant_frame(f: &ResolutionFrame) -> bool {
    relevant_definition(&f.source.card.definition)
        || relevant_key(&f.ability_key)
        || f.steps
            .iter()
            .any(|s| contains_black_expansion_op(std::slice::from_ref(&s.op)))
}
impl Game {
    pub(crate) fn jc087_hide_then_influence(&mut self, f: &ResolutionFrame) -> RuleResult<()> {
        let target = f.targets.first().ok_or("JC087缺少目标角色")?;
        let Some(region) = f.source.region.filter(|r| self.regions.get(*r).is_some_and(|reg|
            !reg.vacant && f.source.source_region_instance.as_ref() == Some(&reg.card.id))) else { return Ok(()); };
        // Keep the core Hide departure/reset/attachment cleanup. Its success
        // result gates the printed "if you do" consequence, including self-hide.
        if self.hide_in_place(&target.id) {
            self.place_influence(f.actor, region, 1);
        }
        Ok(())
    }
    fn black_source(&self, actor: usize, source: &SourceSnapshot) -> RuleResult<()> {
        if !relevant_definition(&source.card.definition)
            || actor >= self.players.len()
            || source.card.owner >= self.players.len()
            || source.card.controller != actor
            || source.card.id.is_empty()
            || source.region.is_none_or(|r| r >= self.regions.len())
            || source
                .source_region_instance
                .as_ref()
                .is_none_or(|id| id.is_empty())
            || source.observed_death.is_some()
            || source.attachment_host_instance.is_some()
        {
            return Err("黑色扩展冻结来源、行动者或原地区实例不符".into());
        }
        Ok(())
    }
    fn black_frame_ability(&self, f: &ResolutionFrame) -> RuleResult<AbilitySpec> {
        let region = f
            .source
            .source_region_instance
            .as_deref()
            .ok_or("黑色扩展缺少原地区")?;
        if let Some(a) = definition(&f.source.card.definition)
            .and_then(|d| d.abilities.into_iter().find(|a| a.key == f.ability_key))
        {
            return Ok(a);
        }
        match f.ability_key.as_str() {
            "renown" => Ok(crate::renown::renown_ability(region)),
            "jc089-combat-glory" => Ok(rules::jc089_combat_glory_ability(region)),
            _ => Err("黑色扩展来源不允许其他程序或能力别名".into()),
        }
    }
    pub(crate) fn validate_black_expansion_frame(&self, f: &ResolutionFrame) -> RuleResult<()> {
        if self.validated_cross_card_frame(f)? { return Ok(()); }
        if !relevant_frame(f) {
            return Ok(());
        }
        self.black_source(f.actor, &f.source)?;
        if f.frame_id.is_empty() {
            return Err("黑色扩展帧实例为空".into());
        }
        if matches!(f.ability_key.as_str(), "deploy" | "reveal") {
            let origin_matches = if f.ability_key == "deploy" {
                !f.source.card.face_down && f.source.valid_character_play()
            } else {
                f.source.card.face_down && f.source.play_source.is_none()
            };
            if !origin_matches
                || !f.steps.is_empty()
                || !f.targets.is_empty()
                || f.cursor != 0
                || !matches!(f.guard, GuardState::Unchecked)
                || f.chosen_region != f.source.region
                || (f.source.card.definition == "JC094" && !matches!(f.already_paid.as_slice(), [PaidCost::Assets(ids)]
                    if f.money_units(0) <= 6 && ids.iter().all(|id| !id.is_empty()) && ids.iter().collect::<BTreeSet<_>>().len() == ids.len()))
            {
                return Err("黑色扩展派遣/现身来源或空程序不符".into());
            }
            return Ok(());
        }
        let paid_valid = if f.source.card.definition == "JC094" && f.ability_key == "jc094-local-sacrifice-destroy" {
            matches!(f.already_paid.as_slice(), [PaidCost::Sacrificed { old_instance, controller, owner }]
                if !old_instance.is_empty() && old_instance != &f.source.card.id && *controller == f.actor && *owner < self.players.len())
        } else { f.already_paid.is_empty() };
        if f.source.card.face_down
            || f.source.play_source.is_some()
            || f.chosen_region.is_some()
            || !paid_valid
        {
            return Err("黑色扩展触发不能伪造暗藏、支付或派遣".into());
        }
        let a = self.black_frame_ability(f)?;
        if f.steps.len() != 1
            || f.steps[0].context != f.actor
            || !same(&f.steps[0].op, &a.ops[0])
            || f.targets.len() != a.targets.len()
            || f.targets.iter().zip(&a.targets).any(|(t, s)| {
                !same(&t.spec, s)
                    || t.id.is_empty()
                    || t.public.instance_id != t.id
                    || t.region_instance.is_some()
            })
        {
            return Err("黑色扩展原子程序或冻结目标规格不符".into());
        }
        let paused_return = f.ability_key == "bq078-death-corpse-return"
            && f.cursor == 1
            && matches!(f.guard, GuardState::Accepted);
        if !paused_return && (f.cursor != 0 || !matches!(f.guard, GuardState::Unchecked)) {
            return Err("黑色扩展原子程序不能保存已执行游标或通过守卫".into());
        }
        Ok(())
    }
    fn bq078_return_actor(&self, f: &ResolutionFrame) -> RuleResult<usize> {
        self.validate_black_expansion_frame(f)?;
        if f.source.card.definition != "BQ078"
            || f.ability_key != "bq078-death-corpse-return"
            || f.cursor != 1
            || !matches!(f.guard, GuardState::Accepted)
        {
            return Err("BQ078回收来源或续体不符".into());
        }
        Ok(f.actor)
    }
    fn bq078_corpse_options(&self, actor: usize, source:&Card) -> RuleResult<Vec<ChoiceOption>> {
        self.players.get(actor).ok_or("BQ078回收行动者无效")?;
        let mut options = vec![];
        let mut instances = BTreeSet::new();
        for c in self.bq095_reference_cards(source) {
            // Validate every inspected graveyard definition before filtering or
            // projecting it. A corrupt non-candidate must also return an error,
            // never reach catalog::card's trusted-runtime panic path.
            let d = catalog::catalog()
                .cards
                .iter()
                .find(|d| d.id == c.definition)
                .ok_or("BQ078回收墓地含未准入定义")?;
            if c.owner >= self.players.len()
                || c.controller >= self.players.len()
                || c.id.is_empty()
                || !instances.insert(c.id.as_str())
            {
                return Err("BQ078回收墓地拥有者、操控者或牌实例无效".into());
            }
            if d.name == "无名尸体" {
                options.push(self.option(c, actor, None, None));
            }
        }
        Ok(options)
    }
    pub(crate) fn bq078_return_start(&mut self, f: ResolutionFrame) -> RuleResult<()> {
        let actor = self.bq078_return_actor(&f)?;
        if self.players[actor].eliminated {
            return Ok(());
        }
        let options = self.bq078_corpse_options(actor,&f.source.card)?;
        if options.is_empty() {
            return Ok(());
        }
        self.choice(
            actor,
            "bq078_corpse_return",
            "将你墓地中的一张无名尸体置于你的手中".into(),
            options,
            1,
            1,
            None,
            ChoiceResolution::Frame {
                frame: Box::new(f),
                choice: FrameChoice::BQ078CorpseReturn,
            },
        );
        Ok(())
    }
    pub(crate) fn bq078_return_complete(
        &mut self,
        f: &ResolutionFrame,
        chooser: usize,
        selected: &[String],
    ) -> RuleResult<()> {
        let actor = self.bq078_return_actor(f)?;
        if chooser != actor
            || self.players[actor].eliminated
            || selected.len() != 1
            || selected.iter().collect::<BTreeSet<_>>().len() != 1
        {
            return Err("BQ078回收必须由冻结行动者选择一张无名尸体".into());
        }
        let options = self.bq078_corpse_options(actor,&f.source.card)?;
        if !options.iter().any(|o| o.id == selected[0]) {
            return Err("BQ078回收的本方墓地实例或牌名已失效".into());
        }
        let c = self.bq095_take_reference(&f.source.card,&selected[0])?;
        let c = self.reset_zone_card(c);
        self.note(format!(
            "{} 将墓地中的无名尸体置于其手中",
            self.players[actor].name
        ));
        // “你” is the controller in the death snapshot. The destination is that
        // actor's hand even when the selected card has a different owner.
        self.players[actor].hand.push(c);
        Ok(())
    }
}
