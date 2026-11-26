//! First serial reference slice. Reuse ordinary payments, target guards and the
//! existing mystic-contest continuation; no second apply or contest kernel.
use crate::{engine::RuleResult, model::*, rules::*};

pub(crate) const CARDS: &[&str] = &["BQ090", "BQ064"];
pub(crate) const DESTROY: &str = "import20-bq090-destroy";
pub(crate) const HAND: &str = "import20-bq090-hand-contest";
pub(crate) const TEST034_HAND:&str="import20-test034-hand-contest";
pub(crate) const EYE_HAND: &str = "import20-bq039-hand-contest";
pub(crate) const SAMPLES: &str = "import20-bq064-take-samples";

pub(crate) fn is_hand_key(key: &str) -> bool { matches!(key, HAND | EYE_HAND | TEST034_HAND | crate::import20_industry::HAND) }
pub(crate) fn hand_ability(id: &str) -> Option<AbilitySpec> {
    let key = match id { "TEST034" => TEST034_HAND, "BQ090" => HAND, "BQ039" => EYE_HAND, "BQ092" => crate::import20_industry::HAND, _ => return None };
    let mut hand = ability(key, "手牌行动：支付2并弃自身，进行隐秘对抗", Timing::Standard,
        vec![Cost::Assets(2), Cost::DiscardSelectedHandCard], vec![],
        vec![Op::MysticContest { actor_bonus: 0 }], None);
    hand.activation_only = true;
    Some(hand)
}

pub(crate) fn definition(id: &str) -> Option<Definition> {
    let abilities = match id {
        "BQ090" => {
            let mut target = target(Zone::Board, EntityKind::Character, Relation::Any, Range::Anywhere);
            target.printed_cost_max = Some(3);
            let mut play = ability(DESTROY, "快速行动：消灭印刷费用不大于3的目标角色",
                Timing::Fast, vec![], vec![target], vec![Op::Destroy(EntityRef::Target(0))], None);
            play.play_only = true;
            vec![play, hand_ability(id).unwrap()]
        }
        "BQ064" => {
            let mut play = ability(SAMPLES, "行动：移除本方秘社所有失控标志，每枚抓一张",
                Timing::Standard, vec![], vec![], vec![Op::BQ064TakeSamples], None);
            play.play_only = true;
            vec![play]
        }
        _ => return None,
    };
    Some(with_abilities(abilities))
}
pub(crate) fn validate_action(id: &str, a: &Action) -> RuleResult<()> {
    if id == "TEST034" {return crate::test034::validate_action(id,a);}
    if id == "BQ092" { return crate::import20_industry::validate_action(id,a); }
    if id == "BQ039" { return crate::import20_observers::validate_action(id, a); }
    if !CARDS.contains(&id) { return Ok(()); }
    let expected = match (id, a.kind.as_str()) {
        ("BQ090", "play") => Action { card_id: a.card_id.clone(), ability_id: a.ability_id.clone(),
            target_id: a.target_id.clone(), ..Action::new("play") },
        ("BQ090", "activate") if a.ability_id.as_deref() == Some(HAND) =>
            Action { card_id: a.card_id.clone(), ability_id: a.ability_id.clone(), ..Action::new("activate") },
        ("BQ064", "play") => Action { card_id: a.card_id.clone(), ability_id: a.ability_id.clone(), ..Action::new("play") },
        _ => return Err("本卡没有该行动程序".into()),
    };
    if *a == expected { Ok(()) } else { Err("本卡行动不可夹带额外目标、费用或选择".into()) }
}

impl Game {
    pub(crate) fn import20_begin_hand(&mut self, actor: usize, a: &Action) -> RuleResult<()> {
        let id = match a.ability_id.as_deref() { Some(TEST034_HAND) => "TEST034", Some(HAND) => "BQ090", Some(EYE_HAND) => "BQ039", Some(crate::import20_industry::HAND) => "BQ092", _ => return Err("非准入神秘学博弈手牌能力".into()) };
        validate_action(id, a)?;
        let player = self.players.get(actor).filter(|p| !p.eliminated).ok_or("手牌行动玩家无效")?;
        let c = player.hand.iter().find(|c| Some(c.id.as_str()) == a.card_id.as_deref()
            && c.definition == id && !c.face_down && c.controller == actor)
            .ok_or("神秘学博弈须弃置本人的原能力手牌")?;
        self.mobility_immutable_identity(c)?;
        let source = self.source_snapshot(c, None);
        let spec = hand_ability(id).unwrap();
        self.check_timing(actor, &spec)?;
        let payment = Action { cost_selected: Some(vec![source.card.id.clone()]), ..a.clone() };
        let paid = self.pay_ability_costs(actor, &source, &spec, &payment)?;
        let frame = self.make_frame(actor, source, &spec, vec![], paid, None);
        self.dispatch_frame(frame, spec.label, None, spec.response_policy);
        Ok(())
    }
    pub(crate) fn import20_take_samples(&mut self, actor: usize) -> RuleResult<()> {
        // This is the existing physical loss-of-control counter, distinct from
        // exposure, secrecy, destruction or temporary influence. Count removals
        // at resolution, not declaration; clearing zero never draws a card.
        let removed = std::mem::take(&mut self.players[actor].society_zone.loss_control);
        self.draw(actor, removed as usize)
    }
}
