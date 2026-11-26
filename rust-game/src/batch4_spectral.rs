//! XG11 follows the manual's additive Raid rule. Personal Moon tiers and live
//! JC038 grants are frozen together once at actual face-up reveal entry.
use crate::{engine::RuleResult, model::*, rules::*};
use serde::{Deserialize, Serialize};
pub(crate) const KEY: &str = "batch4-xg11-reveal-raid";
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RevealRaid { pub event_id: String, pub turn: u32, pub secrecy: u32, pub grants: Vec<Card> }
fn amount(o: &RevealRaid) -> u32 { o.secrecy.min(3).saturating_add(o.grants.len() as u32) }
pub(crate) fn definition() -> Definition {
    with_abilities(vec![ability(KEY, "现身：按本方隐秘门槛及实际授予合并袭击", Timing::Fast, vec![], vec![target(Zone::Board, EntityKind::Character, Relation::Any, Range::SourceRegion)], vec![Op::XG11RevealRaid { observation: None }], Some(Event::Reveal))])
}
pub(crate) fn canonical(a: &AbilitySpec) -> Option<AbilitySpec> {
    if a.key != KEY { return None; }
    let mut expected = definition().abilities.remove(0);
    if let [Op::XG11RevealRaid { observation }] = a.ops.as_slice() {
        expected.ops = vec![Op::XG11RevealRaid { observation: observation.clone() }];
        if let Some(o) = observation { expected.label = format!("袭击{}", amount(o)); }
    } Some(expected)
}
pub(crate) fn validate_action(a: &Action) -> RuleResult<()> {
    let expected = match a.kind.as_str() {
        "deploy" | "conceal" => Action { card_id: a.card_id.clone(), region: a.region, ..Action::new(&a.kind) },
        "reveal" => Action { card_id: a.card_id.clone(), ..Action::new("reveal") },
        _ => return Err("阴魂术士只有正常派遣、秘密派遣及现身操作".into()),
    };
    if *a != expected { return Err("阴魂术士不能预选袭击目标或添加额外载荷".into()); } Ok(())
}
pub(crate) fn validate_choice_action(p: &Pending, a: &Action) -> RuleResult<()> {
    if matches!(&p.resolution, ChoiceResolution::Declare { declaration: d, .. } if d.source.card.definition == "XG11")
        && *a != (Action { choice_id: a.choice_id.clone(), selected: a.selected.clone(), ..Action::new("choose") }) { return Err("阴魂术士袭击待选只接受原目标或放弃".into()); } Ok(())
}
impl Game {
    pub(crate) fn xg11_reveal_ability(&mut self, source: &SourceSnapshot) -> Option<AbilitySpec> {
        let c = &source.card; if c.definition != "XG11" || c.face_down { return None; }
        let secrecy = self.players[c.controller].society_zone.secrecy;
        let grants = self.regions.iter().flat_map(|r| &r.cards).filter(|g| g.definition == "JC038" && !g.face_down && g.id != c.id && self.team(g.controller) == self.team(c.controller)).cloned().collect::<Vec<_>>();
        if secrecy == 0 && grants.is_empty() { return None; }
        let o = RevealRaid { event_id: self.id(), turn: self.turn, secrecy, grants };
        let mut a = definition().abilities.remove(0); a.label = format!("袭击{}", amount(&o)); a.ops = vec![Op::XG11RevealRaid { observation: Some(o) }]; Some(a)
    }
    pub(crate) fn xg11_raid_resolve(&mut self, f: &ResolutionFrame) -> RuleResult<()> {
        let [Step { op: Op::XG11RevealRaid { observation: Some(o) }, .. }] = f.steps.as_slice() else { return Err("阴魂术士袭击结算缺少原观察".into()); };
        self.damage([(f.targets[0].id.clone(), amount(o))].into_iter().collect())
    }
}
