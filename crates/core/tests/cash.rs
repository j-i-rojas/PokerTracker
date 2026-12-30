use chrono::NaiveDate;
use poker_core::*;

const ANA: u128 = 1;
const BETO: u128 = 2;
const CARO: u128 = 3;
const DANI: u128 = 4;
/// A player who sits at no game.
const EVA: u128 = 5;
/// An ID that matches nothing.
const UNKNOWN: u128 = 99;
const GAME: u128 = 100;
const TOURNEY: u128 = 200;
/// $10,000, the default usual buy-in.
const BUY_IN: Cents = 1_000_000;

fn id(n: u128) -> Id {
    Id::from_u128(n)
}

fn date(day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, 12, day).unwrap()
}

/// What `CreateCashGame` takes, so that a test can change one part of it.
struct NewGame {
    id: u128,
    name: String,
    bank: u128,
    tourney: Option<u128>,
    chip_set: Vec<ChipKind>,
    usual_buy_in: Cents,
    players: Vec<u128>,
}

impl Default for NewGame {
    fn default() -> Self {
        Self {
            id: GAME,
            name: String::new(),
            bank: ANA,
            tourney: None,
            chip_set: Settings::default().chip_set,
            usual_buy_in: BUY_IN,
            players: vec![ANA, BETO, CARO, DANI],
        }
    }
}

impl NewGame {
    fn action(self) -> Action {
        Action::CreateCashGame {
            id: id(self.id),
            date: date(25),
            name: self.name,
            bank: id(self.bank),
            tourney: self.tourney.map(id),
            chip_set: self.chip_set,
            usual_buy_in: self.usual_buy_in,
            players: self.players.into_iter().map(id).collect(),
        }
    }
}

/// Data with one cash game, `GAME`.
struct Table {
    data: AppData,
    next_buy_in: u128,
}

/// Ana, Beto, Caro, Dani and Eva, one cash tourney and no games.
fn people() -> AppData {
    let mut data = AppData::default();
    for (n, name) in [
        (ANA, "Ana"),
        (BETO, "Beto"),
        (CARO, "Caro"),
        (DANI, "Dani"),
        (EVA, "Eva"),
    ] {
        let name = name.to_string();
        data.apply(Action::AddPlayer { id: id(n), name }, 0)
            .unwrap();
    }
    data.cash_tourneys.push(CashTourney {
        id: id(TOURNEY),
        name: "Winter".to_string(),
    });
    data
}

fn table(game: NewGame) -> Table {
    let mut data = people();
    data.apply(game.action(), 0).unwrap();
    Table {
        data,
        next_buy_in: 1_000,
    }
}

/// Ana (bank), Beto, Caro and Dani with a $10,000 buy-in each, and a $10,000
/// rebuy for Beto.
fn friday() -> Table {
    let mut t = table(NewGame::default());
    for player in [ANA, BETO, CARO, DANI, BETO] {
        t.buy_in(player, BUY_IN);
    }
    t
}

/// `friday`, counted and closed.
fn closed_friday() -> Table {
    let mut t = friday();
    t.count("Ana", [0, 0, 2, 2]);
    t.count("Beto", [0, 0, 0, 0]);
    t.count("Caro", [0, 0, 1, 5]);
    t.count("Dani", [10, 6, 3, 1]);
    t.close().unwrap();
    t
}

impl Table {
    fn game(&self) -> &CashGame {
        &self.data.cash_games[0]
    }

    fn player(&self, name: &str) -> Id {
        let player = self.data.players.iter().find(|p| p.name == name);
        player.unwrap().id
    }

    fn seat(&self, player: u128) -> &Seat {
        let seats = &self.game().seats;
        seats.iter().find(|seat| seat.player == id(player)).unwrap()
    }

    fn apply(&mut self, action: Action) -> Result<(), RuleError> {
        self.data.apply(action, 0)
    }

    /// Asserts that the action fails with `error` and leaves the data as it
    /// was.
    fn refused(&mut self, action: Action, error: RuleError) {
        let before = self.data.clone();
        assert_eq!(self.apply(action.clone()), Err(error), "{action:?}");
        assert_eq!(self.data, before, "{action:?}");
    }

    fn buy_in(&mut self, player: u128, amount: Cents) -> u128 {
        self.next_buy_in += 1;
        let buy_in = self.next_buy_in;
        self.apply(add_buy_in(player, buy_in, amount)).unwrap();
        buy_in
    }

    fn count(&mut self, name: &str, counts: [u32; 4]) {
        let action = Action::SetCount {
            game: id(GAME),
            player: self.player(name),
            counts: Some(counts.to_vec()),
        };
        self.apply(action).unwrap();
    }

    fn close(&mut self) -> Result<(), RuleError> {
        self.apply(close())
    }

    fn reopen(&mut self) {
        self.apply(Action::ReopenCashGame { game: id(GAME) })
            .unwrap();
    }

    fn nets(&self) -> Vec<Cents> {
        let rows = cash_summary(self.game()).rows;
        rows.iter().map(|row| row.net.unwrap()).collect()
    }
}

fn add_buy_in(player: u128, buy_in: u128, amount: Cents) -> Action {
    Action::AddBuyIn {
        game: id(GAME),
        player: id(player),
        buy_in: id(buy_in),
        amount,
    }
}

fn delete_buy_in(buy_in: u128) -> Action {
    Action::DeleteBuyIn {
        game: id(GAME),
        buy_in: id(buy_in),
    }
}

