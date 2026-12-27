//! In-play attachments share target guards and zone identities with other cards.
//! Host departure is a semantic operation: moving between regions is not departure.
use crate::{
    catalog::card,
    model::*,
    rules::{self, EntityKind, HostLeaveDestination, Relation, Zone},
};

pub(crate) fn scarab_industry(c: &Card) -> bool {
    crate::catalog::has_kind(card(&c.definition), "attachment")
        && card(&c.definition).subtitle.as_deref() == Some("圣甲虫产业")
}

pub(crate) fn own_character_or_industry(c: &Card, actor: usize) -> bool {
    !c.face_down && c.controller == actor && (c.is_character() || scarab_industry(c))
}

impl Game {
    pub(crate) fn attach_card(&mut self, c: Card, host_id: &str) {
        if self.attachment_restriction(host_id, &c.definition).is_some() {
            if !self.generated_disappears(&c) {
                let c = self.reset_zone_card(c);
                self.commit_owner_grave(c, None);
            }
            return;
        }
        let actor = c.controller;
        let id = c.id.clone();
        let definition = c.definition.clone();
        self.attachments.push(Attachment {
            card: c,
            host_id: host_id.to_owned(),
        });
        if let Some(spec) = rules::definition(&definition)
            .attachment
            .as_ref()
            .filter(|s| s.controls_host)
        {
            self.add_control(
                host_id,
                actor,
                ControlLifetime::Attached {
                    source_instance: id.clone(),
                },
                spec.host_subtype_change.clone(),
            );
        }
        self.enter_triggers(actor, &definition, &id, false);
    }

    // Printed icons belong to the live attachment, independently of its host's icons.
    pub(crate) fn region_attachment_cards(&self, region: usize) -> impl Iterator<Item = &Card> {
        self.attachments.iter().filter(move |a| !a.card.face_down
            && self.attachment_host_valid(a) && self.attachment_region(a) == Some(region))
            .map(|a| &a.card)
    }
    pub(crate) fn attachment_current_icons(&self, c: &Card, region: usize) -> Icons {
        if !self.region_attachment_cards(region).any(|live|
            serde_json::to_value(live).unwrap() == serde_json::to_value(c).unwrap()) {
            return Icons::default();
        }
        let d = card(&c.definition);
        let mut permanent = d.permanent_icons;
        permanent.investigation += self.industry_investigation(c);
        if d.subtitle.as_deref() == Some("圣甲虫产业") && self.attachments.iter().any(|a|
            a.card.id == c.id && a.host_id == self.regions[region].card.id) {
            for source in self.regions.iter().flat_map(|r| &r.cards)
                .filter(|s| s.controller == c.controller && !s.face_down && !self.text_blanked(s)) {
                for grant in crate::plan_continuous::grants(source) {
                    if let crate::effect_plan::Grant::IndustryRegionIcons { permanent: bonus } = grant {
                        permanent = permanent.add((*bonus).into());
                    }
                }
            }
        }
        permanent.investigation += self.attachments.iter().filter(|a| a.host_id == c.id && !a.card.face_down
            && !self.text_blanked(&a.card) && self.attachment_host_valid(a)
            && crate::plan_continuous::grants(&a.card).iter().any(|g|
                matches!(g, crate::effect_plan::Grant::HostAttachmentInvestigation {}))).count() as u32;
        permanent.influence += self.msbq03_influence(c);
        if self.printed_as(c, "BQ091") && self.bq095_reference_cards(c).len() >= 7 { permanent.investigation += 1; }
        permanent.add(if self.team(c.controller) == self.first_team {
            d.temporary_icons
        } else { Icons::default() })
    }
    pub(crate) fn attachment_region(&self, attachment: &Attachment) -> Option<usize> {
        let mut current = attachment;
        let mut seen = std::collections::BTreeSet::new();
        loop {
            if !seen.insert(current.card.id.as_str()) { return None; }
            let spec = rules::definitions().get(&current.card.definition)?.attachment.as_ref()?;
            match spec.host.zone {
                Zone::Region => return self.regions.iter().position(|r| !r.vacant && r.card.id == current.host_id),
                Zone::Board => {
                    if let Some(r) = self.regions.iter().position(|r| !r.vacant && r.cards.iter().any(|c| c.id == current.host_id)) { return Some(r); }
                    current = self.attachments.iter().find(|a| a.card.id == current.host_id)?;
                    if current.card.face_down { return None; }
                },
                _ => return None,
            }
        }
    }

