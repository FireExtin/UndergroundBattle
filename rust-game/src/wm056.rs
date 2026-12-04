//! Complete WM056: a paid, once-per-turn, untargeted adjacent influence move.
use crate::{
    catalog,
    engine::RuleResult,
    model::*,
    rules::{self, *},
};
const KEY: &str = "wm056-adjacent-influence";
const TITLE: &str = "选择赃物贩子移走势力标志的相邻地区";
pub(crate) fn definition() -> Definition {
    let mut a = rules::ability(
        KEY,
        "标准行动②：移动相邻地区一个本方势力至本地区（每回合一次）",
        Timing::Standard,
        vec![Cost::Assets(2)],
        vec![],
        vec![Op::WM056MoveOneAdjacentInfluence],
        None,
    );
    a.activation_only = true;
    a.per_turn_limit = Some(1);
    rules::with_abilities(vec![a])
}
impl Game {
    fn wm056_origins(&self, f: &ResolutionFrame) -> Vec<(usize, String)> {
        let Some(dest) = f.source.region.filter(|&r| {
            self.region_live(r)
                && f.source.source_region_instance.as_ref() == Some(&self.regions[r].card.id)
        }) else {
            return vec![];
        };
        let team = self.team(f.actor);
        self.regions
            .iter()
            .enumerate()
            .filter(|(r, v)| !v.vacant && self.regions_adjacent(*r, dest) && self.region_influence(v)[team] > 0)
            .map(|(r, v)| (r, v.card.id.clone()))
            .collect()
    }
    fn wm056_options(&self, regions: &[(usize, String)]) -> Vec<ChoiceOption> {
        regions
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
    pub(crate) fn wm056_start(&mut self, f: ResolutionFrame) -> RuleResult<()> {
        let regions = self.wm056_origins(&f);
        if regions.is_empty() {
            return Ok(());
        }
        self.choice(
            f.actor,
            "wm056-influence-origin",
            TITLE.into(),
            self.wm056_options(&regions),
            1,
            1,
            Some(1),
            ChoiceResolution::Frame {
                frame: Box::new(f),
                choice: FrameChoice::WM056InfluenceOrigin { regions },
            },
        );
        Ok(())
    }
    pub(crate) fn wm056_move(
        &mut self,
        f: &ResolutionFrame,
        chooser: usize,
        regions: &[(usize, String)],
        selected: &[String],
    ) -> RuleResult<()> {
        let origin = selected
            .first()
            .and_then(|id| id.strip_prefix("region:"))
            .and_then(|n| n.parse::<usize>().ok());
        if chooser != f.actor
            || selected.len() != 1
            || regions != self.wm056_origins(f).as_slice()
            || origin.is_none_or(|r| !regions.iter().any(|(n, _)| *n == r))
        {
            return Err("WM056选择者、原地区或势力标志已失效".into());
        }
        let origin = origin.unwrap();
        let dest = f.source.region.unwrap();
        let team = self.team(f.actor);
        self.remove_region_influence(origin, team, 1, Some(f.actor));
        self.place_influence(f.actor, dest, 1);
        self.note(format!(
            "{} 将地区{}的一个本方势力标志移至地区{}",
            self.players[f.actor].name,
            origin + 1,
            dest + 1
        ));
        Ok(())
    }
}
