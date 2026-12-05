//! Face-up character play permissions share normal cost, loyalty and frames.
use crate::{
    catalog::card,
    engine::RuleResult,
    model::{Card, Game, PlaySource},
    rules,
};

impl Game {
    pub(crate) fn jz52_grant(&self, actor: usize) -> Option<&Card> {
        self.regions.iter().flat_map(|r| &r.cards).find(|c|
            self.printed_as(c, "JZ52") && !c.face_down && c.controller == actor)
    }
    fn jz52_play_grant(&self,actor:usize,c:&Card)->Option<&Card> {
        self.regions.iter().flat_map(|r|&r.cards).find(|g|self.printed_as(g, "JZ52") && !g.face_down && g.controller==actor && c.owner==self.bq095_reference_seat(g) && self.bq095_reference_cards(g).iter().any(|v|v.id==c.id))
    }
    pub(crate) fn grave_character_candidates(&self,actor:usize)->Vec<&Card> {
        let mut all=self.bq095_self_grave_sources(actor);
        for grant in self.regions.iter().flat_map(|r|&r.cards).filter(|g|self.printed_as(g, "JZ52")&&!g.face_down&&g.controller==actor) {
            for c in self.bq095_reference_cards(grant) {if !all.iter().any(|v|v.id==c.id){all.push(c);}}
        }
        all
    }
    pub(crate) fn can_play_grave_character(&self, actor: usize, c: &Card) -> bool {
        card(&c.definition).kind=="character" && ((c.owner==actor && !self.locked_grave_reference(c) && rules::definition(&c.definition).graveyard_face_up && self.bq095_reference_cards(c).iter().any(|v|v.id==c.id))
            || (card(&c.definition).magic_icon==rules::MagicIcon::Death && self.jz52_play_grant(actor,c).is_some_and(|grant| !self.locked_grave_reference(grant))))
    }
    pub(crate) fn sealed_play_source(
        &self,
        actor: usize,
        s: &crate::model::SealedCard,
    ) -> Option<PlaySource> {
        use crate::{
            effect_plan::{Grant, SealedPermission},
            plan_continuous::grants,
        };
        let c = &s.card;
        if c.owner != actor || card(&c.definition).kind != "character" || c.face_down && c.controller != actor
        {
            return None;
        }
        let normal_host = self.in_play(&s.host_id).is_some() || s.host_id == format!("society:p{actor}");
        if grants(c).iter().any(|g| {
            matches!(
                g,
                Grant::PlaySealed {
                    cards: SealedPermission::SelfAnyHost
                }
            ) || normal_host
                && matches!(
                    g,
                    Grant::PlaySealed {
                        cards: SealedPermission::SelfCard
                    }
                )
        }) {
            return Some(PlaySource::Sealed { grant: None });
        }
        if !normal_host {
            return None;
        }
        self.sealed_play_grants(actor).next().map(|g| PlaySource::Sealed {
            grant: Some(g.id.clone()),
        })
    }

