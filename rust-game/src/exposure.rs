//! Verified WM039/WM040/WM042 and personal society sun/moon markers.
//! Marker cancellation is immediate; keywords always consult the controller.
use crate::{
    engine::RuleResult,
    model::*,
    rules::{self, *},
};

pub(crate) fn definition(id: &str) -> Option<Definition> {
    match id {
        "WM039" => {
            let mut a = rules::ability(
                "wm039-analysis",
                "行动1：移除本方1暴露，自身获得调查1直到回合结束",
                Timing::Standard,
                vec![Cost::Assets(1)],
                vec![],
                vec![Op::WM039Analysis],
                None,
            );
            a.activation_only = true;
            a.per_turn_limit = Some(1);
            Some(rules::with_abilities(vec![a, crate::mobility::ability()]))
        }
        "WM040" => {
            let mut heal = rules::ability(
                "wm040-heal",
                "快速行动1、横置：放置本方1暴露，移除本地区全部本方角色的全部创伤",
                Timing::Fast,
                vec![Cost::Assets(1), Cost::ExhaustSource],
                vec![],
                vec![Op::WM040Heal],
                None,
            );
            heal.activation_only = true;
            Some(rules::with_abilities(vec![
                rules::ability(
                    "wm040-repress",
                    "进场触发：移除全部暴露，然后遏制实际移除数量",
                    Timing::Fast,
                    vec![],
                    vec![rules::target(
                        Zone::Player,
                        EntityKind::Any,
                        Relation::Any,
                        Range::Anywhere,
                    )],
                    vec![Op::WM040Repress],
                    Some(Event::Enter),
                ),
                heal,
                crate::mobility::ability(),
            ]))
        }
        "WM042" => {
            let mut a = rules::ability(
                "wm042-news",
                "快速行动：新闻管控",
                Timing::Fast,
                vec![],
                vec![],
                vec![],
                None,
            );
            a.play_only = true;
            a.modes = vec![
                Mode {
                    key: "expose".into(),
                    label: "所有秘社各放置1暴露".into(),
                    targets: vec![],
                    ops: vec![Op::WM042Exposure { add: true }],
                },
                Mode {
                    key: "cover".into(),
                    label: "所有秘社各移除1暴露".into(),
                    targets: vec![],
                    ops: vec![Op::WM042Exposure { add: false }],
                },
            ];
            Some(rules::with_abilities(vec![a]))
        }
        _ => None,
    }
}

pub(crate) fn validate_action(id: &str, a: &Action) -> RuleResult<()> {
    if definition(id).is_none() {
        return Ok(());
    }
    if a.selected.is_some()
        || a.choice_id.is_some()
        || a.top.is_some()
        || a.bottom.is_some()
        || a.allocations.is_some()
        || a.cost_selected.is_some()
        || a.deck_draft.is_some()
        || (matches!(a.kind.as_str(), "deploy" | "conceal" | "reveal")
            && (a.option.is_some() || a.target_id.is_some() || a.ability_id.is_some()))
        || (matches!(a.kind.as_str(), "activate" | "play")
            && (a.region.is_some() || a.target_id.is_some()))
        || (a.kind == "activate" && a.option.is_some())
    {
        return Err("暴露牌公开命令含有不属于印刷动作的字段".into());
    }
    Ok(())
}