    pub(crate) fn reattach_source(&mut self, source_id: &str, target_id: &str) {
        if self.in_play(source_id).is_some_and(|(_, c)| self.attachment_restriction(target_id, &c.definition).is_some()) { return; }
        if !self.attachments.iter().any(|a| a.card.id == source_id) {
            if self.board(source_id).is_some_and(|(_,c)| c.is_character() && crate::catalog::has_kind(card(&c.definition), "attachment") && !c.face_down) {
                if let Some((_,card)) = self.remove_board(source_id) {
                    self.attachments.push(Attachment { card, host_id: target_id.into() });
                    let previous = self.effects.len(); self.observe_attachment_committed(source_id);
                    self.batch3_register_entry_order(source_id, previous); self.settle_deaths(); return;
                }
            }
        }
        let Some(index) = self.attachments.iter().position(|a| a.card.id == source_id) else {
            self.note("转移结附的来源已离场，效果不再改变场上对象".into());
            return;
        };
        let changed_host = self.attachments[index].host_id != target_id;
        self.attachments[index].host_id = target_id.into();
        self.note(format!(
            "{} 转移结附",
            card(&self.attachments[index].card.definition).name
        ));
        if changed_host {
            // Capture this successful new attachment before subsequent deaths.
            let previous = self.effects.len();
            self.observe_attachment_committed(source_id);
            self.batch3_register_entry_order(source_id, previous);
        }
        self.settle_deaths();
    }
    pub(crate) fn prepare_region_return(&mut self, region: usize) -> Result<(), String> {
        if self.region_return.is_some() || !self.region_live(region) {
            return Err("赢区回底批次无效".into());
        }
        let mut batch = RegionReturnBatch {
            region,
            hand: vec![],
            bottom: vec![vec![]; self.players.len()],
            orders: vec![None; self.players.len()],
        };
        // BQ PDF10: every in-play character, hidden card and attachment in
        // this region has a destination before any host is removed.
        for (r, c) in self.in_play_cards() {
            if r != Some(region) || (!c.face_down && self.text_rules(c).abilities.iter().any(|a| a.event == Some(rules::Event::HostLeave))) {
                continue;
            }
            if c.owner == crate::encounter::INDEPENDENT || self.has_retreat(c) {
                batch.hand.push(c.id.clone());
            } else {
                batch.bottom[c.owner].push(c.id.clone());
            }
        }
        self.region_return = Some(batch);
        Ok(())
    }
    pub(crate) fn commit_region_return(&mut self, region: usize) -> Result<(), String> {
        let batch = self.region_return.take().ok_or("缺少赢区回底批次")?;
        if batch.region != region || batch.orders.iter().any(Option::is_none) {
            return Err("赢区回底排序未完成".into());
        }
        let ids = batch
            .hand
            .iter()
            .chain(batch.bottom.iter().flatten())
            .cloned()
            .collect::<Vec<_>>();
        if ids
            .iter()
            .any(|id| self.board(id).is_none_or(|(r, _)| r != region))
        {
            return Err("赢区回底对象已失效".into());
        }
        // Remove attachments before their hosts while retaining every object in
        // this explicit batch. No host-departure cleanup can change destinations.
        let mut removing = ids.clone();
        removing.sort_by_key(|id| {
            let mut depth=0; let mut next=id.as_str(); let mut seen=std::collections::BTreeSet::new();
            while seen.insert(next) { if let Some(a)=self.attachments.iter().find(|a|a.card.id==next) {depth+=1;next=&a.host_id;} else {break;} }
            std::cmp::Reverse(depth)
        });
        self.retain_host_leave_triggers(&ids.iter().map(String::as_str).collect::<Vec<_>>());
        let observations=ids.iter().flat_map(|id|self.capture_cq18_departure(id)).collect::<Vec<_>>();
        let mut cards = std::collections::BTreeMap::new();
        for id in removing {
            let (_, c) = self.remove_board(&id).unwrap();
            self.release_departing_seals(&c);
            cards.insert(id, c);
        }
        self.effects.extend(observations.into_iter().map(|declaration|Effect::Declare{declaration}));
        for id in batch.hand {
            let c = self.reset_zone_card(cards.remove(&id).ok_or("撤回对象已失效")?);
            if !self.generated_disappears(&c) { self.players[c.owner].hand.push(c); }
        }
        for (owner, order) in batch.orders.into_iter().enumerate() {
            for id in order.unwrap() {
                let c = self.reset_zone_card(cards.remove(&id).ok_or("回底对象重复或已失效")?);
                if !self.generated_disappears(&c) { self.players[owner].deck.push(c); }
            }
        }
        Ok(())
    }
    pub(crate) fn attachment_fits(&self, card: &Card, host: &str) -> bool {
        self.attachment_host_valid(&Attachment { card: card.clone(), host_id: host.into() })
    }

