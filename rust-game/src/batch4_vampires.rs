//! Package B's independent native slices. These five cards remain unsupported:
//! their contest clauses use the shared protocol through B finite adapters.
//! Blood uses the established grave/seal sources and normal attachment entry.
use crate::{catalog, engine::RuleResult, model::*, rules::*};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

pub(crate) const CARDS: &[&str] = &["BQ027", "BQ031", "BQ032", "BQ036", "BQ038"];
pub(crate) const FEED_TARGET: &str = "batch4-bq027-feed";
pub(crate) const ATTACH_DISCARD: &str = "batch4-bq031-attachment";
pub(crate) const REVEAL_FEED: &str = "batch4-bq032-feed";
pub(crate) const SEARCH: &str = "batch4-bq036-search";
pub(crate) const RAID_FEED: &str = "batch4-bq038-raid";
const BLOOD_CHOICE: &str = "batch4-vampire-blood";
const SEARCH_TITLE: &str = "菲尼克斯：查看顶六张，选择任意装备、武器或状态附属";

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AttachmentObservation {
    pub event_id: String,
    pub turn: u32,
    pub attachment: Attachment,
    pub host: SourceSnapshot,
    pub subtypes: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RaidObservation {
    pub turn: u32,
    /// The accepted raid frame, frozen before responses, not an arbitrary effect.
    pub raid: Box<ResolutionFrame>,
}

/// One qualifying attachment is enough for a counted character. BQ038 freezes
/// these identities in its finite resolved start-bonus receipt.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bq038CharacterWitness {
    pub character: SourceSnapshot,
    pub attachment: Attachment,
}

