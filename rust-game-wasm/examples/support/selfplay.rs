// Original selfplay positions immediately before the command, with the recording build's catalog stamps.
use super::*;

fn stamp(layout: &str) -> String {
    layout.trim_end().replace("@RULES@", catalog::RULES_VERSION)
        .replace("@POOL@", catalog::POOL_VERSION)
        .replace("@ENGINE@", catalog::ENGINE_VERSION)
}

fn position(layout: &str) -> (RoomEnvelope, Vec<Value>) {
    next20::initial(serde_json::from_str(&stamp(layout)).unwrap())
}

fn command(room: &mut RoomEnvelope, steps: &mut Vec<Value>, seat: usize, id: &str, action: Action) {
    let command = RoomCommand { command_id: id.into(), expected_version: room.revision, action: action.into() };
    let result = room.transition(seat, Some(command.clone()), 0).unwrap();
    assert_eq!(result.outcome, "accepted");
    record_transition(room, steps, "applyRoom", json!([seat, command, "0"]), result);
}

pub(super) fn jc061() -> Value {
    let (mut room, mut steps) = position(include_str!("selfplay/jc061-305.json"));
    command(&mut room, &mut steps, 0, "selfplay-305", Action::new("pass"));
    assert!(room.pending.is_none());
    json!({"name":"selfplay-JC061-duel-100453","seed":"100453","steps":steps})
}

pub(super) fn cq19() -> Value {
    let (mut room, mut steps) = position(include_str!("selfplay/cq19-757.json"));
    let shot = room.view(1, 0).game.legal_actions.into_iter().find(|a|
        a.action.ability_id.as_deref() == Some("import20-cq19-fire") && a.action.target_id.as_deref() == Some("i385")
    ).unwrap();
    assert_eq!(shot.action.amount, Some(1));
    command(&mut room, &mut steps, 1, "selfplay-757", shot.action);
    steps.last_mut().unwrap()["webActionId"] = json!(shot.id);
    json!({"name":"selfplay-CQ19-web-duel-100353","seed":"100353","steps":steps})
}

pub(super) fn cq19_http(writer: &mut FixtureWriter) {
    for (seed, layout, seat, revision, target, amount) in [
        ("100007", include_str!("selfplay/cq19-640.json"), 1, 641, "i346", 1),
        ("100030", include_str!("selfplay/cq19-505.json"), 0, 506, "i359", 0),
    ] {
        let state = stamp(layout);
        let mut room = RoomEnvelope::from_persisted(&state).unwrap();
        let mut steps = vec![step(&room, "initialFixture", json!([state]), seat)];
        assert_eq!(room.revision, revision);
        let shot = room.view(seat, 0).game.legal_actions.into_iter().find(|a|
            a.action.ability_id.as_deref() == Some("import20-cq19-fire") &&
            a.action.target_id.as_deref() == Some(target) && a.action.amount == Some(amount)
        ).unwrap();
        command(&mut room, &mut steps, seat, &format!("selfplay-{}", revision - 1), shot.action);
        steps.last_mut().unwrap()["webActionId"] = json!(shot.id);
        writer.push(json!({"name":format!("selfplay-CQ19-http-duel-{seed}"),"seed":seed,"steps":steps}));
    }
}
