//! Complete WM062: a paid fast transaction, then a bounded successor receipt.
//! The optional move refers to the object actually produced by Hide, never a
//! name search or the retired character UID. Historical receipts are consistency
//! witnesses, not cryptographic proof against rewriting an entire game history.
use crate::{catalog, engine::RuleResult, model::*, rules::*};
const KEY: &str = "wm062-hide-then-adjacent-move";
const CHOICE: &str = "wm062-adjacent-move";
const TITLE: &str = "跑路：是否移动刚潜伏的暗藏者";
const DESCRIPTION: &str = "潜伏已经完成。可选择一个相邻地区移动，或不选择地区并确认，留在原地区。";
pub(crate) fn definition() -> Definition {
    let mut victim = target(
        Zone::Board,
        EntityKind::Character,
        Relation::ControlledByActor,
        Range::Anywhere,
    );
    victim.subtype = Some("罪犯".into());
    let mut play = ability(
        KEY,
        "快速行动：令本方罪犯潜伏，然后可移至相邻地区",
        Timing::Fast,
        vec![],
        vec![victim],
        vec![Op::WM062HideCriminalThenOptionalAdjacentMove],
        None,
    );
    play.play_only = true;
    with_abilities(vec![play])
}
pub(crate) fn validate_action(id: &str, a: &Action) -> RuleResult<()> {
    if id == "WM062"
        && (a.kind != "play"
            || a.target_id.is_none()
            || a.region.is_some()
            || a.option.is_some()
            || a.choice_id.is_some()
            || a.selected.is_some()
            || a.top.is_some()
            || a.bottom.is_some()
            || a.allocations.is_some()
            || a.cost_selected.is_some()
            || a.deck_draft.is_some()
            || a.ability_id.as_deref().is_some_and(|key| key != KEY))
    {
        return Err("WM062须先指定一个本方罪犯，移动地区在潜伏后另选".into());
    }
    Ok(())
}
impl Game {
    fn wm062_destinations(&self, region: usize) -> Vec<(usize, String)> {
        self.regions
            .iter()
            .enumerate()
            .filter(|(r, v)| !v.vacant && self.regions_adjacent(region, *r))
            .map(|(r, v)| (r, v.card.id.clone()))
            .collect()
    }
    fn wm062_options(&self, destinations: &[(usize, String)]) -> Vec<ChoiceOption> {
        destinations
            .iter()
            .map(|(r, _)| ChoiceOption {
                id: format!("region:{r}"),
                label: format!(
                    "地区{} {}",
                    r + 1,
                    catalog::card(&self.regions[*r].card.definition).name
                ),
                card: None,
            })
            .collect()
    }
    pub(crate) fn wm062_start(&mut self, f: ResolutionFrame) -> RuleResult<()> {
        let (region, before) = self
            .board(&f.targets[0].id)
            .map(|(r, c)| (r, c.clone()))
            .ok_or("WM062原目标已失效")?;
        let region_instance = self.regions[region].card.id.clone();
        let baseline = self
            .control_baselines
            .iter()
            .find(|b| b.target_instance == before.id)
            .cloned();
        let Some(hidden) = self.hide_in_place_successor(&before.id) else {
            return Ok(());
        };
        // Hide has completed before the optional second step is persisted.
        // Losing another criminal can make JZ48's existing damage lethal.
        // Use the shared cleanup; emitted triggers still wait for this effect.
        self.settle_deaths();
        self.note("跑路：目标已潜伏".into());
        let destinations = self.wm062_destinations(region);
        if destinations.is_empty() {
            return Ok(());
        }
        self.choice(
            f.actor,
            CHOICE,
            TITLE.into(),
            self.wm062_options(&destinations),
            0,
            1,
            None,
            ChoiceResolution::Frame {
                frame: Box::new(f),
                choice: FrameChoice::WM062AdjacentMove {
                    before,
                    hidden,
                    baseline,
                    region,
                    region_instance,
                    destinations,
                },
            },
        );
        self.pending.as_mut().unwrap().choice.description = DESCRIPTION.into();
        Ok(())
    }
    pub(crate) fn wm062_complete(
        &mut self,
        f: &ResolutionFrame,
        chooser: usize,
        a: &Action,
        selected: &[String],
        hidden: &Card,
        region: usize,
        region_instance: &str,
        destinations: &[(usize, String)],
    ) -> RuleResult<()> {
        if chooser != f.actor
            || selected.len() > 1
            || a.card_id.is_some()
            || a.target_id.is_some()
            || a.ability_id.is_some()
            || a.region.is_some()
            || a.option.is_some()
            || a.top.is_some()
            || a.bottom.is_some()
            || a.allocations.is_some()
            || a.cost_selected.is_some()
            || a.deck_draft.is_some()
        {
            return Err("WM062移动选择者或续结算参数无效".into());
        }
        if !self.region_live(region) || self.regions[region].card.id != region_instance
            || !self.board(&hidden.id).is_some_and(|(r, c)| r == region && c.face_down) {
            return Ok(());
        }
        if let Some(id) = selected.first() {
            let dest = destinations
                .iter()
                .find(|(r, _)| id == &format!("region:{r}"))
                .ok_or("WM062只能选择一个有效相邻地区")?;
            if !self.wm062_destinations(region).contains(dest) { return Ok(()); }
            let dest = dest.0;
            self.move_on_board_instance(&hidden.id, dest);
            self.note(format!(
                "跑路：暗藏者从地区{}移至地区{}",
                region + 1,
                dest + 1
            ));
        } else {
            self.note("跑路：不移动，暗藏者留在原地区".into());
        }
        Ok(())
    }
    // A hand -> paid stack/Bury container keeps every Card field except UID
    // and markers reset by fresh(). Do not mutate state while checking it.
}
