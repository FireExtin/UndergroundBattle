//! XG18 shares ordinary character payment/entry; its asset origin is a frozen
//! permission, not an alternative deploy interpreter or client-supplied flag.
use crate::{engine::RuleResult, model::*, rules::*};
use serde::{Deserialize, Serialize};

pub(crate) const KEY: &str = "batch4-xg18-renown-play";
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum PlayedRenown { Printed, Exposure { count: u32 } }
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OmegaAssetPlay {
    pub source: Card,
    pub source_region: usize,
    pub source_region_instance: String,
    pub original_asset: Card,
    pub qualification: PlayedRenown,
    pub turn: u32,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RenownPlay {
    pub event_id: String,
    pub turn: u32,
    pub played: SourceSnapshot,
    pub qualification: PlayedRenown,
}
fn definition_of_renown(id: &str) -> bool { crate::rules::definition(id).traits.renown }
pub(crate) fn definition() -> Definition {
    let mut d = with_abilities(vec![ability(KEY, "强制：打出声望角色，双方秘社各放置暴露1", Timing::Fast,
        vec![], vec![], vec![Op::XG18RenownPlay { observation: None }], Some(Event::XG18RenownPlayed)),
        crate::mobility::ability()]);
    d.traits.public = true; d.modifiers.push(StaticModifier::XG18RenownAssetPlay); d
}
pub(crate) fn validate_action(a: &Action) -> RuleResult<()> {
    let expected = match a.kind.as_str() {
        "deploy" | "conceal" => Action { card_id: a.card_id.clone(), region: a.region, ..Action::new(&a.kind) },
        "reveal" => Action { card_id: a.card_id.clone(), ..Action::new("reveal") },
        _ => return Err("欧米伽小姐只有普通派遣与现身操作".into()),
    };
    if *a != expected { return Err("欧米伽小姐不能附带其他目标、费用或私有载荷".into()); } Ok(())
}
impl Game {
    fn omega_sources(&self) -> impl Iterator<Item = (usize, &Card)> {
        self.regions.iter().enumerate().filter(|(_, r)| !r.vacant).flat_map(|(r, region)| region.cards.iter().map(move |c| (r, c)))
            .filter(|(_, c)| c.definition == "XG18" && !c.face_down && !self.players[c.controller].eliminated)
    }
    fn omega_played_renown(&self, c: &Card) -> Option<PlayedRenown> {
        if !self.has_renown(c) { return None; }
        if definition_of_renown(&c.definition) { return Some(PlayedRenown::Printed); }
        let count = self.society_exposure(c.controller);
        (matches!(c.definition.as_str(), "WM041" | "XG17") && count > 0).then_some(PlayedRenown::Exposure { count })
    }
    pub(crate) fn omega_can_play_assets(&self, actor: usize) -> bool {
        actor < self.players.len() && self.omega_sources().any(|(_, s)| s.controller == actor)
    }
    pub(crate) fn omega_asset_play(&self, actor: usize, c: &Card) -> Option<(Card, PlaySource)> {
        if actor >= self.players.len() || c.owner != actor || c.controller != actor { return None; }
        let (region, source) = self.omega_sources().find(|(_, s)| s.controller == actor)?;
        let mut hand_like = c.clone(); hand_like.face_down = false; hand_like.exhausted = false;
        let qualification = self.omega_played_renown(&hand_like)?;
        let grant = OmegaAssetPlay { source: source.clone(), source_region: region,
            source_region_instance: self.regions[region].card.id.clone(), original_asset: c.clone(), qualification, turn: self.turn };
        Some((hand_like, PlaySource::AssetByXG18(Box::new(grant))))
    }
    pub(crate) fn omega_observe_last_play(&mut self) {
        let Some(f) = self.stack.last().and_then(|item| item.frame.as_ref()) else { return; };
        if f.ability_key != "deploy" { return; }
        let Some(qualification) = self.omega_played_renown(&f.source.card) else { return; };
        let o = RenownPlay { event_id: f.frame_id.clone(), turn: self.turn, played: f.source.clone(), qualification };
        let sources = self.omega_sources().filter(|(_, c)| c.controller == f.actor)
            .map(|(r, c)| self.source_snapshot(c, Some(r))).collect::<Vec<_>>();
        for source in sources {
            let mut a = definition().abilities.remove(0); a.ops = vec![Op::XG18RenownPlay { observation: Some(o.clone()) }];
            self.effects.push_back(Effect::Declare { declaration: Declaration { actor: source.card.controller, source, ability: a } });
        }
    }
    pub(crate) fn omega_forced_declare(&mut self, d: &Declaration) -> RuleResult<bool> {
        if d.ability.event != Some(Event::XG18RenownPlayed) { return Ok(false); }
        if !self.players[d.actor].eliminated {
            let f = self.make_frame(d.actor, d.source.clone(), &d.ability, vec![], vec![], None);
            self.dispatch_frame(f, d.ability.label.clone(), None, ResponsePolicy::Respondable);
        }
        Ok(true)
    }
    pub(crate) fn omega_reject_optional(&self, d: &Declaration) -> RuleResult<()> {
        if d.ability.event == Some(Event::XG18RenownPlayed) { return Err("欧米伽的打出声望奖励是强制触发".into()); } Ok(())
    }
    pub(crate) fn omega_resolve(&mut self, f: &ResolutionFrame) -> RuleResult<()> {
        if f.ability_key != KEY || f.cursor != 1 || !matches!(f.guard, GuardState::Accepted)
            || !matches!(f.steps.as_slice(), [Step { context, op: Op::XG18RenownPlay { .. } }] if *context == f.actor)
            || !f.targets.is_empty() || !f.already_paid.is_empty() || f.chosen_region.is_some() {
            return Err("欧米伽奖励必须经过原响应帧且只能执行一次固定程序".into());
        }
        for seat in 0..self.players.len() { if !self.players[seat].eliminated { self.add_society_markers(seat, 1, 0); } }
        Ok(())
    }
}