use crate::rules::same;
fn raid() -> AbilitySpec {
    ability("raid-1", "袭击1", Timing::Fast, vec![],
        vec![target(Zone::Board, EntityKind::Character, Relation::Any, Range::SourceRegion)],
        vec![Op::DamageTarget { slot: 0, amount: 1 }], Some(Event::Reveal))
}
pub(crate) fn definition(id: &str) -> Option<Definition> {
    let mut d = match id {
        "BQ027" => {
            let mut t = target(Zone::Board, EntityKind::Character, Relation::Any, Range::Anywhere);
            t.subtype = Some("吸血鬼".into());
            let mut a = ability(FEED_TARGET, "牺牲血畜：目标吸血鬼饮血1", Timing::Fast,
                vec![Cost::SacrificeSource], vec![t], vec![Op::BQ027FeedTarget], None);
            a.activation_only = true;
            with_abilities(vec![a])
        }
        "BQ031" => {
            let mut a = ability(ATTACH_DISCARD, "本方吸血鬼或忍者被结附：目标敌方弃1，每回合一次", Timing::Fast,
                vec![], vec![target(Zone::Player, EntityKind::Any, Relation::EnemyTeam, Range::Anywhere)],
                vec![Op::BQ031AttachmentDiscard { observation: None }], Some(Event::BQ031Attachment));
            a.per_turn_limit = Some(1);
            with_abilities(vec![raid(), a])
        }
        "BQ032" => with_abilities(vec![raid(), ability(REVEAL_FEED, "现身：饮血2（至多两张）", Timing::Fast,
            vec![], vec![], vec![Op::BQ032RevealFeed], Some(Event::Reveal))]),
        "BQ036" => with_abilities(vec![ability(SEARCH, "现身：顶六张寻找装备、武器或状态附属，展示入手，其余洗回", Timing::Fast,
            vec![], vec![], vec![Op::BQ036TopSix], Some(Event::Reveal))]),
        "BQ038" => {
            let mut d = crate::rules::attachment_definition(target(Zone::Society, EntityKind::Any, Relation::ControlledByActor, Range::Anywhere));
            d.abilities.push(ability(RAID_FEED, "本方角色袭击：可令其饮血1", Timing::Fast, vec![], vec![],
                vec![Op::BQ038RaidFeed { observation: None }], Some(Event::BQ038Raid)));
            d
        }
        _ => return None,
    };
    if let Some(a) = crate::batch4_vampire_contest::ability_for(id) { d.abilities.push(a); }
    Some(d)
}
pub(crate) fn canonical(id: &str, a: &AbilitySpec) -> Option<AbilitySpec> {
    if crate::batch4_vampire_contest::key(&a.key) { return crate::batch4_vampire_contest::canonical(id, a); }
    let mut expected = definition(id)?.abilities.into_iter().find(|x| x.key == a.key)?;
    match a.ops.as_slice() {
        [Op::BQ031AttachmentDiscard { observation }] if a.key == ATTACH_DISCARD =>
            expected.ops = vec![Op::BQ031AttachmentDiscard { observation: observation.clone() }],
        [Op::BQ038RaidFeed { observation }] if a.key == RAID_FEED =>
            expected.ops = vec![Op::BQ038RaidFeed { observation: observation.clone() }],
        _ => (),
    }
    Some(expected)
}
pub(crate) fn owns(ops: &[Op]) -> bool {
    if crate::batch4_vampire_contest::owns(ops) { return true; }
    ops.iter().any(|op| match op {
        Op::BQ027FeedTarget | Op::BQ031AttachmentDiscard { .. } | Op::BQ032RevealFeed | Op::BQ036TopSix | Op::BQ038RaidFeed { .. } => true,
        Op::ForEachLivingPlayer(ops) | Op::ForEachLivingPlayerFromActor(ops) => owns(ops),
        Op::IfTargetExhausted { exhausted, ready, .. } => owns(&[*exhausted.clone(), *ready.clone()]),
        _ => false,
    })
}
pub(crate) fn related_frame(f: &ResolutionFrame) -> bool {
    CARDS.contains(&f.source.card.definition.as_str()) || crate::batch4_vampire_contest::related(f) || f.steps.iter().any(|s| owns(std::slice::from_ref(&s.op)))
}
pub(crate) fn validate_action(id: &str, a: &Action) -> RuleResult<()> {
    let expected = match (id, a.kind.as_str()) {
        ("BQ032", "activate") if a.ability_id.as_deref() == Some(crate::batch4_vampire_contest::HAND) =>
            Action { card_id: a.card_id.clone(), ability_id: a.ability_id.clone(), ..Action::new("activate") },
        ("BQ036", "activate") if a.ability_id.as_deref() == Some(crate::batch4_vampire_contest::SACRIFICE) =>
            Action { card_id: a.card_id.clone(), ability_id: a.ability_id.clone(), cost_selected: a.cost_selected.clone(), ..Action::new("activate") },
        ("BQ038", "play") if a.ability_id.as_deref().is_none_or(|k| k == "attach") =>
            Action { card_id: a.card_id.clone(), ability_id: a.ability_id.clone(), target_id: a.target_id.clone(), ..Action::new("play") },
        ("BQ027", "activate") if a.ability_id.as_deref() == Some(FEED_TARGET) =>
            Action { card_id: a.card_id.clone(), ability_id: a.ability_id.clone(), target_id: a.target_id.clone(), ..Action::new("activate") },
        ("BQ027" | "BQ031" | "BQ032" | "BQ036", "deploy" | "conceal") =>
            Action { card_id: a.card_id.clone(), region: a.region, ..Action::new(&a.kind) },
        ("BQ027" | "BQ031" | "BQ032" | "BQ036", "reveal") =>
            Action { card_id: a.card_id.clone(), ..Action::new("reveal") },
        _ => return Err("本包尚未准入隐秘对抗行动，仅接受已实现的固定原生程序".into()),
    };
    if *a != expected { return Err("吸血鬼程序不能附带额外目标、费用或数量".into()); }
    Ok(())
}
fn searchable(c: &Card) -> bool {
    let d = catalog::card(&c.definition);
    catalog::has_kind(d, "attachment") && d.subtypes.iter().any(|s| matches!(s.as_str(), "装备" | "武器" | "状态"))
}
impl Game {
    /// Read-only cost eligibility for the BQ036 action adapter. The
    /// existing source-character sacrifice cost cannot express this predicate.
    pub(crate) fn bq036_contest_cost_candidates(&self, actor: usize) -> Vec<String> {
        if self.players.get(actor).is_none_or(|p| p.eliminated) { return vec![]; }
        self.attachments.iter().filter(|a| !a.card.face_down && a.card.controller == actor && self.attachment_host_valid(a))
            .filter(|a| self.board(&a.host_id).is_some_and(|(_, host)| !host.face_down && host.controller == actor
                && catalog::has_kind(catalog::card(&host.definition), "character")))
            .map(|a| a.card.id.clone()).collect()
    }

