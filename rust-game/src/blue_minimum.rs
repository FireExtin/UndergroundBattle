//! JZ24 local sacrifices. The region/cohort policies are approved
//! project rules (2026-10-05), not claims of card-specific official FAQs.
use crate::{catalog::card, engine::RuleResult, model::*};

impl Game {
    pub(crate) fn jz24_start(&mut self, frame: ResolutionFrame) -> RuleResult<()> {
        if self.original_region(&frame.source).is_none() {
            self.note("卡迪纳追迹人：原地区已替换，局部效果不执行".into());
            return Ok(());
        }
        // Freeze once at first execution, after responses. Never recheck hand
        // size while BQ022 recycling and successive sacrifices change hands.
        let remaining_players = (0..self.players.len())
            .map(|i| (frame.actor + i) % self.players.len())
            .filter(|s| {
                !self.players[*s].eliminated
                    && self.team(*s) != self.team(frame.actor)
                    && self.players[*s].hand.len() <= 3
            })
            .collect();
        self.jz24_next(frame, remaining_players)
    }
    pub(crate) fn jz24_next(
        &mut self,
        frame: ResolutionFrame,
        mut remaining_players: Vec<usize>,
    ) -> RuleResult<()> {
        let r = self
            .original_region(&frame.source)
            .ok_or("原地区实例已失效")?;
        while !remaining_players.is_empty() {
            let seat = remaining_players.remove(0);
            let options: Vec<_> = self.region_characters(r)
                .filter(|c| {
                    c.controller == seat && !c.face_down && card(&c.definition).kind == "character"
                })
                .map(|c| self.option(c, seat, Some(r), None))
                .collect();
            if options.is_empty() {
                continue;
            }
            self.choice(
                seat,
                "jz24_sacrifice",
                "牺牲一个原地区中自己操控的角色".into(),
                options,
                1,
                1,
                None,
                ChoiceResolution::Frame {
                    frame: Box::new(frame),
                    choice: FrameChoice::JZ24Sacrifice { remaining_players },
                },
            );
            return Ok(());
        }
        // Continue this frame before Death declarations already queued by
        // remove_dead, matching existing frame-choice continuation ordering.
        self.effects.push_front(Effect::Frame {
            frame: Box::new(frame),
        });
        Ok(())
    }
    pub(crate) fn jz24_complete(
        &mut self,
        frame: ResolutionFrame,
        seat: usize,
        remaining_players: Vec<usize>,
        selected: &[String],
    ) -> RuleResult<()> {
        let r = self
            .original_region(&frame.source)
            .ok_or("原地区实例已失效")?;
        // Reuse the Pending seat passed by the normal choice handler; never
        // infer sacrifice authority from owner or a changed selected card.
        let id = selected
            .first()
            .filter(|_| selected.len() == 1)
            .ok_or("必须选择一个角色牺牲")?;
        if self.team(seat) == self.team(frame.actor)
            || !self.region_characters(r).any(|c| {
                &c.id == id
                    && c.controller == seat
                    && !c.face_down
                    && card(&c.definition).kind == "character"
            })
        {
            return Err("须选择原地区中自己操控的正面角色".into());
        }
        let before_deaths = self.death_instances();
        self.remove_dead(id, RemovalCause::Sacrifice);
        if self.defer_death_caller(frame.clone(), crate::death_continuation::DeathCallerKind::JZ24 { remaining_players: remaining_players.clone() }, &before_deaths) { return Ok(()); }
        self.jz24_next(frame, remaining_players)
    }
}
