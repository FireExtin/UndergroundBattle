//! Hidden contests use the existing paid frame, response stack and private
//! Pending choices. They are not ordinary regional icon confrontations.
use crate::{catalog, engine::RuleResult, model::*, rules::*};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

pub const COMMIT_KIND: &str = "mystic-commit";
pub const REWARD_KIND: &str = "mystic-reward";
const COMMIT_TITLE: &str = "隐秘对抗：秘密选择一张手牌，全部提交后同时展示";
const REWARD_TITLE: &str = "隐秘对抗胜利：选择本人的秘社标志奖励";

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MysticShown {
    #[serde(default, skip_serializing_if = "crate::model::is_false")]
    pub boxes_blank: bool,
    #[serde(default,skip_serializing_if="Option::is_none")]
    pub mswm01: Option<crate::mswm01::ShownWitness>,
    #[serde(default,skip_serializing_if="Option::is_none")]
    pub core_support: Option<crate::bq055::ShownWitness>,
    pub politician_asset: Option<Card>,
    pub seat: usize,
    pub card: Card,
    pub manor: Option<Attachment>,
    pub vampire_observers: Vec<SourceSnapshot>,
    pub destroyed_regions: Vec<String>,
    pub destruction_markers: u32,
    pub value: i64,
}

/// Public only after every participant has committed. `first_winners` belongs
/// to players, so an observer that enters later cannot reset the first win.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ContestOutcome {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub borrow_permission: Option<crate::wm057_borrow::BorrowPermission>,
    pub bonuses: Vec<MysticBonus>,
    pub contest_id: String,
    pub turn: u32,
    pub frame_id: String,
    pub actor: usize,
    pub source: SourceSnapshot,
    pub ability_key: String,
    pub actor_bonus: u32,
    pub participants: Vec<usize>,
    pub shown: Vec<MysticShown>,
    pub totals: [i64; 2],
    pub winner_team: Option<usize>,
    pub first_winners: Vec<usize>,
}

