use crate::{effect_plan::SeatAction, rules::*};

pub(crate) const ID: &str = "LC04";
pub(crate) const KEY: &str = "lc04-entry-tribute";

pub(crate) fn definition() -> Definition {
    let discard = Op::Discard { player: PlayerRef::Context, count: Some(1), redraw: false, optional: false };
    let mut ops = vec![Op::ForEachLivingPlayer(vec![discard])];
    for action in [SeatAction::SacrificeCharacter, SeatAction::SacrificeAttachment,
                   SeatAction::SacrificeHidden, SeatAction::SacrificeAsset] {
        ops.push(Op::ForEachLivingPlayer(vec![Op::SeatAction { action, grave_target: None }]));
    }
    let mut d = with_abilities(vec![ability(KEY, "进场强制：每位玩家弃一手牌，然后依次牺牲角色、附属、暗藏者、资产",
        Timing::Fast, vec![], vec![], ops, Some(Event::Enter))]);
    d.traits.chaos = true;
    d
}
