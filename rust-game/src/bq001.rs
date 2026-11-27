//! BQ001, original image c2c6de0b1d71e37a913c9b2e2c358a0e28702037d6983430bc7bc10a9a1b78a1.
//! The purple +X is the hidden-contest value symbol, not a regional influence icon.
use crate::{catalog, engine::RuleResult, model::*, mystic_contest::MysticShown, rules::*};
use serde::{Deserialize, Serialize};
pub(crate) const ID: &str = "BQ001";
pub(crate) const KEY: &str = "bq001-reveal-star-seal-draw";
pub(crate) const CHOICE: &str = "bq001-star-hand";
const TITLE: &str = "选择本人手中一张星辰领域牌封印在本方秘社上";
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AnchorShownWitness {
    pub sources: Vec<SourceSnapshot>,
    pub anchors: Vec<SealedCard>,
}
pub(crate) fn definition() -> Definition {
    let mut d = with_abilities(vec![ability(
        KEY,
        "现身：封印一张星辰手牌，然后抓一张牌",
        Timing::Fast,
        vec![],
        vec![],
        vec![
            Op::BQ001SealStarHandOnSociety,
            Op::Draw {
                player: PlayerRef::Actor,
                count: 1,
                end: DeckEnd::Top,
            },
        ],
        Some(Event::Reveal),
    )]);
    d.modifiers.push(StaticModifier::BQ001MysticAnchorShown);
    d
}
fn owns(ops: &[Op]) -> bool {
    ops.iter().any(|op| match op {
        Op::BQ001SealStarHandOnSociety => true,
        Op::ForEachLivingPlayer(body) | Op::ForEachLivingPlayerFromActor(body) => owns(body),
        Op::IfTargetExhausted {
            exhausted, ready, ..
        } => owns(std::slice::from_ref(exhausted)) || owns(std::slice::from_ref(ready)),
        _ => false,
    })
}
pub(crate) fn related(a: &AbilitySpec) -> bool {
    a.key.starts_with("bq001-") || owns(&a.ops) || a.modes.iter().any(|m| owns(&m.ops))
}
pub(crate) fn validate_action(id: &str, a: &Action) -> RuleResult<()> {
    if id != ID {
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
        _ => return Err("BQ001只允许普通派遣、暗藏和现身".into()),
    };
    if *a != expected {
        return Err("BQ001角色交易不能夹带额外目标、费用、数量或选择".into());
    }
    Ok(())
}
pub(crate) fn frame_related(f: &ResolutionFrame) -> bool {
    f.source.card.definition == ID
        || f.ability_key.starts_with("bq001-")
        || f.steps.iter().any(|s| owns(std::slice::from_ref(&s.op)))
}
impl Game {
    fn bq001_options(&self, seat: usize) -> Vec<ChoiceOption> {
        self.players
            .get(seat)
            .into_iter()
            .filter(|p| !p.eliminated)
            .flat_map(|p| &p.hand)
            .filter(|c| catalog::card(&c.definition).magic == "星辰")
            .map(|c| self.option(c, seat, None, None))
            .collect()
    }
    pub(crate) fn bq001_start(&mut self, frame: ResolutionFrame) -> RuleResult<()> {
        let seat = frame.actor;
        let options = self.bq001_options(seat);
        // This is an effect choice, not an additional cost or a declared target.
        // An empty matching hand does not discard the following printed draw step.
        if options.is_empty() {
            return self.resolve_frame(frame);
        }
        self.choice(
            seat,
            CHOICE,
            TITLE.into(),
            options,
            1,
            1,
            None,
            ChoiceResolution::Frame {
                frame: Box::new(frame),
                choice: FrameChoice::BQ001StarHand,
            },
        );
        Ok(())
    }
    pub(crate) fn bq001_complete(
        &mut self,
        frame: ResolutionFrame,
        seat: usize,
        a: &Action,
        selected: &[String],
    ) -> RuleResult<()> {
        if seat != frame.actor
            || frame.cursor != 1
            || !matches!(frame.guard, GuardState::Accepted)
            || selected.len() != 1
            || *a
                != (Action {
                    choice_id: a.choice_id.clone(),
                    selected: a.selected.clone(),
                    ..Action::new("choose")
                })
            || !self.bq001_options(seat).iter().any(|o| o.id == selected[0])
        {
            return Err("BQ001只能封印原执行者一张真实星辰手牌".into());
        }
        self.seal_hand_card(seat, &selected[0], &format!("society:p{seat}"))?;
        self.resolve_frame(frame)
    }
    pub(crate) fn bq001_shown_witness(&self, seat: usize) -> Option<AnchorShownWitness> {
        let sources = self
            .regions
            .iter()
            .enumerate()
            .filter(|(_, r)| !r.vacant)
            .flat_map(|(r, region)| {
                region
                    .cards
                    .iter()
                    .filter(move |c| c.definition == ID && !c.face_down && c.controller == seat)
                    .map(move |c| self.source_snapshot(c, Some(r)))
            })
            .collect::<Vec<_>>();
        if sources.is_empty() {
            return None;
        }
        let host = format!("society:p{seat}");
        let anchors = self
            .sealed_cards
            .iter()
            .filter(|s| s.host_id == host && catalog::card(&s.card.definition).name == "精神锚点")
            .cloned()
            .collect();
        Some(AnchorShownWitness { sources, anchors })
    }
    pub(crate) fn bq001_shown_bonus(&self, shown: &MysticShown) -> RuleResult<u32> {
        let Some(w) = &shown.anchor_witness else {
            return Ok(0);
        };
        u32::try_from(w.sources.len())
            .ok()
            .zip(u32::try_from(w.anchors.len()).ok())
            .and_then(|(a, b)| a.checked_mul(b))
            .ok_or_else(|| "BQ001隐秘持续加值溢出".into())
    }
}
