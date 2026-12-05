use crate::{
    effect_plan::{plans, EncounterPriority},
    model::{Card, ChoiceOption, Game},
    rules::Event,
};

pub(crate) const INDEPENDENT: usize = 4;

impl Game {
    pub(crate) fn draw_district(&mut self, aside: &mut Vec<Card>) -> Option<Card> {
        while !self.world.is_empty() {
            let c = self.world.remove(0);
            if c.owner != INDEPENDENT { return Some(c); }
            aside.push(c);
        }
        None
    }

    pub(crate) fn place_encounters(&mut self, aside: Vec<Card>, last_revealed: Option<usize>) {
        for c in aside {
            let priority = plans()[&c.definition].encounter_priority.as_ref().unwrap();
            let district = self.regions.iter().rposition(|r| !r.vacant && (matches!(priority, EncounterPriority::Last)
                || self.current_subtypes(&r.card).iter().any(|s| s == "城市")));
            if let Some(r) = district.or(last_revealed).or_else(|| self.regions.iter().rposition(|r| !r.vacant)) {
                let c = self.fresh(c);
                self.note(format!("{}进入地区{}，处于独立状态", c.name(), r + 1));
                self.regions[r].cards.push(c.clone());
                self.emit_event(INDEPENDENT, self.source_snapshot(&c, Some(r)), Event::Enter);
            } else {
                self.world.push(c);
            }
        }
    }

    pub(crate) fn recycle_encounter(&mut self, c: &Card) {
        let card = self.make_card(c.copy_original.as_deref().unwrap_or(&c.definition), INDEPENDENT);
        let mut world = std::mem::take(&mut self.world);
        world.push(card);
        self.shuffle(&mut world);
        self.world = world;
    }

    pub(crate) fn before_combat_terror(&mut self, region: usize) {
        let mut sources: Vec<_> = self.region_characters(region)
            .filter(|c| c.controller != INDEPENDENT && !c.face_down && !self.text_blanked(c)
                && self.text_rules(c).abilities.iter().any(|a| a.event == Some(Event::BeforeCombat)))
            .map(|c| self.source_snapshot(c, Some(region))).collect();
        sources.sort_by_key(|s| (self.team(s.card.controller) != self.first_team, s.card.controller));
        for source in sources { self.emit_event(source.card.controller, source, Event::BeforeCombat); }
    }

    pub(crate) fn influence_options(&self, seat: usize, count: usize) -> Vec<ChoiceOption> {
        let team = self.team(seat);
        let mut options = Vec::new();
        for (i, district) in self.regions.iter().enumerate().filter(|(_, r)| !r.vacant) {
            let carriers = std::iter::once((&district.card, district.influence[team])).chain(
                self.attachments.iter().filter(|a| a.host_id == district.card.id)
                    .filter_map(|a| a.card.team_influence.map(|marks| (&a.card, marks[team]))));
            for (carrier, marks) in carriers {
                for n in 0..count.min(marks as usize) {
                    options.push(ChoiceOption { id: format!("{i}:{}#{n}", carrier.id),
                        label: format!("地区{} · {} · 第{}枚势力", i + 1, carrier.name(), n + 1), card: None });
                }
            }
        }
        options
    }

    pub(crate) fn spend_influence(&mut self, seat: usize, ids: &[String]) {
        let team = self.team(seat);
        for id in ids {
            let (r, mark) = id.split_once(':').unwrap();
            let region = r.parse().unwrap();
            let (carrier, _) = mark.rsplit_once('#').unwrap();
            self.take_influence_from(region, team, carrier, 1);
            self.record_influence_removal(region, team, 1);
        }
    }
}
