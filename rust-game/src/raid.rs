//! JC038's additive, event-time raid grant reuses the reveal/target/response flow.
use crate::{catalog, engine::RuleResult, model::*, rules::{self, *}};
fn ability(grants: Vec<Card>, printed: u32) -> AbilitySpec {
    rules::ability("jc038-granted-raid", &format!("袭击{}", printed + grants.len() as u32), Timing::Fast, vec![],
        vec![rules::target(Zone::Board, EntityKind::Character, Relation::Any, Range::SourceRegion)],
        vec![Op::JC038GrantedRaid { grants }], Some(Event::Reveal))
}
fn printed_amount(c: &Card) -> u32 {
    if c.text_was_blank { return 0; }
    rules::definition(&c.definition).abilities.iter().filter(|a| a.event == Some(Event::Reveal) && a.key.starts_with("raid-"))
        .filter_map(|a| match a.ops.as_slice() { [Op::DamageTarget { slot: 0, amount }] => Some(*amount), _ => None }).sum()
}
impl Game {
    pub(crate) fn jc038_raid_sources<'a>(&'a self, c: &'a Card) -> impl Iterator<Item = &'a Card> {
        self.regions.iter().flat_map(|r| &r.cards).filter(move |g| self.printed_as(g, "JC038")
            && !g.face_down && g.id != c.id && self.team(g.controller) == self.team(c.controller))
    }
    pub(crate) fn emit_jc038_raid(&mut self, source: &SourceSnapshot) -> bool {
        let c = &source.card;
        if !c.text_was_blank && matches!(c.definition.as_str(), "XG11" | "WM024") { return false; }
        if c.face_down || catalog::card(&c.definition).kind != "character" || catalog::card(&c.definition).society != "王座会" { return false; }
        let grants = self.jc038_raid_sources(c).cloned().collect::<Vec<_>>();
        if grants.is_empty() { return false; }
        let mut source = source.clone();
        source.source_region_instance = source.region.map(|r| self.regions[r].card.id.clone());
        self.effects.push_back(Effect::Declare { declaration: Declaration { actor: c.controller, source,
            ability: ability(grants, printed_amount(c)) } });
        true
    }
    pub(crate) fn jc038_raid_resolve(&mut self, f: &ResolutionFrame, grants: &[Card]) -> RuleResult<()> {
        let n = printed_amount(&f.source.card).saturating_add(grants.len() as u32);
        self.damage([(f.targets[0].id.clone(), n)].into_iter().collect())
    }
}