fn set_count(player: u128, counts: Option<Vec<u32>>) -> Action {
    Action::SetCount {
        game: id(GAME),
        player: id(player),
        counts,
    }
}

fn add_seat(player: u128) -> Action {
    Action::AddSeat {
        game: id(GAME),
        player: id(player),
    }
}

fn remove_seat(player: u128) -> Action {
    Action::RemoveSeat {
        game: id(GAME),
        player: id(player),
    }
}

fn set_bank(bank: u128) -> Action {
    Action::SetCashBank {
        game: id(GAME),
        bank: id(bank),
    }
}

fn set_chips_and_buy_in(chip_set: Vec<ChipKind>, usual_buy_in: Cents) -> Action {
    Action::SetChipsAndBuyIn {
        game: id(GAME),
        chip_set,
        usual_buy_in,
    }
}

fn mark(player: u128) -> Action {
    Action::MarkPayoutPaid {
        game: id(GAME),
        player: id(player),
    }
}

fn unmark(player: u128, marks: usize) -> Action {
    Action::UnmarkPayout {
        game: id(GAME),
        player: id(player),
        marks,
    }
}

fn edit(game: u128, name: &str) -> Action {
    Action::EditCashGame {
        id: id(game),
        date: date(1),
        name: name.to_string(),
    }
}

fn set_tourney(game: u128, tourney: Option<u128>) -> Action {
    Action::SetCashGameTourney {
        game: id(game),
        tourney: tourney.map(id),
    }
}

fn close() -> Action {
    Action::CloseCashGame { game: id(GAME) }
}

fn chip(name: &str, value: Cents) -> ChipKind {
    ChipKind {
        name: name.to_string(),
        color: "#d9d9d9".to_string(),
        value,
    }
}

fn payout(player: u128, amount: Cents, paid: bool) -> Payout {
    Payout {
        player: id(player),
        amount,
        sent: if paid { amount } else { 0 },
        marks: paid.into(),
        earlier: vec![],
        can_undo: paid,
        kept: 0,
        paid,
        correction: None,
    }
}

/// A payout that changed after `sent` was sent.
fn changed(player: u128, amount: Cents, sent: Cents, correction: Correction) -> Payout {
    Payout {
        player: id(player),
        amount,
        sent,
        marks: 1,
        earlier: vec![],
        can_undo: true,
        kept: 0,
        paid: false,
        correction: Some(correction),
    }
}

#[test]
fn finds_missing_money_then_closes() {
    let mut t = friday(); // counts: White, Red, Blue, Black
    t.count("Ana", [0, 0, 2, 2]); // $12,000
    t.count("Beto", [0, 0, 0, 0]);
    t.count("Caro", [0, 0, 1, 5]); // $26,000
    t.count("Dani", [10, 4, 3, 1]); // $11,000
    let s = cash_summary(t.game());
    assert_eq!(
        (s.in_bank, s.difference, s.can_close),
        (5_000_000, 100_000, false)
    );
    assert_eq!(
        t.close(),
        Err(RuleError::ChipsDoNotMatch {
            difference: 100_000
        })
    );
    t.count("Dani", [10, 6, 3, 1]); // $12,000
    t.close().unwrap();
    assert_eq!(t.nets(), [200_000, -2_000_000, 1_600_000, 200_000]);
    let p = cash_payouts(t.game());
    assert_eq!(p.bank_keeps, Some(1_200_000));
    assert_eq!(
        p.rows.iter().map(|r| r.amount).collect::<Vec<_>>(),
        [2_600_000, 1_200_000]
    );
}

#[test]
fn values_chips_of_mixed_colors() {
    let chips = Settings::default().chip_set;
    assert_eq!(chips_value(&chips, &[10, 4, 3, 1]), 1_100_000);
    assert_eq!(chips_value(&chips, &[0, 0, 0, 0]), 0);
    assert_eq!(chips_value(&chips, &[1, 1, 1, 1]), 660_000);
}

#[test]
fn creates_an_open_game_with_seats_in_order() {
    let t = table(NewGame {
        tourney: Some(TOURNEY),
        players: vec![CARO, ANA],
        ..NewGame::default()
    });
    let empty_seat = |player| Seat {
        player: id(player),
        buy_ins: vec![],
        count: None,
        cash_outs: vec![],
        sent: vec![],
    };
    assert_eq!(
        *t.game(),
        CashGame {
            id: id(GAME),
            date: date(25),
            name: None,
            bank: id(ANA),
            tourney: Some(id(TOURNEY)),
            chip_set: Settings::default().chip_set,
            usual_buy_in: BUY_IN,
            seats: vec![empty_seat(CARO), empty_seat(ANA)],
            handovers: vec![],
            closed: false,
        }
    );
}

#[test]
fn a_game_may_start_without_players() {
    let t = table(NewGame {
        players: vec![],
        ..NewGame::default()
    });
    assert!(t.game().seats.is_empty());
    let s = cash_summary(t.game());
    assert_eq!((s.in_bank, s.counted, s.can_close), (0, 0, false));
}

#[test]
fn a_new_game_needs_a_new_id_and_known_references() {
    let mut t = friday();
    t.refused(NewGame::default().action(), RuleError::DuplicateId);
    for game in [
        NewGame {
            id: 101,
            bank: UNKNOWN,
            ..NewGame::default()
        },
        NewGame {
            id: 101,
            tourney: Some(UNKNOWN),
            ..NewGame::default()
        },
        NewGame {
            id: 101,
            players: vec![ANA, UNKNOWN],
            ..NewGame::default()
        },
    ] {
        t.refused(game.action(), RuleError::NotFound);
    }
    let twice = NewGame {
        id: 101,
        players: vec![BETO, ANA, BETO],
        ..NewGame::default()
    };
    t.refused(twice.action(), RuleError::AlreadySeated);
}

