use chrono::NaiveDate;
use poker_core::*;

const ANA: u128 = 1;
const BETO: u128 = 2;
const CARO: u128 = 3;
const LEAGUE: u128 = 500;

fn id(n: u128) -> Id {
    Id::from_u128(n)
}

fn date(day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, 12, day).unwrap()
}

/// A night with what each player won or lost, and nobody's rebuys.
fn night(day: u32, nets: &[(u128, Cents)]) -> Night {
    Night {
        game: id(1_000 + u128::from(day)),
        date: date(day),
        name: None,
        results: nets
            .iter()
            .map(|&(player, net)| NightResult {
                player: id(player),
                net,
                rebuys: 0,
            })
            .collect(),
    }
}

fn apply(data: &mut AppData, action: Action) {
    data.apply(action.clone(), 0)
        .unwrap_or_else(|error| panic!("{action:?}: {error:?}"));
}

/// A game with a $1 chip. Each seat is a player, their buy-ins and what their
/// chips are worth, in dollars.
fn game(
    data: &mut AppData,
    n: u128,
    day: u32,
    tourney: Option<u128>,
    seats: &[(u128, &[i64], u32)],
) {
    let game = id(n);
    apply(
        data,
        Action::CreateCashGame {
            id: game,
            date: date(day),
            name: String::new(),
            bank: id(ANA),
            tourney: tourney.map(id),
            chip_set: vec![ChipKind {
                name: "White".into(),
                color: "#ffffff".into(),
                value: 100,
            }],
            usual_buy_in: 100,
            players: seats.iter().map(|seat| id(seat.0)).collect(),
        },
    );
    for (seat, &(player, buy_ins, chips)) in seats.iter().enumerate() {
        for (at, dollars) in buy_ins.iter().enumerate() {
            apply(
                data,
                Action::AddBuyIn {
                    game,
                    player: id(player),
                    buy_in: id(n * 10_000 + seat as u128 * 100 + at as u128),
                    amount: dollars * 100,
                },
            );
        }
        if !buy_ins.is_empty() {
            apply(
                data,
                Action::SetCount {
                    game,
                    player: id(player),
                    counts: Some(vec![chips]),
                },
            );
        }
    }
}

fn close(data: &mut AppData, n: u128) {
    apply(data, Action::CloseCashGame { game: id(n) });
}

#[test]
fn nights_are_the_closed_games_of_the_tourney_from_the_oldest() {
    let mut data = AppData::default();
    for (n, name) in [(ANA, "Ana"), (BETO, "Beto"), (CARO, "Caro")] {
        let name = name.to_string();
        apply(&mut data, Action::AddPlayer { id: id(n), name });
    }
    let name = "League".to_string();
    apply(
        &mut data,
        Action::CreateCashTourney {
            id: id(LEAGUE),
            name,
        },
    );
    let league = Some(LEAGUE);
    game(&mut data, 10, 9, league, &[(ANA, &[5], 9), (BETO, &[5], 1)]);
    // Caro has a seat, but never put money in.
    game(
        &mut data,
        11,
        2,
        league,
        &[(ANA, &[5, 5, 5], 5), (BETO, &[5], 15), (CARO, &[], 0)],
    );
    game(&mut data, 12, 9, league, &[(ANA, &[5], 5)]);
    game(&mut data, 13, 1, None, &[(ANA, &[5], 5)]);
    for n in [10, 11, 12, 13] {
        close(&mut data, n);
    }
    game(&mut data, 14, 3, league, &[(ANA, &[5], 5)]);

    let nights = tourney_nights(&data, id(LEAGUE));
    let games: Vec<Id> = nights.iter().map(|night| night.game).collect();
    assert_eq!(games, [id(11), id(10), id(12)]);
    let result = |player, net, rebuys| NightResult {
        player: id(player),
        net,
        rebuys,
    };
    assert_eq!(
        nights[0].results,
        [result(ANA, -1_000, 2), result(BETO, 1_000, 0)]
    );
    assert_eq!(nights[0].net(id(CARO)), None);
    assert_eq!(tourney_nights(&data, id(99)), []);
}

