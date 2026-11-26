//! Closed XQ37 entry qualification and same-source current-region influence program.
use crate::model::*;
impl Game {
    pub(crate) fn xq37_entry_influence(&mut self, f: &ResolutionFrame) {
        // Entry qualification was checked when Enter was emitted. At resolution
        // use the same current character, retaining the trigger actor's team.
        // Leaving or hiding creates a different instance; the old ability still resolves.
        if let Some((r, _)) = self
            .board(&f.source.card.id)
            .filter(|(_, c)| !c.face_down && c.definition == "XQ37")
        {
            if self.regions[r].influence[self.team(f.actor)] > 0 {
                self.place_influence(f.actor, r, 1);
            }
        }
    }
}
