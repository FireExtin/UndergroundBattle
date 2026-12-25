//! Marginal contest, claim, and 2v2 support values, inspired by Underworld by SuezKrish
//! and UnderWorldPro (BotCurvePlanner / BotTactics.Economy).
use super::*;

#[derive(Clone, Copy)]
pub(super) struct Piece {
    team: usize,
    icons: Icons,
    hp: Option<u32>,
    worth: i32,
    kill: u32,
    renown: bool,
}

impl Piece {
    pub(super) fn hidden(team: usize) -> Self {
        Self {
            team,
            icons: hidden_icons(),
            hp: None,
            worth: 14,
            kill: 0,
            renown: false,
        }
    }
}

pub(super) fn hidden_icons() -> Icons {
    Icons {
        influence: 1,
        ..Icons::default()
    }
}

pub(super) fn standing(c: &CardView) -> Icons {
    if c.exhausted {
        Icons::default()
    } else {
        c.icons.unwrap_or_else(hidden_icons)
    }
}

pub(super) fn worth(c: &CardView) -> i32 {
    if c.face_down {
        return 14;
    }
    let i = c.icons.unwrap_or_default();
    10 + 3 * c.cost.unwrap_or(0) as i32
        + (8 * i.influence + 6 * i.investigation + 4 * i.combat) as i32
        + 8 * i32::from(c.current_renown == Some(true))
}

pub(super) fn health(c: &CardView) -> u32 {
    c.defense
        .unwrap_or(1)
        .saturating_sub(c.damage.unwrap_or(0))
        .max(1)
}

