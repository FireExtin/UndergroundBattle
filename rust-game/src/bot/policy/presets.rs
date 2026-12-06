//! Deck-specific payoffs use our own printed cards and the same public contest forecast.
use super::*;

impl Policy<'_> {
    fn preset(&self) -> &str {
        self.v.your_deck.as_ref().map_or("", |d| d.id.as_str())
    }

    fn thin_enemy_hand(&self) -> bool {
        self.v
            .players
            .iter()
            .any(|p| !p.eliminated && p.team != self.me.team && p.hand_count <= 3)
    }

    fn death_engines(&self) -> i32 {
        self.field()
            .chain(self.v.attachments.iter().map(|a| &a.card))
            .filter(|c| {
                c.controller == self.v.you
                    && !c.face_down
                    && matches!(
                        c.card_id.as_deref(),
                        Some("JC090" | "BQ094" | "JC045" | "BQ086")
                    )
            })
            .count() as i32
    }

    pub(super) fn keep_combo(&self, d: &CardDefinition) -> i32 {
        match (self.preset(), d.id.as_str()) {
            ("rb-sacrifice", "JC044" | "JC045" | "JC086" | "JZ54") => 15,
            ("rb-sacrifice", "JC090" | "JC049") => 8,
            ("rb-sacrifice", "JC052") => 10 * i32::from(self.assets.len() >= 4),
            ("bg-suppression", "JC058" | "JC032" | "JC036" | "JC065") => 15,
            ("bg-suppression", "JC056" | "JZ25" | "JC035") => 9,
            _ => 0,
        }
    }

    pub(super) fn sacrifice_bonus(&self, c: &CardView) -> i32 {
        let dying = self.hostile_target(&c.instance_id);
        24 * i32::from(dying)
            + if self.preset() == "rb-sacrifice" && !c.face_down {
                16 * self.death_engines()
                    + match c.card_id.as_deref() {
                        Some("XQ17" | "JC085") => 18,
                        _ => 0,
                    }
            } else {
                0
            }
    }

    pub(super) fn sweep(&self, r: &RegionView) -> i32 {
        r.characters
            .iter()
            .map(|c| {
                self.removal(c)
                    + if c.controller == self.v.you {
                        self.sacrifice_bonus(c)
                    } else {
                        0
                    }
            })
            .sum()
    }

    fn hidden_prey(&self, r: &RegionView) -> i32 {
        r.characters
            .iter()
            .filter(|c| c.face_down && self.enemy(c))
            .map(|c| self.removal(c))
            .max()
            .unwrap_or(0)
    }

    pub(super) fn move_combo(&self, c: &CardView, r: &RegionView) -> i32 {
        if c.controller == self.v.you && c.card_id.as_deref() == Some("JC061") && self.money > 0 {
            self.hidden_prey(r)
        } else {
            0
        }
    }

    pub(super) fn entry_combo(&self, d: &CardDefinition, r: &RegionView, reveal: bool) -> i32 {
        match (self.preset(), d.id.as_str()) {
            ("rb-sacrifice", "JC045") => 24,
            ("rb-sacrifice", "JC086") => {
                20 * i32::from(
                    self.v
                        .graveyard
                        .iter()
                        .any(|c| c.owner == self.v.you && c.kind == "character"),
                )
            }
            ("rb-sacrifice", "JC085") => {
                14 * i32::from(
                    self.v
                        .graveyard
                        .iter()
                        .any(|c| c.owner == self.v.you && c.card_id.as_deref() == Some("JC085")),
                )
            }
            ("rb-sacrifice", "JC052") => self.sweep(r),
            ("rb-sacrifice", "JC088") if reveal => r
                .characters
                .iter()
                .filter(|c| self.enemy(c) && !c.face_down && c.cost.is_some_and(|n| n <= 2))
                .map(|c| self.removal(c))
                .max()
                .unwrap_or(0),
            ("bg-suppression", "JC058") if reveal => self.hidden_prey(r),
            ("bg-suppression", "JC061") if self.money > d.cost as i32 => self.hidden_prey(r),
            ("bg-suppression", "JC056") => r
                .characters
                .iter()
                .filter(|c| c.face_down && !c.exhausted)
                .map(|c| self.removal(c) / 2)
                .sum(),
            ("bg-suppression", "JZ22" | "JZ24")
                if self.thin_enemy_hand() && (d.id == "JZ22" || reveal) =>
            {
                22
            }
            ("bg-suppression", "JC032") => 25,
            ("bg-suppression", "JZ25") => 16,
            _ => 0,
        }
    }

    pub(super) fn tactical_combo(
        &self,
        a: &Action,
        c: &CardView,
        d: &CardDefinition,
        t: Option<&CardView>,
    ) -> Option<i32> {
        let id = d.id.as_str();
        let play = a.kind == "play";
        let target = a.target_id.as_deref();
        let region = self.region_target(a);
        let value = match (self.preset(), id) {
            ("rb-sacrifice", "JC042") if !play => {
                let enables = self.v.hand.iter().any(|h| {
                    print(h).is_some_and(|p| {
                        p.kind == "character"
                            && (p.magic == "鲜血" || p.society == "鸣钟教派")
                            && price(h) > self.money
                            && price(h) <= self.money + 2
                    })
                });
                if enables && self.v.phase == "action" && self.v.active_team == self.me.team
                    || self.sacrifice_bonus(c) >= 30
                {
                    26 + self.sacrifice_bonus(c) - worth(c) / 2
                } else {
                    -20
                }
            }
            ("rb-sacrifice", "JC090" | "BQ094") if play => {
                let r = region?;
                18 + self.change(r, None, Some(field::Piece::hidden(self.me.team))) / 2
                    + 6 * self
                        .field()
                        .filter(|x| x.controller == self.v.you && !x.face_down)
                        .count()
                        .min(3) as i32
            }
            ("rb-sacrifice", "JZ54") => self
                .field()
                .filter(|c| Some(c.controller.as_str()) == target && self.enemy(c) && !c.face_down)
                .map(|c| self.removal(c))
                .min()
                .unwrap_or(-20),
            ("rb-sacrifice", "JC049" | "JC096") => {
                if self.me.deck_count > 3 {
                    31 + 9 * i32::from(self.v.hand.len() <= 3)
                } else {
                    -50
                }
            }
            ("rb-sacrifice", "JC092") => {
                self.v
                    .regions
                    .iter()
                    .filter(|r| !r.card_id.is_empty())
                    .map(|r| self.change(r, None, Some(field::Piece::hidden(self.me.team))))
                    .max()
                    .unwrap_or(0)
                    + t.map_or(0, |x| self.keep(x).max(0) / 4)
            }
            ("rb-sacrifice", "JC050") => {
                self.v
                    .regions
                    .iter()
                    .map(|r| self.sweep(r))
                    .max()
                    .unwrap_or(0)
                    - 12
            }
            ("bg-suppression", "JC032") if !play => 40,
            ("bg-suppression", "JC034") => {
                25 + 12
                    * i32::from(self.field().any(|x| {
                        x.controller == self.v.you
                            && !x.face_down
                            && print(x).is_some_and(|v| v.subtypes.iter().any(|t| t == "吸血鬼"))
                    }))
            }
            ("bg-suppression", "BQ039") if play => {
                let host = t?;
                if self.enemy(host) {
                    -40
                } else {
                    8 + 11 * standing(host).combat as i32
                }
            }
            ("bg-suppression", "JC035") if play => {
                let r = region?;
                12 + 16 * i32::from(self.thin_enemy_hand())
                    + self.change(r, None, Some(field::Piece::hidden(self.me.team))) / 3
            }
            ("bg-suppression", "JC065") => {
                let r = region?;
                let prey = r
                    .characters
                    .iter()
                    .filter(|c| c.face_down && Some(c.controller.as_str()) == target)
                    .map(|c| self.removal(c))
                    .min()
                    .unwrap_or(0);
                let repress = a
                    .selected
                    .iter()
                    .flatten()
                    .next()
                    .and_then(|p| self.team_of(p));
                let marks = self
                    .v
                    .regions
                    .iter()
                    .any(|r| r.influence[1 - self.me.team] > 0);
                prey + if repress == Some(1 - self.me.team) && marks {
                    14
                } else {
                    -10
                }
            }
            ("bg-suppression", "XQ27") => {
                self.field()
                    .filter(|c| c.face_down)
                    .map(|c| self.removal(c))
                    .sum::<i32>()
                    - 8
            }
            ("bg-suppression", "JC062") => {
                if self.me.deck_count > 3 {
                    23
                } else {
                    -40
                }
            }
            ("bg-suppression", "BQ037") if !play => {
                let hidden = t?;
                if hidden.controller == self.v.you
                    && print(hidden).is_some_and(|d| d.subtypes.iter().any(|t| t == "吸血鬼"))
                {
                    48
                } else {
                    -20
                }
            }
            _ => return None,
        };
        Some(value)
    }
}
