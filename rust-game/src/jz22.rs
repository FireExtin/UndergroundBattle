//! One closed entry program; no new persistent binding or choice mechanism.
use crate::{
    model::*,
    rules::{self, Op},
};

// Only the two existing exact granted reward programs are runtime exceptions.
// A key string alone never admits a program or changes its original region.
pub(crate) fn runtime_ability_is_admitted(a: &rules::AbilitySpec) -> bool {
    let [Op::PlaceInfluence {
        region_instance,
        amount: 1,
    }] = a.ops.as_slice()
    else {
        return false;
    };
    if region_instance.is_empty() {
        return false;
    }
    let expected = match a.key.as_str() {
        "renown" => crate::renown::renown_ability(region_instance),
        "jc089-combat-glory" => rules::jc089_combat_glory_ability(region_instance),
        _ => return false,
    };
    serde_json::to_value(a).unwrap() == serde_json::to_value(expected).unwrap()
}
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
