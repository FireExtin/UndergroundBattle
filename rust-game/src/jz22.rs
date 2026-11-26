//! One closed entry program; no new persistent binding or choice mechanism.
use crate::{
    model::*,
    rules::{self, Op},
};

// Only the two existing exact granted reward programs are runtime exceptions.
// A key string alone never admits a program or changes its original region.
impl Game {
    pub(crate) fn jz22_low_hand_influence(&mut self, frame: &ResolutionFrame) {
        // Same living enemy-team predicate as JZ24, evaluated after responses.
        let qualifying = self.players.iter().any(|p| {
            !p.eliminated && self.team(p.seat) != self.team(frame.actor) && p.hand.len() <= 3
        });
        if qualifying {
            if let Some(r) = self.blue_original_region(frame) {
                self.place_influence(frame.actor, r, 1);
            }
        }
    }
}
