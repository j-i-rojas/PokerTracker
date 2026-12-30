use chrono::NaiveDate;
use poker_core::*;

fn id(n: u128) -> Id {
    Id::from_u128(n)
}

fn add(data: &mut AppData, n: u128, name: &str) -> Result<(), RuleError> {
    let name = name.to_string();
    data.apply(Action::AddPlayer { id: id(n), name }, 0)
}

fn rename(data: &mut AppData, n: u128, name: &str) -> Result<(), RuleError> {
    let name = name.to_string();
    data.apply(Action::RenamePlayer { id: id(n), name }, 0)
}

fn delete(data: &mut AppData, n: u128) -> Result<(), RuleError> {
    data.apply(Action::DeletePlayer { id: id(n) }, 0)
}

/// Asserts that the action fails with `error` and leaves the data as it was.
fn assert_refused(data: &mut AppData, action: Action, error: RuleError) {
    let before = data.clone();
    assert_eq!(data.apply(action.clone(), 0), Err(error), "{action:?}");
    assert_eq!(*data, before, "{action:?}");
}

fn chip(value: Cents) -> ChipKind {
    ChipKind {
        name: "White".to_string(),
        color: "#d9d9d9".to_string(),
        value,
    }
}

fn settings_with(change: impl FnOnce(&mut Settings)) -> Action {
    let mut settings = Settings::default();
    change(&mut settings);
    Action::UpdateSettings { settings }
}

#[test]
fn default_data() {
    let data = AppData::default();
    assert!(data.players.is_empty());
    assert!(data.cash_games.is_empty());
    assert!(data.cash_tourneys.is_empty());
    assert!(data.eliminations.is_empty());
    assert_eq!(data.settings.currency, "$");
    assert_eq!(data.settings.theme, Theme::System);
    assert_eq!(data.settings.usual_buy_in, 1_000_000);
    let chips: Vec<_> = data
        .settings
        .chip_set
        .iter()
        .map(|c| (c.name.as_str(), c.color.as_str(), c.value))
        .collect();
    assert_eq!(
        chips,
        [
            ("White", "#d9d9d9", 10_000),
            ("Red", "#ff2d4d", 50_000),
            ("Blue", "#1560ff", 100_000),
            ("Black", "#222222", 500_000),
        ]
    );
    assert_eq!(check_chip_set(&data.settings.chip_set), Ok(()));
}

#[test]
fn adds_players_with_trimmed_names() {
    let mut data = AppData::default();
    add(&mut data, 1, "  Ana ").unwrap();
    assert_eq!(
        data.players,
        [Player {
            id: id(1),
            name: "Ana".to_string(),
            hidden: false
        }]
    );
}

#[test]
fn names_are_unique_ignoring_case_and_spaces() {
    let mut data = AppData::default();
    add(&mut data, 1, "Ana").unwrap();
    add(&mut data, 2, "Ñoño").unwrap();
    for name in [" ana ", "ANA", "ÑOÑO"] {
        let action = Action::AddPlayer {
            id: id(3),
            name: name.to_string(),
        };
        assert_refused(&mut data, action, RuleError::NameTaken);
    }
}

#[test]
fn name_length_counts_characters_after_trimming() {
    let mut data = AppData::default();
    for name in ["", "   ", &"a".repeat(31), &"ñ".repeat(31)] {
        let action = Action::AddPlayer {
            id: id(1),
            name: name.to_string(),
        };
        assert_refused(&mut data, action, RuleError::BadName);
    }
    add(&mut data, 1, "a").unwrap();
    add(&mut data, 2, &format!("  {}  ", "ñ".repeat(30))).unwrap();
}

#[test]
fn ids_must_be_new_to_add_and_known_to_change() {
    let mut data = AppData::default();
    add(&mut data, 1, "Ana").unwrap();
    let again = Action::AddPlayer {
        id: id(1),
        name: "Beto".to_string(),
    };
    assert_refused(&mut data, again, RuleError::DuplicateId);
    for action in [
        Action::RenamePlayer {
            id: id(9),
            name: "Beto".to_string(),
        },
        Action::SetPlayerHidden {
            id: id(9),
            hidden: true,
        },
        Action::DeletePlayer { id: id(9) },
    ] {
        assert_refused(&mut data, action, RuleError::NotFound);
    }
}

