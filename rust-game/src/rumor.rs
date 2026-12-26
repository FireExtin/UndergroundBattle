//! A graveyard transfer pauses before a rumor card leaves its original zone.
//! Reuse the normal pending choice/effects/sealed-card machinery, including UID reset.
use crate::{catalog, engine::RuleResult, model::*, rules::*};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GraveyardTransfer {
    pub holder: usize,
    pub from_deck: bool,
    pub redraw: bool,
    pub originals: Vec<Card>,
    pub cursor: usize,
    pub outcomes: Vec<TransferOutcome>,
    pub discard_observers: Vec<SourceSnapshot>,
    pub cause: Option<Box<ResolutionFrame>>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum TransferOutcome {
    Grave(Card),
    Intercepted,
    Sealed { card: Card, host_id: String },
}

impl Game {
    pub(crate) fn grave_seal_subtype(&self, c: &Card) -> Option<&'static str> {
        crate::plan_continuous::grants(c).iter().find_map(|grant| match grant {
            crate::effect_plan::Grant::GraveSeal { host_subtype, asset_color } if !self.players[c.owner].eliminated && self.players[c.owner].assets.iter().any(|a| &catalog::card(&a.definition).color == asset_color) => Some(host_subtype.as_str()),
            _ => None,
        })
    }

    pub(crate) fn grave_seal_regions(&self, c: &Card, subtype: &str) -> Vec<ChoiceOption> {
        self.regions.iter().enumerate().filter(|(_, r)| !r.vacant && self.current_subtypes(&r.card).iter().any(|s| s == subtype))
            .map(|(i, r)| self.option(&r.card, c.owner, Some(i), None)).collect()
    }

    pub(crate) fn offer_grave_seal(&mut self, c: Card) {
        let options = self.grave_seal_subtype(&c).map(|s| self.grave_seal_regions(&c,s)).unwrap_or_default();
        if options.is_empty() { self.bq095_commit_destination(c); }
        else { self.choice(c.owner, "graveSealRegion", "可改为封印在目标地区上".into(), options, 0, 1, None, ChoiceResolution::GraveSeal { card: c }); }
    }

    pub(crate) fn rumor_eligible(&self, c: &Card) -> bool {
        self.grave_seal_subtype(c).is_some() || self.has_rumor(c)
    }
    fn has_rumor(&self, c: &Card) -> bool {
        !c.face_down && (self.gained_keyword(c, crate::effect_plan::GrantedKeyword::Rumor) || crate::rules::definition(&c.definition).traits.rumor || matches!(c.definition.as_str(),"WM042"|"BQ047")
            || (matches!(c.definition.as_str(), "WM033" | "BQ087") && self.players.get(c.controller).is_some_and(|p| p.society_zone.secrecy > 0)))
    }
    pub(crate) fn rumor_interceptors(&self, holder: usize, c: &Card) -> Vec<SourceSnapshot> {
        self.attachments.iter().filter(|a| !a.card.face_down && self.team(holder) != self.team(a.card.controller)
            && crate::plan_exec::event_plan(&a.card.definition, crate::effect_plan::Activation::EnemyRumor).is_some()
            && !self.text_blanked(&a.card) && self.has_rumor(c)).map(|a| self.source_snapshot(&a.card, self.attachment_region(a))).collect()
    }

    pub(crate) fn intercept_rumor(&mut self, c: Card, wells: Vec<SourceSnapshot>, transfer: Option<Box<GraveyardTransfer>>) {
        let previous = self.effects.len();
        for well in wells {
            self.queue_observed_plan(well, Event::EnemyRumor, &c.id);
        }
        self.batch3_register_entry_order(&c.id, previous);
        self.effects.push_back(Effect::FinishRumor { instance: c.id.clone(), card: Some(c), transfer });
    }
    pub(crate) fn take_intercepted_rumor(&mut self, id: &str) -> Option<Card> {
        self.effects.iter_mut().find_map(|e| match e {
            Effect::FinishRumor { instance, card, .. } if instance == id => card.take(),
            _ => None,
        })
    }
    fn rumor_title(c: &Card) -> String {
        if crate::plan_continuous::grants(c).iter().any(|g| matches!(g, crate::effect_plan::Grant::GraveSeal { .. })) { return format!("{}：可改为封印在目标水域地区", catalog::card(&c.definition).name); }
        format!("{}：可改为封印在目标角色上", catalog::card(&c.definition).name)
    }
    fn rumor_options(&self, c: &Card) -> Vec<ChoiceOption> {
        if let Some(s) = self.grave_seal_subtype(c) { return self.grave_seal_regions(c, s); }
        self.binding_options(
            c.owner,
            &self.source_snapshot(c, None),
            &crate::rules::target(
                Zone::Board,
                EntityKind::Character,
                Relation::Any,
                Range::Anywhere,
            ),
        )
    }
    pub(crate) fn allows_effect_discard(&self, actor: usize, holder: usize) -> bool {
        self.team(actor) == self.team(holder) || !self.attachments.iter().any(|a|
            a.card.controller == holder && !a.card.face_down && self.text_rules(&a.card).modifiers.iter().any(|m|
                matches!(m, crate::rules::StaticModifier::Prohibit(crate::effect_plan::Prohibition::EnemyDiscard {}))))
    }

    pub(crate) fn discard_effect_cards(
        &mut self,
        holder: usize,
        ids: &[String],
        cause: &ResolutionFrame,
        redraw: bool,
    ) -> RuleResult<()> {
        let originals = ids
            .iter()
            .map(|id| {
                self.players[holder]
                    .hand
                    .iter()
                    .find(|c| c.id == *id)
                    .cloned()
                    .ok_or_else(|| "效应弃牌引用失效".into())
            })
            .collect::<RuleResult<Vec<_>>>()?;
        if ids.iter().collect::<BTreeSet<_>>().len() != ids.len() {
            return Err("效应弃牌引用重复".into());
        }
        let observers = self.capture_discard_observers(holder);
        self.advance_graveyard_transfer(GraveyardTransfer {
            holder,
            from_deck: false,
            redraw,
            originals,
            cursor: 0,
            outcomes: vec![],
            discard_observers: observers,
            cause: Some(Box::new(cause.clone())),
        })
    }
    pub(crate) fn mill_cards_with_cause(
        &mut self,
        seat: usize,
        count: usize,
        cause: Option<&ResolutionFrame>,
    ) -> RuleResult<()> {
        if self.players[seat].eliminated {
            return Ok(());
        }
        let originals = self.players[seat]
            .deck
            .iter()
            .take(count)
            .cloned()
            .collect();
        self.advance_graveyard_transfer(GraveyardTransfer {
            holder: seat,
            from_deck: true,
            redraw: false,
            originals,
            cursor: 0,
            outcomes: vec![],
            discard_observers: vec![],
            cause: cause.map(|f| Box::new(f.clone())),
        })
    }
    fn take_transfer_card(&mut self, batch: &GraveyardTransfer) -> RuleResult<Card> {
        let original = batch
            .originals
            .get(batch.cursor)
            .ok_or("传闻批次游标越界")?;
        let zone = if batch.from_deck {
            &mut self.players[batch.holder].deck
        } else {
            &mut self.players[batch.holder].hand
        };
        let i = zone
            .iter()
            .position(|c| c == original)
            .ok_or("传闻原手牌或牌库实例已失效")?;
        Ok(zone.remove(i))
    }
    fn commit_transfer_grave(&mut self, batch: &mut GraveyardTransfer) -> RuleResult<()> {
        let c = self.take_transfer_card(batch)?;
        self.bury_transfer_card(batch, c);
        Ok(())
    }
    fn bury_transfer_card(&mut self, batch: &mut GraveyardTransfer, c: Card) {
        let mut source = self.source_snapshot(&c, None);
        source.card.controller = batch.holder;
        let c = self.reset_zone_card(c);
        self.commit_grave_destination(c.clone(), None);
        batch.outcomes.push(TransferOutcome::Grave(c));
        batch.cursor += 1;
        if !batch.from_deck {
            self.emit_event(batch.holder, source, Event::HandDiscard);
        }
    }
    pub(crate) fn finish_intercepted_rumor(&mut self, card: Option<Card>, transfer: Option<Box<GraveyardTransfer>>) -> RuleResult<()> {
        if let Some(mut batch) = transfer {
            if let Some(c) = card {
                self.bury_transfer_card(&mut batch, c);
            } else {
                batch.outcomes.push(TransferOutcome::Intercepted);
                batch.cursor += 1;
            }
            return self.advance_graveyard_transfer(*batch);
        }
        if let Some(c) = card {
            if self.rumor_eligible(&c) && !self.players[c.owner].eliminated {
                let options = self.rumor_options(&c);
                if !options.is_empty() {
                    self.choice(
                        c.owner,
                        "rumor",
                        Self::rumor_title(&c),
                        options,
                        0,
                        1,
                        None,
                        ChoiceResolution::PaidRumor { card: c },
                    );
                    return Ok(());
                }
            }
            let c = self.reset_zone_card(c);
            self.commit_owner_grave(c, None);
        }
        Ok(())
    }
    pub(crate) fn advance_graveyard_transfer(
        &mut self,
        mut batch: GraveyardTransfer,
    ) -> RuleResult<()> {
        while batch.cursor < batch.originals.len() {
            let c = &batch.originals[batch.cursor];
            let wells = self.rumor_interceptors(batch.holder, c);
            if !wells.is_empty() {
                let card = self.take_transfer_card(&batch)?;
                self.intercept_rumor(card, wells, Some(Box::new(batch)));
                return Ok(());
            }
            if self.rumor_eligible(c) && !self.players[c.owner].eliminated {
                let options = self.rumor_options(c);
                if !options.is_empty() {
                    self.choice(
                        c.owner,
                        "rumor",
                        Self::rumor_title(c),
                        options,
                        0,
                        1,
                        None,
                        ChoiceResolution::Rumor { batch },
                    );
                    return Ok(());
                }
            }
            self.commit_transfer_grave(&mut batch)?;
        }
        let graves: Vec<_> = batch
            .outcomes
            .iter()
            .filter_map(|o| {
                if let TransferOutcome::Grave(c) = o {
                    Some(c.clone())
                } else {
                    None
                }
            })
            .collect();
        if batch.redraw && !graves.is_empty() {
            self.effects.push_front(Effect::Draw {
                seat: batch.holder,
                count: graves.len(),
            });
        }
        if batch.from_deck {
            self.observe_black_deck_to_graveyard(batch.holder, &graves);
        } else {
            if batch.cause.as_ref().is_some_and(|f| self.team(f.actor) != self.team(batch.holder) && catalog::card(&f.source.card.definition).kind != "region") {
                for c in &graves {
                    if crate::plan_exec::event_plan(&c.definition, crate::effect_plan::Activation::EnemyDiscardedSelf).is_some() {
                        let mut source = self.source_snapshot(c, None);
                        source.card.controller = batch.holder;
                        self.emit_event(batch.holder, source, Event::EnemyDiscardedSelf);
                    }
                }
            }
            let discarded = batch
                .originals
                .into_iter()
                .zip(batch.outcomes)
                .filter_map(|(c, o)| matches!(o, TransferOutcome::Grave(_)).then_some(c))
                .collect();
            self.emit_discard_observed(batch.holder, discarded, batch.discard_observers);
        }
        Ok(())
    }
    pub(crate) fn rumor_complete(
        &mut self,
        mut batch: GraveyardTransfer,
        chooser: usize,
        selected: &[String],
    ) -> RuleResult<()> {
        let c = batch.originals.get(batch.cursor).ok_or("传闻游标无效")?;
        if chooser != c.owner || !self.rumor_eligible(c) || selected.len() > 1 {
            return Err("传闻必须由原牌拥有者选择".into());
        }
        if let Some(host) = selected.first() {
            if !self.rumor_options(c).iter().any(|o| &o.id == host) {
                return Err("传闻目标已经失效".into());
            }
            if self.shield_stops(chooser, host) {
                self.commit_transfer_grave(&mut batch)?;
            } else {
                let c = self.take_transfer_card(&batch)?;
                self.seal_card_on_valid_host(c, chooser, host);
                let sealed = self.sealed_cards.last().unwrap();
                batch.outcomes.push(TransferOutcome::Sealed {
                    card: sealed.card.clone(),
                    host_id: host.clone(),
                });
                batch.cursor += 1;
            }
        } else {
            self.commit_transfer_grave(&mut batch)?;
        }
        self.advance_graveyard_transfer(batch)
    }
    pub(crate) fn paid_rumor_complete(
        &mut self,
        card: Card,
        chooser: usize,
        selected: &[String],
    ) -> RuleResult<()> {
        if chooser != card.owner || !self.rumor_eligible(&card) || selected.len() > 1 {
            return Err("传闻必须由原牌拥有者选择".into());
        }
        if let Some(host) = selected.first() {
            if !self.rumor_options(&card).iter().any(|o| &o.id == host) {
                return Err("传闻目标已经失效".into());
            }
            if self.shield_stops(chooser, host) {
                let c = self.reset_zone_card(card);
                self.commit_owner_grave(c, None);
            } else {
                self.seal_card_on_valid_host(card, chooser, host);
            }
        } else {
            let c = self.reset_zone_card(card);
            self.commit_owner_grave(c, None);
        }
        Ok(())
    }
    // Only a real paused transfer may retain the unfinished original frame.
    // The batch validator authenticates its whole program and exact queue count.
}
