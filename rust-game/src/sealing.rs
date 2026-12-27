//! Hegemony P15: sealed cards are public, blank and outside play.
//! The first producer binds one character and selects one hand card after drawing.
use crate::{catalog, engine::RuleResult, model::*, rules::Event};

impl Game {
    pub(crate) fn take_free_play(&mut self, actor: usize, id: &str) -> Card {
        if let Some(i) = self.players[actor].hand.iter().position(|c| c.id == id) { self.players[actor].hand.remove(i) }
        else { self.take_sealed(id) }
    }
    pub(crate) fn take_sealed(&mut self, id: &str) -> Card {
        let i = self.sealed_cards.iter().position(|s| s.card.id == id).unwrap();
        self.sealed_cards.remove(i).card
    }
    pub(crate) fn seal_host_valid(&self, host_id: &str) -> bool {
        if self.society_host_seat(host_id).is_some() || self.regions.iter().any(|r| !r.vacant && r.card.id == host_id) { return true; }
        if self.attachments.iter().any(|a| a.card.id == host_id && !a.card.face_down && self.attachment_host_valid(a)) { return true; }
        self.board(host_id).is_some_and(|(_, c)| !c.face_down && c.is_character())
    }

    pub(crate) fn choose_revealed_top_seal(&mut self, frame: ResolutionFrame) -> RuleResult<()> {
        let seat = frame.actor;
        let Some(top) = self.players[seat].deck.first() else { return self.resolve_frame(frame) };
        self.note(format!("展示库顶的{}", top.name()));
        let mut options: Vec<_> = self.in_play_cards().into_iter()
            .filter(|(_, c)| !c.face_down && (c.is_character() || catalog::card(&c.definition).kind == "attachment")
                && self.seal_host_valid(&c.id))
            .map(|(r, c)| self.option(c, seat, r, None)).collect();
        options.push(ChoiceOption { id: format!("society:p{seat}"), label: "本方秘社".into(), card: None });
        self.choice(seat, "sealRevealedTop", "可选择一个封印载体".into(), options, 0, 1, None,
            ChoiceResolution::Frame { frame: Box::new(frame), choice: FrameChoice::SealRevealedTop });
        Ok(())
    }

    pub(crate) fn choose_hand_seal(&mut self, frame: ResolutionFrame) -> RuleResult<()> {
        let seat = frame.actor;
        let host_id = frame.targets.first().ok_or("缺少封印载体目标")?.id.clone();
        if self.players[seat].eliminated || !self.seal_host_valid(&host_id) {
            return Ok(());
        }
        let options = self.players[seat]
            .hand
            .iter()
            .map(|c| self.option(c, seat, None, None))
            .collect::<Vec<_>>();
        if !options.is_empty() {
            self.choice(
                seat,
                "handSeal",
                "选择一张手牌封印在目标角色上".into(),
                options,
                1,
                1,
                None,
                ChoiceResolution::Frame {
                    frame: Box::new(frame),
                    choice: FrameChoice::HandSeal { seat, host_id },
                },
            );
        }
        Ok(())
    }

    pub(crate) fn seal_hand_card(
        &mut self,
        holder: usize,
        id: &str,
        host_id: &str,
    ) -> RuleResult<()> {
        if self.players[holder].eliminated || !self.seal_host_valid(host_id) {
            return Err("原封印载体已离场或翻暗".into());
        }
        let index = self.players[holder]
            .hand
            .iter()
            .position(|c| c.id == id)
            .ok_or("原手牌实例已失效")?;
        let c = self.players[holder].hand.remove(index);
        self.seal_card_on_valid_host(c, holder, host_id);
        Ok(())
    }

    // The selection and source-zone checks stay with each closed producer.
    // This primitive only performs a successful, already validated sealing.
    pub(crate) fn seal_card_on_valid_host(&mut self, c: Card, actor: usize, host_id: &str) -> bool {
        if c.owner == crate::encounter::INDEPENDENT { self.recycle_encounter(&c); return false; }
        // Capture the source and its holder before the zone transition. The
        // sealed card is blank; an already produced explicit trigger survives it.
        let source = self.source_snapshot(&c, None);
        let name = catalog::card(&c.definition).name.clone();
        let card = self.reset_zone_card(c);
        self.sealed_cards.push(SealedCard {
            card,
            host_id: host_id.into(),
        });
        self.note(format!("{name} 被封印在{}上",if self.society_host_seat(host_id).is_some(){"秘社"}else{"目标角色"}));
        let previous=self.effects.len();
        self.emit_card_sealed(source, actor, host_id);
        self.batch3_register_entry_order(host_id,previous);
        self.queue_seal_reincarnation();
        true
    }

    fn observe_seal_count(&mut self, host_id: &str) {
        if let Some((r, c)) = self.board(host_id) {
            let count = self.sealed_cards.iter().filter(|s| s.host_id == host_id).count();
            if crate::plan_exec::event_plan(&c.definition, crate::effect_plan::Activation::HostSealed(count)).is_some() {
                self.emit_event(c.controller, self.source_snapshot(c, Some(r)), Event::HostSealed);
            }
        }
    }

