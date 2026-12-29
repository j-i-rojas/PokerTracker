use chrono::NaiveDate;
use poker_core::*;

const ANA: u128 = 1;
const BETO: u128 = 2;
const CARO: u128 = 3;
const DANI: u128 = 4;
/// A player who only ever holds the bank.
const GABI: u128 = 7;
/// An ID that matches nothing.
const UNKNOWN: u128 = 99;
const LEAGUE: u128 = 500;
const CUP: u128 = 501;
/// $100, the only chip.
const CHIP: Cents = 10_000;

fn id(n: u128) -> Id {
    Id::from_u128(n)
}

fn date(day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, 12, day).unwrap()
}

fn row(player: u128, net: Cents, games: u32) -> LeaderRow {
    LeaderRow {
        player: id(player),
        net,
        games,
    }
}

fn played(event: EventRef, day: u32, name: Option<&str>, net: Cents) -> HistoryRow {
    HistoryRow {
        event,
        date: date(day),
        name: name.map(str::to_string),
        net,
    }
}

fn cash(n: u128) -> EventRef {
    EventRef::Cash(id(n))
}

fn elimination(n: u128) -> EventRef {
    EventRef::Elimination(id(n))
}

fn apply(data: &mut AppData, action: Action) {
    data.apply(action.clone(), 0)
        .unwrap_or_else(|error| panic!("{action:?}: {error:?}"));
}

/// Asserts that the action fails with `error` and leaves the data as it was.
fn refused(data: &mut AppData, action: Action, error: RuleError) {
    let before = data.clone();
    assert_eq!(data.apply(action.clone(), 0), Err(error), "{action:?}");
    assert_eq!(*data, before, "{action:?}");
}

fn people() -> AppData {
    let mut data = AppData::default();
    for (n, name) in [
        (ANA, "Ana"),
        (BETO, "Beto"),
        (CARO, "Caro"),
        (DANI, "Dani"),
        (GABI, "Gabi"),
    ] {
        let name = name.to_string();
        apply(&mut data, Action::AddPlayer { id: id(n), name });
    }
    data
}

fn create_tourney(n: u128, name: &str) -> Action {
    Action::CreateCashTourney {
        id: id(n),
        name: name.to_string(),
    }
}

fn rename_tourney(n: u128, name: &str) -> Action {
    Action::RenameCashTourney {
        id: id(n),
        name: name.to_string(),
    }
}

fn delete_tourney(n: u128) -> Action {
    Action::DeleteCashTourney { id: id(n) }
}

/// An open game with Gabi as the bank. Each seat is a player, what they bought
/// in for (nothing if zero) and what their chips are worth.
fn open_game(
    data: &mut AppData,
    game: u128,
    day: u32,
    tourney: Option<u128>,
    seats: &[(u128, Cents, Cents)],
) {
    let game = id(game);
    let chip = ChipKind {
        name: "White".to_string(),
        color: "#ffffff".to_string(),
        value: CHIP,
    };
    apply(
        data,
        Action::CreateCashGame {
            id: game,
            date: date(day),
            name: String::new(),
            bank: id(GABI),
            tourney: tourney.map(id),
            chip_set: vec![chip],
            usual_buy_in: CHIP,
            players: seats.iter().map(|&(player, ..)| id(player)).collect(),
        },
    );
    for &(player, amount, value) in seats {
        if amount == 0 {
            continue;
        }
        let player = id(player);
        apply(
            data,
            Action::AddBuyIn {
                game,
                player,
                buy_in: Id::from_u128(game.as_u128() << 64 | player.as_u128()),
                amount,
            },
        );
        let counts = Some(vec![(value / CHIP) as u32]);
        apply(
            data,
            Action::SetCount {
                game,
                player,
                counts,
            },
        );
    }
}

