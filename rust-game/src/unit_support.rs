//! Shared unit-test helpers: one real four-seat game, explicit layouts, and
//! actions that round-trip through persistence before and after each step.
#![allow(dead_code)]
use crate::{catalog, model::*};

pub(crate) fn printed_match(g: &mut Game, filter: &crate::effect_plan::PlanFilter, id: &str) -> bool {
    let c = g.make_card(id, 0);
    filter.matches(g, &c, &c, false)
}

pub(crate) fn game() -> Game {
    let mut g = Game::new(
        "unit".into(),
        "LOCAL".into(),
        "teams".into(),
        "P0".into(),
        "watchers".into(),
        8,
    )
    .unwrap();
    for s in 1..4 {
        g.join(format!("P{s}"), "watchers".into()).unwrap();
    }
    for p in &mut g.players {
        p.ready = true;
    }
    g.apply(0, Action::new("start")).unwrap();
    while g.pending.is_some() {
        choose(&mut g, vec![]);
    }
    for p in &mut g.players {
        p.hand.clear();
        p.assets.clear();
        p.graveyard.clear();
    }
    for r in &mut g.regions {
        r.cards.clear();
        r.influence = [0; 2];
    }
    g.regions[0].card = g.make_card("DQJC115", 0);
    g.first_team = 0;
    g.begin_window(Window::Action(0));
    g
}

