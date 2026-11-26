//! Closed, printed programs for the current twenty-card release batch.
//! Printed facts remain disabled in deck construction until their entire card is ready.
use crate::{catalog, engine::RuleResult, model::*, rules::{self, *}};
use std::collections::BTreeMap;
use serde::{Serialize, Deserialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AttachmentEntryObservation {
    pub event_id: String,
    pub attachment: Attachment,
}

pub(crate) const IMPLEMENTING: &[&str] = &["JZ33", "JZ37", "JC043", "BQ054", "JC048", "WM034", "BQ091", "JC068", "BQ094", "JZ52", "BQ080", "JZ57", "JC033", "JC038", "CQ16", "JC034", "JC040", "JC067", "JC065", "JZ29"];
use crate::rules::same;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::unit_support::*;

    #[test]
    fn jz33_face_up_reduction_still_requires_loyalty_and_never_reduces_reveal() {
        let mut g = game();
        let id = held(&mut g, "JZ33", 0);
        g.destroy_all_regions();
        let c = g.players[0].hand[0].clone();
        assert_eq!(g.effective_cost(0, &c), 0);
        assert_eq!(g.paid_reveal_cost(0, &c), 6);
        let action = Action { card_id: Some(id), region: Some(0), ..Action::new("deploy") };
        reject(&mut g, 0, action.clone());
        fund(&mut g, 0, "JC047", 1);
        act(&mut g, 0, action);
        assert_eq!(resources(&g, 0), 1);
        let mut bad = g.clone();
        bad.stack[0].frame.as_mut().unwrap().steps.push(Step { context: 0, op: Op::JZ37DestroyWorld });
    }

    #[test]
    fn jz33_forced_entry_hits_only_face_up_characters_in_destroyed_regions() {
        let mut g = game();
        g.regions[0].destroyed = true;
        let victim = field(&mut g, "JC125", 1);
        let hidden = field(&mut g, "JC125", 2);
        g.board_mut(&hidden).unwrap().face_down = true;
        let safe = g.make_card("JC125", 1);
        let safe_id = safe.id.clone();
        g.regions[1].cards.push(safe);
        fund(&mut g, 0, "JC047", 4);
        let id = held(&mut g, "JZ33", 0);
        play_card(&mut g, 0, &id);
        for _ in 0..12 {
            if g.stack.last().is_some_and(|s| s.frame.as_ref().unwrap().ability_key == "batch20-jz33-scorch") { break; }
            assert!(g.pending.is_none(), "mandatory entry has no optional acceptance");
            pass(&mut g);
        }
        assert_eq!(g.stack.last().unwrap().frame.as_ref().unwrap().ability_key, "batch20-jz33-scorch");
        restore(&mut g);
        top(&mut g);
        assert!(g.board(&victim).is_none());
        assert!(g.board(&hidden).is_some());
        assert_eq!(g.board(&safe_id).unwrap().1.damage, 0);
        let demon = g.regions[0].cards.iter().find(|c| c.definition == "JZ33").unwrap();
        assert_eq!(demon.damage, 1);
    }

    #[test]
    fn jz37_destroys_all_entities_together_but_preserves_assets_and_region_identity() {
        let mut g = game();
        let ids = g.regions.iter().map(|r| r.card.id.clone()).collect::<Vec<_>>();
        let host = field(&mut g, "JC125", 0);
        let hidden = field(&mut g, "JC125", 1);
        g.board_mut(&hidden).unwrap().face_down = true;
        let attachment = g.make_card("BQ022", 1);
        g.attachments.push(Attachment { card: attachment, host_id: host });
        let region_attachment = g.make_card("JC090", 0);
        g.attachments.push(Attachment { card: region_attachment, host_id: ids[0].clone() });
        fund(&mut g, 0, "JC047", 9);
        let id = held(&mut g, "JZ37", 0);
        act(&mut g, 0, Action { card_id: Some(id), ..Action::new("play") });
        while !g.stack.is_empty() { pass(&mut g); }
        assert!(g.regions.iter().all(|r| r.cards.is_empty() && r.destroyed && !r.vacant));
        assert!(g.attachments.is_empty());
        assert_eq!(g.players[0].assets.len(), 9);
        assert_eq!(g.regions.iter().map(|r| r.card.id.clone()).collect::<Vec<_>>(), ids);
        // The destroyed observer still saw its owner's one public character;
        // the hidden opponent did not create a second death event.
        assert!(g.pending.as_ref().is_some_and(|p| matches!(&p.resolution,
            ChoiceResolution::Declare { declaration, .. } if declaration.source.card.definition == "JC090")));
        choose(&mut g, vec!["accept".into()]);
        top(&mut g);
        assert_eq!(g.regions[0].influence, [1, 0]);
        restore(&mut g);
    }
}
fn owns(ops: &[Op]) -> bool {
    ops.iter().any(|op| match op {
        Op::JZ33ScorchDestroyedRegions | Op::JZ37DestroyWorld | Op::BQ054LockTarget | Op::JC043DestroyAttachment
            | Op::Batch20Prepare { .. } | Op::WM034AddOneTime | Op::WM034DestroyOtherCharacters
            | Op::BQ080HideForAttachment { .. } | Op::JZ57MillAndOptionalDraw
            | Op::Batch20SearchEntry | Op::CQ16LockLocalCharacter
            | Op::JC034CombatDiscard { .. } | Op::JC040RepressDiscard { .. }
            | Op::JC065SacrificeHidden | Op::JC065RepressOne | Op::JZ29ReturnOnVampireReveal { .. } => true,
        Op::ForEachLivingPlayer(body) | Op::ForEachLivingPlayerFromActor(body) => owns(body),
        Op::IfTargetExhausted { exhausted, ready, .. } =>
            owns(std::slice::from_ref(exhausted)) || owns(std::slice::from_ref(ready)),
        _ => false,
    })
}
pub(crate) fn owned_ability(a: &AbilitySpec) -> bool {
    a.key.starts_with("batch20-") || owns(&a.ops) || a.modes.iter().any(|m| owns(&m.ops))
        || a.costs.iter().any(|c| matches!(c, Cost::RemoveOneTimeFromSource | Cost::SacrificeControlledSubtype(_)))
}
pub(crate) fn definition(id: &str) -> Option<Definition> {
    if id == "JC065" {
        let mut a = rules::ability("batch20-jc065-interrogate", "快速行动：目标对手牺牲当地暗藏者，独立目标玩家遏制1", Timing::Fast, vec![],
            vec![rules::target(Zone::Region, EntityKind::Any, Relation::Any, Range::Anywhere),
                 rules::target(Zone::Player, EntityKind::Any, Relation::EnemyTeam, Range::Anywhere),
                 rules::target(Zone::Player, EntityKind::Any, Relation::Any, Range::Anywhere)],
            vec![Op::JC065SacrificeHidden, Op::JC065RepressOne], None);
        a.play_only = true; return Some(rules::with_abilities(vec![a]));
    }
    if id == "JZ29" {
        let mut d = rules::attachment_definition(rules::target(Zone::Society, EntityKind::Any, Relation::ControlledByActor, Range::Anywhere));
        d.abilities.push(rules::ability("batch20-jz29-discard", "进场触发：目标玩家弃1", Timing::Fast, vec![],
            vec![rules::target(Zone::Player, EntityKind::Any, Relation::Any, Range::Anywhere)],
            vec![Op::Discard { player: PlayerRef::Target(0), count: Some(1), redraw: false, optional: false }], Some(Event::Enter)));
        d.abilities.push(rules::ability("batch20-jz29-return", "本方吸血鬼现身：可以将锐齿颈环移回拥有者手中", Timing::Fast, vec![], vec![],
            vec![Op::JZ29ReturnOnVampireReveal { observation: None }], Some(Event::VampireRevealed)));
        return Some(d);
    }
    if id == "JC067" { let mut d = Definition::default(); d.traits.public = true; d.traits.renown = true; return Some(d); }
    if id == "JC034" {
        let mut d = rules::attachment_definition(rules::target(Zone::Society, EntityKind::Any, Relation::ControlledByActor, Range::Anywhere));
        d.abilities.push(rules::ability("batch20-jc034-combat", "本方吸血鬼参与并赢战斗：目标对手弃1", Timing::Fast,
            vec![], vec![rules::target(Zone::Player, EntityKind::Any, Relation::EnemyTeam, Range::Anywhere)],
            vec![Op::JC034CombatDiscard { observation: None }], Some(Event::VampireCombatWon)));
        return Some(d);
    }
    if id == "JC040" {
        return Some(rules::with_abilities(vec![rules::ability("batch20-jc040-repress", "敌方一次弃牌：遏制相同数量", Timing::Fast,
            vec![], vec![rules::target(Zone::Player, EntityKind::Any, Relation::Any, Range::Anywhere)],
            vec![Op::JC040RepressDiscard { observation: None }], Some(Event::DiscardObserved))]));
    }
    if id == "JC033" {
        let mut d = rules::attachment_definition(rules::target(Zone::Society, EntityKind::Any, Relation::ControlledByActor, Range::Anywhere));
        let mut a = rules::ability("batch20-jc033-search", "行动1、牺牲：检索吸血鬼角色，展示后暗藏于目标地区并洗牌", Timing::Standard,
            vec![Cost::Assets(1), Cost::SacrificeSource], vec![rules::target(Zone::Region, EntityKind::Any, Relation::Any, Range::Anywhere)],
            vec![Op::Batch20SearchEntry], None);
        a.activation_only = true; d.abilities.push(a); return Some(d);
    }
    if id == "CQ16" {
        let mut a = rules::ability("batch20-cq16-search", "快速行动1、横置：检索印刷费用1的士兵角色置入原地区并洗牌", Timing::Fast,
            vec![Cost::Assets(1), Cost::ExhaustSource], vec![], vec![Op::Batch20SearchEntry], None);
        a.activation_only = true;
        let mut d = rules::with_abilities(vec![rules::ability("batch20-cq16-lock", "进场触发：在原地区目标角色上放置一个锁定标志", Timing::Fast,
            vec![], vec![rules::target(Zone::Board, EntityKind::Character, Relation::Any, Range::SourceRegion)],
            vec![Op::CQ16LockLocalCharacter], Some(Event::Enter)), a]);
        d.traits.public = true; return Some(d);
    }
    if id == "JC038" {
        let mut a = rules::ability("batch20-jc038-discard-draw", "行动：牺牲本方吸血鬼或奴仆，目标对手弃1，然后抓1", Timing::Standard,
            vec![Cost::SacrificeControlledSubtype(vec!["吸血鬼".into(), "奴仆".into()])],
            vec![rules::target(Zone::Player, EntityKind::Any, Relation::EnemyTeam, Range::Anywhere)],
            vec![Op::Discard { player: PlayerRef::Target(0), count: Some(1), redraw: false, optional: false },
                Op::Draw { player: PlayerRef::Actor, count: 1, end: DeckEnd::Top }], None);
        a.activation_only = true; return Some(rules::with_abilities(vec![a]));
    }
    if id == "BQ080" {
        let mut d = rules::with_abilities(vec![
            rules::ability("batch20-bq080-return", "进场触发：回收自己的墓地目标角色", Timing::Fast,
                vec![], vec![rules::target(Zone::Graveyard, EntityKind::Character, Relation::OwnedByActor, Range::Anywhere)],
                vec![Op::Move(EntityRef::Target(0), Destination::ActorHand)], Some(Event::Enter)),
            rules::ability("batch20-bq080-hide", "本方圣甲虫产业附属进场：潜伏", Timing::Fast,
                vec![], vec![], vec![Op::BQ080HideForAttachment { observation: None }], Some(Event::AttachmentEntered)),
        ]);
        d.traits.public = true; d.traits.retreat = true;
        return Some(d);
    }
    if id == "JZ57" {
        let mut host = rules::target(Zone::Board, EntityKind::Character, Relation::Any, Range::Anywhere);
        host.subtype = Some("人类".into());
        let mut d = rules::attachment_definition(host);
        d.attachment.as_mut().unwrap().host_defense_bonus = 1;
        let mut a = rules::ability("batch20-jz57-mill", "行动：横置、牺牲本方不死生物；目标玩家磨2，骷髅可抓1", Timing::Standard,
            vec![Cost::ExhaustSource, Cost::SacrificeControlledSubtype(vec!["不死生物".into()])],
            vec![rules::target(Zone::Player, EntityKind::Any, Relation::Any, Range::Anywhere)],
            vec![Op::JZ57MillAndOptionalDraw], None);
        a.activation_only = true; d.abilities.push(a);
        return Some(d);
    }
    if id == "BQ094" { return rules::death_observer_definition(id); }
    if id == "JZ52" { return Some(Definition::default()); }
    if matches!(id, "JC048" | "WM034" | "BQ091" | "JC068") {
        let label = match id {
            "JC048" => "准备强制触发：时间标志、原地区伤害及重新计数",
            "WM034" => "准备强制触发：若没有时间标志则牺牲",
            "BQ091" => "准备触发：将自己的牌库顶牌置墓",
            _ => "准备强制触发：支付1，否则横置",
        };
        let prep = rules::ability(&format!("batch20-prepare-{id}"), label, Timing::Fast,
            vec![], vec![], vec![Op::Batch20Prepare { event_id: None }], Some(Event::Prepare));
        if id == "WM034" {
            let mut action = rules::ability("batch20-wm034-destroy", "行动：横置并移除自身1个时间标志，消灭所有其他角色",
                Timing::Standard, vec![Cost::ExhaustSource, Cost::RemoveOneTimeFromSource], vec![],
                vec![Op::WM034DestroyOtherCharacters], None);
            action.activation_only = true;
            return Some(rules::with_abilities(vec![rules::ability("batch20-wm034-entry", "时间标志1",
                Timing::Fast, vec![], vec![], vec![Op::WM034AddOneTime], Some(Event::Enter)), action, prep]));
        }
        let host = rules::target(if id == "JC068" { Zone::Society } else { Zone::Region },
            EntityKind::Any, if id == "JC068" { Relation::ControlledByActor } else { Relation::Any }, Range::Anywhere);
        let mut d = rules::attachment_definition(host);
        d.abilities.push(prep);
        return Some(d);
    }
    if id == "JC043" {
        let mut slot = rules::target(Zone::Board, EntityKind::Attachment, Relation::Any, Range::Anywhere);
        slot.predicate = Some(TargetPredicate::JC043SocietyOrOriginalRegion);
        return Some(rules::with_abilities(vec![rules::ability("batch20-jc043-enter",
            "进场触发：消灭结附于秘社或原地区的目标附属", Timing::Fast, vec![], vec![slot],
            vec![Op::JC043DestroyAttachment], Some(Event::Enter))]));
    }
    if id == "BQ054" {
        return Some(rules::with_abilities(vec![
            rules::ability("batch20-bq054-enter", "进场触发：横置原地区的目标暗藏者", Timing::Fast,
                vec![], vec![rules::target(Zone::Board, EntityKind::Hidden, Relation::Any, Range::SourceRegion)],
                vec![Op::Exhaust(EntityRef::Target(0))], Some(Event::Enter)),
            rules::ability("batch20-bq054-discard", "弃牌触发：锁定目标角色或暗藏者", Timing::Fast,
                vec![], vec![rules::target(Zone::Board, EntityKind::CharacterOrHidden, Relation::Any, Range::Anywhere)],
                vec![Op::BQ054LockTarget], Some(Event::HandDiscard)),
        ]));
    }
    let mut a = match id {
        "JZ33" => rules::ability("batch20-jz33-scorch", "进场强制触发：对已毁灭地区的所有角色造成1点伤害",
            Timing::Fast, vec![], vec![], vec![Op::JZ33ScorchDestroyedRegions], Some(Event::Enter)),
        "JZ37" => rules::ability("batch20-jz37-world", "行动：消灭所有角色、暗藏者和附属，毁灭所有地区",
            Timing::Standard, vec![], vec![], vec![Op::JZ37DestroyWorld], None),
        _ => return None,
    };
    a.play_only = id == "JZ37";
    Some(rules::with_abilities(vec![a]))
}
pub(crate) fn validate_ability(id: &str, a: &AbilitySpec) -> RuleResult<()> {
    let mut normalized = a.clone();
    if let [Op::Batch20Prepare { event_id }] = normalized.ops.as_mut_slice() { *event_id = None; }
    if let [Op::BQ080HideForAttachment { observation }] = normalized.ops.as_mut_slice() { *observation = None; }
    for op in &mut normalized.ops { match op {
        Op::JC034CombatDiscard { observation } => *observation = None,
        Op::JC040RepressDiscard { observation } => *observation = None,
        Op::JZ29ReturnOnVampireReveal { observation } => *observation = None,
        _ => {},
    } }
    if owned_ability(a) && definition(id).is_none_or(|d| !d.abilities.iter().any(|e| same(&normalized, e))) {
        return Err("本批卡牌只准入已核原图的完整固定程序".into());
    }
    Ok(())
}
pub(crate) fn validate_action(id: &str, a: &Action) -> RuleResult<()> {
    if id == "JC065" { return crate::jc065::validate_action(a); }
    if matches!(id, "JZ33" | "JZ37" | "JC043" | "BQ054" | "WM034") && a.kind != "activate" && (a.target_id.is_some() || a.option.is_some()
        || a.choice_id.is_some() || a.selected.is_some() || a.top.is_some()
        || a.bottom.is_some() || a.allocations.is_some() || a.cost_selected.is_some()
        || a.deck_draft.is_some() || (matches!(a.kind.as_str(), "reveal" | "play") && a.region.is_some())
        || (a.ability_id.is_some() && a.kind != "play")) {
        return Err("该程序没有额外目标、费用选择或地区选择".into());
    }
    Ok(())
}

