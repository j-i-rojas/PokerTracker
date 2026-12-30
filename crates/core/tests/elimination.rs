use chrono::NaiveDate;
use poker_core::*;

const ANA: u128 = 1;
const BETO: u128 = 2;
const CARO: u128 = 3;
const DANI: u128 = 4;
const ELI: u128 = 5;
const FEDE: u128 = 6;
/// A player who is in no event.
const GABI: u128 = 7;
/// An ID that matches nothing.
const UNKNOWN: u128 = 99;
const EVENT: u128 = 100;
/// $10,000
const BUY_IN: Cents = 1_000_000;
const MINUTE: i64 = 60_000;

fn id(n: u128) -> Id {
    Id::from_u128(n)
}

fn date(day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, 12, day).unwrap()
}

fn level(small: u32, big: u32, minutes: u32) -> Level {
    Level {
        small,
        big,
        minutes,
    }
}

/// Ana (bank) to Fede, $10,000 each, with the default levels and split.
fn setup() -> EliminationSetup {
    EliminationSetup {
        date: date(25),
        name: "Christmas".to_string(),
        bank: id(ANA),
        players: ids(&[ANA, BETO, CARO, DANI, ELI, FEDE]),
        buy_in: BUY_IN,
        starting_chips: 5_000,
        levels: default_levels(),
        split: vec![50, 30, 20],
    }
}

fn ids(players: &[u128]) -> Vec<Id> {
    players.iter().copied().map(id).collect()
}

fn create(setup: EliminationSetup) -> Action {
    Action::CreateElimination {
        id: id(EVENT),
        setup,
    }
}

fn edit(setup: EliminationSetup) -> Action {
    Action::EditElimination {
        id: id(EVENT),
        setup,
    }
}

fn details(name: &str) -> Action {
    Action::EditEliminationDetails {
        id: id(EVENT),
        date: date(1),
        name: name.to_string(),
    }
}

fn buy_in_paid(player: u128, paid: bool) -> Action {
    Action::SetBuyInPaid {
        event: id(EVENT),
        player: id(player),
        paid,
    }
}

fn start() -> Action {
    Action::StartElimination { event: id(EVENT) }
}

fn knock_out(player: u128) -> Action {
    Action::KnockOut {
        event: id(EVENT),
        player: id(player),
    }
}

fn undo() -> Action {
    Action::UndoKnockOut { event: id(EVENT) }
}

fn pause() -> Action {
    Action::PauseTimer { event: id(EVENT) }
}

fn resume() -> Action {
    Action::ResumeTimer { event: id(EVENT) }
}

fn set_level(level: usize) -> Action {
    Action::SetLevel {
        event: id(EVENT),
        level,
    }
}

fn set_split(split: &[u8]) -> Action {
    Action::SetSplit {
        event: id(EVENT),
        split: split.to_vec(),
    }
}

fn close() -> Action {
    Action::CloseElimination { event: id(EVENT) }
}

fn reopen() -> Action {
    Action::ReopenElimination { event: id(EVENT) }
}

fn mark(player: u128) -> Action {
    Action::MarkPrizePaid {
        event: id(EVENT),
        player: id(player),
    }
}

fn unmark(player: u128, marks: usize) -> Action {
    Action::UnmarkPrize {
        event: id(EVENT),
        player: id(player),
        marks,
    }
}

fn delete() -> Action {
    Action::DeleteElimination { event: id(EVENT) }
}