/// The public catalog must agree with the shipped card definitions.
pub(crate) fn assert_current_serial_catalog() {
    let source: serde_json::Value = serde_json::from_str(include_str!("../data/cards.json")).unwrap();
    let catalog = catalog::catalog();
    assert_eq!(catalog.engine_version, source["engineVersion"]);
    assert_eq!(catalog.card_pool_version, source["cardPoolVersion"]);
    assert_eq!(catalog.rules_version, source["rulesVersion"]);
    let cards = source["cards"].as_array().unwrap();
    assert_eq!(catalog.cards.len(), cards.len());
    for (actual, definition) in catalog.cards.iter().zip(cards) {
        assert_eq!(actual.id, definition["id"]);
        assert_eq!(actual.supported, definition["supported"].as_bool().unwrap_or(true));
    }
}
pub(crate) fn field(g: &mut Game, id: &str, seat: usize) -> String {
    let c = if id==crate::tentacle::ID {g.make_generated(crate::generated::GeneratedKind::Tentacle,seat).unwrap()}else{g.make_card(id, seat)};
    let id = c.id.clone();
    g.regions[0].cards.push(c);
    id
}
pub(crate) fn held(g: &mut Game, id: &str, seat: usize) -> String {
    let c = g.make_card(id, seat);
    let id = c.id.clone();
    g.players[seat].hand.push(c);
    id
}
pub(crate) fn fund(g: &mut Game, seat: usize, id: &str, n: usize) {
    for _ in 0..n {
        let c = g.make_card(id, seat);
        g.players[seat].assets.push(c);
    }
}
pub(crate) fn restore(g: &mut Game) {
    let state = serde_json::to_string(g).unwrap();
    let views = (0..4)
        .map(|s| serde_json::to_value(g.view(s)).unwrap())
        .collect::<Vec<_>>();
    *g = Game::from_persisted(&state).unwrap();
    assert_eq!(serde_json::to_string(g).unwrap(), state);
    for s in 0..4 {
        assert_eq!(serde_json::to_value(g.view(s)).unwrap(), views[s]);
    }
}
pub(crate) fn act(g: &mut Game, s: usize, a: Action) {
    restore(g);
    g.apply(s, a).unwrap();
    restore(g);
}
pub(crate) fn reject(g: &mut Game, s: usize, a: Action) {
    let before = serde_json::to_string(g).unwrap();
    assert!(g.apply(s, a).is_err());
    assert_eq!(serde_json::to_string(g).unwrap(), before);
    restore(g);
}
pub(crate) fn choose(g: &mut Game, ids: Vec<String>) {
    let p = g.pending.clone().unwrap();
    act(
        g,
        p.seat,
        Action {
            choice_id: Some(p.choice.id),
            selected: Some(ids),
            ..Action::new("choose")
        },
    );
}
pub(crate) fn pass(g: &mut Game) {
    let s = (0..4)
        .find(|s| g.legal_actions(*s).iter().any(|a| a.action.kind == "pass"))
        .unwrap();
    act(g, s, Action::new("pass"));
}
pub(crate) fn top(g: &mut Game) {
    let n = g.stack.len();
    assert!(n > 0);
    for _ in 0..64 {
        if g.pending.is_some() {
            resolve_choice(g);
        } else if g.stack.len() < n {
            return;
        } else {
            pass(g);
        }
    }
    panic!("bounded stack");
}
pub(crate) fn resolve_choice(g: &mut Game) {
    let p = g.pending.clone().unwrap();
    if matches!(
        p.resolution,
        ChoiceResolution::Forecast { .. }
            | ChoiceResolution::Frame {
                choice: FrameChoice::Forecast { .. },
                ..
            }
    ) {
        let ids = p.choice.options.iter().map(|o| o.id.clone()).collect();
        act(
            g,
            p.seat,
            Action {
                choice_id: Some(p.choice.id),
                top: Some(ids),
                bottom: Some(vec![]),
                ..Action::new("choose")
            },
        );
    } else if matches!(p.resolution, ChoiceResolution::Bottom { .. }) {
        let ids = p.choice.options.iter().map(|o| o.id.clone()).collect();
        act(
            g,
            p.seat,
            Action {
                choice_id: Some(p.choice.id),
                bottom: Some(ids),
                ..Action::new("choose")
            },
        );
    } else if matches!(p.resolution, ChoiceResolution::Damage { .. }) {
        let mut allocations = std::collections::BTreeMap::new();
        allocations.insert(p.choice.options[0].id.clone(), p.choice.amount.unwrap());
        act(
            g,
            p.seat,
            Action {
                choice_id: Some(p.choice.id),
                allocations: Some(allocations),
                ..Action::new("choose")
            },
        );
    } else {
        let ids = p
            .choice
            .options
            .iter()
            .take(p.choice.min.unwrap_or(0))
            .map(|o| o.id.clone())
            .collect();
        choose(g, ids);
    }
}
pub(crate) fn play(g: &mut Game, source: &str, s: usize, target: &str) {
    act(
        g,
        s,
        Action {
            card_id: Some(source.into()),
            target_id: Some(target.into()),
            ..Action::new("play")
        },
    );
    top(g);
}
pub(crate) fn cast(g: &mut Game, id: &str, s: usize, target: &str) {
    let source = held(g, id, s);
    play(g, &source, s, target);
}
pub(crate) fn attach(g: &mut Game, id: &str, target: &str) -> String {
    cast(g, id, 0, target);
    g.attachments.last().unwrap().card.id.clone()
}
pub(crate) fn play_card(g: &mut Game, seat: usize, id: &str) {
    let kind = if g.players[seat]
        .hand
        .iter()
        .find(|c| c.id == id)
        .is_some_and(|c| catalog::card(&c.definition).kind == "character")
    {
        "deploy"
    } else {
        "play"
    };
    act(
        g,
        seat,
        Action {
            card_id: Some(id.into()),
            region: Some(0),
            ..Action::new(kind)
        },
    );
}
pub(crate) fn until_choice(g: &mut Game, kind: &str) {
    for _ in 0..80 {
        if g.pending.as_ref().is_some_and(|p| p.choice.kind == kind) {
            return;
        }
        if g.pending.is_some() {
            resolve_choice(g);
        } else {
            pass(g);
        }
    }
    panic!("missing {kind}");
}
pub(crate) fn play_target(g: &mut Game, id: &str, target: &str) {
    act(
        g,
        0,
        Action {
            card_id: Some(id.into()),
            target_id: Some(target.into()),
            ..Action::new("play")
        },
    );
}
pub(crate) fn resources(g: &Game, s: usize) -> usize {
    g.players[s].assets.iter().filter(|c| !c.exhausted).count()
}
pub(crate) fn drain(g: &mut Game) {
    for _ in 0..100 {
        if g.stack.is_empty() && g.pending.is_none() {
            return;
        }
        if g.pending.is_some() {
            resolve_choice(g);
        } else {
            pass(g);
        }
    }
    panic!("bounded drain");
}
pub(crate) fn kill_source(g: &mut Game, source: &str) {
    fund(g, 0, "JC091", 3);
    let c = held(g, "JC091", 0);
    play_target(g, &c, source);
    until_choice(g, "trigger");
}
pub(crate) fn deck_cards(g: &mut Game, seat: usize, ids: &[&str]) -> Vec<String> {
    g.players[seat].deck.clear();
    let cards = ids
        .iter()
        .map(|id| g.make_card(id, seat))
        .collect::<Vec<_>>();
    let out = cards.iter().map(|c| c.id.clone()).collect();
    g.players[seat].deck = cards;
    out
}


