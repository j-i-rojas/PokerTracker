use std::{
    collections::{BTreeMap, HashSet},
    mem,
};

use chrono::NaiveDate;
use poker_core::*;
use serde_json::{Value, json};

#[path = "data/v1.rs"]
mod v1;
#[path = "data/v2.rs"]
mod v2;

const ANA: u128 = 1;
const BETO: u128 = 2;
const CARO: u128 = 3;
const DANI: u128 = 4;
/// An ID that matches nothing.
const UNKNOWN: u128 = 99;
const TOURNEY: u128 = 50;
/// The closed cash game of `sample`, at this index of `cash_games`.
const CLOSED: usize = 0;
/// The open cash game of `sample`.
const OPEN: usize = 1;
/// The reopened cash game of `sample`, with a tick left from before.
const REOPENED: usize = 2;
/// The event of `sample` still in setup, at this index of `eliminations`.
const SETUP: usize = 0;
/// The running event of `sample`, with one of four players out.
const RUNNING: usize = 1;
/// The closed event of `sample`.
const DONE: usize = 2;

fn id(n: u128) -> Id {
    Id::from_u128(n)
}

fn ids(players: &[u128]) -> Vec<Id> {
    players.iter().copied().map(id).collect()
}

fn date(day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, 12, day).unwrap()
}

fn chip(name: &str, value: Cents) -> ChipKind {
    ChipKind {
        name: name.to_string(),
        color: "#d9d9d9".to_string(),
        value,
    }
}

/// $1, $500, $1,000 and $5,000.
fn chips() -> Vec<ChipKind> {
    vec![
        chip("White", 100),
        chip("Red", 50_000),
        chip("Blue", 100_000),
        chip("Black", 500_000),
    ]
}

fn apply(data: &mut AppData, action: Action) {
    data.apply(action.clone(), 1_000)
        .unwrap_or_else(|error| panic!("{action:?} refused: {error:?}"));
}

/// Ana banks a game where Ana, Beto and Caro put in $10,000 each.
fn cash_game(data: &mut AppData, game: u128, day: u32) {
    apply(
        data,
        Action::CreateCashGame {
            id: id(game),
            date: date(day),
            name: "Friday".to_string(),
            bank: id(ANA),
            tourney: Some(id(TOURNEY)),
            chip_set: chips(),
            usual_buy_in: 1_000_000,
            players: ids(&[ANA, BETO, CARO]),
        },
    );
    for player in [ANA, BETO, CARO] {
        apply(
            data,
            Action::AddBuyIn {
                game: id(game),
                player: id(player),
                buy_in: id(game + player),
                amount: 1_000_000,
            },
        );
    }
}

/// Ana ends with $5,000, Beto $15,000 and Caro $10,000. Beto is ticked.
fn close_cash(data: &mut AppData, game: u128) {
    for (player, counts) in [
        (ANA, [0, 0, 0, 1]),
        (BETO, [0, 0, 0, 3]),
        (CARO, [0, 0, 10, 0]),
    ] {
        apply(
            data,
            Action::SetCount {
                game: id(game),
                player: id(player),
                counts: Some(counts.to_vec()),
            },
        );
    }
    apply(data, Action::CloseCashGame { game: id(game) });
    apply(
        data,
        Action::MarkPayoutPaid {
            game: id(game),
            player: id(BETO),
        },
    );
}

fn setup(players: &[u128]) -> EliminationSetup {
    EliminationSetup {
        date: date(20),
        name: "Christmas".to_string(),
        bank: id(ANA),
        players: ids(players),
        buy_in: 1_000_000,
        starting_chips: 5_000,
        levels: default_levels(),
        split: vec![50, 30, 20],
    }
}

/// Creates the event and, if `start`, ticks every buy-in and starts it.
fn elimination(data: &mut AppData, event: u128, players: &[u128], start: bool) {
    apply(
        data,
        Action::CreateElimination {
            id: id(event),
            setup: setup(players),
        },
    );
    if start {
        for &player in players {
            apply(
                data,
                Action::SetBuyInPaid {
                    event: id(event),
                    player: id(player),
                    paid: true,
                },
            );
        }
        apply(data, Action::StartElimination { event: id(event) });
    }
}

fn knock_out(data: &mut AppData, event: u128, player: u128) {
    apply(
        data,
        Action::KnockOut {
            event: id(event),
            player: id(player),
        },
    );
}

/// Open, closed and reopened games, and events in all three stages.
fn sample() -> AppData {
    let mut data = AppData::default();
    for (n, name) in [(ANA, "Ana"), (BETO, "Beto"), (CARO, "Caro"), (DANI, "Dani")] {
        let name = name.to_string();
        apply(&mut data, Action::AddPlayer { id: id(n), name });
    }
    apply(
        &mut data,
        Action::CreateCashTourney {
            id: id(TOURNEY),
            name: "Winter".to_string(),
        },
    );

    cash_game(&mut data, 100, 4);
    close_cash(&mut data, 100);
    cash_game(&mut data, 200, 18);
    cash_game(&mut data, 300, 11);
    close_cash(&mut data, 300);
    apply(&mut data, Action::ReopenCashGame { game: id(300) });

    elimination(&mut data, 400, &[ANA, BETO, CARO, DANI], false);
    elimination(&mut data, 500, &[ANA, BETO, CARO, DANI], true);
    knock_out(&mut data, 500, DANI);
    elimination(&mut data, 600, &[ANA, BETO, CARO], true);
    knock_out(&mut data, 600, CARO);
    knock_out(&mut data, 600, ANA);
    apply(&mut data, Action::CloseElimination { event: id(600) });
    apply(
        &mut data,
        Action::MarkPrizePaid {
            event: id(600),
            player: id(BETO),
        },
    );
    data
}

fn export(data: &AppData) -> String {
    to_export(data, 1_234)
}

/// `sample` altered by `change` is refused on import for this reason.
#[track_caller]
fn damaged(change: impl FnOnce(&mut AppData), error: RuleError) {
    let mut data = sample();
    change(&mut data);
    assert_eq!(validate(&data), Err(error.clone()));
    assert_eq!(
        from_export(&export(&data)),
        Err(ImportError::Damaged(error))
    );
}

/// `sample` altered by `change` is still accepted, unchanged.
#[track_caller]
fn accepted(change: impl FnOnce(&mut AppData)) {
    let mut data = sample();
    change(&mut data);
    assert_eq!(from_export(&export(&data)), Ok(data));
}

#[test]
fn every_kind_of_record_survives_export_and_import() {
    let data = sample();
    assert_eq!(validate(&data), Ok(()));
    assert!(data.cash_games[CLOSED].closed);
    assert!(!data.cash_games[REOPENED].closed);
    assert!(!data.cash_games[REOPENED].seats[1].sent.is_empty());
    assert_eq!(data.eliminations[SETUP].stage, Stage::Setup);
    assert_eq!(data.eliminations[RUNNING].stage, Stage::Running);
    assert_eq!(data.eliminations[DONE].stage, Stage::Closed);

    assert_eq!(from_export(&export(&data)), Ok(data));
}

#[test]
fn an_empty_app_survives_export_and_import() {
    let data = AppData::default();
    assert_eq!(from_export(&export(&data)), Ok(data));
}

#[test]
fn the_file_names_the_app_its_version_and_the_time() {
    let text = export(&sample());
    assert!(
        text.starts_with(
            r#"{"app":"poker-tracker","format_version":2,"exported_at_ms":1234,"data":{"#
        ),
        "{text}"
    );
    assert_eq!(FORMAT_VERSION, 2);
    assert_eq!(export(&sample()), text);
}

