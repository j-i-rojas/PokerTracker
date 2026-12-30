//! What the frozen files of version 1 hold: `export-v1.json` here and `v1.db` in the
//! store's tests. Never change the values or the files. If a type changes, only the
//! code here changes, to what those old files must be read as.

use chrono::NaiveDate;
use poker_core::*;

fn id(n: u128) -> Id {
    // Shaped like the random ones of the app.
    Id::from_u128(0x5f0c_2b7e_9d41_4a63_8e15_0000_0000_0000 + n)
}

const ANA: u128 = 1;
const INIGO: u128 = 2;
const CARO: u128 = 3;
const DANI: u128 = 4;

fn date(year: i32, month: u32, day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(year, month, day).unwrap()
}

fn chip(name: &str, color: &str, value: Cents) -> ChipKind {
    ChipKind {
        name: name.into(),
        color: color.into(),
        value,
    }
}

fn chips() -> Vec<ChipKind> {
    vec![
        chip("Blanca", "#d9d9d9", 50),
        chip("Red", "#FF2d4d", 10_000),
    ]
}

fn seat(
    player: u128,
    buy_ins: &[(u128, Cents)],
    count: Option<[u32; 2]>,
    paid: Option<Cents>,
) -> Seat {
    let buy_in = |&(n, amount): &(u128, Cents)| BuyIn {
        id: id(n),
        amount,
        at_ms: 1_798_250_000_000 + n as i64,
    };
    Seat {
        player: id(player),
        buy_ins: buy_ins.iter().map(buy_in).collect(),
        count: count.map(Vec::from),
        cash_outs: vec![],
        sent: Vec::from_iter(paid),
    }
}

fn entrant(player: u128, buy_in_paid: bool, prize_paid: Option<Cents>) -> Entrant {
    Entrant {
        player: id(player),
        buy_in_paid,
        prize_sent: Vec::from_iter(prize_paid),
    }
}

fn level(small: u32, big: u32, minutes: u32) -> Level {
    Level {
        small,
        big,
        minutes,
    }
}

/// Every kind of record, in every state, with every optional field filled and empty.
pub fn data() -> AppData {
    let player = |n, name: &str, hidden| Player {
        id: id(n),
        name: name.into(),
        hidden,
    };
    let event = Elimination {
        id: id(30),
        date: date(2026, 12, 27),
        name: "Christmas \"big\" one".into(),
        bank: id(ANA),
        entrants: vec![entrant(ANA, true, None), entrant(INIGO, false, None)],
        buy_in: 1_000_000,
        starting_chips: 5_000,
        levels: vec![level(25, 50, 15), level(50, 100, 20)],
        split: vec![70, 30],
        stage: Stage::Setup,
        timer: Timer {
            level: 0,
            elapsed_ms: 0,
            running_since: None,
        },
        knocked_out: vec![],
    };
    AppData {
        players: vec![
            player(ANA, "Ana", false),
            player(INIGO, "Íñigo", false),
            player(CARO, "Caro 🂡", false),
            player(DANI, "Dani", true),
        ],
        cash_games: vec![
            // Closed again after a correction, and not settled: $1 more for Íñigo,
            // and $1 back from Caro.
            CashGame {
                id: id(20),
                date: date(2026, 12, 25),
                name: Some("Friday".into()),
                bank: id(ANA),
                tourney: Some(id(10)),
                chip_set: chips(),
                usual_buy_in: 1_000_000,
                seats: vec![
                    seat(ANA, &[(101, 1_000_000)], Some([0, 100]), None),
                    seat(INIGO, &[(102, 1_000_000)], Some([2, 80]), Some(800_000)),
                    seat(
                        CARO,
                        &[(103, 500_000), (104, 500_050)],
                        Some([199, 119]),
                        Some(1_200_050),
                    ),
                ],
                handovers: vec![],
                closed: true,
            },
            // Open, with the bank not playing.
            CashGame {
                id: id(21),
                date: date(2027, 1, 1),
                name: None,
                bank: id(DANI),
                tourney: None,
                chip_set: Settings::default().chip_set,
                usual_buy_in: 500_000,
                seats: vec![
                    seat(ANA, &[(105, 500_000)], None, None),
                    seat(CARO, &[], None, None),
                ],
                handovers: vec![],
                closed: false,
            },
        ],
        cash_tourneys: vec![CashTourney {
            id: id(10),
            name: "Winter".into(),
        }],
        eliminations: vec![
            event.clone(),
            Elimination {
                id: id(31),
                bank: id(DANI),
                entrants: vec![
                    entrant(ANA, true, None),
                    entrant(INIGO, true, None),
                    entrant(CARO, true, None),
                ],
                stage: Stage::Running,
                timer: Timer {
                    level: 1,
                    elapsed_ms: 61_234,
                    running_since: Some(1_798_300_000_000),
                },
                knocked_out: vec![id(CARO)],
                ..event.clone()
            },
            // Closed again after a correction: Íñigo got $14,000 for a second place
            // that is worth $6,000 now.
            Elimination {
                id: id(32),
                entrants: vec![
                    entrant(ANA, true, None),
                    entrant(INIGO, true, Some(1_400_000)),
                ],
                stage: Stage::Closed,
                timer: Timer {
                    level: 1,
                    elapsed_ms: 1_200_000,
                    running_since: None,
                },
                knocked_out: vec![id(INIGO)],
                ..event
            },
        ],
        settings: Settings {
            currency: "€".into(),
            theme: Theme::Dark,
            chip_set: chips(),
            usual_buy_in: 1_000_050,
        },
    }
}