/// `open_game`, closed.
fn closed_game(
    data: &mut AppData,
    game: u128,
    day: u32,
    tourney: Option<u128>,
    seats: &[(u128, Cents, Cents)],
) {
    open_game(data, game, day, tourney, seats);
    apply(data, Action::CloseCashGame { game: id(game) });
}

/// A closed game in which `winner` takes `amount` from `loser`.
fn duel(
    data: &mut AppData,
    game: u128,
    day: u32,
    tourney: Option<u128>,
    winner: u128,
    loser: u128,
    amount: Cents,
) {
    let seats = [(winner, amount, 2 * amount), (loser, amount, 0)];
    closed_game(data, game, day, tourney, &seats);
}

/// A running event with one player left, winner takes all, Gabi as the bank.
/// `places` is the finishing order, winner first.
fn finished_event(data: &mut AppData, event: u128, day: u32, buy_in: Cents, places: &[u128]) {
    let event = id(event);
    let setup = EliminationSetup {
        date: date(day),
        name: "Cup".to_string(),
        bank: id(GABI),
        players: places.iter().copied().map(id).collect(),
        buy_in,
        starting_chips: 5_000,
        levels: default_levels(),
        split: vec![100],
    };
    apply(data, Action::CreateElimination { id: event, setup });
    for &player in places {
        let player = id(player);
        let paid = true;
        apply(
            data,
            Action::SetBuyInPaid {
                event,
                player,
                paid,
            },
        );
    }
    apply(data, Action::StartElimination { event });
    for &player in places[1..].iter().rev() {
        let player = id(player);
        apply(data, Action::KnockOut { event, player });
    }
}

/// `finished_event`, closed.
fn closed_event(data: &mut AppData, event: u128, day: u32, buy_in: Cents, places: &[u128]) {
    finished_event(data, event, day, buy_in, places);
    let event = id(event);
    apply(data, Action::CloseElimination { event });
}

fn all_time(data: &AppData) -> Vec<LeaderRow> {
    leaderboard(data, Scope::AllTime)
}

fn league(data: &AppData) -> Vec<LeaderRow> {
    leaderboard(data, Scope::CashTourney(id(LEAGUE)))
}

#[test]
fn open_and_reopened_games_are_excluded() {
    let mut data = people();
    open_game(&mut data, 100, 1, None, &[(ANA, CHIP, CHIP)]);
    finished_event(&mut data, 200, 1, CHIP, &[ANA, BETO]);
    // One event still in setup, with a single entrant.
    let setup = EliminationSetup {
        date: date(1),
        name: "Later".to_string(),
        bank: id(GABI),
        players: vec![id(CARO)],
        buy_in: CHIP,
        starting_chips: 5_000,
        levels: default_levels(),
        split: vec![100],
    };
    apply(&mut data, Action::CreateElimination { id: id(201), setup });
    let nothing = |data: &AppData| {
        assert_eq!(all_time(data), []);
        for player in [ANA, BETO, CARO] {
            assert_eq!(player_history(data, id(player)).games, []);
        }
    };
    nothing(&data);

    apply(&mut data, Action::CloseCashGame { game: id(100) });
    apply(&mut data, Action::CloseElimination { event: id(200) });
    assert_eq!(all_time(&data).len(), 2);

    apply(&mut data, Action::ReopenCashGame { game: id(100) });
    apply(&mut data, Action::ReopenElimination { event: id(200) });
    nothing(&data);
}

#[test]
fn the_all_time_board_has_both_kinds_and_sums_to_zero() {
    let mut data = people();
    duel(&mut data, 100, 1, None, ANA, BETO, 3 * CHIP);
    closed_event(&mut data, 200, 2, 2 * CHIP, &[CARO, ANA, DANI]);
    let rows = all_time(&data);
    assert_eq!(
        rows,
        [
            row(CARO, 4 * CHIP, 1),
            row(ANA, CHIP, 2),
            row(DANI, -2 * CHIP, 1),
            row(BETO, -3 * CHIP, 1),
        ]
    );
    assert_eq!(rows.iter().map(|row| row.net).sum::<Cents>(), 0);
}

