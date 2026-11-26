//! BQ039/WM028 use event-time witnesses and existing declaration/prepare queues.
use crate::{catalog, engine::RuleResult, model::*, rules::*};
use serde::{Deserialize, Serialize};

pub(crate) const CARDS: &[&str] = &["BQ039", "WM028"];
pub(crate) const EYE_WIN: &str = "import20-bq039-battle-win";
pub(crate) const HALL_PREP: &str = "import20-wm028-prepare";

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EyeBattleObservation {
    pub event_id: String,
    pub turn: u32,
    pub region: usize,
    pub region_instance: String,
    pub host: Card,
    pub combat: u32,
    pub winner_team: usize,
}
use crate::rules::same;
pub(crate) fn definition(id: &str) -> Option<Definition> {
    let host = match id {
        "BQ039" => target(Zone::Board, EntityKind::Character, Relation::Any, Range::Anywhere),
        "WM028" => target(Zone::Society, EntityKind::Any, Relation::ControlledByActor, Range::Anywhere),
        _ => return None,
    };
    let mut attach = ability("attach", "结附目标", Timing::Standard, vec![], vec![host.clone()], vec![], None);
    attach.play_only = true;
    let mut abilities = vec![attach];
    if id == "BQ039" {
        abilities.push(ability(EYE_WIN, "赢得宿主参与的战斗：目标敌方玩家弃1", Timing::Fast,
            vec![], vec![target(Zone::Player, EntityKind::Any, Relation::EnemyTeam, Range::Anywhere)],
            vec![Op::BQ039BattleDiscard { observation: None }], Some(Event::BQ039HostBattleWon)));
        abilities.push(crate::import20_contest::hand_ability(id).unwrap());
    } else {
        abilities.push(ability(HALL_PREP, "准备强制触发：持有先手标志则隐秘对抗", Timing::Fast,
            vec![], vec![], vec![Op::WM028Prepare { event_id: None }], Some(Event::Prepare)));
    }
    Some(Definition { abilities, attachment: Some(AttachmentSpec {
        controls_host: false, host_subtype_change: SubtypeChange::None, host,
        host_icons: Icons::default(), host_temporary_icons: None, host_barrier: false,
        host_defense_bonus: 0, host_leaves: HostLeaveDestination::OwnerGraveyard,
    }), ..Definition::default() })
}
pub(crate) fn validate_ability(id: &str, a: &AbilitySpec) -> RuleResult<()> {
    if id == "WM028" && a.event == Some(Event::Prepare) { return crate::jc035::validate_ability(id, a); }
    let mut expected = definition(id).and_then(|d| d.abilities.into_iter().find(|b| b.key == a.key))
        .ok_or("新隐秘附属能力来源或程序无效")?;
    if a.key == EYE_WIN {
        if let [Op::BQ039BattleDiscard { observation }] = a.ops.as_slice() {
            expected.ops = vec![Op::BQ039BattleDiscard { observation: observation.clone() }];
        }
    }
    if same(a, &expected) { Ok(()) } else { Err("新隐秘附属只能保留完整印刷程序".into()) }
}
pub(crate) fn validate_action(id: &str, a: &Action) -> RuleResult<()> {
    if !CARDS.contains(&id) { return Ok(()); }
    let expected = if a.kind == "play" {
        Action { card_id: a.card_id.clone(), ability_id: a.ability_id.clone(), target_id: a.target_id.clone(), ..Action::new("play") }
    } else if id == "BQ039" && a.kind == "activate" && a.ability_id.as_deref() == Some(crate::import20_contest::EYE_HAND) {
        Action { card_id: a.card_id.clone(), ability_id: a.ability_id.clone(), ..Action::new("activate") }
    } else { return Err("附属触发不能改为主动行动".into()); };
    if *a == expected { Ok(()) } else { Err("新隐秘附属行动不可夹带额外目标或费用".into()) }
}

impl Game {
    pub(crate) fn import20_eye_battle_observers(&mut self, team: usize, region: usize) -> Vec<Declaration> {
        let sources = self.attachments.iter().filter(|a| a.card.definition == "BQ039" && !a.card.face_down
            && self.team(a.card.controller) == team && self.attachment_host_valid(a))
            .filter_map(|a| {
                // Exactly the physical set counted by this combat, including
                // either side's host. Inherited icons are not another participant.
                let host = self.regions[region].cards.iter().chain(self.region_attachment_cards(region))
                    .find(|c| c.id == a.host_id && !c.face_down && !c.exhausted
                        && catalog::has_kind(catalog::card(&c.definition), "character")
                        && self.icons(c, region).combat > 0)?;
                Some((self.source_snapshot(&a.card, Some(region)), host.clone(), self.icons(host, region).combat))
            }).collect::<Vec<_>>();
        if sources.is_empty() { return vec![]; }
        let event_id = self.id();
        sources.into_iter().map(|(source, host, combat)| {
            let mut ability = definition("BQ039").unwrap().abilities.remove(1);
            ability.ops = vec![Op::BQ039BattleDiscard { observation: Some(Box::new(EyeBattleObservation {
                event_id: event_id.clone(), turn: self.turn, region,
                region_instance: self.regions[region].card.id.clone(), host, combat, winner_team: team,
            })) }];
            Declaration { actor: source.card.controller, source, ability }
        }).collect()
    }
}
