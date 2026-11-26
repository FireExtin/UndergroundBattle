//! Complete XQ23: a paid, responsive asset return followed by the original
//! clerk becoming an exhausted asset. Shared zone cleanup owns both resets.
use crate::{engine::RuleResult, model::*, rules::{self, *}};

pub(crate) const KEY: &str = "xq23-return-asset-become-asset";
pub(crate) fn definition() -> Definition {
    let mut target = rules::target(Zone::AttachmentOrAsset, EntityKind::Any, Relation::ControlledByActor, Range::Anywhere);
    target.predicate = Some(TargetPredicate::XQ23ActorAsset);
    let mut action = rules::ability(KEY, "快速行动2，横置：退回本方资产，然后自身横置成为资产", Timing::Fast,
        vec![Cost::Assets(2), Cost::ExhaustSource], vec![target], vec![Op::XQ23ReturnAssetThenBecomeAsset], None);
    action.activation_only = true;
    let mut d = rules::with_abilities(vec![action]);
    d.traits.public = true;
    d.traits.retreat = true;
    d
}
pub(crate) fn validate_character_action(id: &str, a: &Action) -> RuleResult<()> {
    if id == "XQ23" && *a != (Action { card_id: a.card_id.clone(), region: a.region, ..Action::new(&a.kind) }) {
        return Err("XQ23派遣或现身不接受额外目标、选项或费用声明".into());
    }
    Ok(())
}
impl Game {
    pub(crate) fn xq23_return_and_become_asset(&mut self, f: &ResolutionFrame) -> RuleResult<()> {
        let target = &f.targets[0].id;
        let i = self.players[f.actor].assets.iter().position(|c| c.id == *target).ok_or("XQ23本方原资产已失效")?;
        let asset = self.players[f.actor].assets.remove(i);
        let owner = asset.owner;
        let asset = self.reset_zone_card(asset);
        self.players[owner].hand.push(asset);
        self.note("谨慎的办事员：原资产移回其拥有者手中".into());
        // The bound target must survive, but the paid ability is independent of
        // its source. Only the still-live original source can perform part two.
        if self.board(&f.source.card.id).is_some_and(|(_, c)| c.definition == "XQ23" && !c.face_down) {
            let (_, clerk) = self.leave_board(&f.source.card.id).unwrap();
            let mut clerk = self.reset_zone_card(clerk);
            clerk.controller = f.actor;
            clerk.exhausted = true;
            self.players[f.actor].assets.push(clerk);
            self.note("谨慎的办事员横置成为行动者的资产".into());
        }
        Ok(())
    }
}