#[test]
fn game_names_are_trimmed_and_limited() {
    let longest = "ñ".repeat(30);
    for (typed, stored) in [
        ("  Friday night ", Some("Friday night")),
        ("", None),
        ("   ", None),
        (&*format!(" {longest} "), Some(&*longest)),
    ] {
        let mut t = table(NewGame {
            name: typed.to_string(),
            ..NewGame::default()
        });
        assert_eq!(t.game().name.as_deref(), stored, "{typed:?}");
        t.apply(edit(GAME, "x")).unwrap();
        t.apply(edit(GAME, typed)).unwrap();
        assert_eq!(t.game().name.as_deref(), stored, "{typed:?}");
    }

    let mut t = friday();
    let long = "a".repeat(31);
    let game = NewGame {
        id: 101,
        name: long.clone(),
        ..NewGame::default()
    };
    t.refused(game.action(), RuleError::BadName);
    t.refused(edit(GAME, &long), RuleError::BadName);
}

#[test]
fn a_game_can_be_edited_open_or_closed() {
    for mut t in [friday(), closed_friday()] {
        let closed = t.game().closed;
        t.apply(set_tourney(GAME, Some(TOURNEY))).unwrap();
        t.apply(edit(GAME, " Late ")).unwrap();
        assert_eq!(t.game().date, date(1));
        assert_eq!(t.game().name.as_deref(), Some("Late"));
        assert_eq!(t.game().tourney, Some(id(TOURNEY)), "left as it was");
        assert_eq!(t.game().closed, closed);
        t.apply(set_tourney(GAME, None)).unwrap();
        assert_eq!(t.game().tourney, None);
        assert_eq!(t.game().name.as_deref(), Some("Late"), "left as it was");
        assert_eq!(t.game().date, date(1), "left as it was");
        assert_eq!(t.game().closed, closed);
        t.apply(edit(GAME, "")).unwrap();
        assert_eq!(t.game().name, None);
        t.refused(edit(UNKNOWN, ""), RuleError::NotFound);
        t.refused(set_tourney(UNKNOWN, None), RuleError::NotFound);
        t.refused(set_tourney(GAME, Some(UNKNOWN)), RuleError::NotFound);
    }
}

#[test]
fn a_new_game_follows_the_settings_rules_for_chips_and_buy_in() {
    let mut t = friday();
    let white = |value| chip("White", value);
    for (chip_set, usual_buy_in, error) in [
        (vec![], BUY_IN, RuleError::BadChipSet),
        (vec![white(0)], BUY_IN, RuleError::BadChipSet),
        (
            vec![white(200), white(500)],
            BUY_IN,
            RuleError::ChipValuesNotMultiples,
        ),
        (vec![white(10_000)], 0, RuleError::BadAmount),
        (vec![white(1)], 1_000_000_000_001, RuleError::BadAmount),
        (vec![white(10_000)], 15_000, RuleError::NotAChipMultiple),
    ] {
        let game = NewGame {
            id: 101,
            chip_set,
            usual_buy_in,
            ..NewGame::default()
        };
        t.refused(game.action(), error);
    }

    let t = table(NewGame {
        chip_set: vec![chip("  White ", 10_000)],
        ..NewGame::default()
    });
    assert_eq!(t.game().chip_set, [chip("White", 10_000)]);
}

#[test]
fn changes_the_chips_and_usual_buy_in_together() {
    let mut t = table(NewGame::default());
    // $300 chips don't fit the old $10,000, nor $900 the old chips of $500.
    let chips = vec![chip(" Green ", 30_000), chip("Gold", 60_000)];
    t.apply(set_chips_and_buy_in(chips, 90_000)).unwrap();
    assert_eq!(
        t.game().chip_set,
        [chip("Green", 30_000), chip("Gold", 60_000)]
    );
    assert_eq!(t.game().usual_buy_in, 90_000);

    let white = |value| chip("White", value);
    for (chips, usual_buy_in, error) in [
        (vec![], BUY_IN, RuleError::BadChipSet),
        (
            vec![white(200), white(500)],
            BUY_IN,
            RuleError::ChipValuesNotMultiples,
        ),
        (vec![white(300_000)], BUY_IN, RuleError::NotAChipMultiple),
        (vec![white(100)], 0, RuleError::BadAmount),
        (vec![white(100)], 1_000_000_000_100, RuleError::BadAmount),
    ] {
        t.refused(set_chips_and_buy_in(chips, usual_buy_in), error);
    }
}

#[test]
fn a_buy_in_locks_the_chips_but_not_the_usual_buy_in() {
    let mut t = table(NewGame::default());
    assert!(!cash_summary(t.game()).chips_locked);
    let buy_in = t.buy_in(BETO, BUY_IN);
    assert!(cash_summary(t.game()).chips_locked);

    let usual = t.game().chip_set.clone();
    let other = vec![chip("White", 10_000)];
    t.refused(
        set_chips_and_buy_in(other.clone(), BUY_IN),
        RuleError::ChipSetLocked,
    );
    t.apply(set_chips_and_buy_in(usual.clone(), 20_000))
        .unwrap();
    assert_eq!(t.game().usual_buy_in, 20_000);
    t.refused(
        set_chips_and_buy_in(usual, 15_000),
        RuleError::NotAChipMultiple,
    );

    t.apply(delete_buy_in(buy_in)).unwrap();
    assert!(!cash_summary(t.game()).chips_locked);
    t.apply(set_chips_and_buy_in(other, BUY_IN)).unwrap();
}

