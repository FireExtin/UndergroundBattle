//! CQ15: an exact attachment grants a paid action to its actual host.
//! The returned sword receipt survives the response window; no control is lent.
use crate::{catalog, engine::RuleResult, model::*, rules::*};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
pub(crate) const PREFIX: &str = "cq15-host:";
pub(crate) const SEARCH: &str = "cq15-three-zone-search";
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SwordPayment {
    pub grant: Attachment,
    pub returned: Card,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SwordSearch {
    pub controller: usize,
    pub name: String,
    pub offered: Vec<String>,
}
use crate::rules::same;
pub(crate) fn definition() -> Definition {
    let mut host = target(
        Zone::Board,
        EntityKind::Character,
        Relation::Any,
        Range::Anywhere,
    );
    host.equipment_host = true;
    let mut d = attachment_definition(host);
    d.attachment.as_mut().unwrap().host_icons.combat = 2;
    d
}
pub(crate) fn granted(g: &Attachment) -> AbilitySpec {
    let mut a = ability(
        &format!("{PREFIX}{}", g.card.id),
        "横置宿主，退回双剑：消灭角色，检索并封印至多三张同名角色",
        Timing::Standard,
        vec![
            Cost::ExhaustSource,
            Cost::CQ15ReturnSword(Box::new(g.clone())),
        ],
        vec![target(
            Zone::Board,
            EntityKind::Character,
            Relation::Any,
            Range::Anywhere,
        )],
        vec![Op::CQ15DestroySearch {
            grant: Box::new(g.clone()),
        }],
        None,
    );
    a.activation_only = true;
    a
}
impl Game {
    pub(crate) fn cq15_wound(&self, c: &Card) -> u32 {
        if !c.face_down
            && self.attachments.iter().any(|a| {
                a.card.definition == "CQ15"
                    && !a.card.face_down
                    && a.host_id == c.id
                    && self.attachment_host_valid(a)
            })
        {
            2
        } else {
            0
        }
    }
    pub(crate) fn cq15_actions(&self, actor: usize) -> Vec<(Action, String)> {
        let mut out = vec![];
        for g in self.attachments.iter().filter(|a| {
            a.card.definition == "CQ15" && !a.card.face_down && self.attachment_host_valid(a)
        }) {
            if self
                .in_play(&g.host_id)
                .is_none_or(|(_, c)| c.controller != actor || c.face_down || c.exhausted)
            {
                continue;
            }
            for (_, t) in self
                .in_play_cards()
                .into_iter()
                .filter(|(_, c)| !c.face_down && catalog::card(&c.definition).kind == "character")
            {
                out.push((
                    Action {
                        card_id: Some(g.host_id.clone()),
                        ability_id: Some(format!("{PREFIX}{}", g.card.id)),
                        target_id: Some(t.id.clone()),
                        ..Action::new("activate")
                    },
                    format!("双剑宿主能力 → {}", catalog::card(&t.definition).name),
                ));
            }
        }
        out
    }
    pub(crate) fn cq15_begin(&mut self, actor: usize, a: &Action) -> RuleResult<()> {
        if *a
            != (Action {
                card_id: a.card_id.clone(),
                ability_id: a.ability_id.clone(),
                target_id: a.target_id.clone(),
                ..Action::new("activate")
            })
        {
            return Err("双剑只声明宿主、实际双剑和角色目标".into());
        }
        let sword = a
            .ability_id
            .as_deref()
            .and_then(|k| k.strip_prefix(PREFIX))
            .ok_or("双剑来源无效")?;
        let g = self
            .attachments
            .iter()
            .find(|g| {
                g.card.id == sword
                    && g.card.definition == "CQ15"
                    && !g.card.face_down
                    && self.attachment_host_valid(g)
            })
            .ok_or("原双剑已不再有效结附")?
            .clone();
        if a.card_id.as_deref() != Some(g.host_id.as_str()) {
            return Err("只能由这把双剑的实际宿主发动".into());
        }
        let (r, c) = self
            .in_play(&g.host_id)
            .filter(|(_, c)| {
                c.controller == actor
                    && !c.face_down
                    && !c.exhausted
                    && catalog::card(&c.definition).kind == "character"
            })
            .ok_or("双剑须由自己未横置的正面角色宿主发动")?;
        let mut source = self.source_snapshot(c, r);
        source.source_region_instance = r.map(|r| self.regions[r].card.id.clone());
        let spec = granted(&g);
        self.check_timing(actor, &spec)?;
        let targets = self.bind_action(actor, &source, &spec, a)?;
        let paid = self.pay_ability_costs(actor, &source, &spec, a)?;
        let f = self.make_frame(actor, source, &spec, targets, paid, None);
        self.dispatch_frame(
            f,
            "元屠、阿鼻双剑：宿主授予能力".into(),
            None,
            spec.response_policy,
        );
        Ok(())
    }
    pub(crate) fn cq15_return_cost(
        &mut self,
        actor: usize,
        s: &SourceSnapshot,
        g: &Attachment,
    ) -> RuleResult<PaidCost> {
        if g.host_id != s.card.id
            || s.card.controller != actor
            || g.card.definition != "CQ15"
            || !self
                .attachments
                .iter()
                .any(|a| same(a, g) && self.attachment_host_valid(a))
            || self.players[g.card.owner].eliminated
        {
            return Err("退回费用必须是授予原宿主能力的同一把双剑".into());
        }
        let (_, c) = self.leave_in_play(&g.card.id).ok_or("原双剑无法退回")?;
        let returned = self.reset_zone_card(c);
        self.players[returned.owner].hand.push(returned.clone());
        Ok(PaidCost::CQ15Returned(Box::new(SwordPayment {
            grant: g.clone(),
            returned,
        })))
    }
    fn cq15_search_ids(&self, s: &SwordSearch) -> Vec<String> {
        let p = &self.players[s.controller];
        p.deck
            .iter()
            .chain(&p.hand)
            .chain(&p.graveyard).chain(self.bq095_headquarters.iter().filter(|z|z.seat==p.seat).flat_map(|z|&z.cards))
            .filter(|c| {
                catalog::card(&c.definition).kind == "character"
                    && catalog::card(&c.definition).name == s.name
            })
            .map(|c| c.id.clone())
            .collect()
    }
    fn cq15_search_options(&self, actor: usize, s: &SwordSearch) -> Vec<ChoiceOption> {
        let p = &self.players[s.controller];
        s.offered
            .iter()
            .filter_map(|id| {
                p.deck
                    .iter()
                    .chain(&p.hand)
                    .chain(&p.graveyard).chain(self.bq095_headquarters.iter().filter(|z|z.seat==p.seat).flat_map(|z|&z.cards))
                    .find(|c| &c.id == id)
            })
            .map(|c| self.option(c, actor, None, None))
            .collect()
    }
    pub(crate) fn cq15_destroy_search(&mut self, f: ResolutionFrame) -> RuleResult<()> {
        let Some((_, c)) = self.in_play(&f.targets[0].id) else {
            return Ok(());
        };
        let search = SwordSearch {
            controller: c.controller,
            name: catalog::card(&c.definition).name.clone(),
            offered: vec![],
        };
        let before_deaths = self.death_instances();
        self.remove_dead(&f.targets[0].id, RemovalCause::Destroy);
        // The destroyed card can still be deciding between its seal and grave.
        // Freeze identity now, but build the three-zone offer after that decision.
        if self.defer_death_caller(
            f.clone(),
            crate::death_continuation::DeathCallerKind::CQ15Search {
                search: search.clone(),
            },
            &before_deaths,
        ) {
            return Ok(());
        }
        self.cq15_search_after_death(f, search)
    }
    pub(crate) fn cq15_search_after_death(
        &mut self,
        f: ResolutionFrame,
        mut search: SwordSearch,
    ) -> RuleResult<()> {
        if self.players[f.actor].eliminated || self.players[search.controller].eliminated {
            return Ok(());
        }
        search.offered = self.cq15_search_ids(&search);
        let opts = self.cq15_search_options(f.actor, &search);
        let max = 3.min(opts.len());
        self.choice(
            f.actor,
            SEARCH,
            "双剑：从原操控者牌库、手牌和墓地封印至多三张同名角色".into(),
            opts,
            0,
            max,
            None,
            ChoiceResolution::Frame {
                frame: Box::new(f),
                choice: FrameChoice::CQ15Search { search },
            },
        );
        Ok(())
    }
    pub(crate) fn cq15_search_finish(
        &mut self,
        f: &ResolutionFrame,
        s: &SwordSearch,
        chooser: usize,
        a: &Action,
        selected: &[String],
    ) -> RuleResult<()> {
        if chooser != f.actor
            || f.cursor != 1
            || s.controller >= self.players.len()
            || selected.len() > 3
            || s.offered != self.cq15_search_ids(s)
            || selected.iter().any(|id| !s.offered.contains(id))
            || selected.iter().collect::<BTreeSet<_>>().len() != selected.len()
            || *a
                != (Action {
                    choice_id: a.choice_id.clone(),
                    selected: a.selected.clone(),
                    ..Action::new("choose")
                })
        {
            return Err("双剑检索须由原发动者在冻结三区中选择至多三张".into());
        }
        let host = format!("society:p{}", f.actor);
        for id in selected {
            let p = &mut self.players[s.controller];
            let c = if let Some(i) = p.deck.iter().position(|c| &c.id == id) {
                p.deck.remove(i)
            } else if let Some(i) = p.hand.iter().position(|c| &c.id == id) {
                p.hand.remove(i)
            } else {
                let i = p
                    .graveyard
                    .iter()
                    .position(|c| &c.id == id)
                    .ok_or("双剑检索实体已离开原区")?;
                self.take_grave_observed(s.controller,i)
            };
            self.seal_card_on_valid_host(c, f.actor, &host);
        }
        self.shuffle_player(s.controller);
        Ok(())
    }
}