    pub(crate) fn emit_card_sealed(&mut self, mut source: SourceSnapshot, actor: usize, host_id: &str) {
        self.observe_seal_count(host_id);
        // 封印公开牌面。本方按原主体的操控席判断，发动封印的席位可以是敌人。
        if let (Some(seat), Some(history)) = (self.society_host_seat(host_id), &mut self.society_sealed_this_turn) { history.insert(seat); }
        let subject = source.card.revealed_face();
        let observers = self.plan_observers(crate::effect_plan::ObservedEvent::Sealed, &subject, Some(host_id), false);
        self.effects.extend(observers.into_iter().map(|declaration| Effect::Declare { declaration }));
        let original_controller = subject.controller;
        source.card.controller = actor;
        self.observe_industry_sealed(&source.card,host_id);
        if crate::plan_exec::event_plan(&source.card.definition, crate::effect_plan::Activation::Sealed).is_some() {
            source.card.face_down = false;
            source.card.controller = original_controller;
            source.attachment_host_instance = Some(host_id.into());
            self.emit_event(original_controller, source, Event::Sealed);
        } else {
            self.emit_event(actor, source, Event::Sealed);
        }
    }

    pub(crate) fn seal_private(&mut self, c: Card, actor: usize, host_id: &str) {
        let mut card = self.reset_zone_card(c);
        card.face_down = true;
        card.controller = actor;
        self.sealed_cards.push(SealedCard {
            card: card.clone(),
            host_id: host_id.into(),
        });
        self.observe_seal_count(host_id);
        self.note("一张手牌被背面封印".into());
        let observers = self.plan_observers(
            crate::effect_plan::ObservedEvent::Sealed,
            &card,
            Some(host_id),
            false,
        );
        self.effects.extend(
            observers
                .into_iter()
                .map(|declaration| Effect::Declare { declaration }),
        );
        self.queue_seal_reincarnation();
    }
    fn queue_seal_reincarnation(&mut self) {
        let c = &self.sealed_cards.last().unwrap().card;
        if crate::rules::definition(&c.definition).traits.reincarnation {
            self.effects.push_back(Effect::Reincarnate { owner: c.owner, instance: c.id.clone(), sealed: true });
        }
    }

    pub(crate) fn shuffle_host_seals(&mut self, host: &str, actor: usize, owners: crate::effect_plan::SealOwners) {
        let (returning, staying): (Vec<_>, Vec<_>) = std::mem::take(&mut self.sealed_cards).into_iter()
            .partition(|s| s.host_id == host && (matches!(owners, crate::effect_plan::SealOwners::All) || self.team(s.card.owner) != self.team(actor)));
        self.sealed_cards = staying;
        let mut shuffled = std::collections::BTreeSet::new();
        for s in returning {
            let owner = s.card.owner;
            if !self.players[owner].eliminated && !self.generated_disappears(&s.card) {
                let c = self.reset_zone_card(s.card);
                self.players[owner].deck.push(c);
                shuffled.insert(owner);
            }
        }
        for seat in shuffled { self.shuffle_player(seat); }
    }

    pub(crate) fn release_departing_seals(&mut self, c: &Card) {
        if !c.face_down && crate::plan_exec::event_plan(&c.definition, crate::effect_plan::Activation::Leave).is_some()
            && !self.text_blanked(c) {
            self.emit_event(c.controller, self.source_snapshot(c, None), Event::Leave);
            self.effects.push_back(Effect::ReleaseHostSeals { host: c.id.clone() });
        } else {
            self.return_sealed_cards(&c.id);
        }
    }

    pub(crate) fn return_sealed_cards(&mut self, host_id: &str) {
        self.release_seals(host_id, None);
    }

    pub(crate) fn release_seals(&mut self, host_id: &str, playing: Option<&str>) {
        let (returning, staying): (Vec<_>, Vec<_>) = std::mem::take(&mut self.sealed_cards)
            .into_iter()
            .partition(|s| s.host_id == host_id && Some(s.card.id.as_str()) != playing);
        self.sealed_cards = staying;
        for s in returning {
            if self.generated_disappears(&s.card) {
                continue;
            }
            let owner = s.card.owner;
            if !self.players[owner].eliminated {
                let name = catalog::card(&s.card.definition).name.clone();
                let hidden = s.card.face_down;
                let card = self.reset_zone_card(s.card);
                self.players[owner].hand.push(card);
                if hidden {
                    self.note("背面封印牌回到拥有者手牌".into());
                } else {
                    self.note(format!("{name}：封印载体离场或翻暗，回到拥有者手牌"));
                }
            }
        }
    }

    pub(crate) fn sealed_card_view(&self, card: &Card, viewer: usize) -> CardView {
        let mut view = self.card_view(card, viewer, None, Some("sealed"));
        view.icons = None;
        view.defense = None;
        view.magic = None;
        view.damage = None;
        view.wounds = None;
        view.shield = None;
        view.cost = None;
        view.cost_appearance = None;
        view.effective_cost = None;
        if card.face_down { view.text = Some("背面封印".into()); return view; }
        view.text = Some(if card.spell_copy { "封印的法术复制：公开、场外、空白；载体离场或翻暗时消失" } else if card.generated.is_some() { "封印生成角色：公开、场外、空白；载体离场或翻暗时生成角色消失，不进入手牌" } else { "封印牌：公开、场外、空白；载体离场或翻暗时回到拥有者手牌" }.into());
        view
    }

}