#[test]
fn a_cash_tourney_board_has_only_its_games() {
    let mut data = people();
    apply(&mut data, create_tourney(LEAGUE, "League"));
    apply(&mut data, create_tourney(CUP, "Cup"));
    duel(&mut data, 100, 1, Some(LEAGUE), ANA, BETO, CHIP);
    duel(&mut data, 101, 2, Some(CUP), CARO, DANI, CHIP);
    duel(&mut data, 102, 3, None, DANI, ANA, CHIP);
    closed_event(&mut data, 200, 4, CHIP, &[BETO, ANA]);
    assert_eq!(league(&data), [row(ANA, CHIP, 1), row(BETO, -CHIP, 1)]);
    assert_eq!(leaderboard(&data, Scope::CashTourney(id(UNKNOWN))), []);
}

#[test]
fn the_board_of_one_event_has_only_its_results() {
    let mut data = people();
    let seats = [(BETO, CHIP, 0), (DANI, CHIP, CHIP), (ANA, CHIP, 2 * CHIP)];
    closed_game(&mut data, 100, 1, None, &seats);
    duel(&mut data, 101, 2, None, BETO, ANA, CHIP);
    closed_event(&mut data, 200, 3, CHIP, &[CARO, DANI]);
    let board = |data: &AppData, event| leaderboard(data, Scope::Event(event));
    assert_eq!(
        board(&data, cash(100)),
        [row(ANA, CHIP, 1), row(DANI, 0, 1), row(BETO, -CHIP, 1)]
    );
    assert_eq!(
        board(&data, elimination(200)),
        [row(CARO, CHIP, 1), row(DANI, -CHIP, 1)]
    );
    apply(&mut data, Action::ReopenCashGame { game: id(100) });
    assert_eq!(board(&data, cash(100)), [], "an open game has no results");
}

#[test]
fn ties_rank_by_fewer_games_then_name_then_id() {
    let mut data = people();
    // Ana and Beto break even: Ana over two games, Beto over one.
    closed_game(&mut data, 100, 1, None, &[(ANA, CHIP, CHIP)]);
    closed_game(
        &mut data,
        101,
        2,
        None,
        &[(ANA, CHIP, CHIP), (BETO, CHIP, CHIP), (CARO, CHIP, CHIP)],
    );
    let rename = |n, name: &str| Action::RenamePlayer {
        id: id(n),
        name: name.to_string(),
    };
    // Byte order would put "Zoe" before "beto".
    apply(&mut data, rename(BETO, "beto"));
    apply(&mut data, rename(CARO, "Zoe"));
    assert_eq!(
        all_time(&data),
        [row(BETO, 0, 1), row(CARO, 0, 1), row(ANA, 0, 2)]
    );
    // Actions keep names unique, so only unchecked data can tie on them.
    data.players.reverse();
    for player in &mut data.players {
        player.name = "Same".to_string();
    }
    assert_eq!(
        all_time(&data),
        [row(BETO, 0, 1), row(CARO, 0, 1), row(ANA, 0, 2)]
    );
}

#[test]
fn seats_without_buy_ins_and_banks_that_do_not_play_count_nothing() {
    let mut data = people();
    closed_game(&mut data, 100, 1, None, &[(ANA, CHIP, CHIP), (BETO, 0, 0)]);
    closed_event(&mut data, 200, 2, CHIP, &[ANA, CARO]);
    assert_eq!(all_time(&data), [row(ANA, CHIP, 2), row(CARO, -CHIP, 1)]);
    for player in [BETO, GABI] {
        assert_eq!(player_history(&data, id(player)).games, []);
    }
}