/// `payout`, or `changed`, of someone who was marked `earlier` as well.
fn marked(earlier: &[Cents], payout: Payout) -> Payout {
    Payout {
        marks: earlier.len() + 1,
        earlier: earlier.to_vec(),
        ..payout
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

fn add_players(data: &mut AppData, players: &[(u128, &str)]) {
    for &(n, name) in players {
        let name = name.to_string();
        data.apply(Action::AddPlayer { id: id(n), name }, 0)
            .unwrap();
    }
}

fn people() -> AppData {
    let mut data = AppData::default();
    add_players(
        &mut data,
        &[
            (ANA, "Ana"),
            (BETO, "Beto"),
            (CARO, "Caro"),
            (DANI, "Dani"),
            (ELI, "Eli"),
            (FEDE, "Fede"),
            (GABI, "Gabi"),
        ],
    );
    data
}

/// Data with one event, `EVENT`.
struct Table {
    data: AppData,
}

fn table(setup: EliminationSetup) -> Table {
    let mut data = people();
    data.apply(create(setup), 0).unwrap();
    Table { data }
}

/// `setup`, with everyone paid and the timer started at time 0.
fn running() -> Table {
    let mut t = table(setup());
    t.pay_all();
    t.apply(start()).unwrap();
    t
}

/// `running`, with Dani first, Ana second and Caro third.
fn finished() -> Table {
    let mut t = running();
    for player in [FEDE, ELI, BETO, CARO, ANA] {
        t.apply(knock_out(player)).unwrap();
    }
    t
}

fn closed() -> Table {
    let mut t = finished();
    t.apply(close()).unwrap();
    t
}

impl Table {
    fn event(&self) -> &Elimination {
        &self.data.eliminations[0]
    }

    fn apply(&mut self, action: Action) -> Result<(), RuleError> {
        self.data.apply(action, 0)
    }

    fn at(&mut self, now_ms: i64, action: Action) {
        self.data.apply(action, now_ms).unwrap();
    }

    fn view(&self, now_ms: i64) -> TimerView {
        timer_view(&self.event().levels, &self.event().timer, now_ms)
    }

    /// Asserts that the action fails with `error` and leaves the data as it
    /// was.
    fn refused(&mut self, action: Action, error: RuleError) {
        let before = self.data.clone();
        assert_eq!(self.apply(action.clone()), Err(error), "{action:?}");
        assert_eq!(self.data, before, "{action:?}");
    }

    fn pay_all(&mut self) {
        let players: Vec<Id> = self.event().entrants.iter().map(|e| e.player).collect();
        for player in players {
            let event = id(EVENT);
            let paid = true;
            self.apply(Action::SetBuyInPaid {
                event,
                player,
                paid,
            })
            .unwrap();
        }
    }

    fn paid_buy_ins(&self) -> Vec<(Id, bool)> {
        let entrants = &self.event().entrants;
        entrants.iter().map(|e| (e.player, e.buy_in_paid)).collect()
    }
}

#[test]
fn prizes_always_equal_the_pot() {
    assert_eq!(
        prizes(6_000_000, &[50, 30, 20]),
        [3_000_000, 1_800_000, 1_200_000]
    );
    assert_eq!(prizes(101, &[50, 30, 20]), [51, 30, 20]); // floors 50+30+20, leftover to first
}

#[test]
fn prizes_of_a_huge_pot_do_not_overflow() {
    let prizes = prizes(Cents::MAX, &[50, 30, 20]);
    assert_eq!(prizes.len(), 3);
    assert_eq!(prizes.iter().sum::<Cents>(), Cents::MAX);
}

#[test]
fn timer_survives_restarts_and_clock_changes() {
    let levels = [
        Level {
            small: 25,
            big: 50,
            minutes: 10,
        },
        Level {
            small: 50,
            big: 100,
            minutes: 10,
        },
    ];
    let t = Timer {
        level: 0,
        elapsed_ms: 0,
        running_since: Some(1_000_000),
    };
    assert_eq!(
        timer_view(&levels, &t, 1_000_000 + 12 * 60_000),
        TimerView {
            level: 1,
            remaining_ms: 8 * 60_000,
            running: true
        }
    );
    assert_eq!(timer_view(&levels, &t, 0).remaining_ms, 10 * 60_000); // clock moved back
    assert_eq!(timer_view(&levels, &t, i64::MAX).remaining_ms, 0);
}

#[test]
fn the_last_level_stays_at_zero() {
    let levels = [level(25, 50, 10), level(50, 100, 10)];
    let timer = Timer {
        level: 0,
        elapsed_ms: 0,
        running_since: Some(0),
    };
    let done = TimerView {
        level: 1,
        remaining_ms: 0,
        running: true,
    };
    assert_eq!(timer_view(&levels, &timer, 20 * MINUTE), done);
    assert_eq!(timer_view(&levels, &timer, 500 * MINUTE), done);
}

#[test]
fn timer_view_accepts_unchecked_data() {
    let mut timer = Timer {
        level: 7,
        elapsed_ms: i64::MAX,
        running_since: Some(i64::MIN),
    };
    let view = timer_view(&[], &timer, i64::MAX);
    assert_eq!((view.remaining_ms, view.running), (0, true));
    let levels = [level(25, 50, 10), level(50, 100, 10)];
    let view = timer_view(&levels, &timer, i64::MAX);
    assert_eq!((view.level, view.remaining_ms), (1, 0));
    timer = Timer {
        level: usize::MAX,
        elapsed_ms: i64::MIN,
        running_since: None,
    };
    let view = timer_view(&levels, &timer, i64::MIN);
    assert_eq!((view.level, view.remaining_ms), (1, 10 * MINUTE));
}

#[test]
fn defaults() {
    let levels = [
        (25, 50),
        (50, 100),
        (100, 200),
        (150, 300),
        (200, 400),
        (300, 600),
        (500, 1_000),
        (1_000, 2_000),
    ]
    .map(|(small, big)| level(small, big, 15));
    assert_eq!(default_levels(), levels);
    assert_eq!(default_split(2), [100]);
    assert_eq!(default_split(3), [50, 30, 20]);
    assert_eq!(default_split(9), [50, 30, 20]);
    assert_eq!(DEFAULT_STARTING_CHIPS, 5_000);
}

#[test]
fn creates_an_event_in_setup() {
    let t = table(EliminationSetup {
        name: "  Christmas ".to_string(),
        players: ids(&[CARO, ANA]),
        ..setup()
    });
    let entrant = |player| Entrant {
        player: id(player),
        buy_in_paid: false,
        prize_sent: vec![],
    };
    assert_eq!(
        *t.event(),
        Elimination {
            id: id(EVENT),
            date: date(25),
            name: "Christmas".to_string(),
            bank: id(ANA),
            entrants: vec![entrant(CARO), entrant(ANA)],
            buy_in: BUY_IN,
            starting_chips: 5_000,
            levels: default_levels(),
            split: vec![50, 30, 20],
            stage: Stage::Setup,
            timer: Timer {
                level: 0,
                elapsed_ms: 0,
                running_since: None,
            },
            knocked_out: vec![],
        }
    );
    assert_eq!(pot(t.event()), 2_000_000);
}

/// Every setup that must be refused, and why.
fn bad_setups() -> Vec<(EliminationSetup, RuleError)> {
    let base = setup;
    let name = |name: &str| EliminationSetup {
        name: name.to_string(),
        ..base()
    };
    let players = |players: &[u128]| EliminationSetup {
        players: ids(players),
        ..base()
    };
    let buy_in = |buy_in| EliminationSetup { buy_in, ..base() };
    let chips = |starting_chips| EliminationSetup {
        starting_chips,
        ..base()
    };
    let levels = |levels| EliminationSetup { levels, ..base() };
    let split = |split: &[u8]| EliminationSetup {
        split: split.to_vec(),
        ..base()
    };
    let bank = EliminationSetup {
        bank: id(UNKNOWN),
        ..base()
    };
    use RuleError::*;
    vec![
        (name("   "), BadName),
        (name(&"x".repeat(31)), BadName),
        (bank, NotFound),
        (players(&[ANA, UNKNOWN]), NotFound),
        (players(&[ANA, BETO, ANA]), AlreadySeated),
        (buy_in(0), BadAmount),
        (buy_in(-1), BadAmount),
        (buy_in(MAX_BUY_IN + 1), BadAmount),
        (chips(0), BadAmount),
        (chips(1_000_000_001), BadAmount),
        (levels(vec![]), BadLevels),
        (levels(vec![level(25, 50, 15); 51]), BadLevels),
        (levels(vec![level(0, 50, 15)]), BadLevels),
        (levels(vec![level(50, 49, 15)]), BadLevels),
        (levels(vec![level(25, 50, 0)]), BadLevels),
        (levels(vec![level(25, 50, 601)]), BadLevels),
        (levels(vec![level(25, 50, 15), level(0, 0, 15)]), BadLevels),
        (split(&[]), BadSplit),
        (split(&[99]), BadSplit),
        (split(&[50, 30, 19]), BadSplit),
        (split(&[100, 0]), BadSplit),
        // These total 100 in u8 arithmetic that wraps around.
        (split(&[200, 156]), BadSplit),
    ]
}

#[test]
fn refuses_bad_setups_on_create() {
    let mut t = Table { data: people() };
    for (setup, error) in bad_setups() {
        t.refused(create(setup), error);
    }
}

#[test]
fn refuses_bad_setups_on_edit() {
    let mut t = table(setup());
    for (setup, error) in bad_setups() {
        t.refused(edit(setup), error);
    }
}

#[test]
fn accepts_setups_at_the_limits() {
    let mut t = table(EliminationSetup {
        name: "x".repeat(30),
        players: vec![],
        buy_in: 1,
        starting_chips: 1,
        levels: vec![level(1, 1, 1)],
        split: vec![100],
        ..setup()
    });
    t.apply(edit(EliminationSetup {
        players: ids(&[ANA]),
        buy_in: MAX_BUY_IN,
        starting_chips: 1_000_000_000,
        levels: vec![level(u32::MAX, u32::MAX, 600); 50],
        split: vec![1; 100],
        ..setup()
    }))
    .unwrap();
}

#[test]
fn a_used_event_id_is_refused() {
    let mut t = table(setup());
    t.refused(create(setup()), RuleError::DuplicateId);
}

#[test]
fn unknown_events_are_refused() {
    let mut t = Table { data: people() };
    for action in [
        edit(setup()),
        details("x"),
        buy_in_paid(ANA, true),
        start(),
        knock_out(ANA),
        undo(),
        pause(),
        resume(),
        set_level(0),
        set_split(&[100]),
        close(),
        reopen(),
        mark(ANA),
        unmark(ANA, 1),
        delete(),
    ] {
        t.refused(action, RuleError::NotFound);
    }
}

#[test]
fn actions_need_their_stage() {
    let need_setup = [edit(setup()), buy_in_paid(ANA, true), start()];
    let need_running = [
        knock_out(ANA),
        undo(),
        pause(),
        resume(),
        set_level(0),
        set_split(&[100]),
        close(),
    ];
    let need_closed = [reopen(), mark(DANI), unmark(DANI, 1)];
    let refuse = |mut t: Table, actions: &[Action], error: RuleError| {
        for action in actions {
            t.refused(action.clone(), error.clone());
        }
    };
    refuse(table(setup()), &need_running, RuleError::NotRunning);
    refuse(table(setup()), &need_closed, RuleError::NotClosed);
    refuse(running(), &need_setup, RuleError::NotInSetup);
    refuse(running(), &need_closed, RuleError::NotClosed);
    refuse(closed(), &need_setup, RuleError::NotInSetup);
    refuse(closed(), &need_running, RuleError::NotRunning);
}

#[test]
fn date_and_name_can_be_edited_at_any_stage() {
    for mut t in [table(setup()), running(), closed()] {
        t.apply(details(" New Year ")).unwrap();
        assert_eq!(
            (t.event().date, t.event().name.as_str()),
            (date(1), "New Year")
        );
        t.refused(details(" "), RuleError::BadName);
        t.refused(details(&"x".repeat(31)), RuleError::BadName);
    }
}

#[test]
fn editing_keeps_the_ticks_of_players_who_stay() {
    let mut t = table(setup());
    t.apply(buy_in_paid(ANA, true)).unwrap();
    t.apply(buy_in_paid(BETO, true)).unwrap();
    t.apply(edit(EliminationSetup {
        players: ids(&[GABI, ANA, CARO]),
        ..setup()
    }))
    .unwrap();
    assert_eq!(
        t.paid_buy_ins(),
        [(id(GABI), false), (id(ANA), true), (id(CARO), false)]
    );
    t.apply(edit(EliminationSetup {
        players: ids(&[GABI, ANA, CARO]),
        buy_in: BUY_IN + 1,
        ..setup()
    }))
    .unwrap();
    assert_eq!(
        t.paid_buy_ins(),
        [(id(GABI), false), (id(ANA), false), (id(CARO), false)]
    );
}

#[test]
fn buy_in_ticks_can_be_set_and_cleared() {
    let mut t = table(setup());
    t.apply(buy_in_paid(BETO, true)).unwrap();
    assert!(t.event().entrants[1].buy_in_paid);
    t.apply(buy_in_paid(BETO, false)).unwrap();
    assert!(!t.event().entrants[1].buy_in_paid);
    t.refused(buy_in_paid(GABI, true), RuleError::NotFound);
}

#[test]
fn starting_needs_every_buy_in() {
    let mut t = table(setup());
    for player in [ANA, BETO, CARO, DANI, ELI] {
        t.apply(buy_in_paid(player, true)).unwrap();
    }
    t.refused(start(), RuleError::BuyInsNotPaid);
    t.apply(buy_in_paid(FEDE, true)).unwrap();
    t.at(5_000, start());
    assert_eq!(t.event().stage, Stage::Running);
    assert_eq!(
        t.event().timer,
        Timer {
            level: 0,
            elapsed_ms: 0,
            running_since: Some(5_000),
        }
    );
}

#[test]
fn starting_needs_two_players() {
    for players in [vec![], ids(&[ANA])] {
        // Also unpaid and with too many places: the players come first.
        let mut t = table(EliminationSetup { players, ..setup() });
        t.refused(start(), RuleError::NotEnoughPlayers);
    }
}

#[test]
fn starting_needs_a_player_for_each_paid_place() {
    // Also unpaid: the split comes first.
    let mut t = table(EliminationSetup {
        players: ids(&[ANA, BETO]),
        ..setup()
    });
    t.refused(start(), RuleError::BadSplit);
}

#[test]
fn six_players_play_to_a_winner() {
    let t = finished();
    let rows = standings(t.event());
    let standing = |player, place, prize: Cents, net: Cents| Standing {
        player: id(player),
        place: Some(place),
        prize,
        net: Some(net),
    };
    assert_eq!(
        rows,
        [
            standing(DANI, 1, 3_000_000, 2_000_000),
            standing(ANA, 2, 1_800_000, 800_000),
            standing(CARO, 3, 1_200_000, 200_000),
            standing(BETO, 4, 0, -1_000_000),
            standing(ELI, 5, 0, -1_000_000),
            standing(FEDE, 6, 0, -1_000_000),
        ]
    );
}

#[test]
fn players_still_in_come_first() {
    let mut t = running();
    t.apply(knock_out(CARO)).unwrap();
    t.apply(knock_out(ANA)).unwrap();
    let still_in = |player| Standing {
        player: id(player),
        place: None,
        prize: 0,
        net: None,
    };
    let out = |player, place| Standing {
        player: id(player),
        place: Some(place),
        prize: 0,
        net: Some(-BUY_IN),
    };
    assert_eq!(
        standings(t.event()),
        [
            still_in(BETO),
            still_in(DANI),
            still_in(ELI),
            still_in(FEDE),
            out(ANA, 5),
            out(CARO, 6),
        ]
    );
}

#[test]
fn undo_restores_the_last_player_out() {
    let mut t = running();
    t.refused(undo(), RuleError::NothingToUndo);
    t.apply(knock_out(FEDE)).unwrap();
    t.apply(knock_out(ELI)).unwrap();
    t.refused(knock_out(FEDE), RuleError::AlreadyOut);
    t.apply(undo()).unwrap();
    assert_eq!(t.event().knocked_out, ids(&[FEDE]));
    t.refused(knock_out(GABI), RuleError::NotFound);
}

#[test]
fn the_last_player_stays_in_and_the_timer_pauses() {
    let mut t = running();
    for player in [FEDE, ELI, BETO, CARO] {
        t.at(MINUTE, knock_out(player));
    }
    assert!(t.view(MINUTE).running);
    t.at(2 * MINUTE, knock_out(ANA));
    let paused = Timer {
        level: 0,
        elapsed_ms: 2 * MINUTE,
        running_since: None,
    };
    assert_eq!(t.event().timer, paused);
    t.refused(knock_out(DANI), RuleError::OnePlayerLeft);
    t.refused(knock_out(ANA), RuleError::AlreadyOut);
    t.refused(resume(), RuleError::OnePlayerLeft);
    // Undoing leaves the timer for the host to resume.
    t.at(3 * MINUTE, undo());
    assert_eq!(t.event().timer, paused);
    t.at(3 * MINUTE, resume());
}

#[test]
fn closing_needs_one_player_left() {
    let mut t = running();
    for player in [FEDE, ELI, BETO, CARO] {
        t.apply(knock_out(player)).unwrap();
    }
    t.refused(close(), RuleError::StillPlaying);
    t.apply(knock_out(ANA)).unwrap();
    t.apply(close()).unwrap();
    assert_eq!(t.event().stage, Stage::Closed);
}

#[test]
fn split_changes_are_checked() {
    let mut t = running();
    for split in [
        &[50, 30, 19][..],
        &[100, 0],
        &[],
        &[40, 20, 10, 10, 10, 5, 5],
        &[200, 156],
    ] {
        t.refused(set_split(split), RuleError::BadSplit);
    }
    t.apply(set_split(&[40, 20, 10, 10, 10, 10])).unwrap();
    assert_eq!(t.event().split, [40, 20, 10, 10, 10, 10]);
}

#[test]
fn pausing_and_resuming_loses_no_time() {
    let mut t = running();
    t.at(20 * MINUTE, pause());
    let paused = TimerView {
        level: 1,
        remaining_ms: 10 * MINUTE,
        running: false,
    };
    assert_eq!(t.view(100 * MINUTE), paused);
    t.at(50 * MINUTE, pause());
    assert_eq!(t.view(100 * MINUTE), paused);
    t.at(60 * MINUTE, resume());
    t.at(61 * MINUTE, resume());
    assert_eq!(
        t.view(64 * MINUTE),
        TimerView {
            level: 1,
            remaining_ms: 6 * MINUTE,
            running: true,
        }
    );
}

#[test]
fn pausing_after_the_clock_moved_back_counts_nothing() {
    let mut t = table(setup());
    t.pay_all();
    t.at(10 * MINUTE, start());
    t.at(0, pause());
    assert_eq!(t.event().timer.elapsed_ms, 0);
}

#[test]
fn setting_a_level_restarts_its_time() {
    let mut t = running();
    t.at(5 * MINUTE, set_level(3));
    let running = TimerView {
        level: 3,
        remaining_ms: 14 * MINUTE,
        running: true,
    };
    assert_eq!(t.view(6 * MINUTE), running);
    t.at(7 * MINUTE, pause());
    t.at(9 * MINUTE, set_level(1));
    let paused = TimerView {
        level: 1,
        remaining_ms: 15 * MINUTE,
        running: false,
    };
    assert_eq!(t.view(60 * MINUTE), paused);
    t.refused(set_level(8), RuleError::BadLevels);
}

#[test]
fn payouts_list_decided_places_without_the_bank() {
    let mut t = running();
    t.apply(set_split(&[40, 25, 20, 15])).unwrap();
    for player in [FEDE, ELI, BETO] {
        t.apply(knock_out(player)).unwrap();
    }
    // Only fourth place is decided. The bank is still in.
    assert_eq!(
        elimination_payouts(t.event()),
        PayoutList {
            rows: vec![payout(BETO, 900_000, false)],
            bank_keeps: Some(0),
            sent: 0,
            to_send: 900_000,
            still_to_send: 900_000,
            to_get_back: 0,
        }
    );
    t.apply(knock_out(ANA)).unwrap();
    t.apply(knock_out(CARO)).unwrap();
    assert_eq!(
        elimination_payouts(t.event()),
        PayoutList {
            rows: vec![
                payout(DANI, 2_400_000, false),
                payout(CARO, 1_500_000, false),
                payout(BETO, 900_000, false),
            ],
            bank_keeps: Some(1_200_000),
            sent: 0,
            to_send: 4_800_000,
            still_to_send: 4_800_000,
            to_get_back: 0,
        }
    );
}

#[test]
fn a_bank_that_is_not_playing_keeps_nothing() {
    let mut t = table(EliminationSetup {
        bank: id(GABI),
        players: ids(&[ANA, BETO]),
        split: vec![100],
        ..setup()
    });
    t.pay_all();
    t.apply(start()).unwrap();
    t.apply(knock_out(ANA)).unwrap();
    let list = elimination_payouts(t.event());
    assert_eq!(list.rows, [payout(BETO, 2_000_000, false)]);
    assert_eq!(list.bank_keeps, None);
}

#[test]
fn zero_prizes_are_left_out() {
    // A pot of 2 cents: 99% of it rounds down and all goes to first place.
    let mut t = table(EliminationSetup {
        players: ids(&[BETO, CARO]),
        buy_in: 1,
        split: vec![99, 1],
        ..setup()
    });
    t.pay_all();
    t.apply(start()).unwrap();
    t.apply(knock_out(BETO)).unwrap();
    assert_eq!(
        elimination_payouts(t.event()).rows,
        [payout(CARO, 2, false)]
    );
}

#[test]
fn prizes_are_ticked_as_paid() {
    let mut t = closed();
    t.apply(mark(CARO)).unwrap();
    let list = elimination_payouts(t.event());
    assert_eq!(
        list.rows,
        [
            payout(DANI, 3_000_000, false),
            payout(CARO, 1_200_000, true)
        ]
    );
    assert_eq!((list.sent, list.to_send), (1_200_000, 4_200_000));
    t.apply(unmark(CARO, 1)).unwrap();
    assert_eq!(elimination_payouts(t.event()).sent, 0);
    // The bank, a player with no prize, and one not in the event.
    for player in [ANA, BETO, GABI, UNKNOWN] {
        t.refused(mark(player), RuleError::NotAPayout);
    }
}

#[test]
fn reopening_returns_to_a_paused_event() {
    let mut t = closed();
    t.apply(reopen()).unwrap();
    assert_eq!(t.event().stage, Stage::Running);
    assert_eq!(t.event().timer.running_since, None);
    assert_eq!(t.event().knocked_out.len(), 5);
}

#[test]
fn closing_again_remembers_the_prizes_sent() {
    let mut t = closed();
    t.apply(mark(DANI)).unwrap();
    t.apply(mark(CARO)).unwrap();
    t.apply(reopen()).unwrap();
    t.apply(set_split(&[50, 20, 30])).unwrap();
    t.apply(close()).unwrap();
    let list = elimination_payouts(t.event());
    assert_eq!(
        list.rows,
        [
            payout(DANI, 3_000_000, true),
            changed(CARO, 1_800_000, 1_200_000, Correction::SendMore(600_000)),
        ]
    );
    assert_eq!((list.sent, list.still_to_send), (4_200_000, 600_000));
    t.apply(mark(CARO)).unwrap();
    let list = elimination_payouts(t.event());
    assert_eq!((list.sent, list.still_to_send), (4_800_000, 0));
    // Unticking brings back what was sent before, however often it is said.
    for _ in 0..2 {
        t.apply(unmark(CARO, 2)).unwrap();
        let list = elimination_payouts(t.event());
        assert_eq!((list.sent, list.still_to_send), (4_200_000, 600_000));
    }
    t.apply(mark(CARO)).unwrap();

    // Fewer paid places: Caro gets nothing now, and stays listed.
    t.apply(reopen()).unwrap();
    t.apply(set_split(&[60, 40])).unwrap();
    t.apply(close()).unwrap();
    let list = elimination_payouts(t.event());
    assert_eq!(
        list.rows,
        [
            changed(DANI, 3_600_000, 3_000_000, Correction::SendMore(600_000)),
            marked(
                &[1_200_000],
                changed(CARO, 0, 1_800_000, Correction::GetBack(1_800_000))
            ),
        ]
    );
    assert_eq!((list.sent, list.to_send), (4_800_000, 3_600_000));
    t.apply(mark(CARO)).unwrap();
    let settled = elimination_payouts(t.event());
    assert_eq!(
        settled.rows[1],
        marked(&[1_200_000, 1_800_000], payout(CARO, 0, true))
    );

    // That was a mistake: nothing came back. With the old split again, Caro must
    // not be paid twice.
    t.apply(unmark(CARO, 3)).unwrap();
    assert_eq!(elimination_payouts(t.event()), list);
    t.apply(reopen()).unwrap();
    t.apply(set_split(&[50, 20, 30])).unwrap();
    t.apply(close()).unwrap();
    let list = elimination_payouts(t.event());
    assert_eq!(
        list.rows[1],
        marked(&[1_200_000], payout(CARO, 1_800_000, true))
    );
}

#[test]
fn time_after_the_last_level_is_not_counted() {
    let mut t = running();
    t.at(MINUTE, set_level(7));
    t.at(100 * 365 * 24 * 60 * MINUTE, pause());
    assert_eq!(t.event().timer.elapsed_ms, 15 * MINUTE);
    assert_eq!(t.view(0).remaining_ms, 0);
}

#[test]
fn deletes_an_event_at_any_stage() {
    for mut t in [table(setup()), running(), closed()] {
        t.apply(delete()).unwrap();
        assert!(t.data.eliminations.is_empty());
    }
}

#[test]
fn a_player_in_an_event_cannot_be_deleted() {
    // Gabi is only the bank.
    let mut t = table(EliminationSetup {
        bank: id(GABI),
        ..setup()
    });
    for player in [BETO, GABI] {
        t.refused(
            Action::DeletePlayer { id: id(player) },
            RuleError::PlayerHasHistory,
        );
    }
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
fn generated_events_always_add_up() {
    let mut random = Random(0x9e37_79b9_7f4a_7c15);
    for night in 0..500 {
        let players: Vec<u128> = (1..=random.between(2, 10) as u128).collect();
        // Sometimes the bank is not playing.
        let bank = random.between(1, players.len() as u64 + 1) as u128;
        let buy_in = match random.between(0, 2) {
            0 => random.between(1, 200),
            1 => random.between(1, 10_000_000),
            _ => random.between(1, MAX_BUY_IN as u64),
        } as Cents;

        // Cut 100 into a percentage for each paid place.
        let places = random.between(1, players.len() as u64);
        let mut split = Vec::new();
        let mut left = 100;
        for place in 1..places {
            let percent = random.between(1, left - (places - place));
            split.push(percent as u8);
            left -= percent;
        }
        split.push(left as u8);

        let mut data = AppData::default();
        for n in 1..=11 {
            add_players(&mut data, &[(n, &format!("Player {n}"))]);
        }
        let setup = EliminationSetup {
            bank: id(bank),
            players: ids(&players),
            buy_in,
            split: split.clone(),
            ..setup()
        };
        data.apply(create(setup), 0).unwrap();
        let mut t = Table { data };
        t.pay_all();
        t.apply(start()).unwrap();

        // Knock players out in a random order. `order` ends best place first.
        let mut still_in = players.clone();
        let mut order = Vec::new();
        while still_in.len() > 1 {
            let next = random.between(0, still_in.len() as u64 - 1) as usize;
            let player = still_in.remove(next);
            t.apply(knock_out(player)).unwrap();
            order.insert(0, player);
        }
        order.insert(0, still_in[0]);
        t.apply(close()).unwrap();

        let pot = buy_in * players.len() as Cents;
        let mut prizes: Vec<Cents> = split
            .iter()
            .map(|&percent| (i128::from(pot) * i128::from(percent) / 100) as Cents)
            .collect();
        prizes[0] += pot - prizes.iter().sum::<Cents>();
        prizes.resize(players.len(), 0);

        let standings = standings(t.event());
        let places: Vec<_> = standings.iter().map(|row| row.player).collect();
        assert_eq!(places, ids(&order), "night {night}");
        let nets: Cents = standings.iter().map(|row| row.net.unwrap()).sum();
        assert_eq!(nets, 0, "night {night}");

        let rows: Vec<_> = order
            .iter()
            .zip(&prizes)
            .filter(|&(&player, &prize)| player != bank && prize > 0)
            .map(|(&player, &prize)| payout(player, prize, false))
            .collect();
        let bank_keeps = order
            .iter()
            .position(|&player| player == bank)
            .map(|place| prizes[place]);
        let to_send = pot - bank_keeps.unwrap_or(0);
        assert_eq!(
            elimination_payouts(t.event()),
            PayoutList {
                rows,
                bank_keeps,
                sent: 0,
                to_send,
                still_to_send: to_send,
                to_get_back: 0,
            },
            "night {night}"
        );
    }
}

#[test]
fn nobody_has_a_place_before_the_start() {
    // A single entrant is not a winner yet.
    for players in [&[ANA][..], &[CARO, ANA, BETO]] {
        let t = table(EliminationSetup {
            players: ids(players),
            ..setup()
        });
        let entered: Vec<Standing> = players
            .iter()
            .map(|&player| Standing {
                player: id(player),
                place: None,
                prize: 0,
                net: None,
            })
            .collect();
        assert_eq!(standings(t.event()), entered);
        assert_eq!(
            elimination_payouts(t.event()),
            PayoutList {
                rows: vec![],
                bank_keeps: Some(0),
                sent: 0,
                to_send: 0,
                still_to_send: 0,
                to_get_back: 0,
            }
        );
    }
}

#[test]
fn a_clock_that_moves_back_and_forward_loses_no_time() {
    let mut t = table(setup());
    t.pay_all();
    t.at(10 * MINUTE, start());
    // None of these pause the timer.
    t.at(0, knock_out(FEDE));
    t.at(0, resume());
    t.at(MINUTE, undo());
    t.at(2 * MINUTE, set_split(&[100]));
    t.at(14 * MINUTE, knock_out(ELI));
    assert_eq!(
        t.view(15 * MINUTE),
        TimerView {
            level: 0,
            remaining_ms: 10 * MINUTE,
            running: true,
        }
    );
}

#[test]
fn a_different_winner_changes_only_some_payouts() {
    let mut t = running();
    t.apply(set_split(&[40, 25, 20, 15])).unwrap();
    // Dani, Ana, Caro, then Beto in fourth.
    for player in [FEDE, ELI, BETO, CARO, ANA] {
        t.apply(knock_out(player)).unwrap();
    }
    t.apply(close()).unwrap();
    for player in [DANI, CARO, BETO] {
        t.apply(mark(player)).unwrap();
    }
    t.apply(reopen()).unwrap();
    t.apply(undo()).unwrap();
    t.apply(undo()).unwrap();
    // Now Caro, Ana, Dani, then Beto still in fourth.
    t.apply(knock_out(DANI)).unwrap();
    t.apply(knock_out(ANA)).unwrap();
    t.apply(close()).unwrap();
    let list = elimination_payouts(t.event());
    assert_eq!(
        list.rows,
        [
            changed(CARO, 2_400_000, 1_200_000, Correction::SendMore(1_200_000)),
            changed(DANI, 1_200_000, 2_400_000, Correction::GetBack(1_200_000)),
            payout(BETO, 900_000, true),
        ]
    );
    let totals = [
        list.sent,
        list.to_send,
        list.still_to_send,
        list.to_get_back,
    ];
    assert_eq!(totals, [4_500_000, 4_500_000, 1_200_000, 1_200_000]);
}

#[test]
fn a_prize_ticked_by_mistake_can_be_undone_at_once_or_after_the_correction() {
    // A wrong split, and a wrong order: Caro second instead of third.
    let wrong = [
        vec![set_split(&[60, 40])],
        vec![undo(), undo(), knock_out(ANA), knock_out(CARO)],
    ];
    let right = [
        vec![set_split(&[50, 30, 20])],
        vec![undo(), undo(), knock_out(CARO), knock_out(ANA)],
    ];
    for (wrong, right) in wrong.into_iter().zip(right) {
        for late in [false, true] {
            let mut t = closed();
            t.apply(mark(CARO)).unwrap();
            let paid = elimination_payouts(t.event());
            let change = |t: &mut Table, actions: &[Action]| {
                t.apply(reopen()).unwrap();
                for action in actions {
                    t.apply(action.clone()).unwrap();
                }
                t.apply(close()).unwrap();
            };
            change(&mut t, &wrong);
            t.apply(mark(CARO)).unwrap();
            if late {
                change(&mut t, &right);
            }
            for _ in 0..2 {
                t.apply(unmark(CARO, 2)).unwrap();
            }
            for marks in [0, 3] {
                t.refused(unmark(CARO, marks), RuleError::MarksChanged);
            }
            if !late {
                change(&mut t, &right);
            }
            assert_eq!(elimination_payouts(t.event()), paid);
        }
    }
}

#[test]
fn a_new_level_goes_on_from_the_last() {
    // It goes the way the default levels do, and then further.
    let defaults = default_levels();
    let mut levels = vec![next_level(&[])];
    while levels.len() < 12 {
        levels.push(next_level(&levels));
    }
    assert_eq!(levels[..defaults.len()], defaults);
    let small: Vec<u32> = levels[defaults.len()..].iter().map(|l| l.small).collect();
    assert_eq!(small, [1_500, 2_000, 3_000, 5_000]);

    // It keeps the minutes and the proportion of the blinds.
    assert_eq!(next_level(&[level(5, 15, 7)]), level(10, 30, 7));
    assert_eq!(next_level(&[level(1, 1, 7)]), level(2, 2, 7));
    // Odd blinds go back to round ones.
    assert_eq!(next_level(&[level(130, 260, 7)]), level(200, 400, 7));
}

#[test]
fn a_new_level_is_always_a_valid_one() {
    let at_the_top = level(u32::MAX, u32::MAX, 600);
    assert_eq!(next_level(std::slice::from_ref(&at_the_top)), at_the_top);
    let wide = level(1, u32::MAX, 1);
    assert_eq!(next_level(std::slice::from_ref(&wide)), wide);
    for small in (1..3_000).chain([999_999, 1_000_000_000, 3_000_000_000]) {
        let next = next_level(&[level(small, small, 1)]);
        assert!(next.small >= small && next.big >= next.small, "{next:?}");
    }
}

#[test]
fn a_split_adds_up() {
    assert_eq!(split_total(&[]), 0);
    assert_eq!(split_total(&[50, 30, 20]), 100);
    assert_eq!(split_total(&[u8::MAX; 3]), 765);
}

#[test]
fn there_is_a_winner_once_one_player_is_left() {
    // Not before the start, even with a single player.
    let alone = table(EliminationSetup {
        players: ids(&[ANA]),
        ..setup()
    });
    assert_eq!(winner(alone.event()), None);
    let mut t = running();
    assert_eq!(winner(t.event()), None);
    for player in [FEDE, ELI, BETO, CARO] {
        t.apply(knock_out(player)).unwrap();
        assert_eq!(winner(t.event()), None);
    }
    t.apply(knock_out(ANA)).unwrap();
    assert_eq!(winner(t.event()), Some(id(DANI)));
    t.apply(close()).unwrap();
    assert_eq!(winner(t.event()), Some(id(DANI)));
}
