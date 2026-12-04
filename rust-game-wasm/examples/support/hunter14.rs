use super::{
    dreamwalker::{attach, command, pick},
    dreamwalker02::deploy,
    next20::{choose, field, fund, held, initial, until},
    veil07::finish,
    *,
};

type Tape = (RoomEnvelope, Vec<Value>);
type Scenario = fn(Game, &str, &str) -> Tape;

const CASES: &[(&str, &[&str], Scenario)] = &[
    ("BQ108", &["each", "oneSeat"], sacrifice),
    ("JC113", &["each", "oneSeat"], sacrifice),
];

fn visit(mut save: impl FnMut(Value)) {
    for (mode, seed) in [("duel", u64::MAX), ("teams", 9007199254740993)] {
        for &(id, branches, run) in CASES {
            for &branch in branches {
                let g = prepared_game(mode, "102938475610293847561047", seed);
                let (_, steps) = run(g, id, branch);
                save(
                    json!({"name":format!("p3b14-{id}-{branch}-{mode}"),"steps":steps,
                    "seed":seed.to_string(),"effectCards":[id],"syntheticInitialLayout":true,
                    "postInitialStateInjection":false}),
                );
            }
        }
    }
}

pub(super) fn record(writer: &mut FixtureWriter) {
    visit(|case| writer.push(case));
}

#[test]
fn printed_cards() {
    visit(drop);
}

fn sacrifice(mut g: Game, id: &str, branch: &str) -> Tape {
    let card = held(&mut g, id, 0);
    fund(&mut g, 0, "JC125", 2);
    let mut choices = Vec::new();
    for seat in 0..g.capacity() {
        if branch == "oneSeat" && seat != g.capacity() - 1 {
            continue;
        }
        let host = field(&mut g, "JC125", seat, 0);
        choices.push((seat, attach(&mut g, "LC25", &host, seat)));
        attach(&mut g, "LC25", &host, seat);
    }
    let (mut r, mut t) = initial(g);
    apply_game(
        &mut r,
        &mut t,
        0,
        if id == "JC113" {
            deploy(&card, Some(0))
        } else {
            command("play", &card, None)
        },
    );
    for (seat, gear) in choices {
        until(&mut r, &mut t, "seatSelection");
        assert_eq!(r.pending.as_ref().unwrap().seat, seat);
        choose(&mut r, &mut t, vec![gear]);
        assert_eq!(
            r.players[seat]
                .graveyard
                .iter()
                .filter(|c| c.definition == "LC25")
                .count(),
            1
        );
    }
    if id == "BQ108" {
        until(&mut r, &mut t, "repressPlayer");
        let player = r
            .pending
            .as_ref()
            .unwrap()
            .choice
            .options
            .last()
            .unwrap()
            .id
            .clone();
        pick(&mut r, &mut t, "repressPlayer", &player);
    }
    finish(&mut r, &mut t, false, None);
    (r, t)
}