#[test]
fn settings_changes_leave_games_alone() {
    let mut t = friday();
    let before = t.data.cash_games.clone();
    let settings = Settings {
        chip_set: vec![chip("Gold", 700)],
        usual_buy_in: 700,
        currency: "COP".to_string(),
        ..Settings::default()
    };
    t.apply(Action::UpdateSettings { settings }).unwrap();
    assert_eq!(t.data.cash_games, before);
}

#[test]
fn changes_the_bank() {
    let mut t = friday();
    t.apply(set_bank(EVA)).unwrap();
    assert_eq!(t.game().bank, id(EVA));
    t.refused(set_bank(UNKNOWN), RuleError::NotFound);
}

#[test]
fn players_join_once() {
    let mut t = friday();
    t.apply(add_seat(EVA)).unwrap();
    assert_eq!(t.game().seats.last().unwrap().player, id(EVA));
    t.refused(add_seat(EVA), RuleError::AlreadySeated);
    t.refused(add_seat(ANA), RuleError::AlreadySeated);
    t.refused(add_seat(UNKNOWN), RuleError::NotFound);
}

#[test]
fn only_a_seat_without_buy_ins_can_be_removed() {
    let mut t = friday();
    t.refused(remove_seat(ANA), RuleError::HasBuyIns);
    t.refused(remove_seat(EVA), RuleError::NotFound);
    t.apply(add_seat(EVA)).unwrap();
    t.apply(remove_seat(EVA)).unwrap();
    assert_eq!(t.game().seats.len(), 4);
}

#[test]
fn records_buy_ins_with_their_time() {
    let mut t = table(NewGame::default());
    t.data.apply(add_buy_in(BETO, 7, 30_000), 1_234).unwrap();
    assert_eq!(
        t.seat(BETO).buy_ins,
        [BuyIn {
            id: id(7),
            amount: 30_000,
            at_ms: 1_234
        }]
    );
}

#[test]
fn a_buy_in_needs_a_valid_amount_and_a_seat() {
    let mut t = friday();
    // Smallest chip $100, buy-in $150.
    t.refused(add_buy_in(ANA, 1, 15_000), RuleError::NotAChipMultiple);
    for amount in [0, -10_000, 1_000_000_000_001, i64::MAX] {
        t.refused(add_buy_in(ANA, 1, amount), RuleError::BadAmount);
    }
    t.refused(add_buy_in(EVA, 1, BUY_IN), RuleError::NotFound);
    // The amount is checked before the seat.
    t.refused(add_buy_in(EVA, 1, 0), RuleError::BadAmount);
    t.apply(add_buy_in(ANA, 1, 1_000_000_000_000)).unwrap();
}

#[test]
fn a_repeated_buy_in_is_recorded_once() {
    let mut t = table(NewGame::default());
    t.apply(add_buy_in(BETO, 7, BUY_IN)).unwrap();
    t.data.apply(add_buy_in(BETO, 7, BUY_IN), 5_000).unwrap();
    assert_eq!(t.seat(BETO).buy_ins.len(), 1);
    assert_eq!(t.seat(BETO).buy_ins[0].at_ms, 0);

    // The same ID for anything else is refused.
    t.refused(add_buy_in(BETO, 7, 2 * BUY_IN), RuleError::DuplicateId);
    t.refused(add_buy_in(CARO, 7, BUY_IN), RuleError::DuplicateId);
    t.refused(add_buy_in(EVA, 7, BUY_IN), RuleError::DuplicateId);
    t.refused(add_buy_in(BETO, 7, 0), RuleError::DuplicateId);

    // A late repeat still succeeds after the count.
    t.count("Beto", [0, 0, 0, 2]);
    let before = t.data.clone();
    t.apply(add_buy_in(BETO, 7, BUY_IN)).unwrap();
    assert_eq!(t.data, before);
}

#[test]
fn buy_ins_of_a_counted_player_are_frozen() {
    let mut t = friday();
    t.count("Ana", [0, 0, 0, 2]);
    let anas = t.seat(ANA).buy_ins[0].id.as_u128();
    t.refused(add_buy_in(ANA, 1, BUY_IN), RuleError::AlreadyCounted);
    t.refused(delete_buy_in(anas), RuleError::AlreadyCounted);
    // Others can still rebuy.
    t.buy_in(BETO, BUY_IN);

    t.apply(set_count(ANA, None)).unwrap();
    assert_eq!(t.seat(ANA).count, None);
    t.apply(add_buy_in(ANA, 1, BUY_IN)).unwrap();
    t.apply(delete_buy_in(anas)).unwrap();
    assert_eq!(t.seat(ANA).buy_ins.len(), 1);
    assert_eq!(t.seat(ANA).buy_ins[0].id, id(1));
    t.refused(delete_buy_in(anas), RuleError::NotFound);
}

#[test]
fn counts_have_one_entry_per_color_within_limits() {
    let mut t = friday();
    for counts in [
        vec![],
        vec![0, 0, 0],
        vec![0, 0, 0, 0, 0],
        vec![100_001, 0, 0, 0],
        vec![0, 0, 0, u32::MAX],
    ] {
        t.refused(set_count(ANA, Some(counts)), RuleError::BadCount);
    }
    t.apply(set_count(ANA, Some(vec![100_000; 4]))).unwrap();
    assert_eq!(t.seat(ANA).count, Some(vec![100_000; 4]));
}

