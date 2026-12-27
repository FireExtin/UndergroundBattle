//! Finite resolved control/type effects. Vec order is activation order.
//! Last valid control wins; subtype grants compose independently in that order.
use crate::{catalog::card, model::*, rules::TargetSlotSpec};

impl Game {
    fn control_recipient(&self, effect: &ControlEffect) -> Option<usize> {
        let (_, target) = self.in_play(&effect.target_instance)?;
        if (target.face_down && !(matches!(effect.lifetime, ControlLifetime::CQ24Attachment { .. }) && crate::batch4_plans::secret(target))) || if matches!(effect.lifetime, ControlLifetime::CQ24Attachment { .. }) {
            !crate::catalog::has_kind(card(&target.definition), "attachment")
        } else { !target.is_character() } {
            return None;
        }
        let recipient = match &effect.lifetime {
            ControlLifetime::CQ24Attachment { .. } => effect.recipient,
            ControlLifetime::TurnEnd { turn } => {
                if *turn != self.turn {
                    return None;
                }
                effect.recipient
            }
            ControlLifetime::Attached { source_instance } => {
                let attachment = self
                    .attachments
                    .iter()
                    .find(|a| a.card.id == *source_instance && a.host_id == target.id)?;
                // Only this finite attachment family creates attached control.
                // Printed eligibility never depends on its own subtype overlay.
                let spec = crate::rules::definition(&attachment.card.definition)
                    .attachment
                    .as_ref()?;
                if !spec.controls_host
                    || !card(&target.definition)
                        .subtypes
                        .iter()
                        .any(|s| s == "人类")
                {
                    return None;
                }
                attachment.card.controller
            }
            ControlLifetime::AttachmentLeaves { source_instance } => {
                self.attachments.iter().find(|a| a.card.id == *source_instance && a.host_id == target.id)?;
                effect.recipient
            }
            ControlLifetime::SourceLeaves { source_instance } => {
                let (_, source) = self.board(source_instance)?;
                if source.face_down {
                    return None;
                }
                // Historical resolved trigger recipient is fixed, even if source changes controller.
                effect.recipient
            }
        };
        self.players
            .get(recipient)
            .filter(|p| !p.eliminated)
            .map(|_| recipient)
    }

    fn active_control_recipient(&self, effect: &ControlEffect) -> Option<usize> {
        if matches!(&effect.lifetime, ControlLifetime::Attached { source_instance } if self.host_abilities_suppressed(source_instance)) {
            return None;
        }
        self.control_recipient(effect)
    }