    pub(crate) fn sealed_play_grants(&self, actor: usize) -> impl Iterator<Item = &Card> {
        use crate::{
            effect_plan::{Grant, SealedPermission},
            plan_continuous::grants,
        };
        self.in_play_cards().into_iter().map(|(_, g)| g).filter(move |g| {
            g.controller == actor
                && !g.face_down
                && grants(g).iter().any(|v| {
                    matches!(
                        v,
                        Grant::PlaySealed {
                            cards: SealedPermission::OwnedCharacter
                        }
                    )
                })
                && !self.text_blanked(g)
                && !self.turn_ability_usage.iter().any(|u| {
                    u.source_instance == g.id && u.ability_key == "play-sealed" && u.turn == self.turn
                })
        })
    }
    pub(crate) fn character_play_source(
        &self,
        actor: usize,
        id: &str,
        concealed: bool,
    ) -> RuleResult<(Card, PlaySource)> {
        if let Some(z)=self.core_zones.iter().find(|z|z.owner==actor&&z.card.as_ref().is_some_and(|c|c.id==id)) {

            if concealed {return Err("核心区不能秘密派遣".into());}
            return Ok((z.card.clone().unwrap(),PlaySource::CoreZone{rest:z.rest}));
        }
        if let Some(c) = self.players[actor].hand.iter().find(|c| c.id == id) {
            if !concealed && card(&c.definition).kind == "character" && self.jz52_grant(actor).is_some() {
                return Err("大维齐尔迈哈穆德在场时不能从手牌正面打出角色".into());
            }
            return Ok((c.clone(), PlaySource::Hand));
        }
        if let Some(c) = self.players[actor].assets.iter().find(|c| c.id == id) {
            if concealed { return Err("欧米伽仅许可资产中的声望角色正面打出".into()); }
            return self.omega_asset_play(actor, c).ok_or("资产没有当前本方欧米伽声望出牌许可".into());
        }
        if let Some(seal) = self.sealed_cards.iter().find(|s| s.card.id == id) {
            if concealed { return Err("封印牌只能正面打出".into()); }
            let origin = self.sealed_play_source(actor, seal).ok_or("当前没有打出该封印角色的许可")?;
            let mut c = seal.card.revealed_face().into_owned();
            c.controller = actor;
            return Ok((c, origin));
        }
        let c = self.grave_character_candidates(actor).into_iter()
            .find(|c| c.id == id)
            .ok_or("出牌来源引用已失效")?;
        if concealed
            || card(&c.definition).kind != "character"
            || !self.can_play_grave_character(actor, c)
        {
            return Err("此墓地牌没有当前正面出牌许可，不能秘密派遣或建立资产".into());
        }
        let source = if c.owner==actor && rules::definition(&c.definition).graveyard_face_up && self.bq095_reference_cards(c).iter().any(|v|v.id==c.id) { PlaySource::Graveyard }
            else {let grant=self.jz52_play_grant(actor,c).ok_or("原墓地出牌许可失效")?.clone();match self.bq095_own_reference(&grant) {crate::bq095::Destination::Headquarters(zone)=>PlaySource::HeadquartersByJZ52{zone,grant:Box::new(grant)},_=>PlaySource::GraveyardByJZ52(Box::new(grant))}};
        let mut c=c.clone();c.controller=actor;Ok((c, source))
    }
    pub(crate) fn take_play_asset(&mut self, actor: usize, id: &str) -> Card {
        let i = self.players[actor].assets.iter().position(|c| c.id == id).unwrap();
        let mut c = self.players[actor].assets.remove(i);
        c.exhausted = false;
        c.face_down = false;
        c
    }

