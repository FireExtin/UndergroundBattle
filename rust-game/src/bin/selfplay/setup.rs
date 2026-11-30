use hegemony_server::{
    catalog::{self, DeckEntry},
    deck,
    model::{Action, Card, ChoiceOption, ChoiceResolution, Effect, Game},
};
use std::collections::BTreeSet;

// SplitMix64 keeps the driver's draws independent of the kernel's PRNG.
pub struct Rng(pub u64);

impl Rng {
    pub fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e3779b97f4a7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d049bb133111eb);
        z ^ (z >> 31)
    }
    pub fn index(&mut self, len: usize) -> usize {
        (self.next() % len as u64) as usize
    }
    pub fn shuffle<T>(&mut self, values: &mut [T]) {
        for i in (1..values.len()).rev() {
            values.swap(i, self.index(i + 1));
        }
    }
}

pub fn opening(mode: &str, seed: u64) -> Result<Game, String> {
    let mut g = Game::new(
        format!("{seed:024x}"),
        "ABCDEF".into(),
        mode.into(),
        "P0".into(),
        "hunters".into(),
        seed,
    )?;
    for seat in 1..g.capacity() {
        g.join(format!("P{seat}"), "hunters".into())?;
    }
    for seat in 0..g.capacity() {
        g.apply(seat, Action::new("ready"))?;
    }
    g.apply(0, Action::new("start"))?;
    deal(&mut g);
    Ok(g)
}

// The HTTP lobby admits public decks. Install the private fixture at the first
// mulligan, after public admission and before a player has acted on a hand.
pub fn deal(g: &mut Game) {
    let mut rng = Rng(g.seed);
    let catalog = catalog::catalog();
    let mut pool = vec![];
    for c in &catalog.cards {
        if (matches!(c.kind.as_str(), "character" | "spell" | "attachment") || catalog::has_kind(c, "task"))
            && !c.id.starts_with("TK")
            && !c.id.starts_with("ZH")
        {
            let weight = if !c.supported && matches!(c.color.as_str(), "紫" | "中立") {
                9
            } else {
                1
            };
            pool.extend(std::iter::repeat_n(c, weight));
        }
    }
    for seat in 0..g.players.len() {
        rng.shuffle(&mut pool);
        let mut names = BTreeSet::new();
        let mut prints: Vec<_> = pool
            .iter()
            .copied()
            .filter(|c| names.insert(&c.name))
            .take(deck::MINIMUM_CARDS)
            .collect();
        let mut entries = prints
            .iter()
            .map(|c| DeckEntry {
                card_id: c.id.clone(),
                count: 1,
            })
            .collect::<Vec<_>>();
        entries.sort_by(|a, b| a.card_id.cmp(&b.card_id));
        rng.shuffle(&mut prints);
        let mut cards: Vec<_> = prints.iter().map(|c| g.make_card(&c.id, seat)).collect();
        let p = &mut g.players[seat];
        p.deck = cards.split_off(p.hand.len());
        p.hand = cards;
        p.deck_id = "custom".into();
        let draft = p.deck_snapshot.as_mut().unwrap();
        draft.id = format!("seat-{seat}");
        draft.name = format!("自对弈 P{seat}");
        draft.description.clear();
        draft.cards = entries;
    }
    let mut world: Vec<_> = catalog
        .cards
        .iter()
        .filter(|c| c.kind == "region" && !catalog::has_kind(c, "task"))
        .collect();
    rng.shuffle(&mut world);
    let regions = g.regions.len();
    let mut cards: Vec<_> = world[..regions + g.world.len()]
        .iter()
        .map(|c| g.make_card(&c.id, 0))
        .collect();
    g.world = cards.split_off(regions);
    for (r, c) in g.regions.iter_mut().zip(cards) {
        r.card = c;
    }
    let seat = g.pending.as_ref().unwrap().seat;
    let options = g
        .view(seat)
        .hand
        .into_iter()
        .map(|c| ChoiceOption {
            id: c.instance_id.clone(),
            label: c.name.clone(),
            card: Some(c),
        })
        .collect();
    g.pending.as_mut().unwrap().choice.options = options;
}

pub fn physical(g: &Game, mut visit: impl FnMut(&Card)) {
    for card in g.shown_aside() {
        visit(card);
    }
    for effect in &g.effects {
        if let Effect::FinishRumor { card: Some(card), .. } = effect {
            visit(card);
        }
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
    for e in &g.effects {
        if let Effect::Bury { card } | Effect::GraveSeal { card } = e {
            visit(card);
        }
    }
    if let Some(ChoiceResolution::GraveSeal { card }) = g.pending.as_ref().map(|p| &p.resolution) {
        visit(card);
    }
}

pub fn counts(g: &Game) -> ([usize; 5], usize) {
    let mut ordinary = [0; 5];
    let mut generated = 0;
    physical(g, |c| {
        if c.generated.is_some() {
            generated += 1;
        } else if c.definition.starts_with("DQ") {
            ordinary[4] += 1;
        } else {
            ordinary[c.owner] += 1;
        }
    });
    (ordinary, generated)
}