    pub fn current_subtypes(&self, c: &Card) -> Vec<String> {
        if c.face_down {
            return vec![];
        }
        let mut result = self.active_form(c).and_then(|form| form.subtypes.clone())
            .unwrap_or_else(|| card(&c.definition).subtypes.clone());
        if let Some(subtype) = c.form.as_ref().and_then(|f| f.character.as_ref()) { result.push(subtype.clone()); }
        if let Some(subtype) = &c.added_subtype {
            if !result.contains(subtype) { result.push(subtype.clone()); }
        }
        if self.jc030_blood_assets_active(c) {
            result.push("吸血鬼".into());
        }
        for effect in self
            .control_effects
            .iter()
            .filter(|e| e.target_instance == c.id && self.active_control_recipient(e).is_some())
        {
            match effect.subtype_change {
                SubtypeChange::None => {}
                SubtypeChange::HumanToVampire => {
                    let human = result.iter().any(|s| s == "人类");
                    result.retain(|s| s != "人类");
                    if human && !result.iter().any(|s| s == "吸血鬼") {
                        result.push("吸血鬼".into());
                    }
                }
                SubtypeChange::AddSlave => {
                    if !result.iter().any(|s| s == "奴仆") {
                        result.push("奴仆".into());
                    }
                }
            }
        }
        // The Manor changes owned cards in every zone, independently of their
        // current controller. Apply before Human/Vampire host-dependent grants.
        self.xq15_owner_subtypes(c, &mut result);
        self.granted_host_subtypes(c, &mut result);
        if result.iter().any(|s| s == "人类") && self.wm038_grants_cultist(c)
            && !result.iter().any(|s| s == "邪教徒") {
            result.push("邪教徒".into());
        }
        // This grant adds types and never changes its own human-host condition.
        // Do not recursively ask attachment_host_valid() while calculating that condition.
        if result.iter().any(|s| s == "人类") && self.attachments.iter().any(|a|
            self.printed_as(&a.card, "JZ57") && !a.card.face_down && a.host_id == c.id) {
            for subtype in ["不死生物", "骷髅"] { if !result.iter().any(|s| s == subtype) { result.push(subtype.into()); } }
        }
        if result.iter().any(|s| s == "人类") && self.wm035_grants_host(c)
            && !result.iter().any(|s| s == "宿主") {
            result.push("宿主".into());
        }
        // A tattoo adds Demon while its current human-host requirement holds.
        // Avoid attachment_host_valid() here: that predicate itself reads types.
        if result.iter().any(|s| s == "人类") && self.attachments.iter().any(|a|
            self.printed_as(&a.card, "JZ39") && !a.card.face_down && a.host_id == c.id)
            && !result.iter().any(|s| s == "恶魔") {
            result.push("恶魔".into());
        }
        if result.iter().any(|s| s == "人类") && self.wm064_live_tattoo(c) && !result.iter().any(|s| s == "罪犯") { result.push("罪犯".into()); }
        // XG12 adds Bat while its Vampire host remains eligible; its moon
        // condition applies only to mobility, not the subtype or combat icons.
        if result.iter().any(|s| s == "吸血鬼") && self.attachments.iter().any(|a|
            self.printed_as(&a.card, "XG12") && !a.card.face_down && a.host_id == c.id)
            && !result.iter().any(|s| s == "蝙蝠") { result.push("蝙蝠".into()); }
        if self.msjc12_grants_slave(c) && result.iter().any(|s|s=="人类") && !result.iter().any(|s|s=="奴仆") {result.push("奴仆".into());}
        if c.is_character() && !self.players.iter().any(|p|p.assets.iter().any(|a|a.id==c.id)) && !self.sealed_cards.iter().any(|s|s.card.id==c.id) && self.mswm01_grants.iter().any(|f|f.actor==c.owner) && result.iter().any(|s|matches!(s.as_str(),"吸血鬼"|"法师")) && !result.iter().any(|s|s=="阴魂") {result.push("阴魂".into());}
        result
    }
    pub(crate) fn target_subtypes(&self, c: &Card, slot: &TargetSlotSpec) -> Vec<String> {
        if slot.printed_subtype {
            card(&c.definition).subtypes.clone()
        } else {
            self.current_subtypes(c)
        }
    }
    pub(crate) fn add_control(
        &mut self,
        target: &str,
        recipient: usize,
        lifetime: ControlLifetime,
        subtype_change: SubtypeChange,
    ) {
        let Some((_, c)) = self.in_play(target) else {
            return;
        };
        if !self
            .control_baselines
            .iter()
            .any(|b| b.target_instance == target)
        {
            self.control_baselines.push(ControlBaseline {
                target_instance: target.into(),
                controller: c.controller,
            });
        }
        self.control_effects.push(ControlEffect {
            target_instance: target.into(),
            recipient,
            lifetime,
            subtype_change,
        });
        self.settle_controls();
    }
    /// Identity reset ends old targeted effects; synthetic baseline control remains unchanged.
    pub(crate) fn controller_after_reset(&self, target: &str) -> Option<usize> {
        let (_, c) = self.in_play(target)?;
        let baseline = self
            .control_baselines
            .iter()
            .find(|b| b.target_instance == target)
            .map_or(c.controller, |b| b.controller);
        Some(
            if self.players.get(baseline).is_some_and(|p| !p.eliminated) {
                baseline
            } else {
                c.owner
            },
        )
    }
    pub(crate) fn settle_controls(&mut self) {
        let effects = std::mem::take(&mut self.control_effects);
        self.control_effects = effects
            .into_iter()
            .filter(|e| self.control_recipient(e).is_some())
            .collect();
        let mut changed = vec![];
        for baseline in &self.control_baselines {
            let Some((_, c)) = self.in_play(&baseline.target_instance) else {
                continue;
            };
            let fallback = if self
                .players
                .get(baseline.controller)
                .is_some_and(|p| !p.eliminated)
            {
                baseline.controller
            } else {
                c.owner
            };
            let controller = self
                .control_effects
                .iter()
                .rev()
                .filter(|e| e.target_instance == c.id)
                .find_map(|e| self.active_control_recipient(e))
                .unwrap_or(fallback);
            if c.controller != controller {
                changed.push((
                    c.id.clone(),
                    controller,
                    !c.face_down && card(&c.definition).unique,
                ));
            }
        }
        for (id, controller, unique) in changed {
            if let Some(c) = self.board_mut(&id) {
                c.controller = controller;
            }
            if unique
                && !self
                    .effects
                    .iter()
                    .any(|e| matches!(e, Effect::Unique { seat } if *seat == controller))
            {
                self.effects.push_back(Effect::Unique { seat: controller });
            }
        }
        let baselines = std::mem::take(&mut self.control_baselines);
        self.control_baselines = baselines
            .into_iter()
            .filter(|b| {
                self.in_play(&b.target_instance).is_some()
                    && self
                        .control_effects
                        .iter()
                        .any(|e| e.target_instance == b.target_instance)
            })
            .collect();
    }
}