#[test]
fn ignores_a_byte_order_mark_surrounding_space_and_unknown_fields() {
    let text = export(&sample());
    let marked = format!("\u{feff}{text}");
    assert_eq!(from_export(&marked), Ok(sample()));
    assert_eq!(from_export(&format!("\n  {text}\r\n\t")), Ok(sample()));
    assert_eq!(from_export(&format!("\u{feff}\r\n{text}\n")), Ok(sample()));

    let extended = text
        .replacen('{', r#"{"note":[1,{"a":null}],"#, 1)
        .replace(r#""hidden":false"#, r#""hidden":false,"nickname":"A""#);
    assert_ne!(extended, text);
    assert_eq!(from_export(&extended), Ok(sample()));
}

#[test]
fn refuses_files_that_are_not_ours() {
    let text = export(&sample());
    let half = &text[..text.len() / 2];
    let changed = |from: &str, to: &str| {
        let other = text.replacen(from, to, 1);
        assert_ne!(other, text, "{from}");
        other
    };
    let others = [
        String::new(),
        "   \n".to_string(),
        "\u{feff}".to_string(),
        "{}".to_string(),
        "null".to_string(),
        "hello".to_string(),
        r#"{"app":"chess","format_version":1,"data":{}}"#.to_string(),
        r#"{"name":"package","version":"1.0.0"}"#.to_string(),
        r#"["poker-tracker",2]"#.to_string(),
        half.to_string(),
        format!("{text} {{}}"),
        changed("poker-tracker", "Poker-Tracker"),
        changed(r#""app":"poker-tracker","#, ""),
        changed(r#""format_version":2,"#, ""),
        changed(r#""format_version":2"#, r#""format_version":0"#),
        changed(r#""format_version":2"#, r#""format_version":-1"#),
        changed(r#""format_version":2"#, r#""format_version":"1""#),
        changed(r#""data":"#, r#""dato":"#),
        changed(r#""players":["#, r#""people":["#),
        changed(r#""value":100}"#, r#""value":100.0}"#),
        changed(r#""hidden":false"#, r#""hidden":0"#),
        changed("2026-12-04", "2026-02-30"),
        r#"{"app":"poker-tracker","format_version":1,"data":[]}"#.to_string(),
    ];
    for other in others {
        assert_eq!(from_export(&other), Err(ImportError::NotOurFile), "{other}");
    }
}

#[test]
fn reports_a_newer_version_without_reading_its_data() {
    for data in [r#"{"players":3}"#, "7", "null"] {
        let text = format!(r#"{{"app":"poker-tracker","format_version":3,"data":{data}}}"#);
        assert_eq!(
            from_export(&text),
            Err(ImportError::NewerVersion { found: 3 })
        );
    }
    assert_eq!(
        from_export(r#"{"app":"poker-tracker","format_version":7}"#),
        Err(ImportError::NewerVersion { found: 7 })
    );
    let deep = format!("{}{}", "[".repeat(100_000), "]".repeat(100_000));
    let text = format!(r#"{{"app":"poker-tracker","format_version":3,"data":{deep}}}"#);
    assert_eq!(
        from_export(&text),
        Err(ImportError::NewerVersion { found: 3 })
    );
    assert_eq!(from_export(&deep), Err(ImportError::NotOurFile));
}

#[test]
fn refuses_bad_settings() {
    use RuleError::*;
    damaged(|d| d.settings.currency = String::new(), BadCurrency);
    damaged(|d| d.settings.currency = "EUROSS".to_string(), BadCurrency);
    damaged(|d| d.settings.currency = " $".to_string(), BadCurrency);
    damaged(|d| d.settings.chip_set.clear(), BadChipSet);
    damaged(
        |d| d.settings.chip_set = vec![chip("White", 100); MAX_CHIP_KINDS + 1],
        BadChipSet,
    );
    damaged(
        |d| d.settings.chip_set[0].color = "white".to_string(),
        BadChipSet,
    );
    damaged(
        |d| d.settings.chip_set[0].name = "White ".to_string(),
        BadChipSet,
    );
    damaged(
        |d| d.settings.chip_set[0].value = MAX_CHIP_VALUE + 1,
        BadChipSet,
    );
    damaged(
        |d| d.settings.chip_set[1].value = 55_000,
        ChipValuesNotMultiples,
    );
    damaged(|d| d.settings.usual_buy_in = 0, BadAmount);
    damaged(|d| d.settings.usual_buy_in = MAX_BUY_IN + 10_000, BadAmount);
    damaged(|d| d.settings.usual_buy_in = 10_001, NotAChipMultiple);
}

#[test]
fn refuses_bad_players_and_cash_tourneys() {
    use RuleError::*;
    damaged(|d| d.players[1].id = id(ANA), DuplicateId);
    damaged(|d| d.players[1].name = "aNA".to_string(), NameTaken);
    damaged(|d| d.players[0].name = String::new(), BadName);
    damaged(|d| d.players[0].name = "a".repeat(31), BadName);
    damaged(|d| d.players[0].name = "Ana ".to_string(), BadName);
    accepted(|d| d.players[0].name = "ñ".repeat(30));

    damaged(
        |d| d.cash_tourneys.push(d.cash_tourneys[0].clone()),
        DuplicateId,
    );
    damaged(|d| d.cash_tourneys[0].name = " ".to_string(), BadName);
    damaged(|d| d.cash_tourneys[0].name = " Winter".to_string(), BadName);
}

#[test]
fn refuses_missing_references() {
    use RuleError::NotFound;
    damaged(
        |d| {
            d.players.remove(1);
        },
        NotFound,
    );
    damaged(|d| d.cash_games[OPEN].bank = id(UNKNOWN), NotFound);
    damaged(
        |d| d.cash_games[OPEN].seats[0].player = id(UNKNOWN),
        NotFound,
    );
    damaged(|d| d.cash_games[OPEN].tourney = Some(id(UNKNOWN)), NotFound);
    damaged(|d| d.cash_tourneys.clear(), NotFound);
    damaged(|d| d.eliminations[SETUP].bank = id(UNKNOWN), NotFound);
    damaged(
        |d| d.eliminations[SETUP].entrants[0].player = id(UNKNOWN),
        NotFound,
    );
}

#[test]
fn refuses_a_bad_cash_game() {
    use RuleError::*;
    damaged(
        |d| d.cash_games[OPEN].id = d.cash_games[CLOSED].id,
        DuplicateId,
    );
    damaged(|d| d.cash_games[OPEN].name = Some(String::new()), BadName);
    damaged(
        |d| d.cash_games[OPEN].name = Some(" Friday".to_string()),
        BadName,
    );
    damaged(|d| d.cash_games[OPEN].name = Some("a".repeat(31)), BadName);
    accepted(|d| d.cash_games[OPEN].name = None);
    damaged(|d| d.cash_games[OPEN].chip_set.clear(), BadChipSet);
    damaged(
        |d| d.cash_games[OPEN].chip_set[0].name = " White".to_string(),
        BadChipSet,
    );
    damaged(|d| d.cash_games[OPEN].usual_buy_in = 0, BadAmount);
    damaged(|d| d.cash_games[OPEN].usual_buy_in = 150, NotAChipMultiple);
    damaged(
        |d| d.cash_games[OPEN].seats[1].player = id(ANA),
        AlreadySeated,
    );
}

#[test]
fn refuses_bad_buy_ins() {
    use RuleError::*;
    // In the same game, even on another seat.
    damaged(
        |d| {
            let seats = &mut d.cash_games[OPEN].seats;
            seats[1].buy_ins[0].id = seats[0].buy_ins[0].id;
        },
        DuplicateId,
    );
    accepted(|d| {
        d.cash_games[OPEN].seats[0].buy_ins[0].id = d.cash_games[CLOSED].seats[0].buy_ins[0].id;
    });
    damaged(
        |d| d.cash_games[OPEN].seats[0].buy_ins[0].amount = 0,
        BadAmount,
    );
    damaged(
        |d| d.cash_games[OPEN].seats[0].buy_ins[0].amount = -100,
        BadAmount,
    );
    damaged(
        |d| d.cash_games[OPEN].seats[0].buy_ins[0].amount = MAX_BUY_IN + 100,
        BadAmount,
    );
    damaged(
        |d| d.cash_games[OPEN].seats[0].buy_ins[0].amount = 150,
        NotAChipMultiple,
    );
}

#[test]
fn refuses_bad_counts() {
    use RuleError::*;
    damaged(
        |d| {
            let seat = &mut d.cash_games[OPEN].seats[0];
            seat.buy_ins.clear();
            seat.count = Some(vec![0; 4]);
        },
        NoBuyIns,
    );
    damaged(
        |d| d.cash_games[OPEN].seats[0].count = Some(vec![0; 3]),
        BadCount,
    );
    damaged(
        |d| d.cash_games[OPEN].seats[0].count = Some(vec![0; 5]),
        BadCount,
    );
    damaged(
        |d| d.cash_games[OPEN].seats[0].count = Some(vec![MAX_CHIP_COUNT + 1, 0, 0, 0]),
        BadCount,
    );
    accepted(|d| d.cash_games[OPEN].seats[0].count = Some(vec![MAX_CHIP_COUNT, 0, 0, 0]));
}

#[test]
fn refuses_a_closed_game_that_would_not_close() {
    use RuleError::*;
    // Beto with one more $1 chip than the bank received.
    damaged(
        |d| d.cash_games[CLOSED].seats[1].count = Some(vec![1, 0, 0, 3]),
        ChipsDoNotMatch { difference: -100 },
    );
    damaged(
        |d| d.cash_games[CLOSED].seats[2].count = None,
        NotEveryoneCounted,
    );
    damaged(|d| d.cash_games[CLOSED].seats.clear(), NoBuyIns);
}

#[test]
fn checks_what_was_sent_in_cash_games() {
    // Whoever it is now, someone else may have been the bank, and the game may have
    // been reopened and closed with anything in it since.
    for game in [OPEN, CLOSED, REOPENED] {
        for seat in [0, 1, 2] {
            for sent in [1, 7, 1_000_000, MAX_POT] {
                accepted(|d| d.cash_games[game].seats[seat].sent = vec![sent]);
                accepted(|d| d.cash_games[game].seats[seat].sent = vec![sent, 0, sent]);
                damaged(
                    |d| d.cash_games[game].seats[seat].sent = vec![sent, sent],
                    RuleError::BadPaidTick,
                );
            }
            for sent in [0, -1, MAX_POT + 1] {
                damaged(
                    |d| d.cash_games[game].seats[seat].sent = vec![sent],
                    RuleError::BadPaidTick,
                );
            }
        }
    }
}

#[test]
fn refuses_more_money_than_a_game_can_hold() {
    use RuleError::*;
    let buy_ins = |count: u128| -> Vec<BuyIn> {
        let buy_in = |n| BuyIn {
            id: id(10_000 + n),
            amount: MAX_BUY_IN,
            at_ms: 0,
        };
        (0..count).map(buy_in).collect()
    };
    let fill = |d: &mut AppData, count| {
        let seats = &mut d.cash_games[OPEN].seats;
        for seat in seats.iter_mut() {
            seat.buy_ins.clear();
        }
        seats[0].buy_ins = buy_ins(count);
    };
    accepted(|d| fill(d, 1_000));
    damaged(|d| fill(d, 1_001), TooMuchMoney);

    let fill = |d: &mut AppData, count: u128| {
        let event = &mut d.eliminations[SETUP];
        event.buy_in = MAX_BUY_IN;
        event.entrants = (0..count)
            .map(|n| Entrant {
                player: id(20_000 + n),
                buy_in_paid: false,
                prize_sent: vec![],
            })
            .collect();
        d.players.extend((0..count).map(|n| Player {
            id: id(20_000 + n),
            name: format!("Player {n}"),
            hidden: false,
        }));
    };
    accepted(|d| fill(d, 1_000));
    damaged(|d| fill(d, 1_001), TooMuchMoney);
}

#[test]
fn refuses_a_bad_elimination_setup_at_any_stage() {
    use RuleError::*;
    damaged(
        |d| d.eliminations[RUNNING].id = d.eliminations[SETUP].id,
        DuplicateId,
    );
    for event in [SETUP, RUNNING, DONE] {
        damaged(|d| d.eliminations[event].name = String::new(), BadName);
        damaged(|d| d.eliminations[event].name = "a ".to_string(), BadName);
        damaged(|d| d.eliminations[event].buy_in = 0, BadAmount);
        damaged(|d| d.eliminations[event].buy_in = MAX_BUY_IN + 1, BadAmount);
        damaged(|d| d.eliminations[event].starting_chips = 0, BadAmount);
        damaged(
            |d| d.eliminations[event].starting_chips = MAX_STARTING_CHIPS + 1,
            BadAmount,
        );
        damaged(|d| d.eliminations[event].levels.clear(), BadLevels);
        damaged(
            |d| {
                let level = d.eliminations[event].levels[0].clone();
                d.eliminations[event].levels = vec![level; MAX_LEVELS + 1];
            },
            BadLevels,
        );
        damaged(|d| d.eliminations[event].levels[0].small = 0, BadLevels);
        damaged(|d| d.eliminations[event].levels[0].big = 1, BadLevels);
        damaged(|d| d.eliminations[event].levels[0].minutes = 0, BadLevels);
        damaged(
            |d| d.eliminations[event].levels[0].minutes = MAX_LEVEL_MINUTES + 1,
            BadLevels,
        );
        damaged(|d| d.eliminations[event].split = vec![50, 30, 10], BadSplit);
        damaged(|d| d.eliminations[event].split = vec![100, 0], BadSplit);
        damaged(|d| d.eliminations[event].split.clear(), BadSplit);
        damaged(
            |d| d.eliminations[event].entrants[1].player = id(ANA),
            AlreadySeated,
        );
    }
}

#[test]
fn refuses_an_event_in_setup_that_has_already_begun() {
    use RuleError::*;
    damaged(
        |d| d.eliminations[SETUP].knocked_out = ids(&[ANA]),
        NotRunning,
    );
    damaged(
        |d| d.eliminations[SETUP].timer.running_since = Some(1),
        BadTimer,
    );
    damaged(|d| d.eliminations[SETUP].timer.level = 1, BadTimer);
    damaged(|d| d.eliminations[SETUP].timer.elapsed_ms = 1, BadTimer);
    damaged(
        |d| d.eliminations[SETUP].entrants[0].prize_sent = vec![1],
        BadPaidTick,
    );
    // More places than players is allowed until the start.
    accepted(|d| d.eliminations[SETUP].entrants.truncate(1));
}

#[test]
fn refuses_a_started_event_that_could_not_have_started() {
    use RuleError::*;
    for event in [RUNNING, DONE] {
        damaged(
            |d| {
                let event = &mut d.eliminations[event];
                event.entrants.truncate(1);
                event.knocked_out.clear();
                event.split = vec![100];
            },
            NotEnoughPlayers,
        );
        damaged(
            |d| d.eliminations[event].entrants[0].buy_in_paid = false,
            BuyInsNotPaid,
        );
        damaged(|d| d.eliminations[event].split = vec![20; 5], BadSplit);
    }
}

#[test]
fn refuses_impossible_knockouts() {
    use RuleError::*;
    damaged(
        |d| d.eliminations[RUNNING].knocked_out = ids(&[UNKNOWN]),
        NotFound,
    );
    damaged(
        |d| d.eliminations[RUNNING].knocked_out = ids(&[DANI, DANI]),
        AlreadyOut,
    );
    damaged(
        |d| d.eliminations[RUNNING].knocked_out = ids(&[ANA, BETO, CARO, DANI]),
        OnePlayerLeft,
    );
    damaged(
        |d| d.eliminations[DONE].knocked_out = ids(&[ANA]),
        StillPlaying,
    );
}

#[test]
fn refuses_an_impossible_timer() {
    use RuleError::*;
    let levels = default_levels().len();
    for event in [RUNNING, DONE] {
        damaged(|d| d.eliminations[event].timer.level = levels, BadLevels);
        damaged(|d| d.eliminations[event].timer.elapsed_ms = -1, BadTimer);
    }
    accepted(|d| d.eliminations[RUNNING].timer.level = levels - 1);
    // The next level begins when the time of one is up, but not after the last.
    let quarter = 15 * 60_000;
    let at = |level, elapsed_ms, running_since| {
        move |d: &mut AppData| {
            d.eliminations[RUNNING].timer = Timer {
                level,
                elapsed_ms,
                running_since,
            }
        }
    };
    accepted(at(0, quarter - 1, None));
    damaged(at(0, quarter, None), BadTimer);
    accepted(at(levels - 1, quarter, None));
    damaged(at(levels - 1, quarter + 1, None), BadTimer);
    for since in [0, MAX_TIME_MS] {
        accepted(at(0, 0, Some(since)));
    }
    for since in [-1, MAX_TIME_MS + 1] {
        damaged(at(0, 0, Some(since)), BadTimer);
    }
    // One player left, so the timer is paused.
    damaged(
        |d| d.eliminations[DONE].timer.running_since = Some(1),
        OnePlayerLeft,
    );
    damaged(
        |d| {
            let event = &mut d.eliminations[RUNNING];
            event.knocked_out = ids(&[ANA, BETO, CARO]);
            event.timer.running_since = Some(1);
        },
        OnePlayerLeft,
    );
}

#[test]
fn checks_the_prizes_sent() {
    let bad = RuleError::BadPaidTick;
    // Three players, so a pot of $30,000.
    for sent in [0, -1, 1, 3_000_100] {
        for event in [RUNNING, DONE] {
            damaged(
                |d| d.eliminations[event].entrants[1].prize_sent = vec![sent],
                bad.clone(),
            );
        }
    }
    // Any prize of any split, since the event may have been reopened.
    for sent in [30_000, 900_000, 3_000_000] {
        accepted(|d| d.eliminations[DONE].entrants[1].prize_sent = vec![sent]);
        accepted(|d| d.eliminations[DONE].entrants[2].prize_sent = vec![sent, 0]);
        damaged(
            |d| d.eliminations[DONE].entrants[2].prize_sent = vec![sent, sent],
            bad.clone(),
        );
    }
    // Ana is the bank since the start, so no prize was ever sent to them.
    damaged(
        |d| d.eliminations[DONE].entrants[0].prize_sent = vec![900_000],
        bad,
    );
}

/// Every way to cut `left` percent into up to `places` more places.
fn splits(places: usize, left: u8, split: &mut Vec<u8>, found: &mut HashSet<Vec<u8>>) {
    if left == 0 {
        found.insert(split.clone());
    } else if places > 0 {
        for percent in 1..=left {
            split.push(percent);
            splits(places - 1, left - percent, split, found);
            split.pop();
        }
    }
}

#[test]
fn exactly_the_possible_prizes_can_have_been_sent() {
    for (players, buy_ins) in [(2, &[1, 50, 99, 173][..]), (3, &[1, 33, 67, 111])] {
        let mut all = HashSet::new();
        splits(players, 100, &mut Vec::new(), &mut all);
        for &buy_in in buy_ins {
            let pot = buy_in * players as Cents;
            let possible: HashSet<Cents> =
                all.iter().flat_map(|split| prizes(pot, split)).collect();
            let mut data = sample();
            let event = &mut data.eliminations[DONE];
            event.buy_in = buy_in;
            event.entrants.truncate(players);
            event.knocked_out = ids(&[CARO, ANA][3 - players..]);
            event.split = vec![100];
            for sent in 0..=pot + 1 {
                data.eliminations[DONE].entrants[1].prize_sent = vec![sent];
                assert_eq!(
                    validate(&data).is_ok(),
                    sent > 0 && possible.contains(&sent),
                    "{sent} of {pot} for {players}"
                );
            }
        }
    }
}

#[test]
fn summarizes_what_a_file_holds() {
    let mut data = sample();
    let expected = DataSummary {
        players: 4,
        cash_games: 3,
        cash_tourneys: 1,
        eliminations: 3,
        latest: Some(date(20)),
    };
    assert_eq!(summarize(&data), expected);

    // The latest date counts at any stage and of either kind.
    data.eliminations[SETUP].date = date(30);
    assert_eq!(summarize(&data).latest, Some(date(30)));
    data.cash_games[OPEN].date = date(31);
    assert_eq!(summarize(&data).latest, Some(date(31)));

    let empty = summarize(&AppData::default());
    assert_eq!((empty.players, empty.latest), (0, None));
}

/// `sample` with a game that has no name and no tourney, so that every
/// optional field is written both filled and empty.
fn every_field() -> AppData {
    let mut data = sample();
    apply(
        &mut data,
        Action::CreateCashGame {
            id: id(700),
            date: date(2),
            name: String::new(),
            bank: id(ANA),
            tourney: None,
            chip_set: chips(),
            usual_buy_in: 1_000_000,
            players: ids(&[BETO]),
        },
    );
    data.players
        .extend(v2::data().players.into_iter().map(|player| Player {
            name: format!("Old {}", player.name),
            ..player
        }));
    data.cash_games.extend(v2::data().cash_games.pop());
    let games = &data.cash_games;
    let handovers = || games.iter().flat_map(|game| &game.handovers);
    let seats = || games.iter().flat_map(|game| &game.seats);
    let events = &data.eliminations;
    let entrants = || events.iter().flat_map(|event| &event.entrants);
    for filled in [true, false] {
        assert!(games.iter().any(|game| game.name.is_some() == filled));
        assert!(games.iter().any(|game| game.tourney.is_some() == filled));
        assert!(seats().any(|seat| seat.count.is_some() == filled));
        assert!(seats().any(|seat| seat.sent.is_empty() != filled));
        assert!(seats().any(|seat| seat.cash_outs.is_empty() != filled));
        assert!(games.iter().any(|game| game.handovers.is_empty() != filled));
        assert!(handovers().any(|handover| handover.cash_out.is_some() == filled));
        assert!(entrants().any(|entrant| entrant.prize_sent.is_empty() != filled));
        assert!(
            events
                .iter()
                .any(|event| event.timer.running_since.is_some() == filled)
        );
    }
    data
}

/// The JSON pointer of every object in `value`, itself at `path`.
fn objects(value: &Value, path: String, found: &mut Vec<String>) {
    match value {
        Value::Object(fields) => {
            for (key, field) in fields {
                objects(field, format!("{path}/{key}"), found);
            }
            found.push(path);
        }
        Value::Array(items) => {
            for (i, item) in items.iter().enumerate() {
                objects(item, format!("{path}/{i}"), found);
            }
        }
        _ => {}
    }
}

/// The export of `every_field` as JSON, and where its objects are.
fn exported_objects() -> (Value, Vec<String>) {
    let file: Value = serde_json::from_str(&export(&every_field())).unwrap();
    let mut found = Vec::new();
    objects(&file, String::new(), &mut found);
    (file, found)
}

/// The JSON pointer of every value in `value` that `wanted` picks.
fn leaves(value: &Value, path: String, wanted: fn(&Value) -> bool, found: &mut Vec<String>) {
    match value {
        Value::Object(fields) => {
            for (key, field) in fields {
                leaves(field, format!("{path}/{key}"), wanted, found);
            }
        }
        Value::Array(items) => {
            for (i, item) in items.iter().enumerate() {
                leaves(item, format!("{path}/{i}"), wanted, found);
            }
        }
        _ if wanted(value) => found.push(path),
        _ => {}
    }
}

/// The largest whole number the page can read, `Number.MAX_SAFE_INTEGER`.
const PAGE_MAX: i64 = (1 << 53) - 1;

/// The fields at `paths`, each once, without the places in lists.
fn field_names(paths: &[String]) -> Vec<String> {
    let name = |path: &String| {
        let parts = path
            .split('/')
            .filter(|part| part.parse::<usize>().is_err());
        parts.collect::<Vec<_>>().join("/")
    };
    let names: std::collections::BTreeSet<String> = paths.iter().map(name).collect();
    names.into_iter().collect()
}

#[test]
fn refuses_every_number_the_page_cannot_read() {
    let (file, _) = exported_objects();
    let mut numbers = Vec::new();
    leaves(&file, String::new(), Value::is_number, &mut numbers);
    // The first two never reach the page.
    numbers.retain(|path| path != "/format_version" && path != "/exported_at_ms");
    assert_eq!(
        field_names(&numbers),
        [
            "/data/cash_games/chip_set/value",
            "/data/cash_games/handovers/amount",
            "/data/cash_games/handovers/at_ms",
            "/data/cash_games/handovers/before/buy_ins",
            "/data/cash_games/handovers/before/cash_outs",
            "/data/cash_games/handovers/before/sent",
            "/data/cash_games/handovers/from_sent",
            "/data/cash_games/handovers/kept",
            "/data/cash_games/seats/buy_ins/amount",
            "/data/cash_games/seats/buy_ins/at_ms",
            "/data/cash_games/seats/cash_outs/at_ms",
            "/data/cash_games/seats/cash_outs/buy_ins",
            "/data/cash_games/seats/cash_outs/counts",
            "/data/cash_games/seats/count",
            "/data/cash_games/seats/sent",
            "/data/cash_games/usual_buy_in",
            "/data/eliminations/buy_in",
            "/data/eliminations/entrants/prize_sent",
            "/data/eliminations/levels/big",
            "/data/eliminations/levels/minutes",
            "/data/eliminations/levels/small",
            "/data/eliminations/split",
            "/data/eliminations/starting_chips",
            "/data/eliminations/timer/elapsed_ms",
            "/data/eliminations/timer/level",
            "/data/eliminations/timer/running_since",
            "/data/settings/chip_set/value",
            "/data/settings/usual_buy_in",
        ]
    );
    for path in numbers {
        for bad in [PAGE_MAX, PAGE_MAX + 1, i64::MAX, -1, i64::MIN] {
            let mut changed = file.clone();
            *changed.pointer_mut(&path).unwrap() = bad.into();
            assert!(
                from_export(&changed.to_string()).is_err(),
                "{path} as {bad} was accepted"
            );
        }
    }
}

#[test]
fn refuses_every_date_the_page_cannot_show() {
    let (file, _) = exported_objects();
    let is_date = |value: &Value| {
        let text = value.as_str().unwrap_or_default();
        text.parse::<NaiveDate>().is_ok()
    };
    let mut dates = Vec::new();
    leaves(&file, String::new(), is_date, &mut dates);
    let names = field_names(&dates);
    assert_eq!(names, ["/data/cash_games/date", "/data/eliminations/date"]);
    for path in dates {
        let with = |date: &str| {
            let mut changed = file.clone();
            *changed.pointer_mut(&path).unwrap() = date.into();
            from_export(&changed.to_string())
        };
        for good in ["0001-01-01", "9999-12-31"] {
            assert!(with(good).is_ok(), "{path} as {good}");
        }
        for bad in ["0000-12-31", "-0001-01-01", "+10000-01-01", "+262142-12-31"] {
            let error = ImportError::Damaged(RuleError::BadDate);
            assert_eq!(with(bad), Err(error), "{path} as {bad}");
        }
    }
}

#[test]
fn actions_refuse_dates_and_hold_times_that_cannot_be_stored() {
    let mut data = sample();
    let far = NaiveDate::from_ymd_opt(10_000, 1, 1).unwrap();
    let name = "Friday".to_string();
    let before = data.clone();
    for action in [
        Action::EditCashGame {
            id: id(200),
            date: far,
            name: name.clone(),
        },
        Action::EditEliminationDetails {
            id: id(400),
            date: far,
            name: name.clone(),
        },
        Action::CreateElimination {
            id: id(900),
            setup: EliminationSetup {
                date: far,
                ..setup(&[ANA])
            },
        },
        Action::CreateCashGame {
            id: id(900),
            date: far,
            name,
            bank: id(ANA),
            tourney: None,
            chip_set: chips(),
            usual_buy_in: 1_000_000,
            players: vec![],
        },
    ] {
        assert_eq!(data.apply(action, 0), Err(RuleError::BadDate));
    }
    assert_eq!(data, before);
    for (n, now_ms, stored) in [(1, i64::MAX, MAX_TIME_MS), (2, i64::MIN, 0)] {
        let action = Action::AddBuyIn {
            game: id(200),
            player: id(ANA),
            buy_in: id(900 + n),
            amount: 1_000_000,
        };
        data.apply(action, now_ms).unwrap();
        let buy_ins = &data.cash_games[OPEN].seats[0].buy_ins;
        assert_eq!(buy_ins.last().unwrap().at_ms, stored);
    }
}

#[test]
fn refuses_a_file_missing_any_key_we_write() {
    let (file, paths) = exported_objects();
    let mut tried = HashSet::new();
    let mut passed = Vec::new();
    for path in &paths {
        let keys = file.pointer(path).unwrap().as_object().unwrap().keys();
        for key in keys {
            for renamed in [false, true] {
                let mut other = file.clone();
                let fields = other.pointer_mut(path).unwrap().as_object_mut().unwrap();
                let value = fields.remove(key).unwrap();
                if renamed {
                    fields.insert(format!("{key}_"), value);
                }
                if from_export(&other.to_string()) != Err(ImportError::NotOurFile) {
                    passed.push(format!("{path}/{key} renamed: {renamed}"));
                }
            }
            tried.insert(key.clone());
        }
    }
    assert!(
        passed.is_empty(),
        "{} accepted: {:#?}",
        passed.len(),
        &passed[..passed.len().min(20)]
    );
    for key in [
        "exported_at_ms",
        "name",
        "tourney",
        "count",
        "sent",
        "prize_sent",
        "cash_outs",
        "handovers",
        "cash_out",
        "from_sent",
        "before",
        "running_since",
        "theme",
        "at_ms",
        "minutes",
    ] {
        assert!(tried.contains(key), "{key}");
    }
}

#[test]
fn ignores_extra_keys_at_every_level() {
    let (mut file, paths) = exported_objects();
    for path in &paths {
        let fields = file.pointer_mut(path).unwrap().as_object_mut().unwrap();
        fields.insert("extra".to_string(), json!([{ "deep": null }]));
    }
    assert_eq!(from_export(&file.to_string()), Ok(every_field()));
}

#[test]
fn refuses_records_written_as_arrays() {
    let file: Value = serde_json::from_str(&export(&sample())).unwrap();
    for (path, fields) in [
        (
            "/data",
            &[
                "players",
                "cash_games",
                "cash_tourneys",
                "eliminations",
                "settings",
            ][..],
        ),
        ("/data/players/0", &["id", "name", "hidden"]),
        (
            "/data/settings",
            &["currency", "theme", "chip_set", "usual_buy_in"],
        ),
    ] {
        let mut other = file.clone();
        let record = other.pointer_mut(path).unwrap();
        *record = fields.iter().map(|&field| record[field].clone()).collect();
        assert_eq!(
            from_export(&other.to_string()),
            Err(ImportError::NotOurFile),
            "{path}"
        );
    }
}

#[test]
fn refuses_a_key_written_twice() {
    let text = export(&sample());
    let twice = text.replacen(r#""sent":[1500000]"#, r#""sent":[1500000],"sent":[]"#, 1);
    assert_ne!(twice, text);
    assert_eq!(from_export(&twice), Err(ImportError::NotOurFile));
}

#[test]
fn any_larger_whole_version_is_newer() {
    let version = |version: &str| {
        from_export(&format!(
            r#"{{"app":"poker-tracker","format_version":{version}}}"#
        ))
    };
    let largest = u128::MAX.to_string();
    for (written, found) in [
        ("4294967295", u32::MAX),
        ("4294967296", u32::MAX),
        ("99999999999999999999", u32::MAX),
        (largest.as_str(), u32::MAX),
        ("3", 3),
    ] {
        assert_eq!(
            version(written),
            Err(ImportError::NewerVersion { found }),
            "{written}"
        );
    }
    // Too large for the parser to tell from a number like 1e400.
    let huge = "9".repeat(400);
    for written in [
        huge.as_str(),
        "1e20",
        "1e400",
        "-2",
        "-99999999999999999999",
        "2.5",
        "2.0",
        "2e3",
        "\"2\"",
        "null",
        "true",
        "[2]",
    ] {
        assert_eq!(version(written), Err(ImportError::NotOurFile), "{written}");
    }
}

/// The key serde_json's `Value` reads as "parse this string", when its
/// `raw_value` feature is on. The app's builds have it on, through Tauri, and so
/// do these tests.
const TOKEN: &str = "$serde_json::private::RawValue";

/// `levels` of token objects, each holding the next as a string of JSON inside
/// 100 arrays. Read as ordinary JSON it is shallow. Read as the token asks, it
/// is 100 times `levels` deep.
fn token_chain(key: &str, levels: usize) -> String {
    let mut inner = "0".to_string();
    let mut object = String::new();
    for _ in 0..levels {
        object = format!(r#"{{"{key}":{}}}"#, Value::from(inner));
        inner = format!("{}{object}{}", "[".repeat(100), "]".repeat(100));
    }
    object
}

/// `TOKEN` with every character written as a `\u` escape.
fn escaped_token() -> String {
    TOKEN
        .chars()
        .map(|c| format!("\\u{:04x}", u32::from(c)))
        .collect()
}

/// `sample`'s export with `value` under an extra key of the file, of `data` and
/// of a player.
fn with_extra(value: &str) -> [String; 3] {
    let text = export(&sample());
    let extra = format!(r#""extra":{value},"#);
    ["{", r#""data":{"#, r#""players":[{"#].map(|before| {
        let other = text.replacen(before, &format!("{before}{extra}"), 1);
        assert_ne!(other, text);
        other
    })
}

#[test]
fn the_raw_value_token_is_a_key_like_any_other() {
    // Without the feature this test would prove nothing.
    let special: Value = serde_json::from_str(&format!(r#"{{"{TOKEN}":"1"}}"#)).unwrap();
    assert_eq!(special, json!(1));

    let deep = format!("{}{}", "[".repeat(200), "]".repeat(200));
    for key in [TOKEN.to_string(), escaped_token()] {
        let values = [
            token_chain(&key, 16),
            format!(r#"{{"{key}":"not json"}}"#),
            format!(r#"{{"{key}":"{deep}"}}"#),
            format!(r#"{{"{key}":7,"other":[]}}"#),
        ];
        for value in values {
            for text in with_extra(&value) {
                assert_eq!(from_export(&text), Ok(sample()), "{key} {value:.80}");
            }
        }
    }
}

#[test]
fn refuses_data_nested_past_the_limit() {
    let deep = format!("{}{}", "[".repeat(100_000), "]".repeat(100_000));
    let [file, data, player] = with_extra(&deep);
    // Extra keys beside `data` are skipped without recursion.
    assert_eq!(from_export(&file), Ok(sample()));
    assert_eq!(from_export(&data), Err(ImportError::NotOurFile));
    assert_eq!(from_export(&player), Err(ImportError::NotOurFile));
}

/// A small fixed-seed generator (xorshift), so failures repeat.
struct Random(u64);

impl Random {
    /// A number from 0 to `count - 1`.
    fn below(&mut self, count: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % count as u64) as usize
    }

    /// True about once in `times`.
    fn one_in(&mut self, times: usize) -> bool {
        self.below(times) == 0
    }

    fn pick<T: Clone>(&mut self, from: &[T]) -> T {
        from[self.below(from.len())].clone()
    }

    /// An ID from the pool of `count` IDs from `first`. Small pools make
    /// generated actions meet: repeated IDs, and ones that match nothing.
    fn id(&mut self, first: u128, count: usize) -> Id {
        id(first + self.below(count) as u128)
    }

    /// Usually one of `known`, sometimes any of the pool.
    fn known(&mut self, known: &[Id], first: u128, count: usize) -> Id {
        if known.is_empty() || self.one_in(12) {
            self.id(first, count)
        } else {
            self.pick(known)
        }
    }

    fn name(&mut self) -> String {
        let long = "x".repeat(31);
        let names = [
            "Ana", "ana", " Beto ", "Caro", "Dani", "Eli", "Fede", "Gabi", "Hugo", "Ines", "Ñandú",
            "ÑANDÚ", "Juan", "Kike", "Lalo", "", "  ", &long,
        ];
        self.pick(&names).to_string()
    }

    fn date(&mut self) -> NaiveDate {
        date(1 + self.below(28) as u32)
    }

    fn amount(&mut self) -> Cents {
        if self.one_in(10) {
            self.pick(&[0, -100, 1, 150, MAX_BUY_IN, MAX_BUY_IN + 100])
        } else {
            self.pick(&[10_000, 50_000, 100_000, 500_000, 1_000_000])
        }
    }

    fn chip_set(&mut self) -> Vec<ChipKind> {
        match self.below(8) {
            0 => Vec::new(),
            1 => vec![chip("White", 300), chip("Red", 500)],
            2 => vec![chip(" White ", 100), chip("Red", 500)],
            3 => vec![chip("Only", 10_000)],
            4 => Settings::default().chip_set,
            _ => chips(),
        }
    }

    fn players(&mut self) -> Vec<Id> {
        let mut players = Vec::new();
        for _ in 0..self.below(7) {
            let player = self.id(1, PLAYERS);
            // A repeated player now and then, which is refused.
            if !players.contains(&player) || self.one_in(20) {
                players.push(player);
            }
        }
        players
    }

    fn setup(&mut self) -> EliminationSetup {
        let mut setup = setup(&[]);
        setup.date = self.date();
        setup.name = self.name();
        setup.bank = self.id(1, PLAYERS);
        setup.players = self.players();
        setup.buy_in = self.amount();
        setup.starting_chips = self.pick(&[5_000, 5_000, 1, 0]);
        setup.split = self.split();
        setup.levels.truncate(self.pick(&[8, 8, 2, 1, 0]));
        setup
    }

    /// Usually how often something was marked as sent to `player`.
    fn marks(&mut self, data: &AppData, of: Id, player: Id) -> usize {
        let marks = sent(data).get(&(of, player)).map_or(0, Vec::len);
        if self.one_in(4) { self.below(4) } else { marks }
    }

    fn split(&mut self) -> Vec<u8> {
        let splits: [&[u8]; 6] = [
            &[100],
            &[70, 30],
            &[50, 30, 20],
            &[100],
            &[50, 30, 10],
            &[20, 20, 20, 20, 20],
        ];
        self.pick(&splits).to_vec()
    }
}

const PLAYERS: usize = 12;
const GAMES: usize = 4;
const TOURNEYS: usize = 3;
const EVENTS: usize = 4;
const GAME_IDS: u128 = 100;
const TOURNEY_IDS: u128 = 200;
const EVENT_IDS: u128 = 300;
const BUY_IN_IDS: u128 = 1_000;
const CASH_OUT_IDS: u128 = 2_000;
const HANDOVER_IDS: u128 = 3_000;

const KINDS: usize = 43;

/// Which variant `action` is. A new one fails to compile here, so that the
/// generator gets it too.
fn kind(action: &Action) -> usize {
    use Action::*;
    match action {
        AddPlayer { .. } => 0,
        RenamePlayer { .. } => 1,
        SetPlayerHidden { .. } => 2,
        DeletePlayer { .. } => 3,
        UpdateSettings { .. } => 4,
        CreateCashGame { .. } => 5,
        EditCashGame { .. } => 6,
        SetCashBank { .. } => 7,
        SetChipsAndBuyIn { .. } => 8,
        DeleteElimination { .. } => 9,
        AddSeat { .. } => 10,
        RemoveSeat { .. } => 11,
        AddBuyIn { .. } => 12,
        DeleteBuyIn { .. } => 13,
        SetCount { .. } => 14,
        CloseCashGame { .. } => 15,
        ReopenCashGame { .. } => 16,
        MarkPayoutPaid { .. } => 17,
        DeleteCashGame { .. } => 18,
        CreateCashTourney { .. } => 19,
        RenameCashTourney { .. } => 20,
        DeleteCashTourney { .. } => 21,
        CreateElimination { .. } => 22,
        EditElimination { .. } => 23,
        EditEliminationDetails { .. } => 24,
        SetBuyInPaid { .. } => 25,
        StartElimination { .. } => 26,
        KnockOut { .. } => 27,
        UndoKnockOut { .. } => 28,
        PauseTimer { .. } => 29,
        ResumeTimer { .. } => 30,
        SetLevel { .. } => 31,
        SetSplit { .. } => 32,
        CloseElimination { .. } => 33,
        ReopenElimination { .. } => 34,
        MarkPrizePaid { .. } => 35,
        SetCashGameTourney { .. } => 36,
        CashOut { .. } => 37,
        UndoCashOut { .. } => 38,
        UnmarkPayout { .. } => 39,
        UnmarkPrize { .. } => 40,
        HandOverBank { .. } => 41,
        UndoHandover { .. } => 42,
    }
}

/// How often each kind is tried, against the others.
fn weight(kind: usize) -> usize {
    match kind {
        // Deletions are rare, so that games and events live long enough.
        9 | 18 | 21 => 1,
        3 => 3,
        // Steps towards closing are common.
        12 | 14 | 25 | 27 => 30,
        37 => 12,
        15 | 26 | 33 => 16,
        _ => 6,
    }
}

/// Counts for a seat of `game`: often exactly what balances the game, if this
/// is the last player to count.
fn counts(random: &mut Random, game: &CashGame, player: Id) -> Option<Vec<u32>> {
    if random.one_in(12) {
        return None;
    }
    let mut counts = vec![0; game.chip_set.len()];
    let summary = cash_summary(game);
    let others: Cents = game
        .seats
        .iter()
        .filter(|seat| seat.player != player)
        .filter_map(|seat| Some(chips_value(&game.chip_set, seat.count.as_ref()?)))
        .sum();
    let left = (on_table(game) - others).max(0);
    let last = summary
        .rows
        .iter()
        .all(|row| row.player == player || row.total_in == 0 || row.payout.is_some());
    let wanted = if last {
        left
    } else {
        left / (1 + random.below(3) as Cents)
    };
    // The smallest chip makes up any buy-in exactly.
    if let Some((i, chip)) = game
        .chip_set
        .iter()
        .enumerate()
        .min_by_key(|(_, chip)| chip.value)
    {
        counts[i] = (wanted / chip.value).min(MAX_CHIP_COUNT.into()) as u32;
    }
    if random.one_in(15) {
        counts.push(MAX_CHIP_COUNT + 1);
    }
    Some(counts)
}

/// An action of the given kind, mostly aimed at what `data` holds.
fn generate(random: &mut Random, data: &AppData, kind: usize) -> Action {
    use Action::*;
    let players: Vec<Id> = data.players.iter().map(|player| player.id).collect();
    let tourneys: Vec<Id> = data
        .cash_tourneys
        .iter()
        .map(|tourney| tourney.id)
        .collect();
    let player = random.known(&players, 1, PLAYERS);
    let tourney = random.known(&tourneys, TOURNEY_IDS, TOURNEYS);
    let maybe_tourney = random.one_in(2).then_some(tourney);

    // Prefer a game that the action can apply to.
    let wants_closed = matches!(kind, 16 | 17 | 39);
    let fitting: Vec<Id> = data
        .cash_games
        .iter()
        // Those who left are paid in open games too.
        .filter(|game| {
            let someone_left = game.seats.iter().any(|seat| !seat.cash_outs.is_empty());
            game.closed == wants_closed || matches!(kind, 17 | 39) && someone_left
        })
        .map(|game| game.id)
        .collect();
    let game = random.known(&fitting, GAME_IDS, GAMES);
    let found = data.cash_games.iter().find(|other| other.id == game);
    let seated: Vec<Id> = found
        .iter()
        .flat_map(|game| game.seats.iter().map(|seat| seat.player))
        .collect();
    let seat = random.known(&seated, 1, PLAYERS);
    let recorded: Vec<Id> = found
        .iter()
        .flat_map(|game| game.seats.iter())
        .flat_map(|seat| seat.buy_ins.iter().map(|buy_in| buy_in.id))
        .collect();

    let cash_outs: Vec<Id> = found
        .iter()
        .flat_map(|game| game.seats.iter())
        .flat_map(|seat| seat.cash_outs.iter().map(|cash_out| cash_out.id))
        .collect();

    let handovers: Vec<Id> = found
        .iter()
        .flat_map(|game| game.handovers.iter().map(|handover| handover.id))
        .collect();

    let stage = match kind {
        23 | 25 | 26 => Stage::Setup,
        34 | 35 | 40 => Stage::Closed,
        _ => Stage::Running,
    };
    let fitting: Vec<Id> = data
        .eliminations
        .iter()
        .filter(|event| event.stage == stage)
        .map(|event| event.id)
        .collect();
    let event = random.known(&fitting, EVENT_IDS, EVENTS);
    let found_event = data.eliminations.iter().find(|other| other.id == event);
    let entered: Vec<Id> = found_event
        .iter()
        .flat_map(|event| event.entrants.iter())
        // Knockouts and buy-ins go to those who still need one.
        .filter(|entrant| match kind {
            25 => !entrant.buy_in_paid,
            27 => found_event.is_some_and(|e| !e.knocked_out.contains(&entrant.player)),
            _ => true,
        })
        .map(|entrant| entrant.player)
        .collect();
    let entrant = random.known(&entered, 1, PLAYERS);

    match kind {
        0 => AddPlayer {
            id: random.id(1, PLAYERS),
            name: random.name(),
        },
        1 => RenamePlayer {
            id: player,
            name: random.name(),
        },
        2 => SetPlayerHidden {
            id: player,
            hidden: random.one_in(2),
        },
        3 => DeletePlayer { id: player },
        4 => UpdateSettings {
            settings: Settings {
                currency: random
                    .pick(&["$", " € ", "", "pesos", "pesoss"])
                    .to_string(),
                theme: random.pick(&[Theme::System, Theme::Light, Theme::Dark]),
                chip_set: random.chip_set(),
                usual_buy_in: random.amount(),
            },
        },
        5 => CreateCashGame {
            id: random.id(GAME_IDS, GAMES),
            date: random.date(),
            name: random.name(),
            bank: player,
            tourney: maybe_tourney,
            chip_set: random.chip_set(),
            usual_buy_in: random.amount(),
            players: random.players(),
        },
        6 => EditCashGame {
            id: random.id(GAME_IDS, GAMES),
            date: random.date(),
            name: random.name(),
        },
        7 => SetCashBank { game, bank: player },
        8 => SetChipsAndBuyIn {
            game,
            // Often its own chips, the only ones allowed after a buy-in.
            chip_set: match found {
                Some(game) if random.one_in(2) => game.chip_set.clone(),
                _ => random.chip_set(),
            },
            usual_buy_in: random.amount(),
        },
        10 => AddSeat { game, player },
        11 => RemoveSeat { game, player: seat },
        12 => AddBuyIn {
            game,
            player: seat,
            buy_in: random.id(BUY_IN_IDS, 40),
            amount: random.amount(),
        },
        13 => DeleteBuyIn {
            game,
            buy_in: random.known(&recorded, BUY_IN_IDS, 40),
        },
        14 => SetCount {
            game,
            player: seat,
            counts: found.and_then(|game| counts(random, game, seat)),
        },
        15 => CloseCashGame { game },
        16 => ReopenCashGame { game },
        17 => MarkPayoutPaid { game, player: seat },
        39 => UnmarkPayout {
            game,
            player: seat,
            marks: random.marks(data, game, seat),
        },
        18 => DeleteCashGame {
            game: random.id(GAME_IDS, GAMES),
        },
        19 => CreateCashTourney {
            id: random.id(TOURNEY_IDS, TOURNEYS),
            name: random.name(),
        },
        20 => RenameCashTourney {
            id: tourney,
            name: random.name(),
        },
        21 => DeleteCashTourney { id: tourney },
        22 => CreateElimination {
            id: random.id(EVENT_IDS, EVENTS),
            setup: random.setup(),
        },
        23 => EditElimination {
            id: event,
            setup: random.setup(),
        },
        24 => EditEliminationDetails {
            id: random.id(EVENT_IDS, EVENTS),
            date: random.date(),
            name: random.name(),
        },
        25 => SetBuyInPaid {
            event,
            player: entrant,
            paid: !random.one_in(10),
        },
        26 => StartElimination { event },
        27 => KnockOut {
            event,
            player: entrant,
        },
        28 => UndoKnockOut { event },
        29 => PauseTimer { event },
        30 => ResumeTimer { event },
        31 => SetLevel {
            event,
            level: random.below(10),
        },
        32 => SetSplit {
            event,
            split: random.split(),
        },
        33 => CloseElimination { event },
        34 => ReopenElimination { event },
        35 => MarkPrizePaid {
            event,
            player: entrant,
        },
        40 => UnmarkPrize {
            event,
            player: entrant,
            marks: random.marks(data, event, entrant),
        },
        36 => SetCashGameTourney {
            game: random.id(GAME_IDS, GAMES),
            tourney: maybe_tourney,
        },
        37 => CashOut {
            game,
            player: seat,
            cash_out: random.id(CASH_OUT_IDS, 40),
            counts: found
                .and_then(|game| counts(random, game, seat))
                .unwrap_or_default(),
        },
        38 => UndoCashOut {
            game,
            cash_out: random.known(&cash_outs, CASH_OUT_IDS, 40),
        },
        41 => {
            let playing = |game: &&CashGame| {
                let mut seats = game.seats.iter();
                seats.any(|seat| seat.player == game.bank && seat.in_play())
            };
            let bank = found.map_or(player, |game| game.bank);
            let counts = found
                .filter(playing)
                .and_then(|game| counts(random, game, bank));
            let shown = found.and_then(|game| preview_handover(game, counts.as_deref()).ok());
            HandOverBank {
                game,
                handover: random.id(HANDOVER_IDS, 40),
                from: bank,
                to: player,
                counts,
                amount: shown.map_or(0, |shown| shown.amount),
            }
        }
        42 => UndoHandover {
            game,
            handover: random.known(&handovers, HANDOVER_IDS, 40),
            returns: found.and_then(undo_handover_returns).unwrap_or(0),
        },
        9 => DeleteElimination {
            event: random.id(EVENT_IDS, EVENTS),
        },
        _ => unreachable!("no kind {kind}"),
    }
}

/// Everything marked as sent, by game or event and player.
fn sent(data: &AppData) -> BTreeMap<(Id, Id), Vec<Cents>> {
    let games = data.cash_games.iter().flat_map(|game| {
        let seats = game.seats.iter();
        seats.map(|seat| ((game.id, seat.player), seat.sent.clone()))
    });
    let events = data.eliminations.iter().flat_map(|event| {
        let entrants = event.entrants.iter();
        entrants.map(|entrant| ((event.id, entrant.player), entrant.prize_sent.clone()))
    });
    let all = games.chain(events);
    all.filter(|(_, sent)| !sent.is_empty()).collect()
}

/// How many of a player's marks of money sent in a cash game can't be undone, since
/// the bank was handed over later.
fn locked(game: &CashGame, player: Id) -> usize {
    let mut marks = game.handovers.iter().rev().take(1).flat_map(|h| &h.before);
    let mark = marks.find(|mark| mark.player == player);
    mark.map_or(0, |mark| mark.sent)
}

/// Checks that the lists of the cash games and closed events account for all the money,
/// and notes in `seen` which corrections there are.
fn check_payouts(data: &AppData, seen: &mut HashSet<mem::Discriminant<Correction>>) {
    let games = data.cash_games.iter().map(|game| {
        let list = if game.closed {
            cash_payouts(game)
        } else {
            left_payouts(game)
        };
        (game.id, list)
    });
    let events = data.eliminations.iter();
    let events = events.filter(|event| event.stage == Stage::Closed);
    let events = events.map(|event| (event.id, elimination_payouts(event)));
    let sent = sent(data);
    for (id, list) in games.chain(events) {
        // After a handover the bank's own is with the money it holds.
        let holder = data
            .cash_games
            .iter()
            .find(|game| game.id == id && !game.handovers.is_empty())
            .map(|game| game.bank);
        let marked: BTreeMap<Id, Cents> = sent
            .iter()
            .filter(|((of, player), _)| *of == id && Some(*player) != holder)
            .map(|((_, player), sent)| (*player, *sent.last().unwrap()))
            .collect();
        let listed = |row: &&Payout| row.sent > 0 || marked.contains_key(&row.player);
        let rows = list.rows.iter().filter(listed);
        let shown: BTreeMap<Id, Cents> = rows.map(|row| (row.player, row.sent)).collect();
        assert_eq!(shown, marked, "everything sent is listed");
        let kept = list.rows.iter().map(|row| row.kept).sum::<Cents>();
        assert_eq!(list.sent + kept, marked.values().sum::<Cents>());
        assert_eq!(
            list.sent - list.to_get_back + list.still_to_send,
            list.to_send
        );
        for row in &list.rows {
            assert_eq!(row.paid, row.sent == row.amount);
            let marks = sent.get(&(id, row.player)).map_or(0, Vec::len);
            assert_eq!(row.marks, marks);
            assert!((0..=row.sent.min(row.amount)).contains(&row.kept));
            assert_eq!(row.correction.is_some(), row.sent > 0 && !row.paid);
            seen.extend(row.correction.as_ref().map(mem::discriminant));
        }
    }
}

#[test]
fn generated_actions_never_leave_invalid_data() {
    let mut random = Random(0x2545_f491_4f6c_dd1d);
    let weighted: Vec<usize> = (0..KINDS)
        .flat_map(|kind| std::iter::repeat_n(kind, weight(kind)))
        .collect();
    let mut data = AppData::default();
    let mut now_ms = 1_000_000;
    let mut accepted = [0_u32; KINDS];
    let (mut total, mut refused) = (0, 0);
    let mut closed_games = 0;
    let mut stages = HashSet::new();
    let mut corrections = HashSet::new();

    for step in 0..60_000 {
        let wanted = random.pick(&weighted);
        let action = generate(&mut random, &data, wanted);
        assert_eq!(kind(&action), wanted);
        // The clock sometimes goes back.
        now_ms += random.below(200_000) as i64 - 10_000;
        let clock = match random.below(500) {
            0 => i64::MAX,
            1 => i64::MIN,
            _ => now_ms,
        };
        let sent_before = sent(&data);
        if data.apply(action.clone(), clock).is_err() {
            refused += 1;
            continue;
        }
        accepted[wanted] += 1;
        total += 1;
        assert_eq!(validate(&data), Ok(()), "step {step}: {action:?}");
        // Always after what only cash-outs and handovers do.
        if total % 100 == 0 || matches!(wanted, 37 | 38 | 41 | 42) {
            let text = export(&data);
            assert_eq!(from_export(&text).as_ref(), Ok(&data));
            let too_large = |value: &Value| {
                let small = value.as_i64().is_some_and(|n| (0..=PAGE_MAX).contains(&n));
                value.is_number() && !small
            };
            let mut found = Vec::new();
            let file = serde_json::from_str(&text).unwrap();
            leaves(&file, String::new(), too_large, &mut found);
            assert_eq!(found, [""; 0], "the page can read every number");
        }
        // Only the payout list itself, a bank that leaves, or deleting everything,
        // changes it.
        if !matches!(wanted, 9 | 17 | 18 | 35 | 39..=42) {
            assert_eq!(sent(&data), sent_before, "step {step}: {action:?}");
        }
        check_payouts(&data, &mut corrections);
        for game in &data.cash_games {
            assert!(on_table(game) >= 0, "step {step}: {action:?}");
            if game.closed {
                let rows = cash_summary(game).rows;
                let nets = rows.iter().filter_map(|row| row.net);
                assert_eq!(nets.sum::<Cents>(), 0, "step {step}: {action:?}");
            }
        }
        // A tick by mistake can be undone.
        let marks = |of: Id, player: Id| sent(&data)[&(of, player)].len();
        let undo = match action.clone() {
            _ if sent(&data) == sent_before => None,
            Action::MarkPayoutPaid { game, player } => Some(Action::UnmarkPayout {
                game,
                player,
                marks: marks(game, player),
            }),
            Action::MarkPrizePaid { event, player } => Some(Action::UnmarkPrize {
                event,
                player,
                marks: marks(event, player),
            }),
            _ => None,
        };
        if let Some(undo) = undo {
            let mut undone = data.clone();
            undone.apply(undo, clock).unwrap();
            assert_eq!(sent(&undone), sent_before, "step {step}: {action:?}");
        }
        // And so can an older one, whatever has changed since, except the bank.
        let all = sent(&data);
        let is_free = |(id, player): (Id, Id)| {
            let mut games = data.cash_games.iter();
            let game = games.find(|game| game.id == id);
            game.is_some_and(|game| all[&(id, player)].len() > locked(game, player))
        };
        let seats: Vec<(Id, Id)> = all.keys().copied().filter(|of| is_free(*of)).collect();
        if !seats.is_empty() {
            let of = random.pick(&seats);
            let before = &all[&of];
            let mut undone = data.clone();
            let undo = Action::UnmarkPayout {
                game: of.0,
                player: of.1,
                marks: before.len(),
            };
            undone.apply(undo, clock).unwrap();
            assert_eq!(validate(&undone), Ok(()));
            let after = sent(&undone).remove(&of).unwrap_or_default();
            assert_eq!(after, before[..before.len() - 1]);
        }
        // Sent twice, by a double tap or because the answer got lost.
        if matches!(wanted, 17 | 35 | 37..=42) {
            let mut again = data.clone();
            let _ = again.apply(action.clone(), clock);
            assert_eq!(again, data, "step {step}: {action:?}");
        }
        closed_games += u32::from(matches!(action, Action::CloseCashGame { .. }));
        for event in &data.eliminations {
            stages.insert(mem::discriminant(&event.stage));
        }
    }

    println!("accepted {total}, refused {refused}, by kind {accepted:?}");
    assert!(
        accepted.iter().all(|&count| count >= 20),
        "every kind of action is accepted: {accepted:?}"
    );
    // Closed, then reopened, games and events.
    assert!(closed_games >= 100 && accepted[16] >= 50 && accepted[34] >= 20);
    assert_eq!(stages.len(), 3);
    assert_eq!(corrections.len(), 4, "every kind of correction came up");
    assert!(refused >= 10_000);
}

/// What importing `text` gives, which must be sound if accepted.
fn import(text: &str) -> Result<AppData, ImportError> {
    let result = from_export(text);
    if let Ok(data) = &result {
        assert_eq!(validate(data), Ok(()), "{text}");
    }
    result
}

#[test]
fn a_cut_or_corrupted_file_never_panics_or_passes_unsound() {
    let mut data = every_field();
    data.players.iter_mut().for_each(|player| {
        player.name.retain(|c| c.is_ascii());
        player.name = player.name.trim().to_string();
    });
    let text = export(&data);
    assert!(text.is_ascii());
    for end in 0..text.len() {
        assert_eq!(import(&text[..end]), Err(ImportError::NotOurFile));
        // The other end of the file alone.
        assert_eq!(import(&text[end + 1..]), Err(ImportError::NotOurFile));
    }

    let mut random = Random(0x853c_49e6_748f_ea9b);
    let (mut accepted, mut not_ours, mut newer, mut damaged) = (0, 0, 0, 0);
    let pieces = [
        "0",
        "1",
        "2",
        "9",
        "-",
        ".",
        "e",
        "\"",
        "{",
        "}",
        "[",
        "]",
        ",",
        ":",
        " ",
        "x",
        "null",
        "true",
        "false",
        "99999999999999999999",
        "9223372036854775807",
        "4294967295",
        "\\u0000",
        "é",
        "\u{feff}",
    ];
    for _ in 0..30_000 {
        let mut corrupted = text.clone().into_bytes();
        for _ in 0..=random.below(3) {
            let at = random.below(corrupted.len());
            let span = (at + 1 + random.below(12)).min(corrupted.len());
            match random.below(5) {
                0 => {
                    corrupted.drain(at..span);
                }
                1 => {
                    let copy = corrupted[at..span].to_vec();
                    corrupted.splice(at..at, copy);
                }
                2 => {
                    corrupted.splice(at..at, random.pick(&pieces).bytes());
                }
                // Changing digits is what most often leaves a readable file.
                3 => {
                    if let Some(i) = corrupted[at..].iter().position(u8::is_ascii_digit) {
                        corrupted[at + i] = b'0' + random.below(10) as u8;
                    }
                }
                _ => {
                    corrupted.splice(at..at + 1, random.pick(&pieces).bytes());
                }
            }
        }
        match import(&String::from_utf8_lossy(&corrupted)) {
            Ok(_) => accepted += 1,
            Err(ImportError::NotOurFile) => not_ours += 1,
            Err(ImportError::NewerVersion { .. }) => newer += 1,
            Err(ImportError::Damaged(_)) => damaged += 1,
        }
    }
    println!("accepted {accepted}, not ours {not_ours}, newer {newer}, damaged {damaged}");
    assert!(accepted > 0 && not_ours > 0 && damaged > 0);
}

#[test]
fn export_files_are_named_after_the_day() {
    let day = NaiveDate::from_ymd_opt(2027, 1, 5).unwrap();
    assert_eq!(export_file_name(day), "poker-tracker-2027-01-05.json");
}

#[test]
fn data_is_empty_without_players_and_games() {
    let mut data = AppData::default();
    assert!(summarize(&data).is_empty());
    let settings = Settings {
        currency: "€".into(),
        ..Settings::default()
    };
    apply(&mut data, Action::UpdateSettings { settings });
    // A tourney without games has no history either.
    let name = "Winter".to_string();
    let tourney = id(TOURNEY);
    apply(&mut data, Action::CreateCashTourney { id: tourney, name });
    assert!(summarize(&data).is_empty());
    let name = "Ana".to_string();
    apply(&mut data, Action::AddPlayer { id: id(ANA), name });
    assert!(!summarize(&data).is_empty());
}

/// A file that a friend may have exported with the first release.
const EXPORT_V1: &str = include_str!("data/export-v1.json");
/// The same of version 2.
const EXPORT_V2: &str = include_str!("data/export-v2.json");

#[test]
fn a_file_of_version_1_is_read_for_good() {
    let data = from_export(EXPORT_V1).unwrap();
    assert_eq!(data, v1::data());
    let games = &data.cash_games;
    assert!(games.iter().all(|game| game.handovers.is_empty()));
    let seats = || games.iter().flat_map(|game| &game.seats);
    assert!(seats().all(|seat| seat.cash_outs.is_empty()));
    let sent: Vec<&[Cents]> = seats().map(|seat| seat.sent.as_slice()).collect();
    assert_eq!(sent, [&[][..], &[800_000], &[1_200_050], &[], &[]]);
    assert_eq!(data.eliminations[2].entrants[1].prize_sent, [1_400_000]);
    // And exported again as a file of today.
    assert_eq!(from_export(&export(&data)), Ok(data));
}

#[test]
fn a_file_of_version_2_is_read_for_good() {
    assert_eq!(from_export(EXPORT_V2), Ok(v2::data()));
}

/// Fails when the format changes. Then don't change the file: raise
/// `FORMAT_VERSION`, whose comment says why, and leave this for the versions before.
#[test]
fn version_2_is_still_written_the_same() {
    if FORMAT_VERSION == 2 {
        assert_eq!(
            to_export(&v2::data(), 1_798_400_000_123),
            EXPORT_V2.trim_end()
        );
    }
}

/// The types that read version 1 have exactly its fields.
#[test]
fn version_1_is_read_with_the_fields_it_had() {
    let file: Value = serde_json::from_str(EXPORT_V1).unwrap();
    let data: poker_core::v1::AppData = serde_json::from_value(file["data"].clone()).unwrap();
    assert_eq!(serde_json::to_value(&data).unwrap(), file["data"]);
}

#[test]
fn refuses_a_file_of_version_1_with_fields_of_version_2() {
    let file: Value = serde_json::from_str(EXPORT_V1).unwrap();
    for (path, field) in [
        ("/data/cash_games/0", "handovers"),
        ("/data/cash_games/1/seats/1", "cash_outs"),
        ("/data/cash_games/0/seats/2", "sent"),
        ("/data/eliminations/2/entrants/0", "prize_sent"),
    ] {
        let mut changed = file.clone();
        let record = changed.pointer_mut(path).unwrap().as_object_mut().unwrap();
        record.insert(field.into(), json!([]));
        assert_eq!(
            from_export(&changed.to_string()),
            Err(ImportError::NotOurFile),
            "{path}/{field}"
        );
    }
    // A field that no version has is ignored, as in any file.
    let mut changed = file.clone();
    changed["data"]["cash_games"][0]["note"] = json!([1]);
    changed["data"]["cash_games"][0]["seats"][0]["note"] = json!(null);
    assert_eq!(from_export(&changed.to_string()), Ok(v1::data()));

    // Neither version is read as the other.
    let as_version = |text: &str, from: u32, to: u32| {
        let (from, to) = [from, to].map(|n| format!("\"format_version\":{n}")).into();
        from_export(&text.replacen(&from, &to, 1))
    };
    let not_ours = Err(ImportError::NotOurFile);
    assert_eq!(as_version(EXPORT_V1, 1, 2), not_ours);
    assert_eq!(as_version(EXPORT_V2, 2, 1), not_ours);
}

#[test]
fn version_1_is_checked_as_strictly_as_today() {
    let file: Value = serde_json::from_str(EXPORT_V1).unwrap();
    let mut paths = Vec::new();
    objects(&file, String::new(), &mut paths);
    for path in &paths {
        for key in file.pointer(path).unwrap().as_object().unwrap().keys() {
            let mut other = file.clone();
            let fields = other.pointer_mut(path).unwrap().as_object_mut().unwrap();
            fields.remove(key);
            let result = from_export(&other.to_string());
            assert_eq!(result, Err(ImportError::NotOurFile), "{path}/{key}");
        }
    }
    let twice = EXPORT_V1.replacen(r#""paid":800000"#, r#""paid":800000,"paid":null"#, 1);
    assert_ne!(twice, EXPORT_V1);
    assert_eq!(from_export(&twice), Err(ImportError::NotOurFile));
    for paid in [0, -1, MAX_POT + 1] {
        let changed = EXPORT_V1.replacen(r#""paid":800000"#, &format!(r#""paid":{paid}"#), 1);
        let error = ImportError::Damaged(RuleError::BadPaidTick);
        assert_eq!(from_export(&changed), Err(error), "{paid}");
    }
}
