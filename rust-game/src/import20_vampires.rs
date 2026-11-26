//! WM025/WM024 adapters. Payments, raid guards, death batches and contests all
//! remain in the existing interpreter. Public admission stays closed.
use crate::{catalog, engine::RuleResult, model::*, mystic_contest::ContestOutcome, rules::*};
use serde::{Deserialize, Serialize};

pub(crate) const CARDS: &[&str] = &["WM025", "WM024"];
pub(crate) const WIN: &str = "import20-wm025-mystic-win";
pub(crate) const RAID: &str = "import20-wm024-reveal-raid";

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AssassinRaid {
    pub event_id: String,
    pub turn: u32,
    // Additive granted raids are observed at reveal. The printed X itself is
    // the enemy exposure count when this damage effect resolves.
    pub grants: Vec<Card>,
}
use crate::rules::same;
pub(crate) fn definition(id: &str) -> Option<Definition> {
    Some(with_abilities(vec![match id {
        "WM025" => ability(WIN, "赢得隐秘对抗：各有本方吸血鬼的地区放置势力1", Timing::Fast,
            vec![], vec![], vec![Op::WM025MysticInfluence { contest_id: None }], Some(Event::MysticContestWon)),
        "WM024" => ability(RAID, "袭击X：按结算时敌方暴露；杀死声望角色则抓1", Timing::Fast,
            vec![], vec![target(Zone::Board, EntityKind::Character, Relation::Any, Range::SourceRegion)],
            vec![Op::WM024RevealRaid { observation: None }], Some(Event::Reveal)),
        _ => return None,
    }]))
}
pub(crate) fn owns(ops: &[Op]) -> bool {
    ops.iter().any(|op| match op {
        Op::WM025MysticInfluence { .. } | Op::WM024RevealRaid { .. } => true,
        Op::ForEachLivingPlayer(body) | Op::ForEachLivingPlayerFromActor(body) => owns(body),
        Op::IfTargetExhausted { exhausted, ready, .. } =>
            owns(std::slice::from_ref(exhausted)) || owns(std::slice::from_ref(ready)),
        _ => false,
    })
}
pub(crate) fn related(a: &AbilitySpec) -> bool {
    matches!(a.key.as_str(), WIN | RAID) || owns(&a.ops) || a.modes.iter().any(|m| owns(&m.ops))
}
fn canonical(id: &str, a: &AbilitySpec) -> Option<AbilitySpec> {
    let mut expected = definition(id)?.abilities.remove(0);
    match (id, a.ops.as_slice()) {
        ("WM025", [Op::WM025MysticInfluence { contest_id }]) =>
            expected.ops = vec![Op::WM025MysticInfluence { contest_id: contest_id.clone() }],
        ("WM024", [Op::WM024RevealRaid { observation }]) =>
            expected.ops = vec![Op::WM024RevealRaid { observation: observation.clone() }],
        _ => return None,
    }
    Some(expected)
}
pub(crate) fn validate_ability(id: &str, a: &AbilitySpec) -> RuleResult<()> {
    if canonical(id, a).is_none_or(|b| !same(a, &b)) {
        return Err("吸血鬼新卡须保留完整原卡触发、目标与程序".into());
    }
    Ok(())
}
pub(crate) fn validate_action(a: &Action) -> RuleResult<()> {
    let expected = match a.kind.as_str() {
        "deploy" | "conceal" => Action { card_id: a.card_id.clone(), region: a.region, ..Action::new(&a.kind) },
        "reveal" => Action { card_id: a.card_id.clone(), ..Action::new("reveal") },
        _ => return Err("本卡只有普通派遣、秘密派遣与现身操作".into()),
    };
    if *a != expected { return Err("本卡不可提前指定触发目标或夹带费用、选择载荷".into()); }
    Ok(())
}
pub(crate) fn validate_choice_action(p: &Pending, a: &Action) -> RuleResult<()> {
    if matches!(&p.resolution, ChoiceResolution::Declare { declaration: d, .. }
        if CARDS.contains(&d.source.card.definition.as_str()) || related(&d.ability))
        && *a != (Action { choice_id: a.choice_id.clone(), selected: a.selected.clone(), ..Action::new("choose") }) {
        return Err("吸血鬼触发待选只接受当前原选项或放弃".into());
    }
    Ok(())
}
impl Game {
    pub(crate) fn wm025_barrier(&self, c: &Card) -> bool {
        c.definition == "WM025" && self.players[c.controller].society_zone.secrecy > 0
    }
    pub(crate) fn wm025_reveal_reduction(&self, actor: usize, c: &Card) -> u32 {
        let mut revealed = c.clone(); revealed.face_down = false;
        if c.controller != actor || catalog::card(&c.definition).kind != "character"
            || !self.current_subtypes(&revealed).iter().any(|s| s == "吸血鬼") { return 0; }
        let sources = self.in_play_cards().into_iter().filter(|(r, source)| r.is_some()
            && source.definition == "WM025" && !source.face_down && source.controller == actor
            && !self.players[actor].eliminated).count() as u32;
        self.players[actor].society_zone.secrecy.saturating_mul(sources)
    }
    pub(crate) fn wm024_enemy_exposure(&self, actor: usize) -> u32 {
        self.players.iter().filter(|p| !p.eliminated && self.team(p.seat) != self.team(actor))
            .fold(0u32, |sum, p| sum.saturating_add(p.society_zone.exposure))
    }
    pub(crate) fn wm024_cost_reduction(&self, actor: usize, c: &Card) -> u32 {
        if c.definition == "WM024" { self.wm024_enemy_exposure(actor).saturating_mul(2) } else { 0 }
    }
    pub(crate) fn wm025_observe_win(&mut self, o: &ContestOutcome) {
        let Some(team) = o.winner_team else { return; };
        let sources = self.in_play_cards().into_iter().filter(|(r, c)| r.is_some() && c.definition == "WM025"
            && !c.face_down && !self.players[c.controller].eliminated
            && self.team(c.controller) == team && o.participants.contains(&c.controller))
            .map(|(r, c)| self.source_snapshot(c, r)).collect::<Vec<_>>();
        for source in sources {
            let mut a = definition("WM025").unwrap().abilities.remove(0);
            a.ops = vec![Op::WM025MysticInfluence { contest_id: Some(o.contest_id.clone()) }];
            self.effects.push_back(Effect::Declare { declaration: Declaration { actor: source.card.controller, source, ability: a } });
        }
    }
    pub(crate) fn wm025_influence(&mut self, actor: usize) {
        let regions = (0..self.regions.len()).filter(|r| self.region_live(*r)
            && self.region_characters(*r).any(|c| c.controller == actor && !c.face_down
                && self.current_subtypes(c).iter().any(|s| s == "吸血鬼"))).collect::<Vec<_>>();
        for region in regions { self.place_influence(actor, region, 1); }
    }
    pub(crate) fn wm024_reveal_ability(&mut self, source: &SourceSnapshot) -> AbilitySpec {
        let grants = self.regions.iter().flat_map(|r| &r.cards).filter(|c| c.definition == "JC038"
            && !c.face_down && c.id != source.card.id && self.team(c.controller) == self.team(source.card.controller))
            .cloned().collect();
        let observation = AssassinRaid { event_id: self.id(), turn: self.turn, grants };
        let mut a = definition("WM024").unwrap().abilities.remove(0);
        a.ops = vec![Op::WM024RevealRaid { observation: Some(observation) }]; a
    }
    pub(crate) fn wm024_raid_resolve(&mut self, f: &ResolutionFrame) -> RuleResult<()> {
        let [Step { op: Op::WM024RevealRaid { observation: Some(o) }, .. }] = f.steps.as_slice()
            else { return Err("杀手袭击缺少原现身观察".into()); };
        let amount = self.wm024_enemy_exposure(f.actor).saturating_add(o.grants.len() as u32);
        let deaths = self.damage_with_receipts([(f.targets[0].id.clone(), amount)].into())?;
        if deaths.iter().any(|d| d.was_renown) { self.draw(f.actor, 1)?; }
        Ok(())
    }
}
