//! Hegemony physical PDF19 / printed18: a face-up Chaos character enters a
//! random live region. Movement is not entry into play and does not reroll.
use crate::{model::*, rules};

impl Game {
    pub(crate) fn wm031_chaos(&self,c:&Card)->bool {c.definition==crate::wm031::ID && self.society_exposure(c.controller)>0}
    pub(crate) fn enters_with_chaos(&self, c: &Card) -> bool {
        rules::definition(&c.definition).traits.chaos || self.wm031_chaos(c) || self.msbq02_chaos(c)
    }
    pub(crate) fn chaos_regions(&self) -> impl Iterator<Item = usize> + '_ {
        (0..self.regions.len()).filter(|&r| self.region_live(r) && !self.has_martial_law(r))
    }
    pub(crate) fn chaos_region(&mut self) -> Option<usize> {
        let regions: Vec<_> = self.chaos_regions().collect();
        if regions.is_empty() { return None; }
        Some(regions[self.random_below(regions.len())])
    }
    pub(crate) fn route_chaos_entry(&mut self, id: &str) -> bool {
        let Some((from, c)) = self.board(id) else { return true; };
        if c.face_down || !self.enters_with_chaos(c) { return true; }
        let Some(region) = self.chaos_region() else {
            let (_, card) = self.remove_board(id).unwrap();
            self.effects.push_front(Effect::Bury { card });
            return false;
        };
        if from != region {
            let (_, c) = self.remove_board(id).unwrap();
            self.regions[region].cards.push(c);
        }
        self.note(format!("混乱进场：随机地区{}", region + 1));
        true
    }
}
