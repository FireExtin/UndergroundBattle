//! Seven complete printed programs.
//! Flow reference: RETORETO/UnderWorldPro @ 0d60c78b68697867697f20f0c171e41445735cc4,
//! Cards/Effects/PlayerCards/JC/JC039_wangzuohuihuiji.cs:23-76 (two activations);
//! Script/Manager/DeckSearchFilter.cs:51-59 (exact printed-cost predicate).
//! Adaptation uses our frozen frames; original card images override the external
//! JC039 missing paid-reveal channel and incomplete unique-card metadata.
//! The other six have templates only in that reference revision. XG010's missing
//! first-action cost 1, CQ008's wrong target-region destination, and BQ059's omitted
//! X <= 5 limit are not copied. The image hashes and printed fields are pinned in
//! data/cards.json via card-specifications.json. Search choices use the existing
//! frame, payment, attachment and preparation queues; no separate execution kernel.
use crate::{
    catalog,
    engine::RuleResult,
    model::*,
    rules::{self, *},
};
use serde::{Deserialize, Serialize};
pub(crate) const CARDS: &[&str] = &["JC039", "JZ23", "JZ28", "XG10", "CQ08", "BQ059", "CQ17"];
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LocalVampireReveal {
    pub event_id: String,
    pub turn: u32,
    pub revealed: SourceSnapshot,
    pub vampire: bool,
}
pub(crate) fn definition(id: &str) -> Option<Definition> {
    let d = match id {
        "JC039" => {
            let mut d = rules::attachment_definition(rules::target(
                Zone::Society,
                EntityKind::Any,
                Relation::ControlledByActor,
                Range::Anywhere,
            ));
            let mut discount = rules::ability(
                "next-bg-jc039-discount",
                "快速行动、横置：本回合下一张蓝牌打出或付费翻面减1",
                Timing::Fast,
                vec![Cost::ExhaustSource],
                vec![],
                vec![Op::CostReductionOnFaceUpOrPaidReveal {
                    filter: CardFilter::PrintedColor("蓝".into()),
                    amount: 1,
                }],
                None,
            );
            discount.activation_only = true;
            let mut target = rules::target(
                Zone::Board,
                EntityKind::Character,
                Relation::ControlledByActor,
                Range::Anywhere,
            );
            target.predicate = Some(TargetPredicate::JC039BlueCharacter);
            let mut hide = rules::ability(
                "next-bg-jc039-hide",
                "快速行动3、横置：目标本方蓝色角色潜伏",
                Timing::Fast,
                vec![Cost::Assets(3), Cost::ExhaustSource],
                vec![target],
                vec![Op::Hide(EntityRef::Target(0))],
                None,
            );
            hide.activation_only = true;
            d.abilities.extend([discount, hide]);
            d
        }
        "JZ23" => rules::with_abilities(vec![rules::ability(
            "next-bg-jz23-reveal",
            "其他本方吸血鬼在原地区现身：可支付1，永久战斗标志，然后目标玩家弃1",
            Timing::Fast,
            vec![],
            vec![rules::target(
                Zone::Player,
                EntityKind::Any,
                Relation::Any,
                Range::Anywhere,
            )],
            vec![
                Op::PayToContinue { assets: 1, loss_control_discount: false },
                Op::JZ23RevealReward { observation: None },
                Op::Discard {
                    player: PlayerRef::Target(0),
                    count: Some(1),
                    redraw: false,
                    optional: false,
                },
            ],
            Some(Event::VampireRevealed),
        )]),
        "JZ28" => rules::with_abilities(vec![
            rules::ability(
                "raid-2",
                "袭击2",
                Timing::Fast,
                vec![],
                vec![rules::target(
                    Zone::Board,
                    EntityKind::Character,
                    Relation::Any,
                    Range::SourceRegion,
                )],
                vec![Op::DamageTarget { slot: 0, amount: 2 }],
                Some(Event::Reveal),
            ),
        ]),
        "BQ059" => {
            let mut d = rules::with_abilities(vec![rules::ability(
                "next-bg-bq059-shield",
                "护盾2：进场强制触发放置两个护盾标志",
                Timing::Fast,
                vec![],
                vec![],
                vec![Op::BQ059EntryShield],
                Some(Event::Enter),
            )]);
            d.traits.public = true;
            d.traits.kill = 4;
            d.traits.guard = 4;
            d
        }
        "CQ17" => {
            let mut d = Definition::default();
            d.traits.public = true;
            d.traits.guard = 1;
            d
        }
        _ => return None,
    };
    Some(d)
}
pub(crate) fn validate_action(id: &str, a: &Action) -> RuleResult<()> {
    if !CARDS.contains(&id) {
        return Ok(());
    }
    let expected = match a.kind.as_str() {
        "deploy" | "conceal" => Action {
            card_id: a.card_id.clone(),
            region: a.region,
            ..Action::new(&a.kind)
        },
        "reveal" => Action {
            card_id: a.card_id.clone(),
            ..Action::new("reveal")
        },
        "play" | "activate" => Action {
            card_id: a.card_id.clone(),
            ability_id: a.ability_id.clone(),
            target_id: if a.kind == "play"
                || id == "XG10"
                || a.ability_id.as_deref() == Some("next-bg-jc039-hide")
            {
                a.target_id.clone()
            } else {
                None
            },
            ..Action::new(&a.kind)
        },
        _ => return Ok(()),
    };
    if *a != expected {
        return Err("蓝灰行动只接受本程序所需的来源、能力和目标字段".into());
    }
    Ok(())
}
impl Game {
    pub(crate) fn cq17_combat_bonus(&self, c: &Card, r: usize) -> u32 {
        if c.face_down
            || catalog::card(&c.definition).kind != "character"
            || catalog::card(&c.definition).color != "灰"
        {
            return 0;
        }
        self.regions
            .get(r)
            .into_iter()
            .flat_map(|r| &r.cards)
            .filter(|s| {
                self.printed_as(s, "CQ17")
                    && !s.face_down
                    && s.id != c.id
                    && s.controller == c.controller
            })
            .count() as u32
    }
    pub(crate) fn next_blue_gray_retreat(&self, c: &Card) -> bool {
        if c.face_down || !c.is_character() {
            return false;
        }
        self.board(&c.id).is_some_and(|(r, _)| {
            self.cq17_combat_bonus(c, r) > 0
                || self.regions[r].cards.iter().any(|s| {
                    self.printed_as(s, "BQ059") && !s.face_down && s.controller == c.controller
                })
        })
    }
    pub(crate) fn observe_jz23_vampire_reveal(&mut self, revealed: &SourceSnapshot) {
        let c = &revealed.card;
        if c.face_down
            || catalog::card(&c.definition).kind != "character"
            || !self.current_subtypes(c).iter().any(|s| s == "吸血鬼")
        {
            return;
        }
        let Some(r) = revealed.region else {
            return;
        };
        let sources = self.regions[r]
            .cards
            .iter()
            .filter(|s| {
                self.printed_as(s, "JZ23")
                    && !s.face_down
                    && s.id != c.id
                    && s.controller == c.controller
            })
            .map(|s| self.source_snapshot(s, Some(r)))
            .collect::<Vec<_>>();
        if sources.is_empty() {
            return;
        }
        let mut frozen = revealed.clone();
        frozen.source_region_instance = Some(self.regions[r].card.id.clone());
        let observation = LocalVampireReveal {
            event_id: self.id(),
            turn: self.turn,
            revealed: frozen,
            vampire: true,
        };
        for source in sources {
            let mut ability = definition("JZ23").unwrap().abilities[0].clone();
            ability.ops[1] = Op::JZ23RevealReward {
                observation: Some(observation.clone()),
            };
            self.effects.push_back(Effect::Declare {
                declaration: Declaration {
                    actor: c.controller,
                    source,
                    ability,
                },
            });
        }
    }
    pub(crate) fn jz23_reward(&mut self, o: &LocalVampireReveal) {
        if let Some(c) = self.board_mut(&o.revealed.card.id).filter(|c| !c.face_down) {
            let placement_before = c.permanent_combat_markers; let placement_id = c.id.clone(); c.permanent_combat_markers = c.permanent_combat_markers.saturating_add(1); self.record_board_marker_write(&placement_id, crate::batch4_markers::MarkerKind::PermanentCombat, placement_before);
        }
    }
    pub(crate) fn next_blue_gray_declare_forced(&mut self, d: &Declaration) -> RuleResult<bool> {
        if d.ability.key != "next-bg-bq059-shield" {
            return Ok(false);
        }
        if !self.players[d.actor].eliminated {
            let f = self.make_frame(d.actor, d.source.clone(), &d.ability, vec![], vec![], None);
            self.dispatch_frame(
                f,
                d.ability.label.clone(),
                None,
                ResponsePolicy::Respondable,
            );
        }
        Ok(true)
    }
}