    /// BQ032 is a hand action with an explicit pay2/discard-self cost, not a
    /// printed-cost play. This helper only authenticates the pre-payment source.
    pub(crate) fn bq032_hand_contest_source(&self, actor: usize, id: &str) -> RuleResult<SourceSnapshot> {
        let player = self.players.get(actor).filter(|p| !p.eliminated).ok_or("宴会司仪手牌行动的玩家无效")?;
        let c = player.hand.iter().find(|c| c.id == id && c.definition == "BQ032" && !c.face_down
            && c.controller == actor && c.owner < self.players.len()).ok_or("神秘学博弈必须从本人原宴会司仪手牌弃置")?;
        if self.vampire_id(id).is_none() { return Err("宴会司仪手牌实例无效".into()); }
        self.mobility_immutable_identity(c)?;
        Ok(self.source_snapshot(c, None))
    }

    /// Evaluate at the BQ038 trigger's resolution, then retain these identities
    /// in its B-owned resolved bonus operation. A
    /// foreign-controlled attachment qualifies; only its character is personal.
    pub(crate) fn bq038_contest_count_witnesses(&self, actor: usize) -> Vec<Bq038CharacterWitness> {
        if self.players.get(actor).is_none_or(|p| p.eliminated) { return vec![]; }
        let mut out = vec![];
        for (r, region) in self.regions.iter().enumerate().filter(|(_, r)| !r.vacant) {
            for character in region.cards.iter().filter(|c| !c.face_down && c.controller == actor
                && catalog::has_kind(catalog::card(&c.definition), "character")) {
                if let Some(attachment) = self.attachments.iter().find(|a| a.host_id == character.id && !a.card.face_down
                    && self.attachment_host_valid(a) && catalog::has_kind(catalog::card(&a.card.definition), "attachment")
                    && self.current_subtypes(&a.card).iter().any(|s| matches!(s.as_str(), "装备" | "武器" | "状态"))) {
                    let mut source = self.source_snapshot(character, Some(r));
                    source.source_region_instance = Some(region.card.id.clone());
                    out.push(Bq038CharacterWitness { character: source, attachment: attachment.clone() });
                }
            }
        }
        out
    }