    pub(crate) fn take_character_play_source(
        &mut self,
        actor: usize,
        id: &str,
        source: PlaySource,
    ) -> RuleResult<Card> {
        match source {
            PlaySource::CoreZone{rest}=>{
                let z=self.core_zones.iter_mut().find(|z|z.owner==actor&&z.rest==rest&&z.card.as_ref().is_some_and(|c|c.id==id)).ok_or("核心派遣原来源失效")?;
                Ok(z.card.take().unwrap())
            },
            PlaySource::Sealed { grant } => {
                if let Some(source_instance) = grant {
                    self.turn_ability_usage.push(crate::model::TurnAbilityUsage {
                        source_instance, ability_key: "play-sealed".into(), turn: self.turn, uses: 1 });
                }
                let mut c = self.take_sealed(id);
                c.controller = actor;
                c.face_down = false;
                Ok(c)
            }
            PlaySource::FreeSealed => { let mut c = self.take_free_play(actor, id); c.controller = actor; c.face_down = false; Ok(c) }
            PlaySource::Hand => self.remove_hand(actor, id),
            PlaySource::AssetByXG18(_) => Ok(self.take_play_asset(actor, id)),
            PlaySource::Graveyard => {
                let c=self.bq095_self_grave_sources(actor).into_iter().find(|c|c.id==id).cloned().ok_or("墓地出牌引用已失效")?;
                self.bq095_take_reference(&c,id)
            },
            PlaySource::GraveyardByJZ52(grant) => self.bq095_take_reference(&grant,id),
            PlaySource::HeadquartersByJZ52{zone,grant} => {
                if grant.controller!=actor || self.bq095_own_reference(&grant)!=crate::bq095::Destination::Headquarters(zone) {return Err("总部出牌原许可区域失效".into());}
                let mut c=self.bq095_take_reference(&grant,id)?;c.controller=actor;Ok(c)
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Action, Icons, Window};

    fn fixture_mode(mode: &str) -> Game {
        let mut g = Game::new(
            "grave-play-tests".into(),
            "QA".into(),
            mode.into(),
            "甲".into(),
            "reclaimers".into(),
            1,
        )
        .unwrap();
        g.join("乙".into(), "reclaimers".into()).unwrap();
        if mode == "teams" {
            g.join("丙".into(), "reclaimers".into()).unwrap();
            g.join("丁".into(), "reclaimers".into()).unwrap();
        }
        for p in &mut g.players {
            p.ready = true;
        }
        g.apply(0, Action::new("start")).unwrap();
        while let Some(p) = g.pending.clone() {
            g.apply(
                p.seat,
                Action {
                    choice_id: Some(p.choice.id),
                    selected: Some(vec![]),
                    ..Action::new("choose")
                },
            )
            .unwrap();
        }
        for p in &mut g.players {
            p.hand.clear();
            p.assets.clear();
            p.graveyard.clear();
        }
        for r in &mut g.regions {
            r.cards.clear();
        }
        g.first_team = 0;
        g.active_team = 0;
        g.priority_team = 0;
        g.window = Some(Window::Action(0));
        g.passed.clear();
        g.team_passed = [false; 2];
        g
    }
    fn fixture() -> Game {
        fixture_mode("duel")
    }
    fn assets(g: &mut Game, actor: usize, ids: &[&str]) {
        for id in ids {
            let c = g.make_card(id, actor);
            g.players[actor].assets.push(c);
        }
    }
    #[test]
    fn grave_play_pays_normal_cost_once_and_persists_its_origin_until_face_up_entry() {
        let mut g = fixture();
        assets(&mut g, 0, &["JC085", "JC084"]);
        let c = g.make_card("JC085", 0);
        let old = c.id.clone();
        g.players[0].graveyard.push(c);
        let action = Action {
            card_id: Some(old.clone()),
            region: Some(0),
            ..Action::new("deploy")
        };
        assert!(g.view(0).legal_actions.iter().any(|a| a.action == action));
        g.apply(0, action).unwrap();
        assert!(g.players[0].hand.is_empty() && g.players[0].graveyard.is_empty());
        assert_eq!(
            g.players[0].assets.iter().filter(|c| c.exhausted).count(),
            2
        );
        let frame = g.stack[0].frame.as_ref().unwrap();
        assert_eq!(frame.source.card.id, old);
        assert_eq!(frame.source.play_source, Some(PlaySource::Graveyard));
        let mut restored = Game::from_persisted(&serde_json::to_string(&g).unwrap()).unwrap();
        for seat in [0, 1] {
            restored.apply(seat, Action::new("pass")).unwrap();
        }
        let entered = &restored.regions[0].cards[0];
        assert_eq!(entered.definition, "JC085");
        assert_ne!(entered.id, old);
        assert!(!entered.face_down);
        assert_eq!(restored.icons(entered, 0).influence, 1);
        assert_eq!(
            restored.players[0]
                .assets
                .iter()
                .filter(|c| c.exhausted)
                .count(),
            2
        );
    }
    #[test]
    fn late_confrontation_grave_entry_waits_for_a_standard_action_window() {
        // Public four-seat evidence: Chernobyl killed JC085 during the final
        // round's influence-after window. The game ended before another action
        // phase. This is an explicit local fixture, not a modified UI room.
        let mut g = fixture_mode("teams");
        assets(&mut g, 0, &["JC085", "JC084"]);
        let c = g.make_card("JC085", 0);
        let old = c.id.clone();
        g.players[0].graveyard.push(c);
        g.turn = 7;
        g.window = Some(Window::After(1, 2));
        let action = Action {
            card_id: Some(old.clone()),
            region: Some(2),
            ..Action::new("deploy")
        };
        assert!(!g.view(0).legal_actions.iter().any(|a| a.action == action));
        let before = serde_json::to_string(&g).unwrap();
        assert!(g.apply(0, action.clone()).is_err());
        assert_eq!(serde_json::to_string(&g).unwrap(), before);

        // Contrast the same permission, card and available payment in a normal
        // action window. No claim that round eight happened in the real game.
        let mut standard = g.clone();
        standard.turn = 8;
        standard.first_team = 1;
        standard.window = Some(Window::Action(0));
        assert!(standard
            .view(0)
            .legal_actions
            .iter()
            .any(|a| a.action == action));
        standard.apply(0, action.clone()).unwrap();
        assert!(standard.players[0].hand.is_empty());
        assert!(standard.players[0].graveyard.is_empty());
        assert_eq!(
            standard.stack[0].frame.as_ref().unwrap().source.play_source,
            Some(PlaySource::Graveyard)
        );
        assert_eq!(
            standard.players[0]
                .assets
                .iter()
                .filter(|c| c.exhausted)
                .count(),
            2
        );

        g.status = "finished".into();
        assert!(!g.view(0).legal_actions.iter().any(|a| a.action == action));
        let before = serde_json::to_string(&g).unwrap();
        assert!(g.apply(0, action).is_err());
        assert_eq!(serde_json::to_string(&g).unwrap(), before);
    }
    #[test]
    fn grave_sources_reject_conceal_asset_unpermitted_foreign_loyalty_cost_and_phase_atomically() {
        let mut g = fixture();
        assets(&mut g, 0, &["JC085", "JC084"]);
        let c = g.make_card("JC085", 0);
        let id = c.id.clone();
        g.players[0].graveyard.push(c);
        for kind in ["conceal", "asset"] {
            let before = serde_json::to_string(&g).unwrap();
            assert!(g
                .apply(
                    0,
                    Action {
                        card_id: Some(id.clone()),
                        region: Some(0),
                        ..Action::new(kind)
                    }
                )
                .is_err());
            assert_eq!(serde_json::to_string(&g).unwrap(), before);
        }
        for altered in 0..5 {
            let mut bad = g.clone();
            let mut target = id.clone();
            match altered {
                0 => bad.players[0].assets[0].exhausted = true,
                1 => {
                    bad.players[0].assets.clear();
                    assets(&mut bad, 0, &["JC125", "JC125"]);
                }
                2 => {
                    let c = bad.make_card("JC084", 0);
                    target = c.id.clone();
                    bad.players[0].graveyard.push(c);
                }
                3 => {
                    let c = bad.make_card("JC085", 1);
                    target = c.id.clone();
                    bad.players[1].graveyard.push(c);
                }
                _ => bad.window = Some(Window::Prepare),
            }
            let before = serde_json::to_string(&bad).unwrap();
            assert!(bad
                .apply(
                    0,
                    Action {
                        card_id: Some(target),
                        region: Some(0),
                        ..Action::new("deploy")
                    }
                )
                .is_err());
            assert_eq!(serde_json::to_string(&bad).unwrap(), before);
        }
    }
    #[test]
    fn conditional_icons_use_controllers_assets_and_team_markers_with_first_team_and_posture() {
        let mut g = fixture();
        let street = g.make_card("JC084", 0);
        let street_id = street.id.clone();
        g.regions[0].cards.push(street);
        g.regions[0].influence = [1, 1];
        assert_eq!(
            g.icons(&g.regions[0].cards[0], 0),
            Icons {
                investigation: 1,
                combat: 1,
                influence: 1
            }
        );
        g.first_team = 1;
        assert_eq!(
            g.icons(&g.regions[0].cards[0], 0),
            Icons {
                investigation: 0,
                combat: 1,
                influence: 0
            }
        );
        g.first_team = 0;
        g.regions[0].influence = [0, 0];
        assert_eq!(g.icons(&g.regions[0].cards[0], 0).influence, 0);
        let dead = g.make_card("JC085", 0);
        g.regions[1].cards.push(dead);
        assets(&mut g, 1, &["JC085"]);
        assert_eq!(g.icons(&g.regions[1].cards[0], 1).influence, 0);
        assets(&mut g, 0, &["JC085"]);
        g.players[0].assets[0].exhausted = true;
        assert_eq!(g.icons(&g.regions[1].cards[0], 1).influence, 1);
        g.regions[1].cards[0].exhausted = true;
        assert_eq!(g.icons(&g.regions[1].cards[0], 1), Icons::default());
        g.board_mut(&street_id).unwrap().face_down = true;
        assert_eq!(
            g.icons(&g.regions[0].cards[0], 0),
            Icons {
                influence: 1,
                ..Icons::default()
            }
        );
    }
    #[test]
    fn teams_do_not_share_personal_domains_and_moved_characters_query_their_current_region() {
        let mut g = fixture_mode("teams");
        let dead = g.make_card("JC085", 0);
        g.regions[0].cards.push(dead);
        assets(&mut g, 1, &["JC085"]);
        assert_eq!(g.icons(&g.regions[0].cards[0], 0).influence, 0);
        g.regions[0].cards[0].controller = 1;
        assert_eq!(g.icons(&g.regions[0].cards[0], 0).influence, 1);
        g.regions[0].cards[0].controller = 0;
        assets(&mut g, 0, &["JC085"]);
        g.players[0].assets[0].exhausted = true;
        assert_eq!(g.icons(&g.regions[0].cards[0], 0).influence, 1);
        let street = g.make_card("JC084", 1);
        g.regions[0].cards.push(street);
        g.regions[0].influence = [1, 1];
        assert_eq!(g.icons(&g.regions[0].cards[1], 0).investigation, 1);
        let moved = g.regions[0].cards.pop().unwrap();
        g.regions[1].cards.push(moved);
        assert_eq!(g.icons(&g.regions[1].cards[0], 1).influence, 0);
        assert_eq!(g.icons(&g.regions[1].cards[0], 1).investigation, 0);
        g.regions[1].influence = [1, 1];
        assert_eq!(g.icons(&g.regions[1].cards[0], 1).influence, 1);
        g.first_team = 1;
        assert_eq!(g.icons(&g.regions[1].cards[0], 1).influence, 0);
    }
}
