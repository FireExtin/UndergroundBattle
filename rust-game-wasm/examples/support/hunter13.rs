use super::{
    dreamwalker::{command, pick, see},
    next20::{deck, field, fund, held, initial, reject},
    veil07::finish,
    *,
};

type Tape = (RoomEnvelope, Vec<Value>);

const CASES: &[(&str, &[&str])] = &[
    ("LC25", &["second"]),
    ("BQ021", &["equipment", "status", "empty", "show"]),
    ("XQ52", &["lobby"]),
];

pub(super) fn record(writer: &mut FixtureWriter) {
    visit(|case| writer.push(case));
}

fn visit(mut save: impl FnMut(Value)) {
    for (mode, seed) in [("duel", u64::MAX), ("teams", 9007199254740993)] {
        for &(id, branches) in CASES {
            for &branch in branches {
                let g = prepared_game(mode, "102938475610293847561046", seed);
                let (_, steps) = match id {
                    "LC25" => dagger(g),
                    "BQ021" => equipment(g, branch),
                    "XQ52" => lobby(mode, seed),
                    _ => panic!("{id}"),
                };
                save(json!({"name":format!("p3b13-{id}-{branch}-{mode}"),"steps":steps,
                    "seed":seed.to_string(),"effectCards":[id],"syntheticInitialLayout":id!="XQ52",
                    "postInitialStateInjection":false}));
            }
        }
    }
}

#[test]
fn printed_cards() {
    visit(drop);
}

fn dagger(mut g: Game) -> Tape {
    let foe = g.capacity()/2;
    let host = field(&mut g, "JC125", foe, 0);
    let vampire = field(&mut g, "JC029", foe, 0);
    let c = held(&mut g, "LC25", 0);
    fund(&mut g, 0, "JC125", 2);
    let (mut r, mut t) = initial(g);
    reject(&mut r, &mut t, 0, command("play", &c, Some(&vampire)));
    apply_game(&mut r, &mut t, 0, command("play", &c, Some(&host)));
    finish(&mut r, &mut t, false, None);
    assert_eq!(r.current_icons(see(&r, &host).unwrap(), 0).combat, 1);
    assert_eq!(r.game.view(0).regions[0].characters[0].current_wound, Some(1));
    (r,t)
}

fn equipment(mut g: Game, branch: &str) -> Tape {
    let c = held(&mut g, "BQ021", 0);
    fund(&mut g, 0, "JC014", 1);
    let library = if branch == "empty" { vec!["JC125"] } else { vec!["JC125","LC25","XQ14"] };
    let ids = deck(&mut g, 0, &library);
    let contest = held(&mut g, "WM083", 0);
    for seat in 1..g.capacity() { held(&mut g, "JC125", seat); }
    let (mut r, mut t) = initial(g);
    reject(&mut r, &mut t, 0, command("asset", &c, None));
    if branch == "show" {
        apply_game(&mut r, &mut t, 0, command("play", &contest, None));
        finish(&mut r, &mut t, false, None);
        assert_eq!(r.mystic_history.last().unwrap().shown[0].value, 4);
    } else {
        apply_game(&mut r, &mut t, 0, command("play", &c, None));
        let i = if branch == "status" { 2 } else { 1 };
        pick(&mut r, &mut t, "search", if branch=="empty" { "" } else { &ids[i] });
        if branch != "empty" {
            assert!(r.players[0].hand.iter().any(|h| h.definition==library[i]));
        }
    }
    (r,t)
}

fn lobby(mode: &str, seed: u64) -> Tape {
    let mut draft = deck::preset("hunters").unwrap();
    draft.cards = [("JC125", 5), ("XQ52", 43), ("LC25", 1), ("BQ021", 1)].into_iter()
        .map(|(id,count)| catalog::DeckEntry {card_id:id.into(),count}).collect();
    let mut illegal = draft.clone();
    illegal.cards[2].count = 4;
    assert!(deck::validate(illegal).is_err());
    let mut g = Game::new_with_deck("102938475610293847561046".into(), "HUNTER".into(),
        mode.into(), "玩家0".into(), draft.clone(), seed).unwrap();
    for seat in 1..g.capacity() { g.join_with_deck(format!("玩家{seat}"),draft.clone()).unwrap(); }
    let (mut r,mut t)=initial(g);
    for seat in 0..r.capacity() { apply_game(&mut r,&mut t,seat,Action::new("ready")); }
    apply_game(&mut r,&mut t,0,Action::new("start"));
    assert!(r.players.iter().all(|p| !p.hand.is_empty()));
    (r,t)
}
