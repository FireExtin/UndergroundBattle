use std::collections::BTreeSet;
use crate::{catalog::{card, catalog}, engine::RuleResult, model::*, rules::Event};

pub(crate) const WISHES: [(&str, &str); 3] = [("character", "角色"), ("attachment", "附属"), ("spell", "事务")];

impl Game {
    pub(crate) fn observe_plan_host_targets(&mut self, frame: &ResolutionFrame) {
        let sources: Vec<_> = self.attachments.iter()
            .filter(|a| !a.card.face_down && self.attachment_host_valid(a)
                && frame.targets.iter().any(|target| target.id == a.host_id)
                && self.board(&a.host_id).is_some_and(|(_, host)| self.is_enemy(frame.actor, host))
                && crate::plan_exec::event_plan(&a.card.definition, crate::effect_plan::Activation::HostEnemyTargeted).is_some())
            .map(|a| self.source_snapshot(&a.card, self.attachment_region(a))).collect();
        for source in sources {
            self.emit_event(source.card.controller, source, Event::HostEnemyTargeted);
        }
    }

    pub(crate) fn choose_printed_kind(&mut self, frame: ResolutionFrame) {
        let options = WISHES.into_iter().map(|(id, label)| ChoiceOption {
            id: id.into(), label: label.into(), card: None,
        }).collect();
        self.choice(frame.actor, "guessKind", "选择一个牌类别".into(), options, 1, 1, None,
            ChoiceResolution::Frame { frame: Box::new(frame), choice: FrameChoice::GuessKind });
    }

    pub(crate) fn offer_revealed_top_split(&mut self, frame: ResolutionFrame, target: usize) -> RuleResult<()> {
        let seat = frame.actor;
        let options: Vec<_> = self.players[seat].deck.iter().take(3)
            .map(|c| self.option(c, seat, None, None)).collect();
        if options.is_empty() { return self.resolve_frame(frame); }
        let shown = options.len();
        self.note(format!("展示库顶：{}", options.iter().map(|o| o.label.as_str()).collect::<Vec<_>>().join("、")));
        self.choice(seat, "splitTopHand", "选择一张展示的牌置于手中".into(), options, 1, 1, None,
            ChoiceResolution::Frame { frame: Box::new(frame), choice: FrameChoice::SplitTopHand { target, shown } });
        Ok(())
    }

    pub(crate) fn choose_revealed_split_seal(&mut self, frame: ResolutionFrame, target: usize, remaining: usize) -> RuleResult<()> {
        let seat = frame.actor;
        if remaining == 0 { return self.resolve_frame(frame); }
        let options = self.players[seat].deck.iter().take(remaining)
            .map(|c| self.option(c, seat, None, None)).collect();
        self.choice(seat, "splitTopSeal", "在目标角色上封印一张展示的牌".into(), options, 1, 1, None,
            ChoiceResolution::Frame { frame: Box::new(frame), choice: FrameChoice::SplitTopSeal { target, shown: remaining } });
        Ok(())
    }

    pub(crate) fn put_top_in_assets(&mut self, seat: usize) {
        if !self.players[seat].deck.is_empty() {
            let c = self.players[seat].deck.remove(0);
            let mut c = self.reset_zone_card(c);
            c.face_down = false;
            c.exhausted = true;
            self.players[seat].assets.push(c);
        }
    }

    pub(crate) fn facility_upkeep(&mut self, frame: ResolutionFrame) -> RuleResult<()> {
        let seat = frame.actor;
        let source = &frame.source.card.id;
        let Some(tracker) = self.board_mut(source) else { return self.resolve_frame(frame); };
        if tracker.time_markers > 0 {
            tracker.time_markers -= 1;
            return self.resolve_frame(frame);
        }
        let deck = &self.players[seat].deck;
        let index = deck.iter().position(|c| crate::catalog::has_kind(card(&c.definition), "attachment")
            && card(&c.definition).subtypes.iter().any(|t| t == "设施"));
        let shown = index.map_or(deck.len(), |i| i + 1);
        if shown > 0 {
            self.note(format!("展示库顶：{}", deck[..shown].iter().map(|c| c.name().as_str()).collect::<Vec<_>>().join("、")));
        }
        if let Some(index) = index {
            let facility = &self.players[seat].deck[index];
            let mut options = self.in_play_cards().into_iter()
                .filter(|(_, c)| self.attachment_fits(facility, &c.id))
                .map(|(r, c)| self.option(c, seat, r, None)).collect::<Vec<_>>();
            options.extend(self.regions.iter().enumerate()
                .filter(|(_, r)| !r.vacant && self.attachment_fits(facility, &r.card.id))
                .map(|(r, region)| self.option(&region.card, seat, Some(r), None)));
            let society = format!("society:p{seat}");
            if self.attachment_fits(facility, &society) {
                options.push(ChoiceOption { id: society, label: "本方秘社".into(), card: None });
            }
            if !options.is_empty() {
                self.choice(seat, "placeFacility", "选择设施的合法结附对象".into(), options, 1, 1, None,
                    ChoiceResolution::Frame { frame: Box::new(frame), choice: FrameChoice::PlaceFacility { index } });
                return Ok(());
            }
        }
        self.finish_facility_upkeep(&frame, shown);
        self.resolve_frame(frame)
    }

    pub(crate) fn finish_facility_upkeep(&mut self, frame: &ResolutionFrame, shown: usize) {
        let seat = frame.actor;
        let mut remainder: Vec<_> = self.players[seat].deck.drain(..shown).collect();
        self.shuffle(&mut remainder);
        self.players[seat].deck.extend(remainder);
        self.place_markers_as(seat, &frame.source.card.id, crate::batch4_markers::MarkerKind::Time, 2);
    }

    pub(crate) fn choose_rival_subtype(&mut self, frame: ResolutionFrame, chooser: usize, next: Option<usize>) {
        let options = catalog().cards.iter().filter(|c| c.kind == "character" && c.supported)
            .flat_map(|c| c.subtypes.iter()).collect::<BTreeSet<_>>().into_iter()
            .map(|name| ChoiceOption { id: name.clone(), label: name.clone(), card: None }).collect();
        self.choice(chooser, "rivalSubtype", "为远古宿敌选择一个角色类别".into(), options, 1, 1, None,
            ChoiceResolution::Frame { frame: Box::new(frame), choice: FrameChoice::RivalSubtype { next } });
    }

    pub(crate) fn observe_rival_entry(&mut self, entered: &Card) {
        if entered.face_down || !entered.is_character() || self.controller_team(entered.controller).is_none() { return; }
        let sources: Vec<_> = self.attachments.iter().filter(|a| !a.card.face_down && !a.card.rival_subtypes.is_empty()
            && self.attachment_host_valid(a) && self.current_subtypes(entered).iter().any(|t| a.card.rival_subtypes.contains(t)))
            .map(|a| self.source_snapshot(&a.card, self.attachment_region(a))).collect();
        if !sources.is_empty() {
            for seat in self.living(1 - self.team(entered.controller)) {
                for source in &sources { self.emit_event(seat, source.clone(), Event::RivalEntered); }
            }
        }
    }
}