    pub(crate) fn attachment_host_valid(&self, attachment: &Attachment) -> bool {
        let Some(spec) = rules::definitions().get(&attachment.card.definition).and_then(|d| d.attachment.as_ref()) else {
            return false;
        };
        if self.awaiting_collection.contains(&attachment.card.id) { return true; }
        if crate::effect_plan::plans().get(&attachment.card.definition).is_some_and(|p| matches!(p.attach_to, Some(crate::effect_plan::AttachmentHost::CharacterOrOwnSociety | crate::effect_plan::AttachmentHost::OwnCharacterOrOwnSociety))) &&
            self.society_host_seat(&attachment.host_id) == Some(attachment.card.controller) { return true; }
        if spec.host.zone == Zone::Region {
            return self.attachment_region(attachment).is_some_and(|r|
                spec.host.subtype.as_ref().is_none_or(|s| self.current_subtypes(&self.regions[r].card).contains(s)));
        }
        if spec.host.zone == Zone::Society {
            return self.society_host_seat(&attachment.host_id).is_some_and(|seat|
                match spec.host.relation {
                    Relation::Any => true,
                    Relation::ControlledByActor | Relation::OwnedByActor => seat == attachment.card.controller,
                    Relation::FriendlyTeam => self.team(seat) == self.team(attachment.card.controller),
                    Relation::EnemyTeam => self.team(seat) != self.team(attachment.card.controller),
                });
        }
        if matches!(spec.host.predicate, Some(rules::TargetPredicate::OwnCharacterOrIndustry)) {
            return self.board(&attachment.host_id).is_some_and(|(_, host)|
                own_character_or_industry(host, attachment.card.controller)
                    && self.attachment_restriction(&host.id, &attachment.card.definition).is_none());
        }
        if spec.host.kind == EntityKind::Attachment {
            return self.in_play(&attachment.host_id).is_some_and(|(_, c)|
                (!c.face_down || crate::batch4_plans::secret(c)) && crate::catalog::has_kind(card(&c.definition), "attachment")
                    && self.attachment_restriction(&c.id, &attachment.card.definition).is_none());
        }
        let Some((_, host)) = self.board(&attachment.host_id) else {
            return false;
        };
        if crate::effect_plan::plans().get(&attachment.card.definition).is_some_and(|p| matches!(p.attach_to, Some(crate::effect_plan::AttachmentHost::NonCoreCharacter)))
            && crate::core_zone::is_core(&host.definition)
        {
            return false;
        }
        // Remaining attached is a continuous condition, not a new targeting event:
        // barriers and shields never remove an already attached card.
        let kind = match spec.host.kind {
            EntityKind::Character => !host.face_down && host.is_character(),
            EntityKind::Hidden => host.face_down && !crate::batch4_plans::is_plan(host),
            _ => false,
        };
        let relation = match spec.host.relation {
            Relation::Any => true,
            Relation::ControlledByActor => host.controller == attachment.card.controller,
            Relation::OwnedByActor => host.owner == attachment.card.controller,
            Relation::FriendlyTeam => self.controller_team(host.controller) == Some(self.team(attachment.card.controller)),
            Relation::EnemyTeam => self.is_enemy(attachment.card.controller, host),
        };
        kind && relation && self.attachment_restriction(&host.id, &attachment.card.definition).is_none()
            && spec
                .host
                .subtype
                .as_ref()
                .is_none_or(|s| self.target_subtypes(host, &spec.host).contains(s))
            && (spec.host.subtypes_any.is_empty()
                || spec
                    .host
                    .subtypes_any
                    .iter()
                    .any(|s| self.target_subtypes(host, &spec.host).contains(s)))
    }
    fn retain_host_leave_triggers(&mut self, hosts: &[&str]) {
        let sources: Vec<_> = self.attachments.iter().filter(|a| !a.card.face_down && hosts.contains(&a.host_id.as_str())
            && self.text_rules(&a.card).abilities.iter().any(|ability| ability.event == Some(rules::Event::HostLeave)))
            .map(|a| self.source_snapshot(&a.card, self.attachment_region(a))).collect();
        for source in sources {
            self.awaiting_collection.insert(source.card.id.clone());
            self.emit_event(source.card.controller, source, rules::Event::HostLeave);
        }
    }