/// A resolved start modifier retains its whole original frame. The card pack
/// that registers this modifier must validate its proof and exact amount.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MysticBonus { pub contest_id: String, pub frame: Box<ResolutionFrame>, pub amount: u32 }

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum MysticReward { Secrecy, Exposure, Decline }

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum MysticPhase {
    /// The integration hook can enqueue ordinary respondable bonus triggers
    /// before the single MysticContinue effect. Nothing has been moved yet.
    BeforeSelection,
    Disposing { outcome: Box<ContestOutcome>, aside: Vec<Card> },
    Selecting { committed: Vec<(usize, String)> },
    Rewards { outcome: Box<ContestOutcome>, awarded: Vec<(usize, MysticReward)>, society_before: Vec<(u32, u32)> },
    After { outcome: Box<ContestOutcome>, next_shown: usize, post_frame: Option<Box<ResolutionFrame>> },
    /// The nested procedure and original frame have completed. Its emitted
    /// trigger/response chain must drain before the parent queue is released.
    Finishing { outcome: Box<ContestOutcome> },
    /// No comparison took place. Keep the nested finish boundary while the
    /// original paid frame completes; never manufacture a zero-value outcome.
    FinishingUnshown { unable: Vec<usize> },
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MysticContest {
    /// An interrupted contest retains its original paid frame and continuation
    /// in the same effects queue. Only the innermost contest can ask a choice.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<Box<MysticContest>>,
    pub response_base: Vec<String>,
    pub bonuses: Vec<MysticBonus>,
    pub contest_id: String,
    pub turn: u32,
    pub frame: Box<ResolutionFrame>,
    pub actor_bonus: u32,
    pub participants: Vec<usize>,
    pub phase: MysticPhase,
}

impl Game {
    pub fn shown_aside(&self) -> impl Iterator<Item = &Card> {
        self.mystic_states().flat_map(|state| match &state.phase {
            MysticPhase::Disposing { aside, .. } => aside.as_slice(),
            _ => &[],
        })
    }

    pub(crate) fn mystic_states(&self) -> impl Iterator<Item = &MysticContest> {
        std::iter::successors(self.mystic_contest.as_ref(), |s| s.parent.as_deref())
    }
    /// Existing card programs append emitted triggers. While a contest or held
    /// departure is paused, new effects belong before its continuation, not
    /// behind the older queue tail. A non-serializable fence identifies only new appends;
    /// removals (elimination), front inserts and entry-order references keep
    /// their existing semantics. No paid frame or effect is copied/replayed.
    pub(crate) fn mystic_effect_scope(&mut self, run: impl FnOnce(&mut Self) -> RuleResult<()>) -> RuleResult<()> {
        let before_blood=self.death_replacements.iter().filter(|d|d.blood.is_some()).map(|d|d.source.card.id.clone()).collect::<std::collections::BTreeSet<_>>();
        let barrier = self.effects.iter().find_map(|e| match e {
            Effect::MysticContinue { contest_id } | Effect::MysticFinish { contest_id }
                if self.mystic_states().any(|s| s.contest_id == *contest_id) => Some((contest_id.clone(),if matches!(e,Effect::MysticFinish { .. }) {1} else {0})),
            Effect::ResumeHidden { id, .. } => Some((id.clone(), 4)),
            Effect::NextPlayerStep { frame, .. } => Some((frame.frame_id.clone(), 3)),
            Effect::DeathFinish { death_instance }
                if self.death_replacements.iter().any(|d| d.source.card.id == *death_instance) => Some((death_instance.clone(),2)),
            _ => None,
        });
        if barrier.is_none() && !self.players.iter().any(|p|p.society_zone.card.as_ref().is_some_and(|c|c.definition==crate::msbq01::ID)){return run(self);}
        let battle_depth = self.extra_battles.len();
        let depth = self.effects.iter().filter(|e| matches!(e, Effect::MysticQueueFence { .. })).count();
        self.effects.push_back(Effect::MysticQueueFence { depth });
        let result = run(self);
        // Starting an extra battle moves the queue that owns this fence into the battle's `later` field.
        let effects = self.extra_battles.get_mut(battle_depth).map_or(&mut self.effects, |battle| &mut battle.later);
        if let Some(index) = effects.iter().position(|e| matches!(e, Effect::MysticQueueFence { depth:d } if *d == depth)) {
            let mut appended = effects.split_off(index);
            appended.pop_front();
            let new_blood=self.death_replacements.iter().any(|d|d.blood.is_some()&&!before_blood.contains(&d.source.card.id));
            let index = barrier.as_ref().and_then(|barrier| effects.iter().position(|e| match e {
                Effect::MysticContinue { contest_id } => barrier.1 == 0 && *contest_id == barrier.0,
                Effect::MysticFinish { contest_id } => barrier.1 == 1 && *contest_id == barrier.0,
                Effect::DeathFinish { death_instance } => barrier.1 == 2 && *death_instance == barrier.0,
                Effect::ResumeHidden { id, .. } => barrier.1 == 4 && *id == barrier.0,
                Effect::NextPlayerStep { frame, .. } => barrier.1 == 3 && frame.frame_id == barrier.0,
                _ => false,
            }));
            let index=if new_blood&&barrier.is_none(){Some(0)}else{index};
            if let Some(index) = index {
                let tail = effects.split_off(index);
                effects.extend(appended);
                effects.extend(tail);
            } else if barrier.is_none() {
                effects.extend(appended);
            }
        }
        result
    }
    pub(crate) fn mystic_contest_start(&mut self, frame: ResolutionFrame, actor_bonus: u32) -> RuleResult<()> {
        let participants = self.players.iter().filter(|p| !p.eliminated).map(|p| p.seat).collect::<Vec<_>>();
        let contest_id = self.id();
        let parent = self.mystic_contest.take().map(Box::new);
        self.mystic_contest = Some(MysticContest { contest_id: contest_id.clone(), turn: self.turn,
            frame: Box::new(frame), actor_bonus, participants, phase: MysticPhase::BeforeSelection,
            parent, bonuses: vec![], response_base: self.stack.iter().map(|s| s.id.clone()).collect() });
        // Existing lower stack items are not responses to this contest. Start
        // hooks, their responses and all resulting triggers finish first.
        let tail = std::mem::take(&mut self.effects);
        self.mystic_start_observers(&contest_id)?;
        self.effects.push_back(Effect::MysticContinue { contest_id:contest_id.clone() });
        if self.mystic_contest.as_ref().unwrap().parent.is_some() {
            self.effects.push_back(Effect::MysticFinish { contest_id });
        }
        self.effects.extend(tail);
        Ok(())
    }
    pub(crate) fn mystic_responses_pending(&self) -> bool {
        self.mystic_contest.as_ref().is_some_and(|s| matches!(s.phase,MysticPhase::Disposing { .. } | MysticPhase::BeforeSelection | MysticPhase::After { .. } | MysticPhase::Finishing { .. } | MysticPhase::FinishingUnshown { .. })
            && self.stack.iter().any(|f| !s.response_base.contains(&f.id)))
    }
    pub(crate) fn mystic_add_bonus(&mut self, frame: ResolutionFrame, amount: u32) {
        let state = self.mystic_contest.as_mut().unwrap();
        state.bonuses.push(MysticBonus { contest_id: state.contest_id.clone(), frame: Box::new(frame), amount });
    }
    pub(crate) fn mystic_contest_resume(&mut self) -> RuleResult<()> {
        let state = self.mystic_contest.as_ref().unwrap();
        if let MysticPhase::Disposing { outcome, .. } = &state.phase {
            return self.mystic_dispose_shown(*outcome.clone(), 0, BTreeSet::new());
        }
        if matches!(state.phase, MysticPhase::After { .. }) { return self.mystic_after_next(); }
        let participants = state.participants.iter().copied().filter(|s| !self.players[*s].eliminated).collect::<Vec<_>>();
        self.mystic_contest.as_mut().unwrap().participants = participants.clone();
        self.mystic_contest.as_mut().unwrap().bonuses.retain(|b| participants.contains(&b.frame.actor));
        for seat in &participants {
            let seat = *seat;
            if !self.players[seat].deck.is_empty() {
                let c = self.players[seat].deck.remove(0);
                let c = self.fresh(c);
                self.players[seat].hand.push(c);
            }
        }
        // Project ruling 2026-10-22: finish all top-to-hand steps, then an
        // unavailable display ends only this contest, with no comparison,
        // reward, display hooks or shuffle. Paid and completed steps remain.
        let unable = participants.iter().copied().filter(|s| self.players[*s].hand.is_empty()).collect::<Vec<_>>();
        if !unable.is_empty() {
            let state = self.mystic_contest.as_ref().unwrap().clone();
            if state.parent.is_some() {
                self.mystic_contest.as_mut().unwrap().phase = MysticPhase::FinishingUnshown { unable };
            } else { self.mystic_contest = None; }
            self.note("隐秘对抗：有参与者无牌展示，本次无胜负、无奖励，未展示牌不洗回".into());
            // Continue the original paid frame once. If nested, its emitted
            // effects still precede the parent's existing continuation.
            return self.resolve_frame(*state.frame);
        }
        self.mystic_contest.as_mut().unwrap().phase = MysticPhase::Selecting { committed: vec![] };
        self.mystic_next_commit()
    }
    fn mystic_next_commit(&mut self) -> RuleResult<()> {
        let state = self.mystic_contest.as_ref().unwrap();
        if let MysticPhase::Selecting { committed } = &state.phase {
            if committed.len() == state.participants.len() {
                let committed = committed.clone();
                let reads = self.in_play_cards().into_iter().filter(|(_, c)| !c.face_down && !self.text_blanked(c))
                    .flat_map(|(_, c)| crate::plan_continuous::grants(c).iter().filter_map(|g| match g {
                        crate::effect_plan::Grant::ShownPerSeal { name } if state.participants.contains(&c.controller) =>
                            Some((c.controller, name.clone())),
                        _ => None,
                    })).collect();
                return self.weigh_shown(committed, reads, vec![0; self.players.len()]);
            }
            let seat = state.participants[committed.len()];
            let options = self.players[seat].hand.iter().map(|c| self.option(c, seat, None, None)).collect();
            self.choice(seat, COMMIT_KIND, COMMIT_TITLE.into(), options, 1, 1, None, ChoiceResolution::Frame {
                frame: state.frame.clone(), choice: FrameChoice::MysticCommit { contest_id: state.contest_id.clone() },
            });
        }
        Ok(())
    }
    pub(crate) fn mystic_commit(&mut self, seat: usize, selected: &[String]) -> RuleResult<()> {
        let state = self.mystic_contest.as_mut().unwrap();
        if let MysticPhase::Selecting { committed } = &mut state.phase {
            if state.participants.get(committed.len()) != Some(&seat) || selected.len() != 1
                || !self.players[seat].hand.iter().any(|c| c.id == selected[0]) {
                return Err("只能由当前参与者提交其一张原手牌".into());
            }
            committed.push((seat, selected[0].clone()));
        }
        self.mystic_next_commit()
    }
    fn mystic_printed_bonus(shown: &MysticShown) -> u32 {
        match shown.card.definition.as_str() {
            "XG20" if shown.politician_asset.is_some() => 3,
            "WM021" => 5,
            "WM032" if !shown.destroyed_regions.is_empty() || shown.destruction_markers > 0 => 3,
            "WM061" | "WM043" => 2,
            "BQ061" => 5,
            "BQ047" => 3,
            "BQ064" => 4,
            "CQ18" | "WM037" | "BQ081" => 1,
            "WM036" => 2,
            _ => crate::rules::definition(&shown.card.definition).traits.mystic_bonus,
        }
    }
    fn mystic_value(&self, shown: &MysticShown, state: &MysticContest) -> RuleResult<i64> {
        let frame = &state.frame;
        let (origin, key, actor) = (&frame.source, frame.ability_key.as_str(), frame.actor);
        let contest = match frame.steps[..frame.cursor].last().map(|step| &step.op) {
            Some(Op::Plan(reference)) => Some(reference.op()),
            _ => None,
        };
        let (bonus, penalty) = match contest {
            Some(crate::effect_plan::PlanOp::MysticContest { shown_bonus, enemy_penalty, .. }) => {
                let bonus = shown_bonus.as_ref().filter(|b| shown.seat == actor
                    && b.filter.as_ref().is_none_or(|filter| filter.matches(self, &origin.card, &shown.card, false)));
                (bonus.map_or(0, |b| b.amount), *enemy_penalty)
            }
            _ => (0, 0),
        };
        let printed = catalog::card(&shown.card.definition);
        let vampire = printed.subtypes.iter().any(|s| s == "吸血鬼")
            || shown.manor.is_some() && printed.kind == "character" && printed.subtypes.iter().any(|s| s == "人类");
        let added = state.bonuses.iter().filter(|b| b.frame.actor == shown.seat).try_fold(0u32, |a,b| a.checked_add(b.amount)).ok_or("隐秘加值溢出")?;
        printed.cost.checked_add(if shown.boxes_blank { 0 } else { Self::mystic_printed_bonus(shown) + self.mystic_extra_shown_bonus(shown) })
            .and_then(|n| n.checked_add(self.bq055_shown_bonus(shown).ok()?))
            .and_then(|n| n.checked_add(u32::from(shown.mswm01.is_some())))
            .and_then(|n| n.checked_add(self.scored_grants(shown.seat).map(|g| match g {
                crate::effect_plan::Grant::ScoredShownBonus { amount } => *amount, _ => 0,
            }).sum()))
            .and_then(|n| n.checked_add(added))
            .and_then(|n| n.checked_add(bonus))
            .and_then(|n| n.checked_add(self.cq25_contest_bonus(origin,key,actor,shown.seat,&shown.card)))
            .and_then(|n| n.checked_add(self.cq09_bonus(origin,key,actor,shown.seat,&shown.card,vampire)))
            .and_then(|n| n.checked_add(if origin.card.definition==crate::bq062::ID&&key==crate::bq062::KEY&&shown.seat==actor&&printed.subtypes.iter().any(|s|s=="命令"){4}else{0}))
            .and_then(|n| n.checked_add(if shown.seat == actor { state.actor_bonus } else { 0 }))
            .and_then(|n| n.checked_add((shown.vampire_observers.len() as u32).checked_mul(2)?))
            .map(|n| {
                let printed_modifier = crate::plan_continuous::grants(&shown.card).iter().filter_map(|grant| match grant {
                    crate::effect_plan::Grant::ShownModifier { amount, self_when: Some(condition), .. } if !shown.boxes_blank
                        && self.plan_condition(condition, shown.seat, &self.source_snapshot(&shown.card, None), None) => Some(i64::from(*amount)),
                    _ => None,
                });
                let shown_modifier: i64 = self.in_play_cards().into_iter().map(|(_, c)| c)
                    .chain(self.players[shown.seat].society_zone.card.iter())
                    .filter(|c| c.controller == shown.seat && !c.face_down && !self.text_blanked(c))
                    .flat_map(|c| crate::plan_continuous::grants(c).iter().map(move |g| (c, g))).filter_map(|(c, g)| match g {
                        crate::effect_plan::Grant::ShownPerControlledSeal { name } => Some(self.sealed_cards.iter()
                            .filter(|s| !s.card.face_down && s.card.name() == name && self.in_play(&s.host_id).is_some_and(|(_, host)|
                                !host.face_down && host.controller == c.controller && (host.is_character() || catalog::has_kind(catalog::card(&host.definition), "attachment"))))
                            .count() as i64),
                        crate::effect_plan::Grant::ShownPrintedCombat { filter } if filter.matches(self, c, &shown.card, false) =>
                            Some(i64::from(printed.permanent_icons.combat + printed.temporary_icons.combat)),
                        crate::effect_plan::Grant::ShownBonus { filter, amount } if filter.matches(self, c, &shown.card, false) =>
                            Some(i64::from(*amount)),
                        crate::effect_plan::Grant::DefenseAndShownPerOther { .. } => Some(i64::from(self.defense_and_shown_bonus(c))),
                        crate::effect_plan::Grant::ShownModifier { amount, initiative_only, society, color, on_society, self_when: None } if
                            (!on_society || self.attachments.iter().any(|a| a.card.id == c.id && self.society_host_seat(&a.host_id) == Some(c.controller)))
                            && color.as_ref().is_none_or(|v| *v == printed.color) && (!initiative_only || self.team(shown.seat) == self.first_team) && society.as_ref().is_none_or(|s| *s == printed.society) => Some(i64::from(*amount)),
                        _ => None,
                    }).chain(printed_modifier).sum();
                i64::from(n) + shown_modifier - if self.team(actor) != self.team(shown.seat) { i64::from(penalty) } else { 0 }
            })
            .ok_or_else(|| "隐秘对抗数值超出表示范围".into())
    }
    pub(crate) fn weigh_shown(&mut self, committed: Vec<(usize, String)>, mut reads: Vec<(usize,String)>, mut bonus: Vec<u32>) -> RuleResult<()> {
        while let Some((seat, name)) = reads.pop() {
            let (base, options) = self.society_seal_weights(seat, Some(&name));
            bonus[seat] += base as u32;
            if !options.is_empty() {
                let n = options.len();
                self.choice(seat, "anchorWeight", "选择本次计为两张的精神锚点".into(), options, 0, n, None,
                    ChoiceResolution::Frame { frame: self.mystic_contest.as_ref().unwrap().frame.clone(),
                        choice: FrameChoice::ShownWeights { committed, reads, bonus } });
                return Ok(());
            }
        }
        self.mystic_reveal_all(&committed, &bonus)
    }

    fn mystic_reveal_all(&mut self, committed: &[(usize, String)], seal_bonus: &[u32]) -> RuleResult<()> {
        let state = self.mystic_contest.as_ref().unwrap().clone();
        let mut shown = vec![]; let mut totals = [0i64; 2];
        let boxes_blank = self.regions.iter().flat_map(|r| &r.cards).any(|c| !c.face_down && !c.exhausted && self.text_rules(c).modifiers.iter().any(|m| matches!(m, crate::rules::StaticModifier::Prohibit(crate::effect_plan::Prohibition::MysticBoxes {}))));
        for (seat, id) in committed {
            let c = self.players[*seat].hand.iter().find(|c| c.id == *id).unwrap().clone();
            let vampire = self.current_subtypes(&c).iter().any(|s| s == "吸血鬼");
            let mut vampire_observers = vec![];
            if vampire {
                for (r, region) in self.regions.iter().enumerate().filter(|(_,r)| !r.vacant) {
                    for observer in &region.cards {
                        if observer.definition == "WM021" && !observer.face_down && observer.controller == *seat {
                            vampire_observers.push(self.source_snapshot(observer, Some(r)));
                        }
                    }
                }
            }
            let manor = if self.xq15_owner_aura(&c) { self.attachments.iter().find(|a| a.card.definition == "XQ15" && !a.card.face_down
                && a.card.controller == c.owner && self.society_host_seat(&a.host_id) == Some(c.owner) && self.attachment_host_valid(a)).cloned() } else { None };
            let politician_asset = if c.definition=="XG20" { self.players[*seat].assets.iter().find(|a| catalog::card(&a.definition).subtypes.iter().any(|s|s=="政治家")).cloned() } else {None};
            let mut item = MysticShown { boxes_blank, mswm01: self.mswm01_shown(*seat,&c), core_support: self.bq055_shown_witness(*seat), politician_asset, seat: *seat, card: c, manor, vampire_observers, value: 0,
                destroyed_regions: self.regions.iter().filter(|r| !r.vacant && r.destroyed).map(|r| r.card.id.clone()).collect(),
                destruction_markers: self.players[*seat].destruction_markers };
            item.value = i64::from(std::mem::take(&mut self.players[*seat].next_shown_bonus)) + i64::from(seal_bonus[*seat]) + self.mystic_value(&item, &state)?;
            totals[self.team(*seat)] = totals[self.team(*seat)].checked_add(item.value).ok_or("隐秘队伍合计溢出")?;
            shown.push(item);
        }
        let winner_team = if totals[0] == totals[1] { None } else { Some(usize::from(totals[1] > totals[0])) };
        let first_winners = state.participants.iter().copied().filter(|seat| winner_team == Some(self.team(*seat))
            && !self.mystic_history.iter().any(|o| o.turn == self.turn && o.winner_team == Some(self.team(*seat)) && o.participants.contains(seat))).collect();
        let outcome = ContestOutcome { borrow_permission: crate::wm057_borrow::permission(&state.frame), bonuses: state.bonuses.clone(), contest_id: state.contest_id.clone(), turn: self.turn, frame_id: state.frame.frame_id.clone(),
            actor: state.frame.actor, source: state.frame.source.clone(), ability_key: state.frame.ability_key.clone(), actor_bonus: state.actor_bonus,
            participants: state.participants.clone(), shown, totals, winner_team, first_winners };
        // All private commitments are now complete. No earlier log contains a
        // submitted card ID, definition, cost or a teammate's private choice.
        for s in &outcome.shown { self.note(format!("{} 隐秘对抗展示 {}，数值 {}", self.players[s.seat].name, catalog::card(&s.card.definition).name, s.value)); }
        self.note(format!("隐秘对抗：团队1 {}，团队2 {}；{}", totals[0], totals[1], winner_team.map_or("平局，无胜方".into(), |t| format!("团队{}获胜",t+1))));
        {
            use crate::effect_plan::Activation;
            let first = !self.mystic_history.iter().any(|o| o.turn == self.turn)
                && !self.mystic_states().any(|s| matches!(s.phase, MysticPhase::Disposing { .. }));
            let observers: Vec<_> = self.in_play_cards().into_iter().filter(|(_,c)| !c.face_down && !self.text_blanked(c))
                .filter_map(|(r,c)| {
                    let event = if first && crate::plan_exec::event_plan(&c.definition, Activation::FirstMysticEnd).is_some() {
                        crate::rules::Event::FirstMysticEnd
                    } else if crate::plan_exec::event_plan(&c.definition, Activation::MysticEnd).is_some() {
                        crate::rules::Event::MysticEnd
                    } else { return None; };
                    outcome.shown.iter().find(|s| s.seat == c.controller).map(|s| (self.source_snapshot(c, r), event, s.card.id.clone()))
                }).collect();
            if !observers.is_empty() {
                let aside = outcome.shown.iter().map(|s| self.remove_hand(s.seat, &s.card.id)).collect::<RuleResult<Vec<_>>>()?;
                let id = outcome.contest_id.clone();
                self.mystic_contest.as_mut().unwrap().phase = MysticPhase::Disposing { outcome: Box::new(outcome), aside };
                let previous = self.effects.len();
                for (source, event, shown) in observers { self.queue_observed_plan(source, event, &shown); }
                self.batch3_register_entry_order(&id, previous);
                self.effects.push_back(Effect::MysticContinue { contest_id: id });
                return Ok(());
            }
        }
        self.mystic_dispose_shown(outcome, 0, BTreeSet::new())
    }
    pub(crate) fn take_shown_card(&mut self, seat: usize, id: &str) -> Option<Card> {
        let cards = match &mut self.mystic_contest.as_mut().unwrap().phase {
            MysticPhase::Disposing { aside, .. } => aside,
            _ => &mut self.players[seat].hand,
        };
        cards.iter().position(|c| c.id == id).map(|i| cards.remove(i))
    }
    pub(crate) fn mystic_dispose_shown(&mut self, outcome: ContestOutcome, start: usize, mut shuffled: BTreeSet<usize>) -> RuleResult<()> {
        for (index,s) in outcome.shown.iter().enumerate().skip(start) {
            if matches!(&self.mystic_contest.as_ref().unwrap().phase, MysticPhase::Disposing { aside, .. } if !aside.iter().any(|c| c.id == s.card.id)) { continue; }
            if !s.boxes_blank && crate::plan_continuous::grants(&s.card).iter().any(|g| matches!(g,
                crate::effect_plan::Grant::SealShownOnSociety { condition } if self.plan_condition(condition, s.seat, &self.source_snapshot(&s.card,None), None))) {
                let c = self.take_shown_card(s.seat, &s.card.id).unwrap();
                self.seal_card_on_valid_host(c, s.seat, &format!("society:p{}",s.seat));
                continue;
            }
            if !s.boxes_blank && outcome.winner_team == Some(self.team(s.seat)) && crate::plan_continuous::grants(&s.card).iter().any(|g| matches!(g, crate::effect_plan::Grant::SealShownWin {})) {
                let source = self.source_snapshot(&s.card, None);
                let options = self.binding_options(s.seat, &source, &crate::rules::target(crate::rules::Zone::Board, crate::rules::EntityKind::Character, crate::rules::Relation::Any, crate::rules::Range::Anywhere));
                if !options.is_empty() {
                    self.choice(s.seat, "shownSeal", "将展示牌封印在目标角色上".into(), options, 1, 1, None,
                        ChoiceResolution::ShownSeal { outcome: Box::new(outcome), index, shuffled });
                    return Ok(());
                }
            }
            let c = self.take_shown_card(s.seat, &s.card.id).unwrap(); let c = self.reset_zone_card(c); let owner = c.owner;
            self.players[owner].deck.push(c); shuffled.insert(owner);
        }
        for owner in shuffled { self.shuffle_player(owner); }
        self.mystic_history.push(outcome.clone());
        let previous = self.effects.len();
        self.pack_a_observe_mystic_win(&outcome);
        self.mystic_win_observers(&outcome)?;
        self.batch3_register_entry_order(&outcome.contest_id, previous);
        let society_before = self.players.iter().map(|p| (p.society_zone.exposure,p.society_zone.secrecy)).collect();
        self.mystic_contest.as_mut().unwrap().phase = MysticPhase::Rewards { outcome: Box::new(outcome), awarded: vec![], society_before };
        self.mystic_next_reward()
    }
    pub(crate) fn mystic_opposite(&self, seat: usize) -> usize { if self.mode == "duel" { 1-seat } else { seat ^ 2 } }
    fn mystic_reward_options(&self, seat: usize) -> Vec<ChoiceOption> {
        let mut out = vec![ChoiceOption { id: "secrecy".into(), label: "本人的秘社放置隐秘1".into(), card: None }];
        let enemy = self.mystic_opposite(seat);
        if !self.players[enemy].eliminated { out.push(ChoiceOption { id: "exposure".into(), label: format!("正对面的 {} 秘社放置暴露1",self.players[enemy].name), card: None }); }
        out
    }
    fn mystic_next_reward(&mut self) -> RuleResult<()> {
        let state = self.mystic_contest.as_ref().unwrap();
        if let MysticPhase::Rewards { outcome, awarded, .. } = &state.phase {
            let mut winners = outcome.participants.iter().copied().filter(|s| outcome.winner_team == Some(self.team(*s)));
            if let Some(seat) = winners.nth(awarded.len()) {
                let options = self.mystic_reward_options(seat);
                self.choice(seat, REWARD_KIND, REWARD_TITLE.into(), options, 0, 1, None, ChoiceResolution::Frame {
                    frame: state.frame.clone(), choice: FrameChoice::MysticReward { contest_id: state.contest_id.clone() },
                });
            } else {
                self.mystic_contest.as_mut().unwrap().phase = MysticPhase::After { outcome: outcome.clone(), next_shown: 0, post_frame: None };
                return self.mystic_after_next();
            }
        }
        Ok(())
    }
    pub(crate) fn mystic_reward(&mut self, seat: usize, selected: &[String]) -> RuleResult<()> {
        if selected.len() > 1 || selected.first().is_some_and(|id| !self.mystic_reward_options(seat).iter().any(|o| o.id == *id)) {
            return Err("隐秘胜利奖励只由原胜方本人领取一次".into());
        }
        let reward = match selected.first().map(String::as_str) {
            Some("secrecy") => { self.add_society_markers(seat,0,1); MysticReward::Secrecy },
            Some("exposure") => { self.add_society_markers(self.mystic_opposite(seat),1,0); MysticReward::Exposure },
            None => MysticReward::Decline,
            _ => return Err("未知隐秘对抗奖励".into()),
        };
        if let MysticPhase::Rewards { awarded, .. } = &mut self.mystic_contest.as_mut().unwrap().phase { awarded.push((seat,reward)); }
        self.mystic_next_reward()
    }
    fn mystic_after_next(&mut self) -> RuleResult<()> {
        let state = self.mystic_contest.as_ref().unwrap().clone();
        if let MysticPhase::After { outcome, next_shown, .. } = state.phase {
            if let Some(shown) = outcome.shown.get(next_shown) {
                self.effects.push_front(Effect::MysticContinue { contest_id: state.contest_id });
                let post = (!shown.boxes_blank && matches!(shown.card.definition.as_str(), "WM061" | "BQ081")).then(|| ResolutionFrame { resource_payments: vec![],
                    frame_id: self.id(), ability_key: if shown.card.definition == "BQ081" { crate::import20_broker::SHOWN } else { crate::pack_a_contest::EARTH_SHOWN }.into(), actor: shown.seat,
                    source: self.source_snapshot(&shown.card, None), targets: vec![], already_paid: vec![],
                    guard: GuardState::Accepted, cursor: 1,
                    steps: vec![Step { context: shown.seat, op: Op::MoveDeckTopToGraveyard { player: PlayerRef::Actor, count: 1 } }],
                    chosen_region: None,
                });
                if let MysticPhase::After { next_shown, post_frame, .. } = &mut self.mystic_contest.as_mut().unwrap().phase {
                    *next_shown += 1;
                    *post_frame = post.clone().map(Box::new);
                }
                self.mystic_effect_scope(|g| {
                    if !g.players[shown.seat].eliminated {
                        if let Some(frame) = post { g.mill_cards_with_cause(shown.seat, 1, Some(&frame))?; }
                        else if !shown.boxes_blank {
                            let source = g.source_snapshot(&shown.card, None);
                            g.emit_event(shown.seat, source, crate::rules::Event::ShownAfter);
                            g.mystic_shown_after(&outcome, next_shown)?;
                        }
                    }
                    Ok(())
                })?;
                return Ok(());
            }
            if state.parent.is_some() {
                self.mystic_contest.as_mut().unwrap().phase = MysticPhase::Finishing { outcome:outcome.clone() };
            } else {
                self.mystic_contest = None;
            }
            self.pack_a_mystic_after(&state.frame, &outcome)?;
            self.cq13_after(&state.frame,&outcome)?;
            self.resolve_frame(*state.frame)?;
        }
        Ok(())
    }
    pub(crate) fn won_frame_mystic(&self, frame: &ResolutionFrame) -> bool {
        self.mystic_history.iter().any(|o| o.frame_id == frame.frame_id
            && o.winner_team == Some(self.team(frame.actor)))
    }

    pub(crate) fn mystic_finish_nested(&mut self) {
        self.mystic_contest = self.mystic_contest.take().unwrap().parent.map(|p| *p);
    }
    pub(crate) fn mystic_revealed_hands(&self, viewer: usize) -> Vec<RevealedHandView> {
        if let Some(Pending { resolution: ChoiceResolution::Frame { choice: FrameChoice::ShownWeights { committed, .. }, .. }, .. }) = &self.pending {
            return committed.iter().map(|(s,id)| RevealedHandView { player_id: player_id(*s),
                cards: vec![self.card_view(self.players[*s].hand.iter().find(|c| c.id == *id).unwrap(),viewer,None,None)] }).collect();
        }
        let outcome = match (&self.pending, &self.mystic_contest) {
            (Some(Pending { resolution: ChoiceResolution::ShownSeal { outcome, .. }, .. }), _) => outcome,
            (_, Some(MysticContest { phase: MysticPhase::Disposing { outcome, .. } | MysticPhase::Rewards { outcome, .. } | MysticPhase::After { outcome, .. } | MysticPhase::Finishing { outcome }, .. })) => outcome,
            _ => return vec![],
        };
        outcome.shown.iter().map(|s| RevealedHandView { player_id: player_id(s.seat), cards: vec![self.card_view(&s.card,viewer,None,None)] }).collect()
    }
}