impl Policy<'_> {
    fn piece(&self, c: &CardView) -> Option<Piece> {
        let team = self.team_of(&c.controller)?;
        Some(Piece {
            team,
            icons: standing(c),
            worth: worth(c),
            hp: (!c.face_down
                && c.current_damage_prevention != Some(true)
                && c.current_spirit_protection != Some(true))
            .then(|| health(c)),
            kill: if c.exhausted {
                0
            } else {
                c.current_kill
                    .unwrap_or_else(|| print(c).map_or(0, |d| d.rule_traits.kill))
            },
            renown: !c.exhausted && c.current_renown == Some(true),
        })
    }

    pub(super) fn entrant(&self, d: &CardDefinition, hidden: bool) -> Piece {
        let icons = if hidden {
            hidden_icons()
        } else {
            self.printed_icons(d)
        };
        Piece {
            team: self.me.team,
            icons: if !hidden && d.rule_traits.slow {
                Icons::default()
            } else {
                icons
            },
            hp: (!hidden).then(|| d.defense.unwrap_or(1).max(1)),
            worth: if hidden {
                14
            } else {
                10 + (3 * d.cost + 8 * icons.influence + 6 * icons.investigation + 4 * icons.combat)
                    as i32
            },
            kill: if hidden { 0 } else { d.rule_traits.kill },
            renown: !hidden && d.rule_traits.renown,
        }
    }

    pub(super) fn claim_value(&self, r: &RegionView, net: i32, board: i32) -> i32 {
        let side = if net >= 0 {
            self.me.team
        } else {
            1 - self.me.team
        };
        let threshold = r.threshold as i32;
        let points = r.points as i32;
        let progress = net.abs().min(threshold) * (24 + 14 * points) / threshold;
        let thresholds = self.v.team_win_scores.unwrap_or([self.v.win_score; 2]);
        let wins = self.scores[side] + r.points >= thresholds[side]
            && (self.scores[1 - side] < thresholds[1 - side]
                || self.scores[side] + r.points > self.scores[1 - side]);
        let claim = if net.abs() >= threshold {
            20 + 15 * points + (220 - 8 * r.index.min(6) as i32) * i32::from(wins)
                - (net.signum() * board / 4).clamp(-24, 24)
        } else {
            0
        };
        net.signum() * (progress + claim)
    }

    fn forecast(&self, r: &RegionView, remove: Option<&CardView>, add: Option<Piece>) -> i32 {
        if r.skip_confrontation {
            return 0;
        }
        let team = self.me.team;
        let mut net = [0; 3];
        for (i, n) in net.iter_mut().enumerate() {
            *n = r.icons_by_team[team].at(i) as i32 - r.icons_by_team[1 - team].at(i) as i32;
        }
        for (p, delta) in remove
            .and_then(|c| self.piece(c))
            .map(|p| (p, -1))
            .into_iter()
            .chain(add.map(|p| (p, 1)))
        {
            let sign = if p.team == team { delta } else { -delta };
            for (i, n) in net.iter_mut().enumerate() {
                *n += sign * p.icons.at(i) as i32;
            }
        }
        let pieces = r
            .characters
            .iter()
            .filter(|c| remove.is_none_or(|old| old.instance_id != c.instance_id))
            .filter_map(|c| self.piece(c))
            .chain(add);
        let mut board = 0;
        let mut renown = 0i32;
        let mut kills = 0;
        let mut victims = Vec::new();
        let battle = if (r.index, 1) >= self.next_contest {
            net[1].signum()
        } else {
            0
        };
        for p in pieces {
            let sign = if p.team == team { 1 } else { -1 };
            board += sign * p.worth;
            renown += sign * i32::from(p.renown);
            if sign == battle && p.icons.combat > 0 {
                kills += p.kill;
            }
            if sign == -battle {
                if let Some(hp) = p.hp {
                    victims.push((hp, p));
                }
            }
        }
        // shortcut: project visible kills greedily before influence, revisit if split-damage choices reverse a claim.
        let mut damage = net[1].unsigned_abs() + kills;
        let mut combat = 0;
        victims.sort_by_key(|(hp, p)| std::cmp::Reverse(p.worth * 4 / *hp as i32));
        for (hp, p) in victims {
            if hp <= damage {
                damage -= hp;
                combat += battle * p.worth;
                net[2] += battle * p.icons.influence as i32;
                renown += battle * i32::from(p.renown);
                board += battle * p.worth;
            }
        }
        let marks = r.influence[team] as i32 - r.influence[1 - team] as i32;
        let gain = net[2] + renown.signum();
        let now = self.claim_value(
            r,
            marks
                + if (r.index, 2) >= self.next_contest {
                    gain
                } else {
                    0
                },
            board,
        );
        let future = self.claim_value(r, marks + 2 * gain, board);
        // Investigation draws once regardless of margin. Scale by remaining hand room.
        let room = self.hand_room();
        let draw = if net[0] > 0 {
            if self.me.deck_count <= 2 {
                -35
            } else if room == 0 {
                6
            } else if room == 1 {
                14
            } else if self.v.hand.len() <= 4 {
                36
            } else {
                23
            }
        } else if net[0] < 0 {
            -24
        } else {
            0
        };
        now + future / 3
            + if (r.index, 0) >= self.next_contest {
                draw
            } else {
                0
            }
            + combat
    }

    pub(super) fn change(
        &self,
        r: &RegionView,
        remove: Option<&CardView>,
        add: Option<Piece>,
    ) -> i32 {
        self.forecast(r, remove, add) - self.base[r.index]
    }

    pub(super) fn baseline(&self, r: &RegionView) -> i32 {
        self.forecast(r, None, None)
    }

    pub(super) fn exhaust_swing(&self, c: &CardView) -> i32 {
        if c.exhausted || !self.enemy(c) {
            return 0;
        }
        let Some(region) = c.region else { return 0 };
        let Some(mut tired) = self.piece(c) else { return 0 };
        tired.icons = Icons::default();
        tired.kill = 0;
        tired.renown = false;
        self.change(&self.v.regions[region], Some(c), Some(tired))
    }

    pub(super) fn teammate_support(&self, r: &RegionView, piece: &Piece) -> i32 {
        if !self.is_teams() || r.skip_confrontation {
            return 0;
        }
        let team = self.me.team;
        let mate_count = r.characters.iter().filter(|c| self.is_teammate(c)).count();
        if mate_count == 0 {
            return 0;
        }
        let marks = r.influence[team] as i32 - r.influence[1 - team] as i32;
        let net_inf =
            r.icons_by_team[team].influence as i32 - r.icons_by_team[1 - team].influence as i32;
        let net_combat =
            r.icons_by_team[team].combat as i32 - r.icons_by_team[1 - team].combat as i32;
        let enemy_kills: u32 = r
            .characters
            .iter()
            .filter(|c| self.enemy(c) && !c.exhausted && standing(c).combat > 0)
            .map(|c| {
                c.current_kill
                    .unwrap_or_else(|| print(c).map_or(0, |d| d.rule_traits.kill))
            })
            .sum();
        let enemy_dmg = if net_combat < 0 {
            net_combat.unsigned_abs() + enemy_kills
        } else {
            0
        };
        let mate_threatened = (r.index, 1) >= self.next_contest
            && enemy_dmg > 0
            && r.characters.iter().any(|c| {
                self.is_teammate(c)
                    && !c.face_down
                    && c.current_damage_prevention != Some(true)
                    && c.current_spirit_protection != Some(true)
                    && health(c) <= enemy_dmg
            });
        if mate_threatened && piece.icons.combat > 0 {
            return 14 + 4 * piece.icons.combat.min(2) as i32;
        }
        if net_combat >= 0 {
            let projected = marks + net_inf;
            if projected >= r.threshold as i32 + 2 {
                return -14;
            }
            if projected < r.threshold as i32
                && projected + piece.icons.influence as i32 >= r.threshold as i32
            {
                return 8;
            }
        }
        0
    }

    pub(super) fn movement(&self, c: &CardView, dest: &RegionView) -> i32 {
        let from = &self.v.regions[c.region.unwrap()];
        if from.index == dest.index {
            return 0;
        }
        let piece = self.piece(c);
        self.change(from, Some(c), None)
            + self.change(dest, None, piece)
            + piece.map_or(0, |p| self.teammate_support(dest, &p))
    }

    pub(super) fn prevent_battle_damage(&self, c: &CardView) -> i32 {
        let r = &self.v.regions[c.region.unwrap()];
        if r.characters
            .iter()
            .any(|x| self.enemy(x) && standing(x).combat > 0 && x.current_wound.unwrap_or(0) > 0)
        {
            return 0;
        }
        let mut safe = self.piece(c).unwrap();
        safe.hp = None;
        self.change(r, Some(c), Some(safe))
    }

    pub(super) fn removal(&self, c: &CardView) -> i32 {
        let side = self.team_of(&c.controller);
        let sign = if side == Some(self.me.team) {
            -1
        } else if side.is_some() {
            1
        } else {
            0
        };
        let swing = c
            .region
            .map_or(0, |r| self.change(&self.v.regions[r], Some(c), None));
        let rescue = if self.is_teams() && self.enemy(c) {
            c.region.map_or(0, |idx| {
                let r = &self.v.regions[idx];
                let has_mate = r.characters.iter().any(|x| self.is_teammate(x));
                let threatens = standing(c).combat > 0
                    && r.icons_by_team[1 - self.me.team].combat
                        > r.icons_by_team[self.me.team].combat
                    || standing(c).influence > 0
                        && r.influence[self.me.team] + r.icons_by_team[self.me.team].influence
                            >= r.threshold.saturating_sub(2);
                10 * i32::from(has_mate && threatens)
            })
        } else {
            0
        };
        swing + sign * worth(c) / 2 + rescue
    }
}