#[test]
fn only_players_with_buy_ins_are_counted() {
    let mut t = friday();
    t.apply(add_seat(EVA)).unwrap();
    t.refused(set_count(EVA, Some(vec![0; 4])), RuleError::NoBuyIns);
    t.refused(set_count(UNKNOWN, None), RuleError::NotFound);
    t.apply(set_count(EVA, None)).unwrap();
}

#[test]
fn closing_needs_a_buy_in() {
    let mut t = table(NewGame::default());
    t.refused(close(), RuleError::NoBuyIns);
    assert!(!cash_summary(t.game()).can_close);
}

#[test]
fn closing_needs_everyone_counted_then_a_matching_total() {
    let mut t = friday();
    t.count("Ana", [0, 0, 0, 1]);
    // The chips don't match either, but the missing counts come first.
    t.refused(close(), RuleError::NotEveryoneCounted);
    let s = cash_summary(t.game());
    assert_eq!(s.uncounted, [id(BETO), id(CARO), id(DANI)]);
    assert!(!s.can_close);

    t.count("Beto", [0; 4]);
    t.count("Caro", [0; 4]);
    t.count("Dani", [0, 0, 0, 10]);
    let s = cash_summary(t.game());
    assert!(s.uncounted.is_empty() && !s.can_close);
    assert_eq!((s.counted, s.difference), (5_500_000, -500_000));
    t.refused(
        close(),
        RuleError::ChipsDoNotMatch {
            difference: -500_000,
        },
    );
}

#[test]
fn summarizes_every_seat_in_order() {
    let mut t = friday();
    t.apply(add_seat(EVA)).unwrap();
    t.count("Caro", [0, 0, 1, 5]);
    let row = |player, total_in, payout, net| CashRow {
        player: id(player),
        total_in,
        payout,
        net,
        cashed_out: 0,
        left: false,
    };
    assert_eq!(
        cash_summary(t.game()),
        CashSummary {
            in_bank: 5_000_000,
            counted: 2_600_000,
            difference: 2_400_000,
            // Eva has nothing to count.
            uncounted: vec![id(ANA), id(BETO), id(DANI)],
            chips_locked: true,
            can_close: false,
            rows: vec![
                row(ANA, 1_000_000, None, None),
                row(BETO, 2_000_000, None, None),
                row(CARO, 1_000_000, Some(2_600_000), Some(1_600_000)),
                row(DANI, 1_000_000, None, None),
                row(EVA, 0, None, None),
            ],
        }
    );
}

#[test]
fn a_seat_without_buy_ins_does_not_block_closing() {
    let mut t = friday();
    t.apply(add_seat(EVA)).unwrap();
    t.count("Ana", [0, 0, 0, 2]);
    t.count("Beto", [0; 4]);
    t.count("Caro", [0, 0, 0, 6]);
    t.count("Dani", [0, 0, 0, 2]);
    let s = cash_summary(t.game());
    assert!(s.uncounted.is_empty() && s.can_close);
    t.close().unwrap();
    // Closing again is refused, so a closed game cannot be closed.
    assert!(!cash_summary(t.game()).can_close);
}

#[test]
fn actions_for_open_games_are_refused_on_closed_ones() {
    let mut t = closed_friday();
    let rebuy = t.seat(BETO).buy_ins[1].id.as_u128();
    for action in [
        set_bank(BETO),
        set_chips_and_buy_in(Settings::default().chip_set, BUY_IN),
        add_seat(EVA),
        remove_seat(ANA),
        add_buy_in(ANA, 1, BUY_IN),
        // Even a repeat of a recorded buy-in.
        add_buy_in(BETO, rebuy, BUY_IN),
        delete_buy_in(rebuy),
        set_count(ANA, None),
        close(),
    ] {
        t.refused(action, RuleError::GameClosed);
    }
}

#[test]
fn actions_for_closed_games_are_refused_on_open_ones() {
    let mut t = friday();
    t.refused(
        Action::ReopenCashGame { game: id(GAME) },
        RuleError::GameOpen,
    );
    // Nobody has left, so there is nobody to pay yet.
    t.refused(mark(CARO), RuleError::NotAPayout);
}

#[test]
fn actions_on_an_unknown_game_are_not_found() {
    let mut t = friday();
    let game = id(UNKNOWN);
    let player = id(ANA);
    for action in [
        Action::SetCashBank { game, bank: player },
        Action::SetChipsAndBuyIn {
            game,
            chip_set: Settings::default().chip_set,
            usual_buy_in: BUY_IN,
        },
        Action::AddSeat { game, player },
        Action::RemoveSeat { game, player },
        Action::AddBuyIn {
            game,
            player,
            buy_in: id(1),
            amount: BUY_IN,
        },
        Action::DeleteBuyIn { game, buy_in: game },
        Action::SetCount {
            game,
            player,
            counts: None,
        },
        Action::CloseCashGame { game },
        Action::ReopenCashGame { game },
        Action::MarkPayoutPaid { game, player },
        Action::UnmarkPayout {
            game,
            player,
            marks: 1,
        },
        Action::DeleteCashGame { game },
    ] {
        t.refused(action, RuleError::NotFound);
    }
}

