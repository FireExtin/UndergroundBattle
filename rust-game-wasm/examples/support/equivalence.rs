//! Replay command inputs recorded by an independent Native build.
use super::*;
use std::{fs::File, io::BufReader, path::Path};

fn read(path: &Path) -> Value {
    serde_json::from_reader(BufReader::new(File::open(path).unwrap())).unwrap()
}

fn views(room: &RoomEnvelope, expected: &Value) {
    let seats = expected.as_array().unwrap();
    assert_eq!(room.players.len(), seats.len());
    for (seat, projection) in seats.iter().enumerate() {
        assert!(
            json!(room.view(seat, room.pacing.last_server_now_ms)) == *projection,
            "seat {seat} projection differs at revision {}",
            room.revision
        );
    }
}

fn transition(
    room: &RoomEnvelope,
    seat: usize,
    command: &Value,
    now: &Value,
    expected: &Value,
) -> RoomEnvelope {
    let command = serde_json::from_value(command.clone()).unwrap();
    let time = now.as_str().unwrap_or("0").parse().unwrap();
    let actual = room.transition(seat, command, time).unwrap();
    assert!(
        json!(actual) == *expected,
        "transition differs at revision {}, seat {seat}",
        room.revision
    );
    // The next command always consumes the candidate's persisted bytes.
    RoomEnvelope::from_persisted(&actual.state).unwrap()
}

fn replay(case: &Value) {
    let mut current = case["initial"]["state"]
        .as_str()
        .map(|s| RoomEnvelope::from_persisted(s).unwrap());
    if let Some(room) = &current {
        views(room, &case["initial"]["views"]);
    }
    for (index, row) in case["steps"].as_array().unwrap().iter().enumerate() {
        let args = &row["args"];
        let seat = row["seat"].as_u64().unwrap() as usize;
        let room = match row["operation"].as_str() {
            Some("initialFixture") => {
                RoomEnvelope::from_persisted(args[0].as_str().unwrap()).unwrap()
            }
            Some("newGame") => {
                let a = |i: usize| args[i].as_str().unwrap();
                RoomEnvelope::from_game(
                    Game::new(
                        a(0).into(),
                        a(1).into(),
                        a(2).into(),
                        a(3).into(),
                        a(4).into(),
                        a(5).parse().unwrap(),
                    )
                    .unwrap(),
                )
            }
            Some("joinGame") => {
                let mut room = current.take().unwrap();
                assert_eq!(
                    room.game
                        .join(
                            args[0].as_str().unwrap().into(),
                            args[1].as_str().unwrap().into()
                        )
                        .unwrap(),
                    seat
                );
                room.revision = room.game.version;
                room
            }
            Some("applyRoom") => transition(
                current.as_ref().unwrap(),
                seat,
                &args[1],
                &args[2],
                &row["transition"],
            ),
            Some("pollRoom") => transition(
                current.as_ref().unwrap(),
                seat,
                &Value::Null,
                &args[1],
                &row["transition"],
            ),
            None => {
                let before = current.as_ref().unwrap();
                assert!(
                    serde_json::to_string(before).unwrap() == row["state"].as_str().unwrap(),
                    "broken tape at step {index}"
                );
                let room = transition(
                    before,
                    seat,
                    &row["command"],
                    &row["serverNowMs"],
                    &row["expected"],
                );
                if let Some(duplicate) = row.get("duplicate") {
                    transition(&room, seat, &row["command"], &row["serverNowMs"], duplicate);
                }
                room
            }
            op => panic!("unsupported recorded operation {op:?}"),
        };
        views(&room, &row["views"]);
        if let Some(bytes) = row.get("state").filter(|_| row["operation"].is_string()) {
            let state = serde_json::to_string(&room).unwrap();
            assert!(
                state == bytes.as_str().unwrap(),
                "private state differs at step {index}"
            );
            assert_eq!(json!(room.revision), row["version"]);
            current = Some(RoomEnvelope::from_persisted(&state).unwrap());
        } else {
            current = Some(room);
        }
    }
    for row in case["rejectedCommands"].as_array().into_iter().flatten() {
        transition(
            current.as_ref().unwrap(),
            row["seat"].as_u64().unwrap() as usize,
            &row["command"],
            &row["serverNow"],
            &row["expected"],
        );
    }
    for row in case["quotes"].as_array().into_iter().flatten() {
        let room = RoomEnvelope::from_persisted(row["state"].as_str().unwrap()).unwrap();
        let quote = room
            .quote(
                row["seat"].as_u64().unwrap() as usize,
                serde_json::from_value(row["request"].clone()).unwrap(),
            )
            .unwrap();
        assert!(json!(quote) == row["expected"]);
    }
    println!(
        "{}: {} steps",
        case["name"],
        case["steps"].as_array().unwrap().len()
    );
}

pub(super) fn replay_directory(directory: &Path) {
    let index = read(&directory.join("commands.json"));
    assert!(
        index["catalog"] == json!(catalog::catalog()),
        "catalog changed"
    );
    for entry in index["cases"].as_array().unwrap() {
        replay(&read(
            &directory.join(entry["fixtureFile"].as_str().unwrap()),
        ));
    }
    let wins = read(&directory.join("bq058.json"));
    assert!(wins["catalog"] == index["catalog"]);
    for case in wins["cases"].as_array().unwrap() {
        replay(case);
    }
    replay(&read(&directory.join("death.json")));
}