#[cfg(not(feature = "society-fixtures"))]
pub(crate) fn game_without_influence(actor: usize) -> Game {
    let mut g = crate::jc029_tests::game(actor);
    for region in &mut g.regions { region.influence = [0; 2]; }
    g
}

#[cfg(not(feature = "society-fixtures"))]
pub(crate) fn game_with_empty_decks(actor: usize) -> Game {
    let mut g = crate::jc029_tests::game(actor);
    for player in &mut g.players { player.deck.clear(); }
    g
}

pub(crate) fn choice_action(g: &Game, selected: Vec<String>) -> Action {
    Action {
        choice_id: Some(g.pending.as_ref().unwrap().choice.id.clone()),
        selected: Some(selected),
        ..Action::new("choose")
    }
}

pub(crate) fn grave(g: &mut Game, definition: &str, seat: usize) -> String {
    let card = g.make_card(definition, seat);
    let id = card.id.clone();
    g.players[seat].graveyard.push(card);
    id
}

#[cfg(not(feature = "society-fixtures"))]
pub(crate) mod room {
    //! Commands, journal replay, persistence and all-seat projections for prepared Room fixtures.
    use crate::{model::{Action, Game}, room::{Decision, RoomCommand, RoomEnvelope, SessionAction}};
    use serde_json::{json, Value};

    pub(crate) struct RoomTrace {
        pub(crate) name: &'static str,
        pub(crate) room: RoomEnvelope,
        pub(crate) initial: Value,
        pub(crate) steps: Vec<Value>,
        prefix: &'static str,
    }

    impl RoomTrace {
        pub(crate) fn for_layout(name: &'static str, mut g: Game, room_id: &str, prefix: &'static str) -> Self {
            g.room_id = room_id.into();
            let room = crate::jc029_tests::envelope(&g);
            let initial = json!({"state":serde_json::to_string(&room).unwrap(),"views":(0..room.game.players.len()).map(|s|room.view(s,0)).collect::<Vec<_>>()});
            Self {
                name,
                room,
                initial,
                steps: vec![],
                prefix,
            }
        }

        pub(crate) fn command(&mut self, seat: usize, action: SessionAction, error: bool) {
            let state = serde_json::to_string(&self.room).unwrap();
            let command = RoomCommand {
                command_id: format!("{}-{}-{}", self.prefix, self.name, self.steps.len()),
                expected_version: self.room.revision,
                action,
            };
            let expected = self
                .room
                .transition(seat, Some(command.clone()), 0)
                .unwrap();
            assert_eq!(
                expected.error_code.is_some(),
                error,
                "{} action {:?}: {:?}", self.name, command.action, expected.error_message
            );
            if !error {
                assert_eq!(
                    serde_json::to_string(&self.room.replay_events(&expected.journal).unwrap())
                        .unwrap(),
                    expected.state
                );
            }
            if error {
                assert_eq!(expected.state, state);
            }
            self.room = RoomEnvelope::from_persisted(&expected.state).unwrap();
            assert_eq!(serde_json::to_string(&self.room).unwrap(), expected.state);
            let game = serde_json::to_string(&self.room.game).unwrap();
            assert_eq!(
                serde_json::to_string(&Game::from_persisted(&game).unwrap()).unwrap(),
                game
            );
            self.steps.push(json!({"state":state,"seat":seat,"command":command,"serverNowMs":"0","expected":expected,"views":(0..self.room.game.players.len()).map(|s|self.room.view(s,0)).collect::<Vec<_>>()}));
        }