impl Game {
    pub(crate) fn society_exposure(&self, seat: usize) -> u32 {
        self.players[seat].society_zone.exposure
    }
    pub(crate) fn hand_limit(&self, seat: usize) -> usize {
        let z = &self.players[seat].society_zone;
        // Bound the public count identically on native and wasm32.
        (7u64 + u64::from(z.secrecy))
            .saturating_sub(u64::from(z.exposure))
            .min(u64::from(u32::MAX)) as usize
    }
    pub(crate) fn add_society_markers(&mut self, seat: usize, exposure: u32, secrecy: u32) {
        if self.players[seat].eliminated {
            return;
        }
        let z = &mut self.players[seat].society_zone;
        let sun = u64::from(z.exposure) + u64::from(exposure);
        let moon = u64::from(z.secrecy) + u64::from(secrecy);
        z.exposure = sun.saturating_sub(moon).min(u64::from(u32::MAX)) as u32;
        z.secrecy = moon.saturating_sub(sun).min(u64::from(u32::MAX)) as u32;
    }
    pub(crate) fn take_secrecy(&mut self, actor: usize, seat: usize) {
        let secrecy = &mut self.players[seat].society_zone.secrecy;
        *secrecy = secrecy.saturating_sub(1);
        self.add_society_markers(actor, 0, 1);
    }
    pub(crate) fn current_public(&self, c: &Card, actor: usize) -> bool {
        !self.text_blanked(c) && (rules::definition(&c.definition).traits.public
            || self.gained_keyword(c, crate::effect_plan::GrantedKeyword::Public)
            || (matches!(c.definition.as_str(),"WM023"|"WM040"|"WM060"|"BQ078"|"BQ082") && self.society_exposure(actor) > 0))
    }
    pub(crate) fn wm039_analysis(&mut self, f: &ResolutionFrame) {
        let z = &mut self.players[f.actor].society_zone;
        if z.exposure == 0 { return; }
        z.exposure -= 1;
        if self
            .board(&f.source.card.id)
            .is_some_and(|(_, c)| !c.face_down)
        {
            self.turn_attribute_modifiers.push(TurnAttributeModifier {
                target_instance: f.source.card.id.clone(),
                defense_bonus: 0,
                kill_bonus: 0,
                grants_retreat: false,
                printed_defense_override: None,
                ordinary_icons: Icons {
                    investigation: 1,
                    ..Default::default()
                },
                grants_renown: false,
                grants_barrier: false, prevents_damage: false,
                expires_turn: self.turn, ..Default::default()
            });
        }
    }
    pub(crate) fn wm040_heal(&mut self, f: &ResolutionFrame) {
        self.add_society_markers(f.actor, 1, 0);
        if let Some(r) = self.original_region(&f.source) {
            let ids: Vec<_> = self.region_characters(r).filter(|c| !c.face_down && c.controller == f.actor)
                .map(|c| c.id.clone()).collect();
            for id in ids { self.board_mut(&id).unwrap().wounds = 0; }
        }
    }
    pub(crate) fn wm042_exposure(&mut self, add: bool) {
        for seat in 0..self.players.len() {
            if self.players[seat].eliminated {
                continue;
            }
            if add {
                self.add_society_markers(seat, 1, 0);
            } else {
                let z = &mut self.players[seat].society_zone;
                z.exposure = z.exposure.saturating_sub(1);
            }
        }
    }
    pub(crate) fn wm040_repress_start(&mut self, f: ResolutionFrame) -> RuleResult<()> {
        let removed: Vec<_> = self
            .players
            .iter()
            .filter(|p| !p.eliminated)
            .map(|p| (p.seat, p.society_zone.exposure))
            .collect();
        let count = removed.iter().fold(0u32, |n, (_, x)| n.saturating_add(*x));
        for (seat, _) in &removed {
            self.players[*seat].society_zone.exposure = 0;
        }
        let seat = f.targets[0]
            .id
            .strip_prefix('p')
            .and_then(|s| s.parse::<usize>().ok())
            .ok_or("遏制玩家无效")?;
        let regions = self.batch20_repress_regions(seat);
        let n = (count as usize).min(regions.iter().map(|(_, _, n)| *n as usize).sum());
        if n > 0 {
            self.choice(
                seat,
                "influence",
                format!("遏制{n}：选择并移除本方势力标志"),
                self.batch20_repress_options(&regions, n),
                n,
                n,
                Some(n as u32),
                ChoiceResolution::Frame {
                    frame: Box::new(f),
                    choice: FrameChoice::WM040Repress {
                        seat,
                        removed,
                        regions,
                    },
                },
            );
        }
        Ok(())
    }
    pub(crate) fn wm040_repress_complete(
        &mut self,
        seat: usize,
        regions: &[(usize, String, u32)],
        selected: &[String],
    ) -> RuleResult<()> {
        let team = self.team(seat);
        for (r, uid, _) in regions {
            let n = selected
                .iter()
                .filter(|id| id.starts_with(&format!("region:{r}:marker:")))
                .count() as u32;
            let _reg = self
                .regions
                .get(*r)
                .filter(|r| !r.vacant && r.card.id == *uid && self.region_influence(r)[team] >= n)
                .ok_or("遏制原地区已失效")?;
            self.remove_influence_recorded(*r,team,n,Some(seat));
        }
        Ok(())
    }
}
