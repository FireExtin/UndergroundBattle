use hegemony_server::{
    catalog::{self, DeckEntry},
    deck,
    model::{Action, Card, ChoiceResolution, Effect, Game},
    society::{SocietyDeckConstraint, SocietyDefinition},
};
use std::collections::{BTreeMap, BTreeSet};

pub use hegemony_server::bot::Rng;

pub fn starting_societies() -> Vec<&'static SocietyDefinition> {
    catalog::catalog().societies.iter().filter(|s| s.card.supported
        && !s.deck_constraints.iter().any(|r| matches!(r, SocietyDeckConstraint::NotStartingSociety))).collect()
}

pub fn draft(seed: u64, seat: usize) -> deck::DeckDraft {
    let mut rng = Rng(seed.wrapping_add((seat as u64).wrapping_mul(0xd1342543de82ef95)));
    let societies = starting_societies();
    let society = societies.get(rng.index(societies.len() + 1)).copied();
    draft_for(&mut rng, seat, society, None)
}

pub fn draft_for(rng: &mut Rng, seat: usize, society: Option<&SocietyDefinition>, cheap: Option<usize>) -> deck::DeckDraft {
    let catalog = catalog::catalog();
    let constraint = society.and_then(|s| s.deck_constraints.first());
    let shoggoth = matches!(constraint, Some(SocietyDeckConstraint::Shoggoth));
    let core = if shoggoth {
        let cores: Vec<_> = catalog.cards.iter().filter(|c| c.supported && c.kind == "character" && c.subtitle.as_deref() == Some("修格斯")).collect();
        Some(cores[rng.index(cores.len())])
    } else { None };
    let mut pool: Vec<_> = catalog.cards.iter().filter(|c| {
        deck::is_player_card(c) && !core.is_some_and(|core| core.name == c.name)
            && c.required_society.as_ref().is_none_or(|faction| society.is_some_and(|s| s.card.society == *faction))
            && match constraint {
                Some(SocietyDeckConstraint::ColorOrSubtype { color, subtype }) => c.color == *color || c.subtypes.contains(subtype),
                Some(SocietyDeckConstraint::MinimumSubtitle { .. }) => true,
                _ => constraint.is_none() || society.is_some_and(|s| c.color == s.card.color)
                || (c.color == "中立" && !matches!(constraint, Some(SocietyDeckConstraint::PurpleOnly)))
                || (shoggoth && c.color == "红"),
            }
    }).collect();
    rng.shuffle(&mut pool);
    let mut names = BTreeSet::new();
    pool.retain(|c| names.insert(&c.name));
    let mut copies: Vec<_> = pool.into_iter().flat_map(|c|
        std::iter::repeat_n(c, c.deck_copy_limit.unwrap_or(3).min(3))).collect();
    rng.shuffle(&mut copies);
    let quota = match constraint {
        Some(SocietyDeckConstraint::MinimumSubtitle { subtitle, count }) => {
            copies.sort_by_key(|c| c.subtitle.as_ref() != Some(subtitle));
            *count
        }
        Some(SocietyDeckConstraint::MinimumColor { color, count }) => {
            copies.sort_by_key(|c| c.color != *color);
            *count
        }
        Some(SocietyDeckConstraint::Shoggoth) => {
            copies.sort_by_key(|c| !c.subtypes.iter().any(|t| t == "命令"));
            12
        }
        _ => 0,
    };
    rng.shuffle(&mut copies[quota..]);
    if let Some(target) = cheap {
        // Keep the mandatory cards, then fill the remaining two-cost-or-less slots first.
        let needed = target.saturating_sub(copies[..quota].iter().filter(|c| c.cost <= 2).count());
        copies[quota..].sort_by_key(|c| c.cost > 2);
        copies[quota + needed..].sort_by_key(|c| c.cost <= 2);
    }
    let mut counts = BTreeMap::new();
    for c in copies.iter().take(deck::MINIMUM_CARDS) {
        *counts.entry(c.id.clone()).or_default() += 1;
    }
    deck::DeckDraft {
        id: format!("seat-{seat}"), name: format!("自对弈 P{seat}"), description: String::new(),
        society_id: society.map(|s| s.card.id.clone()), core_card_id: core.map(|c| c.id.clone()),
        cards: counts.into_iter().map(|(card_id, count)| DeckEntry { card_id, count }).collect(),
        rules_version: catalog.rules_version.clone(), card_pool_version: catalog.card_pool_version.clone(),
        engine_version: catalog.engine_version.clone(), updated_at: String::new(),
    }
}