#[test]
fn deletes_a_game_open_or_closed() {
    for mut t in [friday(), closed_friday()] {
        t.apply(Action::DeleteCashGame { game: id(GAME) }).unwrap();
        assert!(t.data.cash_games.is_empty());
    }
}

#[test]
fn ticks_payouts_and_totals_them() {
    let mut t = closed_friday();
    let p = cash_payouts(t.game());
    assert_eq!(
        p,
        PayoutList {
            rows: vec![
                payout(CARO, 2_600_000, false),
                payout(DANI, 1_200_000, false)
            ],
            bank_keeps: Some(1_200_000),
            sent: 0,
            to_send: 3_800_000,
            still_to_send: 3_800_000,
            to_get_back: 0,
        }
    );
    t.apply(mark(DANI)).unwrap();
    let p = cash_payouts(t.game());
    assert_eq!(p.rows[1], payout(DANI, 1_200_000, true));
    assert_eq!((p.sent, p.to_send), (1_200_000, 3_800_000));
    assert_eq!(t.seat(DANI).sent, [1_200_000]);
    t.apply(unmark(DANI, 1)).unwrap();
    assert!(t.seat(DANI).sent.is_empty());
    assert_eq!(cash_payouts(t.game()).sent, 0);
}

#[test]
fn only_payout_rows_can_be_ticked() {
    let mut t = closed_friday();
    // The bank, a zero payout, someone not seated and someone unknown.
    for player in [ANA, BETO, EVA, UNKNOWN] {
        t.refused(mark(player), RuleError::NotAPayout);
    }
}

#[test]
fn a_bank_who_is_not_playing_keeps_nothing() {
    let mut t = friday();
    t.apply(set_bank(EVA)).unwrap();
    t.count("Ana", [0, 0, 0, 2]);
    t.count("Beto", [0, 0, 0, 4]);
    t.count("Caro", [0, 0, 0, 3]);
    t.count("Dani", [0, 0, 0, 1]);
    t.close().unwrap();
    let p = cash_payouts(t.game());
    assert_eq!(p.bank_keeps, None);
    assert_eq!(
        p.rows,
        [
            payout(ANA, 1_000_000, false),
            payout(BETO, 2_000_000, false),
            payout(CARO, 1_500_000, false),
            payout(DANI, 500_000, false),
        ]
    );
    assert_eq!(p.to_send, 5_000_000);
}

#[test]
fn a_seated_bank_without_buy_ins_keeps_nothing() {
    let mut t = friday();
    t.apply(add_seat(EVA)).unwrap();
    t.apply(set_bank(EVA)).unwrap();
    assert_eq!(cash_payouts(t.game()).bank_keeps, None);
}

#[test]
fn a_bank_who_lost_everything_keeps_zero() {
    let mut t = friday();
    t.count("Ana", [0; 4]);
    t.count("Beto", [0, 0, 0, 10]);
    t.count("Caro", [0; 4]);
    t.count("Dani", [0; 4]);
    t.close().unwrap();
    let p = cash_payouts(t.game());
    assert_eq!(p.bank_keeps, Some(0));
    assert_eq!(p.rows, [payout(BETO, 5_000_000, false)]);
}

#[test]
fn payouts_of_an_open_game_skip_the_uncounted() {
    let mut t = friday();
    let p = cash_payouts(t.game());
    assert_eq!(
        (p.rows.len(), p.bank_keeps, p.sent, p.to_send),
        (0, Some(0), 0, 0)
    );
    t.count("Caro", [0, 0, 1, 5]);
    let p = cash_payouts(t.game());
    assert_eq!(p.rows, [payout(CARO, 2_600_000, false)]);
    assert_eq!(p.to_send, 2_600_000);
}

/// Ana, Beto, Caro and Dani, closed with Eva as the bank and everyone ticked.
fn all_paid() -> Table {
    let mut t = friday();
    t.apply(set_bank(EVA)).unwrap();
    t.count("Ana", [0, 0, 2, 2]); // $12,000
    t.count("Beto", [0, 0, 0, 1]); // $5,000
    t.count("Caro", [0, 0, 1, 4]); // $21,000
    t.count("Dani", [0, 0, 2, 2]); // $12,000
    t.close().unwrap();
    for player in [ANA, BETO, CARO, DANI] {
        t.apply(mark(player)).unwrap();
    }
    t
}

/// The rows, and the amounts sent, to send, still to send and to get back.
fn list(t: &Table) -> (Vec<Payout>, [Cents; 4]) {
    let list = cash_payouts(t.game());
    let totals = [
        list.sent,
        list.to_send,
        list.still_to_send,
        list.to_get_back,
    ];
    (list.rows, totals)
}