#[test]
fn renames_a_player() {
    let mut data = AppData::default();
    add(&mut data, 1, "Ana").unwrap();
    add(&mut data, 2, "Beto").unwrap();
    rename(&mut data, 1, " ANA ").unwrap();
    assert_eq!(data.players[0].name, "ANA");
    rename(&mut data, 1, "Caro").unwrap();
    assert_eq!(data.players[0].name, "Caro");
    for (name, error) in [("beto", RuleError::NameTaken), (" ", RuleError::BadName)] {
        let action = Action::RenamePlayer {
            id: id(1),
            name: name.to_string(),
        };
        assert_refused(&mut data, action, error);
    }
}

#[test]
fn hidden_players_keep_their_names() {
    let mut data = AppData::default();
    add(&mut data, 1, "Ana").unwrap();
    data.apply(
        Action::SetPlayerHidden {
            id: id(1),
            hidden: true,
        },
        0,
    )
    .unwrap();
    assert!(data.players[0].hidden);
    assert_eq!(add(&mut data, 2, "ana"), Err(RuleError::NameTaken));
    data.apply(
        Action::SetPlayerHidden {
            id: id(1),
            hidden: false,
        },
        0,
    )
    .unwrap();
    assert!(!data.players[0].hidden);
}

#[test]
fn deletes_an_unused_player() {
    let mut data = AppData::default();
    add(&mut data, 1, "Ana").unwrap();
    add(&mut data, 2, "Beto").unwrap();
    delete(&mut data, 1).unwrap();
    assert_eq!(data.players.len(), 1);
    assert_eq!(data.players[0].id, id(2));
}

fn cash_game(bank: Id, seats: Vec<Seat>) -> CashGame {
    CashGame {
        id: id(100),
        date: NaiveDate::from_ymd_opt(2026, 12, 28).unwrap(),
        name: None,
        bank,
        tourney: None,
        chip_set: Settings::default().chip_set,
        usual_buy_in: 1_000_000,
        seats,
        handovers: vec![],
        closed: false,
    }
}

fn elimination(bank: Id, entrants: Vec<Entrant>, knocked_out: Vec<Id>) -> Elimination {
    Elimination {
        id: id(200),
        date: NaiveDate::from_ymd_opt(2026, 12, 28).unwrap(),
        name: "Sunday".to_string(),
        bank,
        entrants,
        buy_in: 1_000_000,
        starting_chips: 1_000,
        levels: vec![Level {
            small: 5,
            big: 10,
            minutes: 15,
        }],
        split: vec![50, 30, 20],
        stage: Stage::Setup,
        timer: Timer {
            level: 0,
            elapsed_ms: 0,
            running_since: None,
        },
        knocked_out,
    }
}

#[test]
fn a_player_with_history_cannot_be_deleted() {
    let mut base = AppData::default();
    add(&mut base, 1, "Ana").unwrap();
    add(&mut base, 2, "Beto").unwrap();
    let seat = Seat {
        player: id(1),
        buy_ins: vec![],
        count: None,
        cash_outs: vec![],
        sent: vec![],
    };
    let entrant = Entrant {
        player: id(1),
        buy_in_paid: false,
        prize_sent: vec![],
    };
    let refused = |data: &mut AppData| {
        let action = Action::DeletePlayer { id: id(1) };
        assert_refused(data, action, RuleError::PlayerHasHistory);
    };

    for game in [cash_game(id(2), vec![seat]), cash_game(id(1), vec![])] {
        let mut data = base.clone();
        data.cash_games.push(game);
        refused(&mut data);
    }
    for event in [
        elimination(id(2), vec![entrant], vec![]),
        elimination(id(1), vec![], vec![]),
        elimination(id(2), vec![], vec![id(1)]),
    ] {
        let mut data = base.clone();
        data.eliminations.push(event);
        refused(&mut data);
    }
}