pub fn opening(mode: &str, seed: u64) -> Result<Game, String> {
    let mut g = Game::new_with_deck(format!("{seed:024x}"), "ABCDEF".into(), mode.into(),
        "P0".into(), draft(seed, 0), seed)?;
    for seat in 1..g.capacity() {
        g.join_with_deck(format!("P{seat}"), draft(seed, seat))?;
    }
    for seat in 0..g.capacity() {
        g.apply(seat, Action::new("ready"))?;
    }
    g.apply(0, Action { option: Some("encounters".into()), ..Action::new("start") })?;
    mix_world(&mut g);
    Ok(g)
}

// Preserve opening regions and their entry triggers. Later regions sample the full world pool.
pub fn mix_world(g: &mut Game) {
    let mut world: Vec<_> = catalog::catalog().cards.iter()
        .filter(|c| c.supported && c.kind == "region" && !catalog::has_kind(c, "task")
            && !g.regions.iter().any(|r| r.card.definition == c.id))
        .collect();
    Rng(g.seed).shuffle(&mut world);
    let mut replacements = world.iter();
    g.world = std::mem::take(&mut g.world).into_iter().map(|c|
        if catalog::card(&c.definition).kind == "encounter" { c } else { g.make_card(&replacements.next().unwrap().id, 0) }).collect();
}

pub fn physical(g: &Game, mut visit: impl FnMut(&Card)) {
    for card in g.shown_aside() {
        visit(card);
    }
    for p in &g.players {
        for c in p
            .hand
            .iter()
            .chain(&p.deck)
            .chain(&p.assets)
            .chain(&p.graveyard)
            .chain(&p.score_cards)
            .chain(&p.society_zone.card)
        {
            visit(c);
        }
    }
    for c in &g.world {
        visit(c);
    }
    for r in &g.regions {
        if !r.vacant {
            visit(&r.card);
        }
        for c in &r.cards {
            visit(c);
        }
    }
    for a in &g.attachments {
        visit(&a.card);
    }
    for s in &g.sealed_cards {
        visit(&s.card);
    }
    for c in g.stack.iter().filter_map(|s| s.card.as_ref()) {
        visit(c);
    }
    for z in &g.bq095_headquarters {
        for c in &z.cards {
            visit(c);
        }
    }
    for c in g.core_zones.iter().filter_map(|z| z.card.as_ref()) {
        visit(c);
    }
    for c in g.death_replacements.iter().filter_map(|d| d.card.as_ref()) {
        visit(c);
    }
    for e in g.effects.iter().chain(g.extra_battles.iter().flat_map(|battle| &battle.later)) {
        match e {
            Effect::Bury { card } | Effect::FinishPlayedSpell { card } | Effect::GraveSeal { card } | Effect::FinishRumor { card: Some(card), .. } => visit(card),
            Effect::CoreReturn { departure } => visit(&departure.card),
            _ => {}
        }
    }
    match g.pending.as_ref().map(|p| &p.resolution) {
        Some(ChoiceResolution::GraveSeal { card }) | Some(ChoiceResolution::PaidRumor { card }) => visit(card),
        Some(ChoiceResolution::CoreReturn { departure }) => visit(&departure.card),
        _ => {}
    }
}

pub fn counts(g: &Game) -> ([usize; 5], usize) {
    let mut ordinary = [0; 5];
    let mut generated = 0;
    physical(g, |c| {
        if c.is_generated() {
            generated += 1;
        } else if c.copy_original.as_ref().unwrap_or(&c.definition).starts_with("DQ") {
            ordinary[4] += 1;
        } else {
            ordinary[c.owner] += 1;
        }
    });
    (ordinary, generated)
}
