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

    pub(super) fn asset_combo(&self, c: &CardView) -> i32 {
        let has_magic = |m: &str| self.assets.iter().any(|a| a.magic.as_deref() == Some(m));
        let count_magic = |m: &str| {
            self.assets
                .iter()
                .filter(|a| a.magic.as_deref() == Some(m))
                .count()
        };
        match (self.preset(), c.magic.as_deref()) {
            ("yg-xeno-hunters", Some("心灵")) => 10,
            ("wp-spirit-renown", Some("神圣")) => 10 * i32::from(!has_magic("神圣")),
            ("veil-sanctuary", Some("心灵")) => 10 * i32::from(count_magic("心灵") < 2),
            ("veil-sanctuary", Some("神圣")) => 8 * i32::from(!has_magic("神圣")),
            ("hunters-return", Some("死亡")) => 10 * i32::from(!has_magic("死亡")),
            ("hunters-return", Some("神圣")) => 8 * i32::from(!has_magic("神圣")),
            ("mist-court", Some("鲜血")) => 10 * i32::from(count_magic("鲜血") < 2),
            ("clock-watch", Some("鲜血")) => 8 * i32::from(!has_magic("鲜血")),
            ("clock-watch", Some("死亡")) => 8 * i32::from(!has_magic("死亡")),
            _ => 0,
        }
    }

    pub(super) fn keep_combo(&self, d: &CardDefinition) -> i32 {
        match (self.preset(), d.id.as_str()) {
            ("rb-sacrifice", "JC044" | "JC045" | "JC086" | "JZ54") => 15,
            ("rb-sacrifice", "JC090" | "JC049") => 8,
            ("rb-sacrifice", "JC052") => 10 * i32::from(self.assets.len() >= 4),
            ("bg-suppression", "JC058" | "JC032" | "JC036" | "JC065") => 15,
            ("bg-suppression", "JC056" | "JZ25" | "JC035") => 9,
            ("yg-xeno-hunters", "JC007" | "XG01" | "JC018" | "XQ03") => 15,
            ("wp-spirit-renown", "LC05" | "JC076" | "JC105" | "JZ64") => 15,
            ("veil-sanctuary", "JC012" | "JC007" | "LC11" | "XG22" | "JC010") => 15,
            ("veil-sanctuary", "JC004" | "JC003" | "JC078" | "WM008" | "BQ073") => 9,
            ("hunters-return", "JC025" | "XQ39" | "JC026" | "WM019" | "WM015" | "JC086") => 15,
            ("hunters-return", "JC014" | "JC016" | "JC019" | "JC085" | "JC091") => 9,
            ("mist-court", "JC039" | "BQ030" | "BQ031" | "BQ034" | "XG10" | "JC036") => 15,
            ("mist-court", "JC040" | "JC034" | "BQ040" | "JC029" | "JC102") => 9,
            ("clock-watch", "JC053" | "JC044" | "JC045" | "JC055" | "JC058" | "JC065") => 15,
            ("clock-watch", "WM033" | "JC048" | "JC051" | "JC056" | "JC049" | "JC050") => 9,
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
            ("yg-xeno-hunters", "JC007" | "XG01") => 18,
            ("yg-xeno-hunters", "JC018") => {
                8 * self.assets.iter()
                    .filter(|a| a.magic.as_deref() == Some("心灵"))
                    .count() as i32
            }
            ("wp-spirit-renown", "JC105") => {
                12 * self.field()
                    .filter(|c| c.controller == self.v.you && c.current_spirit_protection.is_some())
                    .count() as i32
            }
            ("wp-spirit-renown", "JC076") if reveal => 15,
            ("veil-sanctuary", "JC007") => 18,
            ("veil-sanctuary", "LC11") => {
                12 + 10 * i32::from(r.icons_by_team[1 - self.me.team].combat > 0)
            }
            ("veil-sanctuary", "JC004") => {
                if r.characters.iter().any(|c| self.enemy(c) && c.exhausted) {
                    22
                } else if r.characters.iter().any(|c| self.enemy(c) && !c.exhausted) {
                    14
                } else {
                    0
                }
            }
            ("veil-sanctuary", "JC002") if reveal => {
                14 * i32::from(r.characters.iter().any(|c| self.enemy(c) && !c.exhausted))
            }
            ("veil-sanctuary", "JC010") => {
                18 * i32::from(self.field().any(|c| self.enemy(c) && c.exhausted))
            }
            ("veil-sanctuary", "JC076") if reveal => 15 * i32::from(self.hand_room() > 0),
            ("hunters-return", "JC026" | "WM015") => 18,
            ("hunters-return", "JC086") => {
                20 * i32::from(
                    self.v
                        .graveyard
                        .iter()
                        .any(|c| c.owner == self.v.you && c.kind == "character"),
                )
            }
            ("hunters-return", "JC085") => {
                14 * i32::from(
                    self.assets.iter().any(|a| a.magic.as_deref() == Some("死亡"))
                        || self
                            .v
                            .graveyard
                            .iter()
                            .any(|c| c.owner == self.v.you && c.card_id.as_deref() == Some("JC085")),
                )
            }
            ("hunters-return", "JC088") if reveal => r
                .characters
                .iter()
                .filter(|c| self.enemy(c) && !c.face_down && c.cost.is_some_and(|n| n <= 2))
                .map(|c| self.removal(c))
                .max()
                .unwrap_or(0),
            ("hunters-return", "JC014") => {
                10 * i32::from(!r.characters.iter().any(|c| self.enemy(c)))
            }
            ("mist-court", "BQ030" | "BQ031" | "XG10" | "BQ034") => 18,
            ("mist-court", "JC040") => {
                16 * i32::from(
                    self.field()
                        .chain(self.v.attachments.iter().map(|a| &a.card))
                        .any(|x| {
                            x.controller == self.v.you
                                && matches!(
                                    x.card_id.as_deref(),
                                    Some("BQ031" | "JC034" | "BQ039")
                                )
                        }),
                )
            }
            ("mist-court", "JC029") if reveal => r
                .characters
                .iter()
                .filter(|c| self.enemy(c) && !c.face_down && field::health(c) <= 1)
                .map(|c| self.removal(c))
                .max()
                .unwrap_or(8),
            ("mist-court", "JC104") => 12,
            ("clock-watch", "JC045") => 22,
            ("clock-watch", "JC044") => {
                18 * i32::from(self.v.regions.iter().any(|x| x.influence[1 - self.me.team] > 0))
            }
            ("clock-watch", "JC055") => 16,
            ("clock-watch", "JC051") if reveal => 28,
            ("clock-watch", "JC058") if reveal => self.hidden_prey(r),
            ("clock-watch", "JC056") => r
                .characters
                .iter()
                .filter(|c| c.face_down && !c.exhausted)
                .map(|c| self.removal(c) / 2)
                .sum(),
            _ => 0,
        }
    }

    pub(super) fn interrogate_region(&self, region: &RegionView, victim: Option<&str>) -> i32 {
        self.v.players.iter().filter(|p| p.team != self.me.team && !p.eliminated && victim.is_none_or(|id| p.id == id))
            .map(|p| region.characters.iter().filter(|c| c.face_down && c.controller == p.id)
                .map(|c| self.removal(c)).min().unwrap_or(0)).max().unwrap_or(0)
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
                let prey = self.v.regions.iter().map(|r| self.interrogate_region(r, None)).max().unwrap_or(0);
                let marks = self.v.regions.iter().any(|r| r.influence[1 - self.me.team] > 0);
                prey + if marks { 14 } else { -10 }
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
            ("yg-xeno-hunters", "XQ03" | "JC003") | ("wp-spirit-renown", "XG32") => {
                let prey = t?;
                if self.enemy(prey) && !prey.exhausted && (prey.region?, 2) >= self.next_contest {
                    self.removal(prey)
                } else {
                    0
                }
            }
            ("wp-spirit-renown", "XQ43") => region?
                .characters.iter()
                .filter(|c| c.current_spirit_protection.is_some() && c.converted_temporary_icons.is_none())
                .filter_map(|c| {
                    let team = self.team_of(&c.controller)?;
                    let icons = print(c).unwrap().temporary_icons;
                    let gain = (8 * icons.investigation + 6 * icons.combat + 12 * icons.influence) as i32;
                    Some(if team == self.me.team { gain } else { -gain })
                })
                .sum(),
            ("wp-spirit-renown", "WM072") => {
                let r = region?;
                let ours = r.influence[self.me.team] as i32;
                let theirs = r.influence[1 - self.me.team] as i32;
                self.claim_value(r, ours + theirs, 0) - self.claim_value(r, ours - theirs, 0)
            }
            ("veil-sanctuary", "JC003") => {
                let prey = t?;
                if self.enemy(prey) && !prey.exhausted && (prey.region?, 2) >= self.next_contest {
                    self.exhaust_swing(prey).max(self.removal(prey) / 2)
                } else {
                    0
                }
            }
            ("veil-sanctuary", "JC010") if !play => {
                let prey = t?;
                if self.enemy(prey) {
                    self.removal(prey) + 18
                } else {
                    -40
                }
            }
            ("veil-sanctuary", "BQ073" | "JC006") => {
                let prey = t?;
                if self.enemy(prey) {
                    self.removal(prey) + 10
                } else {
                    -40
                }
            }
            ("veil-sanctuary", "JZ05") => {
                let ally = t?;
                if self.enemy(ally) {
                    -40
                } else if self.hostile_target(&ally.instance_id) {
                    -self.removal(ally) + 16
                } else if matches!(ally.card_id.as_deref(), Some("JC002" | "JC076"))
                    && self.money >= 4
                {
                    18
                } else {
                    -20
                }
            }
            ("hunters-return", "WM019") if play => {
                let combat_bodies = self
                    .field()
                    .filter(|x| x.controller == self.v.you && standing(x).combat > 0)
                    .count() as i32;
                32 + 6 * combat_bodies.min(3)
            }
            ("hunters-return", "JC019") if play => {
                let host = t?;
                if self.enemy(host) {
                    -40
                } else {
                    24 + worth(host) / 3 + 6 * standing(host).combat as i32
                }
            }
            ("hunters-return", "JC089") if play => {
                let host = t?;
                if self.enemy(host) {
                    if field::health(host) <= 1 {
                        self.removal(host) + 12
                    } else {
                        -40
                    }
                } else if field::health(host) <= 1 {
                    -50
                } else {
                    18 + worth(host) / 3
                }
            }
            ("hunters-return", "JC091") => {
                let prey = t?;
                if self.enemy(prey) {
                    self.removal(prey) + 12
                } else {
                    -40
                }
            }
            ("hunters-return", "JC020") if !play => {
                let prey = t?;
                if !self.enemy(prey) {
                    -40
                } else if field::health(prey) <= 1 {
                    self.removal(prey) + 10
                } else if prey.face_down && !prey.exhausted {
                    self.removal(prey) / 2
                } else {
                    -10
                }
            }
            ("mist-court", "XG10") if !play => {
                let host = t?;
                if self.enemy(host) {
                    self.removal(host) * 2
                } else {
                    let engines = self
                        .field()
                        .filter(|x| {
                            x.controller == self.v.you
                                && matches!(x.card_id.as_deref(), Some("BQ030" | "BQ031"))
                        })
                        .count() as i32;
                    34 + 14 * engines + 4 * standing(host).combat as i32
                }
            }
            ("mist-court", "JC028") if !play => {
                let host = t?;
                if self.enemy(host) || host.instance_id == c.instance_id {
                    -40
                } else {
                    let engines = self
                        .field()
                        .filter(|x| {
                            x.controller == self.v.you
                                && matches!(x.card_id.as_deref(), Some("BQ030" | "BQ031"))
                        })
                        .count() as i32;
                    let dying = self.hostile_target(&c.instance_id);
                    if engines > 0 || dying {
                        22 + 14 * engines + 20 * i32::from(dying) + 4 * standing(host).combat as i32
                    } else {
                        -10
                    }
                }
            }
            ("mist-court", "JC111") if !play => -40,
            ("mist-court", "BQ040" | "BQ039") if play => {
                let host = t?;
                if self.enemy(host) {
                    -40
                } else {
                    let engines = self
                        .field()
                        .filter(|x| {
                            x.controller == self.v.you
                                && matches!(x.card_id.as_deref(), Some("BQ030" | "BQ031"))
                        })
                        .count() as i32;
                    16 + 12 * engines + 8 * standing(host).combat as i32
                }
            }
            ("mist-court", "JC034") if play => {
                26 + 12
                    * i32::from(self.field().any(|x| {
                        x.controller == self.v.you
                            && !x.face_down
                            && print(x).is_some_and(|v| v.subtypes.iter().any(|s| s == "吸血鬼"))
                    }))
            }
            ("mist-court", "JC102") => {
                let prey = t?;
                if !self.enemy(prey) {
                    -40
                } else if field::health(prey) <= 1 {
                    self.removal(prey) + 14
                } else {
                    self.removal(prey) / 2
                }
            }
            ("mist-court", "JC101") if play => {
                let prey = t?;
                if self.enemy(prey) {
                    worth(prey) / 2 + 10
                } else {
                    -40
                }
            }
            ("clock-watch", "JC042") if !play => {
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
            ("clock-watch", "JC044") if !play => {
                if self.v.regions.iter().any(|r| r.influence[1 - self.me.team] > 0) {
                    34
                } else {
                    -20
                }
            }
            ("clock-watch", "JC065") => {
                let prey = self
                    .v
                    .regions
                    .iter()
                    .map(|r| self.interrogate_region(r, None))
                    .max()
                    .unwrap_or(0);
                let marks = self.v.regions.iter().any(|r| r.influence[1 - self.me.team] > 0);
                let has_emblem = self.v.attachments.iter().any(|x| {
                    x.card.controller == self.v.you
                        && !x.card.exhausted
                        && x.card.card_id.as_deref() == Some("JC053")
                });
                prey + if marks { 16 + 8 * i32::from(has_emblem) } else { -10 }
            }
            ("clock-watch", "JC048") if play => {
                let r = region?;
                let enemies: i32 = r
                    .characters
                    .iter()
                    .filter(|x| self.enemy(x))
                    .map(worth)
                    .sum();
                let allies: i32 = r
                    .characters
                    .iter()
                    .filter(|x| !self.enemy(x))
                    .map(worth)
                    .sum();
                (enemies - allies) / 2 + 10 * i32::from(r.influence[1 - self.me.team] > 0)
            }
            ("clock-watch", "JC050") => {
                self.v
                    .regions
                    .iter()
                    .map(|r| self.sweep(r))
                    .max()
                    .unwrap_or(0)
                    - 12
            }
            ("clock-watch", "JC047") => {
                let r = region?;
                r.characters
                    .iter()
                    .filter(|x| !x.face_down)
                    .map(|x| {
                        if field::health(x) <= 1 {
                            self.removal(x)
                        } else if self.enemy(x) {
                            4
                        } else {
                            -6
                        }
                    })
                    .sum()
            }
            ("clock-watch", "JC049") => {
                if self.me.deck_count > 3 && self.hand_room() >= 2 {
                    31 + 9 * i32::from(self.v.hand.len() <= 3)
                } else {
                    -50
                }
            }
            _ => return None,
        };
        Some(value)
    }
}