        pub(crate) fn action(&mut self, seat: usize, action: Action) {
            if let Some(w) = self.room.pacing.window.clone() {
                let intent_id = format!("{}-intent-{}", self.prefix, self.steps.len());
                self.command(
                    seat,
                    SessionAction::BeginResponse {
                        window_id: w.id.clone(),
                        intent_id: intent_id.clone(),
                    },
                    false,
                );
                self.command(
                    seat,
                    SessionAction::SubmitResponse {
                        window_id: w.id,
                        intent_id,
                        action,
                    },
                    false,
                );
            } else {
                self.command(seat, SessionAction::Game { action }, false);
            }
        }

        pub(crate) fn finish(&mut self) {
            for _ in 0..64 {
                if self.room.game.pending.is_some() {
                    return;
                }
                if self.room.game.stack.is_empty() {
                    return;
                }
                let w = self
                    .room
                    .pacing
                    .window
                    .clone()
                    .expect("responsive paid frame");
                let seat = *w
                    .members
                    .iter()
                    .find(|(_, d)| matches!(d, Decision::Undecided { .. }))
                    .unwrap()
                    .0;
                self.command(seat, SessionAction::PassResponse { window_id: w.id }, false);
            }
            panic!("finite stack did not finish");
        }

        pub(crate) fn legal(
            &self,
            actor: usize,
            kind: &str,
            source: &str,
            target: Option<&str>,
            region: Option<usize>,
        ) -> Action {
            self.room
                .game
                .legal_actions(actor)
                .into_iter()
                .find(|a| {
                    a.action.kind == kind
                        && a.action.card_id.as_deref() == Some(source)
                        && target.is_none_or(|t| a.action.target_id.as_deref() == Some(t))
                        && region.is_none_or(|r| a.action.region == Some(r))
                })
                .unwrap_or_else(|| panic!("{} missing {kind} for {source}", self.name))
                .action
        }

        pub(crate) fn response_priority(&mut self, actor: usize) {
            for _ in 0..8 {
                let window = self
                    .room
                    .pacing
                    .window
                    .clone()
                    .expect("live response window");
                if window.holder_team == self.room.game.team(actor) {
                    return;
                }
                let seat = *window
                    .members
                    .iter()
                    .find(|(_, d)| matches!(d, Decision::Undecided { .. }))
                    .unwrap()
                    .0;
                self.command(
                    seat,
                    SessionAction::PassResponse {
                        window_id: window.id,
                    },
                    false,
                );
            }
            panic!("response priority did not reach actor");
        }
    }

    pub(crate) fn with_duplicate_receipts(mut case: Value) -> Value {
        for step in case["steps"].as_array_mut().unwrap() {
            let state = step["expected"]["state"].as_str().unwrap();
            let room = RoomEnvelope::from_persisted(state).unwrap();
            let seat = step["seat"].as_u64().unwrap() as usize;
            let command = serde_json::from_value(step["command"].clone()).unwrap();
            let duplicate = room.transition(seat, Some(command), 0).unwrap();
            assert_eq!(duplicate.outcome, "rejected");
            assert!(!duplicate.changed && duplicate.journal.is_empty());
            assert_eq!(duplicate.state, state);
            step["duplicate"] = serde_json::to_value(duplicate).unwrap();
        }
        case
    }
}

pub(crate) fn enter_search(g: &mut Game, card: &str, choice: &str) {
    fund(g, 0, card, catalog::card(card).cost as usize);
    let source = held(g, card, 0);
    play_card(g, 0, &source);
    until_choice(g, "trigger");
    choose(g, vec!["accept".into()]);
    until_choice(g, choice);
}