#[test]
fn closing_again_remembers_what_was_sent() {
    let mut t = all_paid();
    t.reopen();
    t.count("Caro", [0, 0, 2, 4]); // $1,000 more
    t.count("Dani", [0, 0, 1, 2]); // $1,000 less
    t.close().unwrap();
    let sent = [ANA, BETO, CARO, DANI].map(|player| &t.seat(player).sent[..]);
    let paid = [[1_200_000], [500_000], [2_100_000], [1_200_000]];
    assert_eq!(sent, paid);
    let (rows, totals) = list(&t);
    assert_eq!(
        rows,
        [
            payout(ANA, 1_200_000, true),
            payout(BETO, 500_000, true),
            changed(CARO, 2_200_000, 2_100_000, Correction::SendMore(100_000)),
            changed(DANI, 1_100_000, 1_200_000, Correction::GetBack(100_000)),
        ]
    );
    assert_eq!(totals, [5_000_000, 5_000_000, 100_000, 100_000]);

    // Ticking settles it, and then it is a payout like any other.
    t.apply(mark(CARO)).unwrap();
    assert_eq!(list(&t).1, [5_100_000, 5_000_000, 0, 100_000]);
    t.apply(mark(DANI)).unwrap();
    assert_eq!(list(&t).1, [5_000_000, 5_000_000, 0, 0]);
    let settled = Payout {
        marks: 2,
        earlier: vec![1_200_000],
        ..payout(DANI, 1_100_000, true)
    };
    assert_eq!(list(&t).0[3], settled);

    // Unticking brings back what was sent before, however often it is said.
    for _ in 0..2 {
        t.apply(unmark(DANI, 2)).unwrap();
        assert_eq!(t.seat(DANI).sent, [1_200_000]);
    }
    assert_eq!(list(&t).1, [5_100_000, 5_000_000, 0, 100_000]);
}

#[test]
fn what_was_sent_outlives_several_corrections() {
    let mut t = all_paid();
    for (caro, dani) in [([0, 0, 2, 4], [0, 0, 1, 2]), ([0, 0, 4, 4], [0, 0, 4, 1])] {
        t.reopen();
        t.count("Caro", caro);
        t.count("Dani", dani);
        t.close().unwrap();
    }
    let (rows, totals) = list(&t);
    assert_eq!(
        rows[2..],
        [
            changed(CARO, 2_400_000, 2_100_000, Correction::SendMore(300_000)),
            changed(DANI, 900_000, 1_200_000, Correction::GetBack(300_000)),
        ]
    );
    assert_eq!(totals, [5_000_000, 5_000_000, 300_000, 300_000]);

    // Back at the first payouts, exactly those were sent.
    t.reopen();
    t.count("Caro", [0, 0, 1, 4]);
    t.count("Dani", [0, 0, 2, 2]);
    t.close().unwrap();
    assert!(list(&t).0.iter().all(|row| row.paid));
}

#[test]
fn money_sent_to_someone_who_gets_nothing_stays_listed() {
    let mut t = all_paid();
    t.reopen();
    t.count("Beto", [0; 4]);
    t.count("Caro", [0, 0, 1, 5]);
    t.close().unwrap();
    let (rows, totals) = list(&t);
    assert_eq!(
        rows[1],
        changed(BETO, 0, 500_000, Correction::GetBack(500_000))
    );
    assert_eq!(totals, [5_000_000, 5_000_000, 500_000, 500_000]);
    t.apply(mark(BETO)).unwrap();
    assert_eq!(t.seat(BETO).sent, [500_000, 0]);
    // Settled, and it can be undone.
    let settled = Payout {
        marks: 2,
        earlier: vec![500_000],
        ..payout(BETO, 0, true)
    };
    assert_eq!(list(&t).0[1], settled);
    t.apply(unmark(BETO, 2)).unwrap();
    assert_eq!(list(&t).0, rows);
}

#[test]
fn money_sent_to_the_new_bank_stays_listed_until_settled() {
    let mut t = all_paid();
    t.reopen();
    t.apply(set_bank(ANA)).unwrap();
    t.close().unwrap();
    let (rows, totals) = list(&t);
    assert_eq!(
        rows[0],
        changed(ANA, 0, 1_200_000, Correction::ReturnToBank(1_200_000))
    );
    assert_eq!(totals, [5_000_000, 3_800_000, 0, 1_200_000]);
    assert_eq!(cash_payouts(t.game()).bank_keeps, Some(1_200_000));

    // The bank changes back without a settlement: everything is as it was.
    let mut back = t.data.clone();
    let game = id(GAME);
    for action in [Action::ReopenCashGame { game }, set_bank(EVA), close()] {
        back.apply(action, 0).unwrap();
    }
    assert_eq!(back, all_paid().data);

    t.apply(mark(ANA)).unwrap();
    assert_eq!(t.seat(ANA).sent, [1_200_000, 0]);
    assert_eq!(list(&t).1, [3_800_000, 3_800_000, 0, 0]);
}

#[test]
fn a_player_with_money_sent_cannot_be_removed() {
    let mut t = friday();
    let buy_in = t.next_buy_in + 1;
    t.apply(add_seat(EVA)).unwrap();
    t.apply(add_buy_in(EVA, buy_in, BUY_IN)).unwrap();
    t.count("Ana", [0, 0, 0, 6]);
    t.count("Beto", [0; 4]);
    t.count("Caro", [0; 4]);
    t.count("Dani", [0, 0, 0, 4]);
    t.count("Eva", [0, 0, 0, 2]);
    t.close().unwrap();
    t.apply(mark(EVA)).unwrap();
    t.reopen();
    t.apply(set_count(EVA, None)).unwrap();
    t.apply(delete_buy_in(buy_in)).unwrap();
    t.refused(remove_seat(EVA), RuleError::HasSentMoney);

    // Closing the game lists it, and then the seat can go.
    t.close().unwrap();
    let row = changed(EVA, 0, 1_000_000, Correction::GetBack(1_000_000));
    assert_eq!(list(&t).0.last(), Some(&row));
    t.apply(mark(EVA)).unwrap();
    t.reopen();
    t.apply(remove_seat(EVA)).unwrap();
}