#[test]
fn hidden_players_still_appear() {
    let mut data = people();
    duel(&mut data, 100, 1, None, ANA, BETO, CHIP);
    let hidden = true;
    apply(
        &mut data,
        Action::SetPlayerHidden {
            id: id(ANA),
            hidden,
        },
    );
    assert_eq!(all_time(&data), [row(ANA, CHIP, 1), row(BETO, -CHIP, 1)]);
    assert_eq!(player_history(&data, id(ANA)).net, CHIP);
}

#[test]
fn deleting_a_cash_tourney_keeps_its_games() {
    let mut data = people();
    apply(&mut data, create_tourney(LEAGUE, "League"));
    apply(&mut data, create_tourney(CUP, "Cup"));
    duel(&mut data, 100, 1, Some(LEAGUE), ANA, BETO, CHIP);
    duel(&mut data, 101, 2, Some(CUP), ANA, BETO, CHIP);
    open_game(&mut data, 102, 3, Some(LEAGUE), &[]);
    apply(&mut data, delete_tourney(LEAGUE));
    let tourneys: Vec<Option<Id>> = data.cash_games.iter().map(|game| game.tourney).collect();
    assert_eq!(tourneys, [None, Some(id(CUP)), None]);
    assert_eq!(data.cash_tourneys.len(), 1);
    assert_eq!(league(&data), []);
    assert_eq!(all_time(&data)[0], row(ANA, 2 * CHIP, 2));
}

#[test]
fn cash_tourney_names_are_trimmed_and_need_not_be_unique() {
    let mut data = people();
    apply(&mut data, create_tourney(LEAGUE, "  League "));
    apply(&mut data, create_tourney(CUP, "League"));
    apply(
        &mut data,
        rename_tourney(CUP, &format!(" {} ", "x".repeat(30))),
    );
    let names: Vec<&str> = data.cash_tourneys.iter().map(|t| &*t.name).collect();
    assert_eq!(names, ["League", &"x".repeat(30)]);
    for name in ["  ", &"x".repeat(31)] {
        refused(&mut data, create_tourney(502, name), RuleError::BadName);
        refused(&mut data, rename_tourney(CUP, name), RuleError::BadName);
    }
}

#[test]
fn cash_tourney_ids_are_checked() {
    let mut data = people();
    apply(&mut data, create_tourney(LEAGUE, "League"));
    refused(
        &mut data,
        create_tourney(LEAGUE, "Other"),
        RuleError::DuplicateId,
    );
    refused(&mut data, rename_tourney(CUP, "Cup"), RuleError::NotFound);
    refused(&mut data, delete_tourney(CUP), RuleError::NotFound);
}

#[test]
fn history_has_totals_best_and_worst() {
    let mut data = people();
    closed_game(
        &mut data,
        100,
        1,
        None,
        &[(ANA, 2 * CHIP, 5 * CHIP), (BETO, 4 * CHIP, CHIP)],
    );
    closed_event(&mut data, 200, 2, 2 * CHIP, &[BETO, ANA]);
    assert_eq!(
        player_history(&data, id(ANA)),
        PlayerHistory {
            total_in: 4 * CHIP,
            total_out: 5 * CHIP,
            net: CHIP,
            best: Some(played(cash(100), 1, None, 3 * CHIP)),
            worst: Some(played(elimination(200), 2, Some("Cup"), -2 * CHIP)),
            games: vec![
                played(elimination(200), 2, Some("Cup"), -2 * CHIP),
                played(cash(100), 1, None, 3 * CHIP),
            ],
        }
    );
    // Prizes count as money out.
    assert_eq!(player_history(&data, id(BETO)).total_out, 5 * CHIP);
}

#[test]
fn of_equal_nights_the_newest_is_the_best_and_the_worst() {
    let mut data = people();
    let won = |data: &mut AppData, game, day| duel(data, game, day, None, ANA, BETO, CHIP);
    won(&mut data, 100, 3);
    won(&mut data, 101, 5);
    won(&mut data, 102, 1);
    let newest = |net| Some(played(cash(101), 5, None, net));
    for (player, net) in [(ANA, CHIP), (BETO, -CHIP)] {
        let history = player_history(&data, id(player));
        assert_eq!((history.best, history.worst), (newest(net), newest(net)));
    }
}

