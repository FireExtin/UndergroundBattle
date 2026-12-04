//! Finite B adapters; shared protocol scheduling remains in mystic_contest.
use crate::{engine::RuleResult, model::Game, mystic_contest::{ContestOutcome, MysticShown}};
impl Game {
    pub(crate) fn mystic_start_observers(&mut self, contest_id: &str) -> RuleResult<()> { self.b_mystic_start(contest_id) }
    pub(crate) fn mystic_win_observers(&mut self, outcome: &ContestOutcome) -> RuleResult<()> { let winners = outcome.participants.iter().copied().filter(|s| Some(self.team(*s)) == outcome.winner_team).collect::<Vec<_>>();
        self.emit_plan_step(crate::effect_plan::Activation::MysticWin, crate::rules::Event::MysticContestWon, None, |s| winners.contains(&s));
        let clubs: Vec<_> = self.attachments.iter().filter(|a| !a.card.face_down && self.text_rules(&a.card).abilities.iter()
            .any(|p| p.event == Some(crate::rules::Event::PlayerMysticWin)))
            .map(|a| self.source_snapshot(&a.card, self.attachment_region(a))).collect();
        for shown in &outcome.shown {
            let seat = shown.seat;
            if winners.contains(&seat) && !self.players[seat].eliminated {
                for source in &clubs { self.emit_event(seat, source.clone(), crate::rules::Event::PlayerMysticWin); }
            }
        }
        self.wm057_observe_win(outcome); self.wm025_observe_win(outcome); self.wm044_observe_win(outcome);
        self.wm027_observe_win(outcome); self.b_mystic_win(outcome); Ok(()) }
    pub(crate) fn mystic_shown_after(&mut self, outcome: &ContestOutcome, index: usize) -> RuleResult<()> { self.wm043_shown_after(outcome, index)?; self.b_mystic_shown(outcome, index)?; self.bq034_shown(outcome,index)?; self.wm037_shown(outcome,index) }
    pub(crate) fn mystic_extra_shown_bonus(&self, shown: &MysticShown) -> u32 { self.b_mystic_extra(shown) + crate::next20_blue_vampires::shown_bonus(&shown.card.definition) }
}