#[test]
fn a_running_total_starts_with_the_first_game_and_waits_out_missed_ones() {
    let nights = [
        night(1, &[(ANA, 5)]),
        night(2, &[(ANA, -7), (BETO, 7)]),
        night(3, &[(ANA, 1)]),
        night(4, &[(BETO, -2)]),
    ];
    assert_eq!(
        running_totals(&nights, id(ANA)),
        [Some(5), Some(-2), Some(-1), Some(-1)]
    );
    assert_eq!(
        running_totals(&nights, id(BETO)),
        [None, Some(7), Some(7), Some(5)]
    );
    assert_eq!(running_totals(&nights, id(CARO)), [None; 4]);
}

#[test]
fn awards_go_to_who_earned_them() {
    let mut nights = [
        night(1, &[(ANA, -8), (BETO, 3), (CARO, 5)]),
        night(2, &[(ANA, 2), (BETO, -2)]),
        night(3, &[(ANA, 9), (BETO, -12), (CARO, 3)]),
        night(4, &[(ANA, -1), (BETO, 11), (CARO, -10)]),
    ];
    nights[0].results[1].rebuys = 1;
    nights[2].results[1].rebuys = 2;
    nights[2].results[0].rebuys = 1;
    let one = |player, night, net| OneNight {
        player: id(player),
        night,
        net,
    };
    let awards = awards(&nights);
    assert_eq!(awards.best, [one(BETO, 3, 11)]);
    assert_eq!(awards.worst, [one(BETO, 2, -12)]);
    let player = id(BETO);
    assert_eq!(awards.rebuys, [Rebuys { player, count: 3 }]);
    // Caro won twice in a row: the night in between they were not there.
    let streak = |player| Streak {
        player: id(player),
        nights: 2,
    };
    assert_eq!(awards.streak, [streak(ANA), streak(CARO)]);
    let won = |player, played| NightsWon {
        player: id(player),
        won: 2,
        played,
    };
    assert_eq!(awards.won, [won(ANA, 4), won(BETO, 4), won(CARO, 3)]);
    // Beto climbed 11 from −11, to exactly zero. Ana climbed 11 too, from −8 to 3.
    let comeback = |player, from, from_night, to, to_night| Comeback {
        player: id(player),
        from,
        from_night,
        to,
        to_night,
    };
    assert_eq!(
        awards.comeback,
        [comeback(ANA, -8, 0, 3, 2), comeback(BETO, -11, 2, 0, 3)]
    );
}

#[test]
fn a_climb_that_stays_below_zero_is_no_comeback() {
    let nights = [
        night(1, &[(ANA, -20), (BETO, 4)]),
        night(2, &[(ANA, 19), (BETO, -1)]),
    ];
    assert_eq!(awards(&nights).comeback, []);
}

#[test]
fn a_comeback_starts_from_the_lowest_point_before_it() {
    let nights = [
        night(1, &[(ANA, -5)]),
        night(2, &[(ANA, 6)]),
        night(3, &[(ANA, -10)]),
        night(4, &[(ANA, 12)]),
        night(5, &[(ANA, -30)]),
    ];
    let expected = Comeback {
        player: id(ANA),
        from: -9,
        from_night: 2,
        to: 3,
        to_night: 3,
    };
    assert_eq!(awards(&nights).comeback, [expected]);
}

#[test]
fn nobody_gets_an_award_for_nothing() {
    assert_eq!(awards(&[]), Awards::default());
    let even = [night(1, &[(ANA, 0), (BETO, 0)])];
    assert_eq!(awards(&even), Awards::default());
    // One night won is no streak.
    let one = [night(1, &[(ANA, 1), (BETO, -1)])];
    assert_eq!(awards(&one).streak, []);
    assert_eq!(awards(&one).won.len(), 1);
}