#[test]
fn history_runs_from_the_newest_game() {
    let mut data = people();
    closed_event(&mut data, 200, 5, CHIP, &[ANA, BETO]);
    duel(&mut data, 100, 5, None, ANA, BETO, CHIP);
    duel(&mut data, 101, 9, None, ANA, BETO, CHIP);
    closed_event(&mut data, 201, 5, CHIP, &[ANA, BETO]);
    duel(&mut data, 102, 5, None, ANA, BETO, CHIP);
    duel(&mut data, 103, 1, None, ANA, BETO, CHIP);
    closed_event(&mut data, 202, 7, CHIP, &[ANA, BETO]);
    let events: Vec<EventRef> = player_history(&data, id(ANA))
        .games
        .iter()
        .map(|game| game.event)
        .collect();
    assert_eq!(
        events,
        [
            cash(101),
            elimination(202),
            cash(102),
            cash(100),
            elimination(201),
            elimination(200),
            cash(103),
        ]
    );
}

#[test]
fn an_unknown_player_has_an_empty_history() {
    let mut data = people();
    duel(&mut data, 100, 1, None, ANA, BETO, CHIP);
    assert_eq!(
        player_history(&data, id(UNKNOWN)),
        PlayerHistory {
            total_in: 0,
            total_out: 0,
            net: 0,
            best: None,
            worst: None,
            games: vec![],
        }
    );
}

#[test]
fn board_and_history_agree_on_every_net() {
    let mut data = people();
    apply(&mut data, create_tourney(LEAGUE, "League"));
    closed_game(
        &mut data,
        100,
        1,
        Some(LEAGUE),
        &[
            (ANA, 5 * CHIP, 11 * CHIP),
            (BETO, 3 * CHIP, 0),
            (CARO, 4 * CHIP, CHIP),
        ],
    );
    duel(&mut data, 101, 2, None, DANI, ANA, 7 * CHIP);
    closed_event(&mut data, 200, 2, 3 * CHIP, &[BETO, ANA, CARO, DANI]);
    closed_event(&mut data, 201, 3, CHIP, &[CARO, DANI]);
    open_game(&mut data, 102, 4, None, &[(ANA, CHIP, 0)]);
    let rows = all_time(&data);
    assert_eq!(rows.len(), 4);
    for row in rows {
        let history = player_history(&data, row.player);
        assert_eq!(history.net, row.net);
        assert_eq!(history.net, history.total_out - history.total_in);
        assert_eq!(history.games.len(), row.games as usize);
    }
}

#[test]
fn huge_sums_stop_at_the_limits() {
    let mut data = people();
    // Actions cap amounts far below what it takes to overflow.
    for game in [100, 101] {
        closed_game(
            &mut data,
            game,
            1,
            None,
            &[(ANA, CHIP, CHIP), (BETO, CHIP, CHIP)],
        );
    }
    for game in &mut data.cash_games {
        game.chip_set[0].value = Cents::MAX;
        // Ana wins almost the largest amount, Beto loses it.
        game.seats[0].buy_ins[0].amount = 1;
        game.seats[1].buy_ins[0].amount = Cents::MAX;
        game.seats[1].count = Some(vec![0]);
    }
    assert_eq!(
        all_time(&data),
        [row(ANA, Cents::MAX, 2), row(BETO, Cents::MIN, 2)]
    );
    let ana = player_history(&data, id(ANA));
    assert_eq!(
        (ana.total_in, ana.total_out, ana.net),
        (2, Cents::MAX, Cents::MAX)
    );
    let beto = player_history(&data, id(BETO));
    assert_eq!(
        (beto.total_in, beto.total_out, beto.net),
        (Cents::MAX, 0, Cents::MIN)
    );
}
