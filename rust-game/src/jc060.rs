//! Complete printed JC060. Its continuous grant is derived from live friendly
//! advisers and immutable printed domains, never stored on a recipient.
use crate::{
    catalog::card,
    model::{Card, Game, MagicDomainCount},
    rules::{Definition, MagicIcon, StaticModifier},
};

pub(crate) fn definition() -> Definition {
    Definition {
        modifiers: vec![StaticModifier::JC060FriendlyUnprintedMindAndCombat],
        ..Default::default()
    }
}


impl Game {
    /// Each live face-up adviser contributes one Mind and one permanent Combat
    /// to every currently friendly character with no *printed* domain. Hidden
    /// cards and assets are different card types, even when their print is a
    /// character. Exhaustion does not switch off a continuous ability.
    pub(crate) fn jc060_friendly_sources(&self, c: &Card) -> u32 {
        let printed = card(&c.definition);
        if c.face_down || printed.kind != "character" || printed.magic_icon != MagicIcon::None {
            return 0;
        }
        let Some((_, live)) = self.board(&c.id)
        else {
            return 0;
        };
        if live.face_down || live.definition != c.definition || live.controller != c.controller {
            return 0;
        }
        u32::try_from(
            self.regions
                .iter()
                .flat_map(|r| &r.cards)
                .filter(|source| {
                    !source.face_down
                        && self.printed_as(source, "JC060")
                        && self.team(source.controller) == self.team(live.controller)
                })
                .count(),
        )
        .unwrap_or(u32::MAX)
    }

    /// Current number of magic icons, shared by domain targets and spirit
    /// advantage. A printed domain contributes one; each adviser adds one.
    /// This is intentionally separate from immutable deck/asset filters.
    pub fn current_magic_count(&self, c: &Card) -> u32 {
        if c.face_down || self.domains_suppressed(c) {
            return 0;
        }
        u32::from(card(&c.definition).magic_icon != MagicIcon::None)
            + self.jc060_friendly_sources(c) + u32::from(self.granted_domain(c).is_some())
    }

    pub(crate) fn granted_domain(&self, c: &Card) -> Option<&'static str> {
        crate::plan_continuous::grants(c).iter().find_map(|g| match g {
            crate::effect_plan::Grant::Domain { value, condition } if !c.face_down && !self.text_blanked(c)
                && self.board(&c.id).is_some_and(|(r, _)| self.plan_condition(condition, c.controller, &self.source_snapshot(c, Some(r)), None)) => Some(value.as_str()),
            _ => None,
        })
    }

    pub(crate) fn jc060_current_domains(&self, c: &Card) -> Option<Vec<MagicDomainCount>> {
        if self.domains_suppressed(c) { return Some(vec![]); }
        let count = self.jc060_friendly_sources(c);
        let mut domains = Vec::new();
        if count > 0 { domains.push(MagicDomainCount { magic: "心灵".into(), count }); }
        if let Some(magic) = self.granted_domain(c) {
            let printed = &card(&c.definition).magic;
            if !printed.is_empty() { domains.push(MagicDomainCount { magic: printed.clone(), count: 1 }); }
            domains.push(MagicDomainCount { magic: magic.into(), count: 1 });
        }
        (!domains.is_empty()).then_some(domains)
    }
}
