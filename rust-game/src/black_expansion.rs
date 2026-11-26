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
    fn bq078_return_actor(&self, f: &ResolutionFrame) -> RuleResult<usize> {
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