#[test]
fn updates_settings_and_trims_the_currency() {
    let mut data = AppData::default();
    let action = settings_with(|s| {
        s.currency = "  COP$ ".to_string();
        s.theme = Theme::Dark;
        s.chip_set = vec![chip(200), chip(600)];
        s.usual_buy_in = 1_000;
    });
    data.apply(action, 0).unwrap();
    assert_eq!(data.settings.currency, "COP$");
    assert_eq!(data.settings.theme, Theme::Dark);
    assert_eq!(data.settings.chip_set, [chip(200), chip(600)]);
    assert_eq!(data.settings.usual_buy_in, 1_000);
}

#[test]
fn settings_limits() {
    let mut data = AppData::default();
    for currency in ["", "   ", "ABCDEF"] {
        let action = settings_with(|s| s.currency = currency.to_string());
        assert_refused(&mut data, action, RuleError::BadCurrency);
    }
    for buy_in in [0, -10_000, 1_000_000_000_001] {
        let action = settings_with(|s| s.usual_buy_in = buy_in);
        assert_refused(&mut data, action, RuleError::BadAmount);
    }
    let action = settings_with(|s| s.usual_buy_in = 1_000_001);
    assert_refused(&mut data, action, RuleError::NotAChipMultiple);
    // The chip set is checked first.
    let action = settings_with(|s| {
        s.chip_set.clear();
        s.currency.clear();
        s.usual_buy_in = 0;
    });
    assert_refused(&mut data, action, RuleError::BadChipSet);

    let action = settings_with(|s| {
        s.currency = "€€€€€".to_string();
        s.chip_set = vec![chip(1)];
        s.usual_buy_in = 1_000_000_000_000;
    });
    data.apply(action, 0).unwrap();
}

#[test]
fn chip_values_must_be_multiples_of_the_smallest() {
    let mut data = AppData::default();
    let action = settings_with(|s| s.chip_set = vec![chip(200), chip(500)]);
    assert_refused(&mut data, action, RuleError::ChipValuesNotMultiples);
    // The smallest chip need not come first.
    assert_eq!(check_chip_set(&[chip(500), chip(100)]), Ok(()));
}

#[test]
fn chip_set_limits() {
    let mut data = AppData::default();
    let action = settings_with(|s| s.chip_set.clear());
    assert_refused(&mut data, action, RuleError::BadChipSet);

    assert_eq!(check_chip_set(&vec![chip(100); 20]), Ok(()));
    assert_eq!(
        check_chip_set(&vec![chip(100); 21]),
        Err(RuleError::BadChipSet)
    );
    assert_eq!(check_chip_set(&[chip(10_000_000_000)]), Ok(()));
    for value in [0, -100, 10_000_000_001] {
        assert_eq!(
            check_chip_set(&[chip(value)]),
            Err(RuleError::BadChipSet),
            "{value}"
        );
    }

    let named = |name: &str| ChipKind {
        name: name.to_string(),
        ..chip(100)
    };
    assert_eq!(check_chip_set(&[named(&"ñ".repeat(30))]), Ok(()));
    for name in ["", "  ", &"a".repeat(31)] {
        assert_eq!(
            check_chip_set(&[named(name)]),
            Err(RuleError::BadChipSet),
            "{name:?}"
        );
    }

    let colored = |color: &str| ChipKind {
        color: color.to_string(),
        ..chip(100)
    };
    assert_eq!(check_chip_set(&[colored("#AbCdEf")]), Ok(()));
    for color in [
        "", "d9d9d9", "#d9d9d", "#d9d9d9a", "#d9d9dg", "#+9d9d9", "red", "#ééé",
    ] {
        assert_eq!(
            check_chip_set(&[colored(color)]),
            Err(RuleError::BadChipSet),
            "{color:?}"
        );
    }
}

#[test]
fn settings_store_chip_names_trimmed() {
    let mut data = AppData::default();
    let action = settings_with(|s| s.chip_set[0].name = "  White ".to_string());
    data.apply(action, 0).unwrap();
    assert_eq!(data.settings.chip_set[0].name, "White");
}
