// Original selfplay positions immediately before the command, with the recording build's catalog stamps.
use super::*;

fn position(layout: &str) -> (RoomEnvelope, Vec<Value>) {
    let layout = layout.replace("@RULES@", catalog::RULES_VERSION)
        .replace("@POOL@", catalog::POOL_VERSION)
        .replace("@ENGINE@", catalog::ENGINE_VERSION);
    next20::initial(serde_json::from_str(&layout).unwrap())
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