    fn vampire_id(&self, id: &str) -> Option<u64> {
        id.strip_prefix('i').and_then(|x| x.parse::<u64>().ok()).filter(|n| *n > 0 && *n <= self.sequence && id == format!("i{n}"))
    }
    pub(crate) fn vampire_trigger_available(&self, d: &Declaration) -> bool {
        d.ability.key != ATTACH_DISCARD || !self.turn_ability_usage.iter().any(|u| u.source_instance == d.source.card.id && u.ability_key == ATTACH_DISCARD && u.turn == self.turn && u.uses >= 1)
    }
    pub(crate) fn bq031_observe_attachment(&mut self, id: &str) -> usize {
        let Some(attachment) = self.attachments.iter().find(|a| a.card.id == id && !a.card.face_down && self.attachment_host_valid(a)).cloned() else { return 0; };
        let Some((r, host)) = self.in_play(&attachment.host_id).filter(|(_, c)| !c.face_down && catalog::has_kind(catalog::card(&c.definition), "character")) else { return 0; };
        let actor = host.controller; let subtypes = self.current_subtypes(host);
        if self.players[actor].eliminated || !subtypes.iter().any(|s| matches!(s.as_str(), "吸血鬼" | "忍者")) { return 0; }
        let host = self.source_snapshot(host, r);
        let sources = self.in_play_cards().into_iter().filter(|(_, c)| c.definition == "BQ031" && !c.face_down && c.controller == actor)
            .filter(|(_, c)| !self.turn_ability_usage.iter().any(|u| u.source_instance == c.id && u.ability_key == ATTACH_DISCARD && u.turn == self.turn && u.uses >= 1))
            .map(|(r, c)| self.source_snapshot(c, r)).collect::<Vec<_>>();
        if sources.is_empty() { return 0; }
        let observation = AttachmentObservation { event_id: self.id(), turn: self.turn, attachment, host, subtypes };
        let count = sources.len();
        for source in sources {
            let mut a = definition("BQ031").unwrap().abilities.remove(1);
            a.ops = vec![Op::BQ031AttachmentDiscard { observation: Some(Box::new(observation.clone())) }];
            self.effects.push_back(Effect::Declare { declaration: Declaration { actor, source, ability: a } });
        }
        count
    }
    fn vampire_is_raid(&self, f: &ResolutionFrame) -> RuleResult<bool> {
        let printed = catalog::catalog().cards.iter().find(|d| d.id == f.source.card.definition && catalog::runtime_implemented(d));
        if f.actor >= self.players.len() || f.source.card.controller != f.actor || f.source.card.face_down || printed.is_none_or(|d| !catalog::has_kind(d, "character"))
            || f.source.card.owner >= self.players.len() || self.vampire_id(&f.source.card.id).is_none()
            || self.vampire_id(&f.frame_id).is_none_or(|n| n <= self.vampire_id(&f.source.card.id).unwrap_or(u64::MAX))
            || f.source.region.is_none_or(|r| r >= self.regions.len()) || f.source.play_source.is_some() || f.source.death_echo.is_some()
            || f.source.observed_death.is_some() || f.source.observed_exposure.is_some() || f.source.observed_mobility_grant.is_some()
            || f.cursor != 0 || !matches!(f.guard, GuardState::Unchecked) || f.chosen_region.is_some() || !f.already_paid.is_empty()
            || self.batch3_physical_cards().any(|c| c.id == f.source.card.id) && self.in_play(&f.source.card.id).is_none() { return Ok(false); }
        if f.ability_key == crate::jc097::KEY {  return Ok(true); }
        if f.ability_key == "jc038-granted-raid" { return self.validated_cross_card_frame(f); }
        if f.source.card.definition == "XG11" && f.ability_key == crate::batch4_spectral::KEY {  return Ok(true); }
        let Some(a) = crate::rules::definition(&f.source.card.definition).abilities.iter().find(|a| a.key == f.ability_key && a.key.starts_with("raid-") && a.event == Some(Event::Reveal)) else { return Ok(false); };
        if !matches!(a.ops.as_slice(), [Op::DamageTarget { slot: 0, .. }]) || !same(&f.steps, &a.ops.iter().cloned().map(|op| Step { context: f.actor, op }).collect::<Vec<_>>())
            || f.targets.len() != 1 || !same(&f.targets[0].spec, &a.targets[0]) || f.targets[0].public.region != f.source.region || f.targets[0].public.kind != "character"
            || self.vampire_id(&f.targets[0].id).is_none() || f.targets[0].region_instance.is_some() || f.targets[0].public.instance_id != f.targets[0].id
            || !f.targets[0].public.valid || f.targets[0].public.status != "valid" || f.targets[0].public.invalid_reason.is_some() { return Ok(false); }
        self.mobility_immutable_identity(&f.source.card)?;
        Ok(true)
    }
    pub(crate) fn bq038_observe_raid(&mut self, f: &ResolutionFrame) {
        // Fast exit avoids a catalog/receipt scan for every ordinary frame.
        if !f.ability_key.starts_with("raid-") && f.ability_key != "jc038-granted-raid" && f.ability_key != crate::batch4_spectral::KEY { return; }
        if !self.vampire_is_raid(f).unwrap_or(false) { return; }
        let sources = self.attachments.iter().filter(|a| a.card.definition == "BQ038" && !a.card.face_down && a.card.controller == f.actor
            && a.host_id == format!("society:p{}", f.actor) && self.attachment_host_valid(a)).map(|a| self.source_snapshot(&a.card, None)).collect::<Vec<_>>();
        for source in sources {
            let mut a = definition("BQ038").unwrap().abilities.remove(1);
            a.ops = vec![Op::BQ038RaidFeed { observation: Some(Box::new(RaidObservation { turn: self.turn, raid: Box::new(f.clone()) })) }];
            self.effects.push_back(Effect::Declare { declaration: Declaration { actor: f.actor, source, ability: a } });
        }
    }
    fn vampire_feed_spec(&self, f: &ResolutionFrame) -> RuleResult<(String, usize, bool)> {
        match f.steps.as_slice() {
            [Step { op: Op::BQ027ShownFeed { .. }, .. }] => Ok((f.targets.first().ok_or("血畜展示后尚未绑定目标")?.id.clone(), 1, false)),
            [Step { op: Op::BQ031WinFeed { .. }, .. }] => Ok((f.source.card.id.clone(), 1, false)),
            [Step { op: Op::BQ027FeedTarget, .. }] => Ok((f.targets[0].id.clone(), 1, false)),
            [Step { op: Op::BQ032RevealFeed, .. }] => Ok((f.source.card.id.clone(), 2, true)),
            [Step { op: Op::BQ038RaidFeed { observation: Some(o) }, .. }] => Ok((o.raid.source.card.id.clone(), 1, false)),
            _ => Err("不是准入饮血程序".into()),
        }
    }
    fn cancel_stale_shown_feed(&mut self, frame: &ResolutionFrame) -> bool {
        if frame.ability_key != crate::batch4_vampire_contest::SHOWN ||
            frame.targets.iter().all(|t| self.valid_bound_target(frame.actor, &frame.source, t)) {
            return false;
        }
        if let Some(crate::mystic_contest::MysticContest {
            phase: crate::mystic_contest::MysticPhase::After { post_frame, .. }, ..
        }) = &mut self.mystic_contest {
            *post_frame = None;
        }
        true
    }
    pub(crate) fn vampire_feed_start(&mut self, f: ResolutionFrame) -> RuleResult<()> {
        if self.cancel_stale_shown_feed(&f) { return Ok(()); }
        let (recipient, amount, optional) = self.vampire_feed_spec(&f)?;
        // Project ruling 2026-10-22: BQ038 may observe any personal character's
        // raid, but an ineligible non-vampire moves no blood from either zone.
        // The original raid remains on the existing stack and continues.
        let Some(c) = self.blood_drinker(&recipient) else { return Ok(()); };
        let seat = c.controller; let title = format!("{}：饮血{amount}", catalog::card(&c.definition).name);
        let options = self.blood_options(seat); let max = amount.min(options.len());
        if max == 0 { return Ok(()); }
        self.choice(seat, BLOOD_CHOICE, title, options, if optional { 0 } else { max }, max, None,
            ChoiceResolution::Frame { frame: Box::new(f), choice: FrameChoice::VampireBlood });
        Ok(())
    }
    pub(crate) fn vampire_feed_finish(&mut self, f: &ResolutionFrame, chooser: usize, selected: &[String]) -> RuleResult<()> {
        if self.cancel_stale_shown_feed(f) { return Ok(()); }
        let (host, amount, optional) = self.vampire_feed_spec(f)?;
        let c = self.blood_drinker(&host).ok_or("原饮血角色已失效")?;
        let options = self.blood_options(c.controller); let max = amount.min(options.len());
        if chooser != c.controller || f.cursor != 1 || !matches!(f.guard, GuardState::Accepted) || selected.len() > max || !optional && selected.len() != max
            || selected.iter().collect::<BTreeSet<_>>().len() != selected.len() || selected.iter().any(|id| !options.iter().any(|o| o.id == *id)) { return Err("饮血选择必须来自当前操控者墓地或本人秘社封印".into()); }
        // Insert the full selected batch before normal entry observations fire.
        let mut entered = vec![];
        for id in selected { entered.push(self.attach_selected_blood(chooser, &host, id)?); }
        for (definition, id) in &entered { self.enter_triggers(chooser, definition, id, false); }
        if f.ability_key == crate::batch4_vampire_contest::SHOWN {
            if let Some(crate::mystic_contest::MysticContest { phase: crate::mystic_contest::MysticPhase::After { post_frame, .. }, .. }) = &mut self.mystic_contest { *post_frame = None; }
        }
        Ok(())
    }
    pub(crate) fn bq031_discard(&mut self, f: ResolutionFrame) -> RuleResult<()> {
        let seat = f.targets[0].id.strip_prefix('p').unwrap().parse::<usize>().unwrap();
        if self.players[seat].eliminated || self.players[seat].hand.is_empty() { return Ok(()); }
        let options = self.players[seat].hand.iter().map(|c| self.option(c, seat, None, None)).collect();
        self.choice(seat, "discard", "弃 1 张手牌".into(), options, 1, 1, None,
            ChoiceResolution::Frame { frame: Box::new(f), choice: FrameChoice::Discard { seat, redraw: false } });
        Ok(())
    }
    pub(crate) fn bq036_search_start(&mut self, f: ResolutionFrame) -> RuleResult<()> {
        let inspected_ids = self.players[f.actor].deck.iter().take(6).map(|c| c.id.clone()).collect();
        let options = self.players[f.actor].deck.iter().take(6).filter(|c| searchable(c)).map(|c| self.option(c, f.actor, None, None)).collect::<Vec<_>>();
        let max = options.len();
        self.choice(f.actor, SEARCH, SEARCH_TITLE.into(), options, 0, max, None,
            ChoiceResolution::Frame { frame: Box::new(f), choice: FrameChoice::BQ036TopSix { inspected_ids } });
        Ok(())
    }
    pub(crate) fn bq036_search_finish(&mut self, f: &ResolutionFrame, inspected: &[String], selected: &[String]) -> RuleResult<()> {
        if f.ability_key != SEARCH || f.cursor != 1 || !matches!(f.guard, GuardState::Accepted)
            || self.players[f.actor].deck.iter().take(6).map(|c| c.id.clone()).collect::<Vec<_>>() != inspected
            || selected.iter().collect::<BTreeSet<_>>().len() != selected.len()
            || selected.iter().any(|id| !self.players[f.actor].deck.iter().take(6).any(|c| c.id == *id && searchable(c))) {
            return Err("菲尼克斯搜寻必须来自原顶六张的合法附属".into());
        }
        for id in selected {
            let i = self.players[f.actor].deck.iter().position(|c| c.id == *id).unwrap();
            let c = self.players[f.actor].deck.remove(i);
            self.note(format!("{} 展示菲尼克斯搜寻的 {}", self.players[f.actor].name, catalog::card(&c.definition).name));
            let c = self.reset_zone_card(c); self.players[f.actor].hand.push(c);
        }
        self.shuffle_player(f.actor);
        self.note(format!("{} 完成菲尼克斯顶六张搜寻并洗牌", self.players[f.actor].name));
        Ok(())
    }
    pub(crate) fn bq036_private_choice(&self, p: &Pending, viewer: usize) -> Choice {
        let mut out = p.choice.clone();
        if let ChoiceResolution::Frame { frame, choice: FrameChoice::BQ036TopSix { inspected_ids } } = &p.resolution {
            if viewer == frame.actor { out.preview_cards = inspected_ids.iter().filter_map(|id| self.players[viewer].deck.iter().find(|c| c.id == *id)).map(|c| self.card_view(c, viewer, None, None)).collect(); }
        }
        out
    }
}