#[test]
fn a_game_holds_only_so_much_money() {
    let mut t = table(NewGame::default());
    for buy_in in 1..=1_000 {
        t.apply(add_buy_in(BETO, buy_in, MAX_BUY_IN)).unwrap();
    }
    let smallest = 10_000;
    t.refused(add_buy_in(ANA, 2_000, smallest), RuleError::TooMuchMoney);
    // Sent again, a recorded one is still fine.
    t.apply(add_buy_in(BETO, 1, MAX_BUY_IN)).unwrap();
    t.apply(delete_buy_in(1)).unwrap();
    t.apply(add_buy_in(ANA, 2_000, smallest)).unwrap();
}

#[test]
fn a_bank_only_player_can_be_hidden_but_not_deleted() {
    let mut t = friday();
    t.apply(set_bank(EVA)).unwrap();
    t.refused(
        Action::DeletePlayer { id: id(EVA) },
        RuleError::PlayerHasHistory,
    );
    t.apply(Action::SetPlayerHidden {
        id: id(EVA),
        hidden: true,
    })
    .unwrap();
    assert!(t.data.players[4].hidden);
}

/// A small fixed-seed generator (xorshift), so failures repeat.
struct Random(u64);

impl Random {
    /// A number from `low` to `high`, both included.
    fn between(&mut self, low: u64, high: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        low + self.0 % (high - low + 1)
    }
}

#[test]
fn generated_balanced_nights_always_add_up() {
    let mut random = Random(0x9e37_79b9_7f4a_7c15);
    for night in 0..500 {
        // Every chip is a multiple of the smallest, in any order.
        let smallest = [1, 5, 25, 100, 10_000][random.between(0, 4) as usize];
        let mut multiples = vec![1];
        for _ in 0..random.between(0, 4) {
            multiples.push(random.between(1, 100));
        }
        let turn = random.between(0, multiples.len() as u64 - 1) as usize;
        multiples.rotate_left(turn);
        let chips: Vec<_> = multiples
            .iter()
            .map(|&multiple| chip("Chip", smallest * multiple as Cents))
            .collect();

        let players: Vec<u128> = (1..=random.between(1, 9) as u128).collect();
        // Sometimes the bank is not playing.
        let bank = random.between(1, players.len() as u64 + 1) as u128;
        let mut data = AppData::default();
        for n in 1..=10 {
            let name = format!("Player {n}");
            data.apply(Action::AddPlayer { id: id(n), name }, 0)
                .unwrap();
        }
        let game = NewGame {
            bank,
            chip_set: chips.clone(),
            usual_buy_in: smallest,
            players: players.clone(),
            ..NewGame::default()
        };
        data.apply(game.action(), 0).unwrap();
        let mut t = Table {
            data,
            next_buy_in: 1_000,
        };

        // Buy-ins and totals, in units of the smallest chip.
        let mut totals = Vec::new();
        for &player in &players {
            let mut total = 0;
            for _ in 0..random.between(1, 4) {
                let units = random.between(1, 200);
                t.buy_in(player, smallest * units as Cents);
                total += units;
            }
            totals.push(total);
        }

        // Share the chips out at random: some players may end with nothing.
        let mut left: u64 = totals.iter().sum();
        let mut payouts = Vec::new();
        for (seat, &player) in players.iter().enumerate() {
            let units = if seat + 1 == players.len() {
                left
            } else if random.between(0, 3) == 0 {
                0
            } else {
                random.between(0, left)
            };
            left -= units;
            payouts.push(smallest * units as Cents);

            // Make up the amount with a random mix of colors.
            let mut rest = units;
            let mut counts = vec![0; multiples.len()];
            for (color, &multiple) in multiples.iter().enumerate() {
                let taken = random.between(0, rest / multiple);
                counts[color] = taken as u32;
                rest -= taken * multiple;
            }
            let ones = multiples.iter().position(|&m| m == 1).unwrap();
            counts[ones] += rest as u32;
            t.apply(set_count(player, Some(counts))).unwrap();
        }
        t.close()
            .unwrap_or_else(|error| panic!("night {night}: {error:?}"));

        let summary = cash_summary(t.game());
        let in_bank = smallest * totals.iter().sum::<u64>() as Cents;
        assert_eq!(summary.in_bank, in_bank, "night {night}");
        let counted: Vec<_> = summary.rows.iter().map(|row| row.payout.unwrap()).collect();
        assert_eq!(counted, payouts, "night {night}");
        assert_eq!(t.nets().iter().sum::<Cents>(), 0, "night {night}");

        let list = cash_payouts(t.game());
        let rows: Vec<_> = players
            .iter()
            .zip(&payouts)
            .filter(|&(&player, &amount)| player != bank && amount > 0)
            .map(|(&player, &amount)| payout(player, amount, false))
            .collect();
        assert_eq!(list.rows, rows, "night {night}");
        let seat = players.iter().position(|&player| player == bank);
        assert_eq!(
            list.bank_keeps,
            seat.map(|seat| payouts[seat]),
            "night {night}"
        );
        let kept = list.bank_keeps.unwrap_or(0);
        assert_eq!(list.to_send + kept, in_bank, "night {night}");
        let sum: Cents = rows.iter().map(|row| row.amount).sum();
        assert_eq!(list.to_send, sum, "night {night}");
    }
}

/// `chips_value` takes any chips, so it saturates instead of overflowing.
#[test]
fn a_huge_chip_value_does_not_overflow() {
    let chips = vec![chip("Huge", 10_000_000_000); 20];
    assert_eq!(chips_value(&chips, &[u32::MAX; 20]), Cents::MAX);
}
