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
    Sealed { card: Card, host_id: String },
}

impl Game {
    fn rumor_eligible(&self, c: &Card) -> bool {
        !c.face_down && (self.gained_keyword(c, crate::effect_plan::GrantedKeyword::Rumor) || crate::rules::definition(&c.definition).traits.rumor || matches!(c.definition.as_str(),"WM042"|"BQ047")
            || (matches!(c.definition.as_str(), "WM033" | "BQ087") && self.players.get(c.controller).is_some_and(|p| p.society_zone.secrecy > 0)))
    }
    fn rumor_title(c: &Card) -> String {
        format!("{}：可改为封印在目标角色上", catalog::card(&c.definition).name)
    }
    fn rumor_options(&self, c: &Card) -> Vec<ChoiceOption> {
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
        let mut source = self.source_snapshot(&c, None);
        source.card.controller = batch.holder;
        let c = self.reset_zone_card(c);
        self.commit_owner_grave(c.clone(), None);
        batch.outcomes.push(TransferOutcome::Grave(c));
        batch.cursor += 1;
        if !batch.from_deck {
            self.emit_event(batch.holder, source, Event::HandDiscard);
        }
        Ok(())
    }
    pub(crate) fn advance_graveyard_transfer(
        &mut self,
        mut batch: GraveyardTransfer,
    ) -> RuleResult<()> {
        while batch.cursor < batch.originals.len() {
            let c = &batch.originals[batch.cursor];
            if self.rumor_eligible(c) && !self.players[c.owner].eliminated {
                let options = self.rumor_options(c);
                if !options.is_empty() {
                    if batch.cause.is_none() {
                        return Err("可暂停的传闻须有真实效应来源".into());
                    }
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
                let sealed = self.sealed_cards.last().ok_or("传闻未完成封印")?;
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
    // Only a real paused transfer may retain the unfinished original frame.
    // The batch validator authenticates its whole program and exact queue count.
}