impl Game {
    pub(crate) fn jc033_reveal_reduction(&self, actor: usize) -> u32 {
        self.attachments.iter().filter(|a| a.card.definition == "JC033" && !a.card.face_down
            && a.card.controller == actor && self.attachment_host_valid(a)).count() as u32
    }
    fn batch20_search_options(&self, f: &ResolutionFrame) -> Vec<ChoiceOption> {
        self.players[f.actor].deck.iter().filter(|c| {
            let d = catalog::card(&c.definition);
            d.kind == "character" && if f.source.card.definition == "JC033" {
                d.subtypes.iter().any(|s| s == "吸血鬼")
            } else { d.cost == 1 && d.subtypes.iter().any(|s| s == "士兵") }
        }).map(|c| self.option(c, f.actor, None, None)).collect()
    }
    fn batch20_search_region(&self, f: &ResolutionFrame) -> Option<usize> {
        if f.source.card.definition == "JC033" {
            let t = f.targets.first()?;
            let r = t.id.strip_prefix("region:")?.parse::<usize>().ok()?;
            self.regions.get(r).filter(|region| !region.vacant && Some(&region.card.id) == t.region_instance.as_ref()).map(|_| r)
        } else { self.original_region(&f.source) }
    }
    fn batch20_search_title(f: &ResolutionFrame) -> &'static str {
        if f.source.card.definition == "JC033" { "检索一张吸血鬼角色，展示后暗藏进场并洗牌" }
        else { "检索一张印刷费用1的士兵角色置入原地区并洗牌" }
    }
    pub(crate) fn batch20_search_start(&mut self, f: ResolutionFrame) -> RuleResult<()> {
        if self.players[f.actor].eliminated { return Ok(()); }
        let options = self.batch20_search_options(&f);
        let n = usize::from(!options.is_empty());
        self.choice(f.actor, "batch20_search", Self::batch20_search_title(&f).into(), options, n, n, None,
            ChoiceResolution::Frame { frame: Box::new(f), choice: FrameChoice::Batch20SearchEntry });
        self.pending.as_mut().unwrap().choice.allow_decline = Some(false);
        Ok(())
    }
    pub(crate) fn batch20_search_complete(&mut self, f: &ResolutionFrame, chooser: usize, selected: &[String]) -> RuleResult<()> {
        let options = self.batch20_search_options(f);
        if chooser != f.actor || selected.len() != usize::from(!options.is_empty())
            || selected.iter().any(|id| !options.iter().any(|o| &o.id == id)) { return Err("检索选择不符".into()); }
        if let Some(id) = selected.first() {
            let i = self.players[f.actor].deck.iter().position(|c| &c.id == id).ok_or("检索牌已不在牌库")?;
            self.note(format!("{} 展示检索的 {}", self.players[f.actor].name, catalog::card(&self.players[f.actor].deck[i].definition).name));
            // A vanished original region cannot receive the card. Preserve it in
            // the deck and still perform the printed shuffle.
            if let Some(r) = self.batch20_search_region(f) {
                let c = self.players[f.actor].deck.remove(i);
                let mut c = self.reset_zone_card(c); c.controller = f.actor;
                c.face_down = f.source.card.definition == "JC033";
                let (id, definition, hidden) = (c.id.clone(), c.definition.clone(), c.face_down);
                self.regions[r].cards.push(c);
                if !hidden { self.enter_triggers(f.actor, &definition, &id, false); }
            }
        }
        self.shuffle_player(f.actor);
        Ok(())
    }
    pub(crate) fn observe_bq080_attachment_entry(&mut self, id: &str) {
        let Some(a) = self.attachments.iter().find(|a| a.card.id == id && !a.card.face_down && self.attachment_host_valid(a)
            && catalog::card(&a.card.definition).subtitle.as_deref() == Some("圣甲虫产业")).cloned() else { return; };
        let actor = a.card.controller;
        let observers = self.regions.iter().enumerate().flat_map(|(r, _)| self.region_characters(r).map(move |c| (r,c)))
            .filter(|(_,c)| c.definition == "BQ080" && !c.face_down && c.controller == actor)
            .map(|(r,c)| self.source_snapshot(c, Some(r))).collect::<Vec<_>>();
        if observers.is_empty() { return; }
        let observation = AttachmentEntryObservation { event_id: self.id(), attachment: a };
        for source in observers {
            let mut ability = definition("BQ080").unwrap().abilities[1].clone();
            ability.ops = vec![Op::BQ080HideForAttachment { observation: Some(observation.clone()) }];
            self.effects.push_back(Effect::Declare { declaration: Declaration { actor, source, ability } });
        }
    }
    pub(crate) fn pay_subtype_sacrifice(&mut self, actor: usize, subtypes: &[String], a: &Action) -> RuleResult<PaidCost> {
        let ids = a.cost_selected.as_ref().filter(|ids| ids.len() == 1).ok_or("请选择一名符合类别的本方角色牺牲")?;
        let (_,c) = self.board(&ids[0]).filter(|(_,c)| !c.face_down && c.controller == actor
            && catalog::card(&c.definition).kind == "character").ok_or("牺牲费用须为本方明置角色")?;
        let actual = self.current_subtypes(c);
        if !subtypes.iter().any(|s| actual.contains(s)) { return Err("牺牲角色不符合费用类别".into()); }
        let receipt = PaidCost::SacrificedSubtype { card: c.clone(), subtypes: actual };
        self.remove_dead(&ids[0], RemovalCause::Sacrifice);
        Ok(receipt)
    }
    pub(crate) fn jz57_resolve(&mut self, f: ResolutionFrame) -> RuleResult<()> {
        let seat = f.targets[0].id.strip_prefix('p').and_then(|s| s.parse::<usize>().ok()).filter(|s| *s < self.players.len()).ok_or("磨牌目标玩家无效")?;
        self.mill_cards_with_cause(seat, 2, Some(&f))?;
        if self.pending.is_some() { self.effects.push_front(Effect::JZ57AfterMill { frame: Box::new(f) }); return Ok(()); }
        self.jz57_after_mill(f)
    }
    pub(crate) fn jz57_after_mill(&mut self, f: ResolutionFrame) -> RuleResult<()> {
        if f.already_paid.iter().any(|p| matches!(p, PaidCost::SacrificedSubtype { subtypes, .. } if subtypes.iter().any(|s| s == "骷髅"))) {
            self.choice(f.actor, "trigger", "骷髅纹身：可以抓一张牌".into(), vec![ChoiceOption { id: "draw".into(), label: "抓一张牌".into(), card: None }],
                0, 1, None, ChoiceResolution::Frame { frame: Box::new(f), choice: FrameChoice::Batch20OptionalDraw });
        }
        Ok(())
    }
    pub(crate) fn batch20_optional_draw(&mut self, f: &ResolutionFrame, chooser: usize, selected: &[String]) -> RuleResult<()> {
        if f.ability_key != "batch20-jz57-mill" || chooser != f.actor || f.cursor != 1
            || !f.already_paid.iter().any(|p| matches!(p, PaidCost::SacrificedSubtype { subtypes, .. } if subtypes.iter().any(|s| s == "骷髅")))
            || selected.len() > 1 || selected.first().is_some_and(|s| s != "draw") { return Err("骷髅抓牌续体无效".into()); }
        if !selected.is_empty() { self.draw(f.actor, 1)?; }
        Ok(())
    }
    pub(crate) fn original_region(&self, s: &SourceSnapshot) -> Option<usize> {
        s.region.filter(|r| self.regions.get(*r).is_some_and(|region|
            !region.vacant && s.source_region_instance.as_ref() == Some(&region.card.id)))
    }
    fn region_time(&self, r: usize) -> u32 {
        self.regions[r].cards.iter().map(|c| c.time_markers)
            .chain(self.region_attachment_cards(r).map(|c| c.time_markers))
            .fold(0u32, u32::saturating_add)
    }
    pub(crate) fn batch20_prepare_resolve(&mut self, f: &ResolutionFrame) -> RuleResult<()> {
        match f.source.card.definition.as_str() {
            "JC048" => {
                if let Some(c) = self.board_mut(&f.source.card.id).filter(|c| !c.face_down) {
                    let placement_before=c.time_markers;let placement_id=c.id.clone();c.time_markers = c.time_markers.saturating_add(1);self.record_board_marker_write(&placement_id,crate::batch4_markers::MarkerKind::Time,placement_before);
                }
                if let Some(r) = self.original_region(&f.source) {
                    let n = self.region_time(r);
                    self.damage(self.region_characters(r).filter(|c| !c.face_down
                        && catalog::card(&c.definition).kind == "character").map(|c| (c.id.clone(), n)).collect())?;
                    if self.region_time(r) >= 3 { self.remove_dead(&f.source.card.id, RemovalCause::Sacrifice); }
                }
            }
            "WM034" => {
                if self.board(&f.source.card.id).is_some_and(|(_,c)| !c.face_down && self.effective_time_markers(c) == 0) {
                    self.remove_dead(&f.source.card.id, RemovalCause::Sacrifice);
                }
            }
            "BQ091" => self.mill_cards_with_cause(f.actor, 1, Some(f))?,
            "JC068" => {
                if self.resources(f.actor) == 0 { self.jc068_exhaust(&f.source.card.id); }
                else {
                    self.choice(f.actor, "upkeep", "阿格斯IV：支付1，否则横置".into(), self.jc068_upkeep_options(f.actor),
                        1, 1, None, ChoiceResolution::Frame { frame: Box::new(f.clone()), choice: FrameChoice::JC068Upkeep });
                }
            }
            _ => return Err("非准入准备效果".into()),
        }
        Ok(())
    }
    pub(crate) fn mill_cards(&mut self, seat: usize, count: usize) {
        self.mill_cards_with_cause(seat, count, None).expect("fixture mill without a resumable rumor");
    }
    fn jc068_exhaust(&mut self, id: &str) {
        if let Some(c) = self.board_mut(id) { c.exhausted = true; }
    }
    fn jc068_upkeep_options(&self, seat: usize) -> Vec<ChoiceOption> {
        let mut options = vec![ChoiceOption { id: "exhaust".into(), label: "横置阿格斯IV".into(), card: None }];
        if self.resources(seat) > 0 { options.insert(0, ChoiceOption { id: "pay".into(), label: "支付1".into(), card: None }); }
        options
    }
    pub(crate) fn jc068_upkeep_complete(&mut self, f: &ResolutionFrame, chooser: usize, selected: &[String]) -> RuleResult<()> {
        if chooser != f.actor || f.source.card.definition != "JC068" || f.cursor != 1 { return Err("维护费用来源或选择者不符".into()); }
        match selected.first().map(String::as_str) {
            Some("pay") if selected.len() == 1 => self.pay(f.actor, 1)?,
            Some("exhaust") if selected.len() == 1 => self.jc068_exhaust(&f.source.card.id),
            _ => return Err("须支付或横置".into()),
        }
        Ok(())
    }
    pub(crate) fn jc068_blocks_conceal(&self, seat: usize) -> bool {
        self.attachments.iter().any(|a| a.card.definition == "JC068" && !a.card.face_down && !a.card.exhausted
            && self.attachment_host_valid(a) && self.team(a.card.controller) != self.team(seat))
    }
    pub(crate) fn wm034_time_payments(&self, source: &SourceSnapshot) -> Vec<TimeMarkerPayment> {
        self.in_play_cards().into_iter().filter(|(_, c)| !c.face_down && c.time_markers > 0
            && (c.id == source.card.id || self.attachments.iter().any(|a| a.card.id == c.id && a.host_id == source.card.id)))
            .map(|(region,c)| TimeMarkerPayment { carrier: c.clone(), region,
                attachment_host: self.attachments.iter().find(|a| a.card.id == c.id).map(|a| a.host_id.clone()),
                remaining: c.time_markers - 1 }).collect()
    }
    pub(crate) fn wm034_pay_time(&mut self, source: &SourceSnapshot, action: &Action) -> RuleResult<PaidCost> {
        let ids = action.cost_selected.as_ref().filter(|ids| ids.len() == 1).ok_or("请选择来源自身或其附属的时间标志")?;
        let p = self.wm034_time_payments(source).into_iter().find(|p| p.carrier.id == ids[0]).ok_or("来源没有该时间标志")?;
        self.board_mut(&p.carrier.id).ok_or("载体离场")?.time_markers = p.remaining;
        Ok(PaidCost::SourceRemovedTime(p))
    }
    pub(crate) fn wm034_destroy_others(&mut self, f: &ResolutionFrame) {
        let deaths = self.regions.iter().enumerate().flat_map(|(r, reg)| reg.cards.iter().map(move |c| (r,c)))
            .filter(|(_,c)| !c.face_down && c.id != f.source.card.id && catalog::card(&c.definition).kind == "character")
            .map(|(r,c)| (c.id.clone(), RemovalCause::Destroy, self.source_snapshot(c, Some(r)))).collect();
        self.remove_death_batch(deaths);
    }
    pub(crate) fn jz33_scorch(&mut self) -> RuleResult<()> {
        let allocations = self.regions.iter().enumerate().filter(|(_,r)| !r.vacant && r.destroyed)
            .flat_map(|(r,_)| self.region_characters(r))
            .filter(|c| !c.face_down && catalog::card(&c.definition).kind == "character")
            .map(|c| (c.id.clone(), 1)).collect::<BTreeMap<_, _>>();
        self.damage(allocations)
    }
    pub(crate) fn jz37_destroy_world(&mut self,actor:usize) {
        // Freeze one simultaneous wave before losing any observers or control grants.
        let characters = self.regions.iter().enumerate().flat_map(|(r, region)|
            region.cards.iter().filter(|c| c.face_down || catalog::card(&c.definition).kind == "character")
                .map(move |c| (r, c)))
            .map(|(r,c)| (c.id.clone(), RemovalCause::Destroy, self.source_snapshot(c, Some(r))));
        // Remove explicitly destroyed attachments first, so a host-leaves-to-hand
        // clause cannot rescue an attachment from this same destroy wave.
        let deaths = self.attachments.iter().map(|a| (a.card.id.clone(), RemovalCause::Destroy,
                self.source_snapshot(&a.card, self.attachment_region(a))))
            .chain(characters)
            .collect();
        self.destroy_wave_as(actor,deaths);
        self.destroy_all_regions();
    }
    pub(crate) fn batch20_reject_optional(&self, d: &Declaration) -> RuleResult<()> {
        if matches!(d.ability.key.as_str(), "batch20-jz33-scorch" | "death-observer-BQ094") { return Err("该能力是强制触发".into()); }
        Ok(())
    }
    pub(crate) fn batch20_declare_forced(&mut self, d: &Declaration) -> RuleResult<bool> {
        if !matches!(d.ability.key.as_str(), "batch20-jz33-scorch" | "death-observer-BQ094") { return Ok(false); }
        if !self.players[d.actor].eliminated {
            let f = self.make_frame(d.actor, d.source.clone(), &d.ability, vec![], vec![], None);
            self.dispatch_frame(f, d.ability.label.clone(), None, ResponsePolicy::Respondable);
        }
        Ok(true)
    }
}