    pub(crate) fn host_leaves(&mut self, host_id: &str) {
        self.retain_host_leave_triggers(&[host_id]);
        let blood_departure=self.capture_msbq01_host(host_id);
        if let Some((_, c)) = self.in_play(host_id) { let c = c.clone(); self.release_departing_seals(&c); }
        else { self.return_sealed_cards(host_id); }
        let children = self.attachments.iter().filter(|a| a.host_id == host_id && a.card.is_character())
            .map(|a| (a.card.id.clone(), RemovalCause::Destroy, self.source_snapshot(&a.card, self.attachment_region(a)))).collect::<Vec<_>>();
        if !children.is_empty() { self.remove_death_batch(children); }
        let all = std::mem::take(&mut self.attachments);
        let (departing, staying): (Vec<_>, Vec<_>) = all
            .into_iter()
            .partition(|a| a.host_id == host_id && !self.awaiting_collection.contains(&a.card.id));
        self.attachments = staying;
        for attachment in departing {
            self.release_departing_seals(&attachment.card);
            if let Some(context)=&blood_departure {if crate::msbq01::blood(&attachment.card)&&rules::definition(&attachment.card.definition).attachment.as_ref().is_some_and(|s|matches!(s.host_leaves,HostLeaveDestination::OwnerGraveyard))&&!self.players[attachment.card.owner].eliminated{self.hold_msbq01_attachment(attachment,context.clone());continue;}}
            let owner = attachment.card.owner;
            let name = card(&attachment.card.definition).name.clone();
            let destination = rules::definition(&attachment.card.definition)
                .attachment
                .as_ref()
                .map_or(HostLeaveDestination::OwnerGraveyard, |s| s.host_leaves);
            let controller = attachment.card.controller;
            let mut c = self.reset_zone_card(attachment.card);
            let recipient = if destination == HostLeaveDestination::ControllerHand { controller } else { owner };
            if !self.players[recipient].eliminated {
                match destination {
                    HostLeaveDestination::ControllerHand => {
                        c.controller = controller;
                        self.players[controller].hand.push(c);
                        self.note(format!("{name}：宿主离场，回收至操控者手牌"));
                    }
                    HostLeaveDestination::OwnerHand => {
                        self.players[owner].hand.push(c);
                        self.note(format!("{name}：宿主离场，回收至拥有者手牌"));
                    }
                    HostLeaveDestination::OwnerGraveyard => {
                        self.commit_owner_grave(c, None);
                        self.note(format!("{name}：宿主离场，附属进入拥有者墓地"));
                    }
                }
            }
        }
        self.append_msbq01_boundaries(host_id);
    }
    pub(crate) fn leave_board(&mut self, id: &str) -> Option<(usize, Card)> {
        let region = self.board(id)?.0;
        self.leave_in_play(id).map(|(_, c)| (region, c))
    }
    pub(crate) fn leave_in_play(&mut self, id: &str) -> Option<(Option<usize>, Card)> {
        self.leave_in_play_observed(id,None)
    }
    pub(crate) fn leave_in_play_observed(&mut self,id:&str,observations:Option<Vec<Declaration>>)->Option<(Option<usize>,Card)>{
        let observations=observations.unwrap_or_else(||self.capture_cq18_departure(id));
        // Freeze the last controller before host departure removes control grants.
        let warden = self.in_play(id).filter(|(_, c)| matches!(c.definition.as_str(),"BQ053"|"CQ13") && !c.face_down)
            .map(|(r, c)| self.source_snapshot(c, r));
        let blank = self.in_play(id).is_some_and(|(_, c)| self.text_blanked(c));
        if self.in_play(id).is_some() {
            self.host_leaves(id);
        }
        let mut removed = self.remove_in_play(id);
        if let Some((_, c)) = &mut removed { c.text_was_blank = blank; }
        if removed.is_some(){self.bq065_cancelled.retain(|f|f.source.card.id!=id);}
        // Removed snapshots retain their last controller for death triggers.
        // The old target/source identity cannot carry its effects into a new one.
        self.settle_controls();
        if removed.is_some() {
            self.effects.extend(observations.into_iter().map(|declaration|Effect::Declare{declaration}));
            if let Some(source) = warden { self.emit_event(source.card.controller, source, crate::rules::Event::Leave); }
        }
        removed
    }
    pub(crate) fn settle_attachments(&mut self) {
        let invalid = self
            .attachments
            .iter()
            .filter(|a| !self.attachment_host_valid(a))
            .map(|a| a.card.id.clone())
            .collect::<Vec<_>>();
        for id in invalid {
            if self.attachments.iter().any(|a| a.card.id == id && a.card.is_character()) { self.remove_dead(&id, RemovalCause::Destroy); continue; }
            if let Some(index) = self.attachments.iter().position(|a| a.card.id == id) {
                // A host losing its required type is not departure. Neither this
                // cleanup nor destroying an attachment itself invokes recycling.
                let attachment = self.attachments.remove(index);
                self.release_departing_seals(&attachment.card);
                let owner = attachment.card.owner;
                self.note(format!(
                    "{}：结附条件不再满足，附属进入拥有者墓地",
                    card(&attachment.card.definition).name
                ));
                let c = self.reset_zone_card(attachment.card);
                if !self.players[owner].eliminated {
                    self.commit_owner_grave(c, None);
                }
            }
        }
    }
    pub(crate) fn in_play_cards(&self) -> Vec<(Option<usize>, &Card)> {
        let mut result = self
            .regions
            .iter()
            .enumerate()
            .flat_map(|(r, region)| region.cards.iter().map(move |c| (Some(r), c)))
            .collect::<Vec<_>>();
        for attachment in &self.attachments {
            if self.attachment_host_valid(attachment) {
                result.push((self.attachment_region(attachment), &attachment.card));
            }
        }
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Explicit initial layouts isolate rules. After setup, ordinary card scenarios
    // below use real Actions, never administration commands or live room edits.
    fn fixture(mode: &str) -> Game {
        let mut g = Game::new(
            "attachment-test".into(),
            "TEST".into(),
            mode.into(),
            "P0".into(),
            "hunters".into(),
            8726,
        )
        .unwrap();
        for s in 1..g.capacity() {
            g.join(format!("P{s}"), "hunters".into()).unwrap();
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
        }
        for r in &mut g.regions {
            r.cards.clear();
        }
        g.first_team = 0;
        g.begin_window(Window::Action(0));
        g
    }
    fn field(g: &mut Game, definition: &str, owner: usize, r: usize, hidden: bool) -> String {
        let mut c = g.make_card(definition, owner);
        c.face_down = hidden;
        let id = c.id.clone();
        g.regions[r].cards.push(c);
        id
    }
    fn hand(g: &mut Game, definition: &str, owner: usize) -> String {
        let c = g.make_card(definition, owner);
        let id = c.id.clone();
        g.players[owner].hand.push(c);
        id
    }
    fn assets(g: &mut Game, owner: usize, definition: &str, n: usize) {
        for _ in 0..n {
            let c = g.make_card(definition, owner);
            g.players[owner].assets.push(c);
        }
    }
    fn attach(g: &mut Game, actor: usize, host: &str) {
        assets(g, actor, "JC125", 1);
        let id = hand(g, "BQ022", actor);
        g.apply(
            actor,
            Action {
                card_id: Some(id),
                target_id: Some(host.into()),
                ..Action::new("play")
            },
        )
        .unwrap();
        resolve_top(g);
    }
    fn resolve_top(g: &mut Game) {
        let n = g.stack.len();
        assert!(n > 0);
        while g.stack.len() >= n && g.pending.is_none() {
            let seat = (0..g.players.len())
                .find(|s| g.team(*s) == g.priority_team && !g.passed.contains(s))
                .unwrap();
            g.apply(seat, Action::new("pass")).unwrap();
        }
    }
    #[test]
    fn attachment_targets_public_humans_or_vampires_any_team_any_region_and_pays_atomically() {
        let mut g = fixture("teams");
        let hosts = [
            field(&mut g, "LC22", 0, 0, false),
            field(&mut g, "LC22", 1, 4, false),
            field(&mut g, "LC22", 2, 3, false),
            field(&mut g, "XQ12", 3, 4, false),
        ];
        let hidden = field(&mut g, "LC22", 2, 1, true);
        let barrier = field(&mut g, "JZ08", 2, 1, false);
        let spell = field(&mut g, "XQ03", 2, 1, false); // malformed board fixture, still never a character target
        let equipment = hand(&mut g, "BQ022", 0);
        assets(&mut g, 0, "JC125", 1);
        let candidates = g
            .legal_actions(0)
            .into_iter()
            .filter(|a| a.action.kind == "play" && a.action.card_id.as_deref() == Some(&equipment))
            .collect::<Vec<_>>();
        assert_eq!(candidates.len(), 4);
        for host in &hosts {
            assert!(candidates
                .iter()
                .any(|a| a.action.target_id.as_ref() == Some(host)));
        }
        for invalid in [hidden, barrier, spell] {
            let before = serde_json::to_string(&g).unwrap();
            assert!(g
                .apply(
                    0,
                    Action {
                        card_id: Some(equipment.clone()),
                        target_id: Some(invalid),
                        ..Action::new("play")
                    }
                )
                .is_err());
            assert_eq!(serde_json::to_string(&g).unwrap(), before);
        }
        g.apply(
            0,
            Action {
                card_id: Some(equipment.clone()),
                target_id: Some(hosts[1].clone()),
                ..Action::new("play")
            },
        )
        .unwrap();
        assert_eq!(g.resources(0), 0);
        assert!(g.attachments.is_empty());
        assert!(
            g.stack
                .last()
                .unwrap()
                .frame
                .as_ref()
                .unwrap()
                .already_paid
                .len()
                == 1
        );
        resolve_top(&mut g);
        assert_eq!(g.attachments.len(), 1);
        let a = &g.attachments[0];
        assert_eq!(a.host_id, hosts[1]);
        assert_eq!(a.card.owner, 0);
        assert_eq!(a.card.controller, 0);
        assert_ne!(a.card.id, equipment);
        assert!(g.players[0]
            .graveyard
            .iter()
            .all(|c| c.definition != "BQ022"));
        assert!(g
            .regions
            .iter()
            .flat_map(|r| r.cards.iter())
            .all(|c| c.definition != "BQ022"));
        for viewer in 0..4 {
            let v = g.view(viewer);
            let a = &v.attachments[0];
            assert_eq!(a.card.kind, "attachment");
            assert!(!a.card.face_down);
            assert_eq!(a.card.region, Some(4));
            assert_eq!(a.card.card_id.as_deref(), Some("BQ022"));
            assert_eq!(a.card.owner, "p0");
            assert_eq!(
                v.regions[4].icons_by_team,
                g.view(0).regions[4].icons_by_team
            );
            assert!(
                v.regions[1]
                    .characters
                    .iter()
                    .find(|c| c.face_down)
                    .unwrap()
                    .card_id
                    .is_none()
                    || viewer == 2
            );
        }
    }
    #[test]
    fn multiple_equipment_stacks_only_on_host_and_exhausted_host_contributes_zero() {
        let mut g = fixture("teams");
        let host = field(&mut g, "LC22", 2, 0, false);
        attach(&mut g, 0, &host);
        attach(&mut g, 0, &host);
        assert_eq!(g.icons(g.board(&host).unwrap().1, 0).combat, 3);
        assert_eq!(g.contest_counts(0, 1), [0, 3]);
        assert_eq!(g.contributors(1, 0, 1), vec![2]);
        assert_eq!(g.view(0).regions[0].characters.len(), 1);
        assert_eq!(g.view(0).attachments.len(), 2);
        g.board_mut(&host).unwrap().exhausted = true;
        assert_eq!(g.contest_counts(0, 1), [0, 0]);
    }
    #[test]
    fn attachment_missing_host_after_murder_response_buries_single_card_without_refund() {
        let mut g = fixture("duel");
        let host = field(&mut g, "LC22", 1, 0, false);
        let equipment = hand(&mut g, "BQ022", 0);
        let murder = hand(&mut g, "JC091", 1);
        assets(&mut g, 0, "JC125", 1);
        assets(&mut g, 1, "JC091", 3);
        g.apply(
            0,
            Action {
                card_id: Some(equipment),
                target_id: Some(host.clone()),
                ..Action::new("play")
            },
        )
        .unwrap();
        g.apply(0, Action::new("pass")).unwrap();
        g.apply(
            1,
            Action {
                card_id: Some(murder),
                target_id: Some(host.clone()),
                ..Action::new("play")
            },
        )
        .unwrap();
        resolve_top(&mut g);
        assert!(g.board(&host).is_none());
        assert_eq!(g.stack.len(), 1);
        let mut g = Game::from_persisted(&serde_json::to_string(&g).unwrap()).unwrap();
        resolve_top(&mut g);
        assert!(g.attachments.is_empty());
        assert_eq!(g.resources(0), 0);
        assert_eq!(
            g.players[0]
                .graveyard
                .iter()
                .filter(|c| c.definition == "BQ022")
                .count(),
            1
        );
        assert!(g
            .log
            .iter()
            .any(|l| l.text.contains("合金指虎") && l.text.contains("取消")));
    }
    #[test]
    fn actual_hide_recycles_to_owner_new_private_identity_without_response_or_hidden_attachment() {
        let mut g = fixture("duel");
        let host = field(&mut g, "LC22", 1, 0, false);
        attach(&mut g, 0, &host);
        let old = g.attachments[0].card.id.clone();
        let chase = hand(&mut g, "JC063", 0);
        assets(&mut g, 0, "JC063", 2);
        g.apply(
            0,
            Action {
                card_id: Some(chase),
                target_id: Some(host.clone()),
                option: Some("hide".into()),
                ..Action::new("play")
            },
        )
        .unwrap();
        resolve_top(&mut g);
        assert!(g.attachments.is_empty());
        assert!(g.stack.is_empty());
        assert!(g.board(&host).is_none());
        let returned = g.players[0]
            .hand
            .iter()
            .find(|c| c.definition == "BQ022")
            .unwrap();
        assert_ne!(returned.id, old);
        assert_eq!(returned.controller, returned.owner);
        assert!(g.players[1].hand.iter().all(|c| c.definition != "BQ022"));
        assert!(g
            .view(1)
            .hand
            .iter()
            .all(|c| c.card_id.as_deref() != Some("BQ022")));
        assert!(g
            .regions
            .iter()
            .flat_map(|r| r.cards.iter())
            .any(|c| c.face_down));
    }
    #[test]
    fn ordinary_move_preserves_equipment_but_host_departure_and_attachment_destruction_differ() {
        let mut g = fixture("duel");
        let host = field(&mut g, "JC059", 0, 0, false);
        attach(&mut g, 0, &host);
        let attachment_id = g.attachments[0].card.id.clone();
        g.board_mut(&host).unwrap().damage = 1;
        g.board_mut(&host).unwrap().exhausted = true;
        // This test covers the operation and attachment lifecycle. Real mobility
        // declaration/response admission is exercised by the continuous BQ035 tests.
        g.move_on_board_instance(&host, 1);
        assert_eq!(g.board(&host).unwrap().0, 1);
        assert_eq!(g.board(&host).unwrap().1.damage, 1);
        assert!(g.board(&host).unwrap().1.exhausted);
        assert_eq!(g.attachments[0].card.id, attachment_id);
        assert_eq!(g.view(1).attachments[0].card.region, Some(1));
        g.remove_dead(&attachment_id, RemovalCause::Destroy);
        g.settle_deaths();
        assert!(g.board(&host).is_some());
        assert!(g.attachments.is_empty());
        assert!(g.players[0]
            .graveyard
            .iter()
            .any(|c| c.definition == "BQ022"));
        assert!(g.players[0].hand.iter().all(|c| c.definition != "BQ022"));
        g.board_mut(&host).unwrap().exhausted = false;
        attach(&mut g, 0, &host);
        g.return_hand(&host);
        assert!(g.attachments.is_empty());
        assert_eq!(
            g.players[0]
                .hand
                .iter()
                .filter(|c| c.definition == "BQ022")
                .count(),
            1
        );
    }
    #[test]
    fn invalid_host_type_destroys_instead_of_recycling_and_world_hide_uses_shared_cleanup() {
        let mut g = fixture("duel");
        let host = field(&mut g, "LC22", 0, 0, false);
        attach(&mut g, 0, &host);
        // No released card changes type. This is explicitly a continuous-condition primitive fixture.
        g.board_mut(&host).unwrap().definition = "XQ03".into();
        g.settle_attachments();
        assert!(g.attachments.is_empty());
        assert!(g.players[0]
            .graveyard
            .iter()
            .any(|c| c.definition == "BQ022"));
        let second = field(&mut g, "LC22", 1, 0, false);
        attach(&mut g, 0, &second);
        g.world_hide(None, false);
        assert!(g.attachments.is_empty());
        assert!(g.players[0].hand.iter().any(|c| c.definition == "BQ022"));
    }
    #[test]
    fn won_region_batches_cross_owner_equipment_and_preserves_aura_until_every_order_is_saved() {
        let mut g = fixture("teams");
        let host0 = field(&mut g, "LC22", 0, 0, false);
        let host1 = field(&mut g, "LC22", 1, 0, false);
        let aura = field(&mut g, "JC059", 0, 0, false);
        let patient = field(&mut g, "JC125", 1, 0, false);
        attach(&mut g, 1, &host0);
        attach(&mut g, 0, &host1);
        let hidden = field(&mut g, "LC21", 2, 0, true);
        field(&mut g, "LC20", 2, 0, false);
        field(&mut g, "JC125", 3, 0, true);
        field(&mut g, "LC23", 3, 0, false);
        g.board_mut(&hidden).unwrap().damage = 7;
        g.board_mut(&patient).unwrap().damage = 1;
        g.board_mut(&host0).unwrap().exhausted = true;
        g.board_mut(&host0).unwrap().shield = 2;
        g.board_mut(&host1).unwrap().controller = 0;
        let old_ids = g
            .in_play_cards()
            .iter()
            .map(|(_, c)| c.id.clone())
            .collect::<std::collections::BTreeSet<_>>();
        let old_prefixes = g
            .players
            .iter()
            .map(|p| serde_json::to_string(&p.deck).unwrap())
            .collect::<Vec<_>>();
        let mut expected_bottoms = vec![Vec::<String>::new(); 4];
        let old_decks = g.players.iter().map(|p| p.deck.len()).collect::<Vec<_>>();
        let old_equipment = g
            .players
            .iter()
            .map(|p| p.deck.iter().filter(|c| c.definition == "BQ022").count())
            .collect::<Vec<_>>();
        g.begin_window(Window::Win(0, 0));
        for seat in 0..4 {
            g.apply(seat, Action::new("pass")).unwrap();
        }
        for seat in 0..4 {
            let pending = g.pending.clone().unwrap();
            assert_eq!(pending.seat, seat);
            assert_eq!(pending.choice.options.len(), if seat < 2 { 3 } else { 2 });
            let ids = pending
                .choice
                .options
                .iter()
                .rev()
                .map(|o| o.id.clone())
                .collect::<Vec<_>>();
            expected_bottoms[seat] = ids
                .iter()
                .map(|id| g.board(id).unwrap().1.definition.clone())
                .collect();
            g = Game::from_persisted(&serde_json::to_string(&g).unwrap()).unwrap();
            g.apply(
                seat,
                Action {
                    choice_id: Some(pending.choice.id),
                    bottom: Some(ids),
                    ..Action::new("choose")
                },
            )
            .unwrap();
            if seat < 3 {
                assert!(g.board(&aura).is_some());
                assert!(g.board(&patient).is_some());
                assert_eq!(g.attachments.len(), 2);
                assert_eq!(
                    g.players.iter().map(|p| p.deck.len()).collect::<Vec<_>>(),
                    old_decks
                );
            }
        }
        assert!(g.region_return.is_none());
        assert!(g.attachments.is_empty());
        let mut new_ids = std::collections::BTreeSet::new();
        for seat in 0..4 {
            assert_eq!(
                g.players[seat].deck.len(),
                old_decks[seat] + expected_bottoms[seat].len()
            );
            assert_eq!(
                serde_json::to_string(&g.players[seat].deck[..old_decks[seat]]).unwrap(),
                old_prefixes[seat]
            );
            let returned = &g.players[seat].deck[old_decks[seat]..];
            assert_eq!(
                returned
                    .iter()
                    .map(|c| c.definition.clone())
                    .collect::<Vec<_>>(),
                expected_bottoms[seat]
            );
            for c in returned {
                assert!(!old_ids.contains(&c.id) && new_ids.insert(c.id.clone()));
                assert_eq!((c.owner, c.controller), (seat, seat));
                assert!(!c.exhausted && !c.face_down);
                assert_eq!((c.damage, c.wounds, c.shield), (0, 0, 0));
            }
            assert!(g.players[seat].hand.iter().all(|c| c.definition != "BQ022"));
            assert!(g.players[seat].graveyard.is_empty());
            assert_eq!(
                g.players[seat]
                    .deck
                    .iter()
                    .filter(|c| c.definition == "BQ022")
                    .count(),
                old_equipment[seat] + usize::from(seat < 2)
            );
        }
        assert!(g.log.iter().all(|l| !l.text.contains("死亡")));
    }
}
