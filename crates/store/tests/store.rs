use std::{
    ffi::{c_char, c_int, c_void},
    fs,
    io::{BufRead, BufReader, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    ptr, thread,
    time::Duration,
};

use chrono::NaiveDate;
use poker_core::*;
use poker_store::*;
use rusqlite::{Connection, auto_extension, config::DbConfig, ffi, functions::FunctionFlags};
use tempfile::TempDir;

#[path = "../../core/tests/data/v1.rs"]
mod v1;
#[path = "../../core/tests/data/v2.rs"]
mod v2;

fn id(n: u128) -> Id {
    Id::from_u128(n)
}

fn temp() -> (TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("poker.db");
    (dir, path)
}

fn open(path: &Path) -> Store {
    Store::open(path).unwrap()
}

/// A second connection, to look at or damage the file behind the store's back.
fn raw(path: &Path) -> Connection {
    Connection::open(path).unwrap()
}

fn sql(path: &Path, statements: &str) {
    raw(path).execute_batch(statements).unwrap();
}

fn add_player(n: u128, name: &str) -> Action {
    Action::AddPlayer {
        id: id(n),
        name: name.to_string(),
    }
}

fn apply(store: &mut Store, action: Action) -> AppData {
    store.apply(action, 1_000).unwrap()
}

/// A store holding one player of each name.
fn with_players(path: &Path, names: &[&str]) -> Store {
    let mut store = open(path);
    for (n, name) in (1..).zip(names) {
        apply(&mut store, add_player(n, name));
    }
    store
}

fn names(data: &AppData) -> Vec<&str> {
    data.players.iter().map(|p| p.name.as_str()).collect()
}

/// Every file of the directory, with its bytes.
fn snapshot(dir: &TempDir) -> Vec<(String, Vec<u8>)> {
    let read = |name: String| {
        let bytes = fs::read(dir.path().join(&name)).unwrap();
        (name, bytes)
    };
    files(dir).into_iter().map(read).collect()
}

/// At least one record of every kind, and changed settings.
fn sample() -> AppData {
    let mut data = AppData::default();
    let date = NaiveDate::from_ymd_opt(2026, 12, 20).unwrap();
    let mut settings = data.settings.clone();
    settings.currency = "€".to_string();
    let actions = [
        add_player(1, "Ana"),
        add_player(2, "Beto"),
        Action::UpdateSettings { settings },
        Action::CreateCashTourney {
            id: id(10),
            name: "Winter".to_string(),
        },
        Action::CreateCashGame {
            id: id(20),
            date,
            name: "Friday".to_string(),
            bank: id(1),
            tourney: Some(id(10)),
            chip_set: Settings::default().chip_set,
            usual_buy_in: 1_000_000,
            players: vec![id(1), id(2)],
        },
        Action::AddBuyIn {
            game: id(20),
            player: id(2),
            buy_in: id(21),
            amount: 1_000_000,
        },
        Action::CreateElimination {
            id: id(30),
            setup: EliminationSetup {
                date,
                name: "Christmas".to_string(),
                bank: id(1),
                players: vec![id(1), id(2)],
                buy_in: 1_000_000,
                starting_chips: 5_000,
                levels: default_levels(),
                split: vec![100],
            },
        },
    ];
    for action in actions {
        data.apply(action, 1_000).unwrap();
    }
    data
}

/// Logs every row written to `record` from now on.
fn log_writes(path: &Path) {
    sql(
        path,
        "CREATE TABLE log (what TEXT);
         CREATE TRIGGER log_insert AFTER INSERT ON record
           BEGIN INSERT INTO log VALUES ('insert ' || new.kind || ' ' || substr(new.id, -1)); END;
         CREATE TRIGGER log_update AFTER UPDATE ON record
           BEGIN INSERT INTO log VALUES ('update ' || new.kind || ' ' || substr(new.id, -1)); END;
         CREATE TRIGGER log_delete AFTER DELETE ON record
           BEGIN INSERT INTO log VALUES ('delete ' || old.kind || ' ' || substr(old.id, -1)); END;",
    );
}

/// The writes logged since the last call, sorted.
fn writes(path: &Path) -> Vec<String> {
    let conn = raw(path);
    let mut statement = conn.prepare("SELECT what FROM log").unwrap();
    let rows = statement.query_map([], |row| row.get(0)).unwrap();
    let mut writes: Vec<String> = rows.map(Result::unwrap).collect();
    writes.sort();
    conn.execute("DELETE FROM log", []).unwrap();
    writes
}

fn backup_body(path: &Path) -> String {
    raw(path)
        .query_row("SELECT body FROM backup", [], |row| row.get(0))
        .unwrap()
}

fn files(dir: &TempDir) -> Vec<String> {
    let entries = fs::read_dir(dir.path()).unwrap();
    let mut names: Vec<String> = entries
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    names
}

/// Confirms a restore, as the user would after seeing its preview.
fn restore(store: &mut Store) -> Result<Replaced, StoreError> {
    let turn = store.preview_restore()?.turn;
    store.restore(turn, 77)
}

/// The data and the backup, if there is one.
fn both(store: &Store, path: &Path) -> (AppData, Option<AppData>) {
    let backup = store.has_backup().unwrap().then(|| backup_body(path));
    let backup = backup.map(|body| serde_json::from_str(&body).unwrap());
    (store.load().unwrap(), backup)
}

#[track_caller]
fn assert_damaged<T: std::fmt::Debug>(result: Result<T, StoreError>) {
    assert!(matches!(result, Err(StoreError::Damaged(_))), "{result:?}");
}

#[test]
fn a_new_database_loads_the_default_data() {
    let (_dir, path) = temp();
    let store = open(&path);
    assert_eq!(store.load().unwrap(), AppData::default());
    assert!(!store.has_backup().unwrap());
    let version: i64 = raw(&path)
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .unwrap();
    assert_eq!(version, 2);
}

#[test]
fn an_empty_file_is_a_new_database() {
    let (_dir, path) = temp();
    fs::write(&path, b"").unwrap();
    assert_eq!(open(&path).load().unwrap(), AppData::default());
}

#[test]
fn actions_survive_closing_and_reopening() {
    let (_dir, path) = temp();
    let mut store = open(&path);
    let mut expected = AppData::default();
    for action in [add_player(1, "Ana"), add_player(2, "Beto")] {
        expected.apply(action.clone(), 1_000).unwrap();
        assert_eq!(apply(&mut store, action), expected);
    }
    drop(store);
    assert_eq!(open(&path).load().unwrap(), expected);
}

#[test]
fn a_rejected_action_changes_no_rows() {
    let (_dir, path) = temp();
    let mut store = with_players(&path, &["Ana"]);
    log_writes(&path);
    let result = store.apply(add_player(2, "ana"), 1_000);
    assert!(
        matches!(result, Err(StoreError::Rule(RuleError::NameTaken))),
        "{result:?}"
    );
    assert_eq!(writes(&path), Vec::<String>::new());
}

#[test]
fn list_order_is_kept_after_a_deletion() {
    let (_dir, path) = temp();
    let mut store = with_players(&path, &["Ana", "Beto", "Caro", "Dani"]);
    apply(&mut store, Action::DeletePlayer { id: id(2) });
    apply(&mut store, add_player(5, "Eli"));
    drop(store);
    let data = open(&path).load().unwrap();
    assert_eq!(names(&data), ["Ana", "Caro", "Dani", "Eli"]);
}

#[test]
fn apply_writes_only_the_affected_rows() {
    let (_dir, path) = temp();
    let mut store = with_players(&path, &["Ana", "Beto", "Caro"]);
    log_writes(&path);

    apply(&mut store, add_player(4, "Dani"));
    assert_eq!(writes(&path), ["insert player 4"]);

    let rename = Action::RenamePlayer {
        id: id(1),
        name: "Anna".to_string(),
    };
    apply(&mut store, rename.clone());
    assert_eq!(writes(&path), ["update player 1"]);

    apply(&mut store, rename);
    assert_eq!(writes(&path), Vec::<String>::new());

    // The later players move up.
    apply(&mut store, Action::DeletePlayer { id: id(2) });
    assert_eq!(
        writes(&path),
        ["delete player 2", "update player 3", "update player 4"]
    );
}

#[test]
fn a_failed_write_leaves_everything_as_it_was() {
    let (_dir, path) = temp();
    let mut store = with_players(&path, &["Ana", "Beto", "Caro"]);
    let before = store.load().unwrap();
    // Deleting Ana moves Beto, then fails on Caro.
    sql(
        &path,
        "CREATE TRIGGER fail BEFORE UPDATE ON record WHEN new.position = 1
         BEGIN SELECT RAISE(ABORT, 'no'); END;",
    );
    let result = store.apply(Action::DeletePlayer { id: id(1) }, 1_000);
    assert!(matches!(result, Err(StoreError::Sql(_))), "{result:?}");
    assert_eq!(store.load().unwrap(), before);
}

#[test]
fn apply_waits_for_another_writer_and_builds_on_its_change() {
    let (_dir, path) = temp();
    let mut store = open(&path);
    let other = raw(&path);
    other
        .execute_batch(&format!(
            "BEGIN IMMEDIATE;
             INSERT INTO record VALUES ('player', '{0}', 0,
               '{{\"id\":\"{0}\",\"name\":\"Ana\",\"hidden\":false}}');",
            id(1)
        ))
        .unwrap();
    let writer = thread::spawn(move || {
        thread::sleep(Duration::from_millis(200));
        other.execute_batch("COMMIT").unwrap();
    });
    let data = apply(&mut store, add_player(2, "Beto"));
    writer.join().unwrap();
    assert_eq!(names(&data), ["Ana", "Beto"]);
}

#[test]
fn exported_data_imported_into_a_second_store_loads_equal() {
    let (_dir, path) = temp();
    let data = sample();
    let mut first = open(&path);
    first.replace_all(&data).unwrap();
    let export = to_export(&first.load().unwrap(), 5);

    let (_dir, path) = temp();
    let mut second = with_players(&path, &["Zoe"]);
    let incoming = from_export(&export).unwrap();
    assert_eq!(second.replace_all(&incoming).unwrap().data, data);
    drop(second);
    assert_eq!(open(&path).load().unwrap(), data);
}

#[test]
fn an_invalid_import_is_refused_and_changes_nothing() {
    let (_dir, path) = temp();
    let mut store = with_players(&path, &["Ana"]);
    let mut incoming = sample();
    incoming.players[0].name = String::new();
    let before = fs::read(&path).unwrap();
    let result = store.replace_all(&incoming);
    assert!(
        matches!(result, Err(StoreError::Rule(RuleError::BadName))),
        "{result:?}"
    );
    assert_eq!(fs::read(&path).unwrap(), before);
}

#[test]
fn a_failed_import_keeps_the_old_data_and_the_old_backup() {
    let (_dir, path) = temp();
    let mut store = with_players(&path, &["Ana"]);
    let mut beto = AppData::default();
    beto.apply(add_player(2, "Beto"), 0).unwrap();
    store.replace_all(&beto).unwrap();
    apply(&mut store, add_player(9, "Zoe"));
    let data = store.load().unwrap();
    let backup = backup_body(&path);
    sql(&path, FAIL);
    let result = store.replace_all(&sample());
    assert!(matches!(result, Err(StoreError::Sql(_))), "{result:?}");
    assert_eq!(store.load().unwrap(), data);
    assert_eq!(backup_body(&path), backup);
}

#[test]
fn an_import_keeps_what_it_replaces_as_the_one_backup() {
    let (_dir, path) = temp();
    let mut store = with_players(&path, &["Ana"]);
    let first = store.load().unwrap();
    let replaced = store.replace_all(&sample()).unwrap();
    assert_eq!((&replaced.data, replaced.has_backup), (&sample(), true));
    assert_eq!(both(&store, &path), (sample(), Some(first.clone())));

    store.replace_all(&first).unwrap();
    assert_eq!(both(&store, &path), (first, Some(sample())));
}

#[test]
fn importing_on_a_new_phone_leaves_nothing_to_restore() {
    // Also with changed settings and a tourney without games.
    for prepared in [false, true] {
        let (_dir, path) = temp();
        let mut store = open(&path);
        if prepared {
            let name = "Winter".to_string();
            apply(&mut store, Action::CreateCashTourney { id: id(5), name });
            let settings = sample().settings;
            apply(&mut store, Action::UpdateSettings { settings });
        }
        assert!(!store.replace_all(&sample()).unwrap().has_backup);
        assert!(!store.has_backup().unwrap());
        assert!(matches!(store.preview_restore(), Err(StoreError::NoBackup)));
        assert!(matches!(store.restore(1, 0), Err(StoreError::NoBackup)));
        assert_eq!(store.load().unwrap(), sample());
    }
}

#[test]
fn importing_an_empty_file_by_mistake_keeps_the_original_data() {
    let (_dir, path) = temp();
    let mut store = with_players(&path, &["Ana"]);
    let original = store.load().unwrap();
    let empty = AppData::default();
    assert!(store.replace_all(&empty).unwrap().has_backup);
    assert!(store.replace_all(&empty).unwrap().has_backup);
    // Then the right one.
    assert!(store.replace_all(&sample()).unwrap().has_backup);
    assert_eq!(both(&store, &path), (sample(), Some(original)));
}

#[test]
fn restoring_swaps_the_data_and_the_backup_and_can_be_reversed() {
    let (dir, path) = temp();
    let mut store = with_players(&path, &["Ana"]);
    let old = store.load().unwrap();
    store.replace_all(&sample()).unwrap();
    // Months of history later.
    let now = apply(&mut store, add_player(9, "Zoe"));

    let preview = store.preview_restore().unwrap();
    assert_eq!(preview.previous, summarize(&old));
    assert_eq!(preview.current, Some(summarize(&now)));
    let replaced = restore(&mut store).unwrap();
    assert_eq!((&replaced.data, replaced.has_backup), (&old, true));
    assert_eq!(both(&store, &path), (old.clone(), Some(now.clone())));

    drop(store);
    let mut store = open(&path);
    restore(&mut store).unwrap();
    assert_eq!(both(&store, &path), (now, Some(old)));
    assert_eq!(files(&dir), ["poker.db"], "nothing had to be set aside");
}

#[test]
fn confirming_a_restore_twice_swaps_once() {
    let (_dir, path) = temp();
    let mut store = with_players(&path, &["Ana"]);
    let old = store.load().unwrap();
    store.replace_all(&sample()).unwrap();
    let turn = store.preview_restore().unwrap().turn;
    store.restore(turn, 0).unwrap();
    let outdated = |result| matches!(result, Err(StoreError::OutdatedPreview));
    assert!(outdated(store.restore(turn, 0)));
    assert_eq!(both(&store, &path), (old.clone(), Some(sample())));

    // Nor does it count for another backup than the one shown.
    let turn = store.preview_restore().unwrap().turn;
    store.replace_all(&sample()).unwrap();
    assert!(outdated(store.restore(turn, 0)));
    assert_eq!(both(&store, &path), (sample(), Some(old)));
}

#[test]
fn empty_data_does_not_become_the_backup_when_restoring() {
    let (_dir, path) = temp();
    let mut store = with_players(&path, &["Ana"]);
    let old = store.load().unwrap();
    store.replace_all(&AppData::default()).unwrap();
    let replaced = restore(&mut store).unwrap();
    assert_eq!((&replaced.data, replaced.has_backup), (&old, false));
    assert_eq!(both(&store, &path), (old, None));
}

/// Makes writing the players fail, after the games and tourneys.
const FAIL: &str = "CREATE TRIGGER fail BEFORE INSERT ON record WHEN new.kind = 'player'
    BEGIN SELECT RAISE(ABORT, 'no'); END;";

#[test]
fn a_failed_restore_keeps_the_data_and_the_backup() {
    let (_dir, path) = temp();
    let mut store = with_players(&path, &["Ana"]);
    store.replace_all(&sample()).unwrap();
    store.replace_all(&AppData::default()).unwrap();
    let before = both(&store, &path);
    assert_eq!(before.1, Some(sample()));
    sql(&path, FAIL);
    let result = restore(&mut store);
    assert!(matches!(result, Err(StoreError::Sql(_))), "{result:?}");
    assert_eq!(both(&store, &path), before);
    // And it can be tried again.
    sql(&path, "DROP TRIGGER fail");
    assert_eq!(restore(&mut store).unwrap().data, sample());
}

#[test]
fn an_unreadable_backup_is_damaged_and_changes_nothing() {
    let (dir, path) = temp();
    let mut store = with_players(&path, &["Ana"]);
    store.replace_all(&sample()).unwrap();
    sql(&path, "UPDATE backup SET body = '{'");
    // Nor if the data can't be read either.
    for damage in ["", UNREADABLE] {
        sql(&path, damage);
        let before = snapshot(&dir);
        let damaged = |error| matches!(error, StoreError::DamagedBackup(_));
        assert!(damaged(store.preview_restore().unwrap_err()));
        assert!(damaged(store.restore(1, 0).unwrap_err()));
        assert_eq!(snapshot(&dir), before);
    }
}

const UNREADABLE: &str = "UPDATE record SET body = 'nonsense' WHERE kind = 'player'";

/// A store whose backup is `sample` and whose data can't be read.
fn unreadable(path: &Path) -> Store {
    let mut store = with_players(path, &["Ana"]);
    store.replace_all(&sample()).unwrap();
    store.replace_all(&sample()).unwrap();
    sql(path, UNREADABLE);
    store
}

#[test]
fn unreadable_data_is_set_aside_before_a_restore() {
    let (dir, path) = temp();
    drop(unreadable(&path));
    let before = fs::read(&path).unwrap();
    let mut store = open(&path);
    assert_damaged(store.load());
    let preview = store.preview_restore().unwrap();
    assert_eq!(preview.current, None);
    assert_eq!(preview.previous, summarize(&sample()));

    let replaced = restore(&mut store).unwrap();
    assert_eq!((&replaced.data, replaced.has_backup), (&sample(), false));
    assert_eq!(both(&store, &path), (sample(), None));
    assert_eq!(files(&dir), ["poker.db", "unreadable-77.db"]);
    let copy = dir.path().join("unreadable-77.db");
    assert_eq!(fs::read(copy).unwrap(), before);
    // The store goes on as usual.
    apply(&mut store, add_player(9, "Zoe"));
    drop(store);
    assert_eq!(open(&path).load().unwrap().players.len(), 3);
}

#[test]
fn nothing_is_restored_if_unreadable_data_cannot_be_set_aside() {
    let (dir, path) = temp();
    let mut store = unreadable(&path);
    // The name is taken, by something that must not be overwritten either.
    fs::write(dir.path().join("unreadable-77.db"), "older").unwrap();
    let before = snapshot(&dir);
    let result = restore(&mut store);
    assert!(
        matches!(result, Err(StoreError::NotSetAside(_))),
        "{result:?}"
    );
    assert_eq!(snapshot(&dir), before);
    let turn = store.preview_restore().unwrap().turn;
    assert_eq!(store.restore(turn, 78).unwrap().data, sample());
}

#[test]
fn a_restore_of_unreadable_data_that_fails_leaves_everything_as_it_was() {
    let (dir, path) = temp();
    let mut store = unreadable(&path);
    let before = fs::read(&path).unwrap();
    // In the way of the new database.
    let blocked = dir.path().join("poker.db.new");
    fs::create_dir(&blocked).unwrap();
    let result = restore(&mut store);
    assert!(
        matches!(result, Err(StoreError::NotSetAside(_))),
        "{result:?}"
    );
    assert_eq!(fs::read(&path).unwrap(), before);
    assert_eq!(store.preview_restore().unwrap().previous.players, 2);

    // What a try that was cut short left behind is no problem.
    fs::remove_dir(&blocked).unwrap();
    fs::write(&blocked, "half").unwrap();
    let turn = store.preview_restore().unwrap().turn;
    assert_eq!(store.restore(turn, 78).unwrap().data, sample());
    assert!(!blocked.exists());
    assert_eq!(open(&path).load().unwrap(), sample());
}

#[test]
fn a_backup_in_a_corrupt_database_can_be_restored() {
    let (_dir, path) = temp();
    let mut store = with_players(&path, &["Ana"]);
    store.replace_all(&sample()).unwrap();
    store.replace_all(&sample()).unwrap();
    drop(store);
    let root: usize = raw(&path)
        .query_row(
            "SELECT rootpage FROM sqlite_schema WHERE name = 'record'",
            [],
            |row| row.get::<_, i64>(0),
        )
        .unwrap()
        .try_into()
        .unwrap();
    let mut bytes = fs::read(&path).unwrap();
    let page = 4096;
    bytes[(root - 1) * page..root * page].fill(0xAA);
    fs::write(&path, &bytes).unwrap();

    let mut store = open(&path);
    assert!(store.load().is_err());
    assert_eq!(store.preview_restore().unwrap().current, None);
    assert_eq!(restore(&mut store).unwrap().data, sample());
    assert_eq!(
        fs::read(path.with_file_name("unreadable-77.db")).unwrap(),
        bytes
    );
    apply(&mut store, add_player(9, "Zoe"));
}

/// Such as a number that the page can't read, which locks the app all the same.
#[test]
fn data_that_breaks_a_rule_is_kept_as_the_backup_and_also_set_aside() {
    let (dir, path) = temp();
    let mut store = with_players(&path, &["Ana"]);
    let old = store.load().unwrap();
    store.replace_all(&sample()).unwrap();
    sql(
        &path,
        "UPDATE record SET body = replace(body, '\"at_ms\":1000', '\"at_ms\":9007199254740992')
         WHERE kind = 'cash_game'",
    );
    let broken = store.load().unwrap();
    assert_ne!(broken, sample());
    let replaced = restore(&mut store).unwrap();
    assert_eq!((&replaced.data, replaced.has_backup), (&old, true));
    assert_eq!(both(&store, &path), (old, Some(broken)));
    assert_eq!(files(&dir), ["poker.db", "unreadable-77.db"]);
}

/// A store with Ana, and `sample` picked for it.
fn with_waiting(path: &Path) -> (Store, PendingImport) {
    let store = with_players(path, &["Ana"]);
    let mut pending = PendingImport::default();
    let pick = pending.start();
    assert!(pending.finish(pick, sample()));
    (store, pending)
}

#[track_caller]
fn assert_nothing_waits(pending: &mut PendingImport, store: &mut Store) {
    let before = store.load().unwrap();
    let had_backup = store.has_backup().unwrap();
    let result = pending.confirm(store);
    assert!(
        matches!(result, Err(StoreError::NothingToImport)),
        "{result:?}"
    );
    assert_eq!(store.load().unwrap(), before);
    assert_eq!(store.has_backup().unwrap(), had_backup);
}

#[test]
fn a_picked_file_is_imported_once() {
    let (_dir, path) = temp();
    let (mut store, mut pending) = with_waiting(&path);
    let before = store.load().unwrap();
    assert_eq!(pending.confirm(&mut store).unwrap().data, sample());
    assert_nothing_waits(&mut pending, &mut store);
    assert_eq!(restore(&mut store).unwrap().data, before);
}

#[test]
fn nothing_is_imported_before_a_file_was_picked_or_after_it_was_dropped() {
    let (_dir, path) = temp();
    let (mut store, mut pending) = with_waiting(&path);
    assert_nothing_waits(&mut PendingImport::default(), &mut store);

    pending.cancel();
    assert_nothing_waits(&mut pending, &mut store);

    // Picking again drops the last file, even if nothing comes of it.
    let pick = pending.start();
    assert!(pending.finish(pick, sample()));
    pending.start();
    assert_nothing_waits(&mut pending, &mut store);
}

#[test]
fn a_pick_that_was_cancelled_or_followed_by_another_does_not_wait() {
    let (_dir, path) = temp();
    let mut store = with_players(&path, &["Ana"]);
    let mut pending = PendingImport::default();

    let cancelled = pending.start();
    pending.cancel();
    assert!(!pending.finish(cancelled, sample()));
    assert_nothing_waits(&mut pending, &mut store);

    let first = pending.start();
    let second = pending.start();
    assert!(pending.finish(second, sample()));
    assert!(!pending.finish(first, AppData::default()));
    assert_eq!(pending.confirm(&mut store).unwrap().data, sample());
}

#[test]
fn a_file_that_could_not_be_imported_can_be_tried_again() {
    let (_dir, path) = temp();
    let (mut store, mut pending) = with_waiting(&path);
    let before = store.load().unwrap();
    sql(&path, FAIL);
    let result = pending.confirm(&mut store);
    assert!(matches!(result, Err(StoreError::Sql(_))), "{result:?}");
    assert_eq!(store.load().unwrap(), before);
    sql(&path, "DROP TRIGGER fail");
    assert_eq!(pending.confirm(&mut store).unwrap().data, sample());
}

#[test]
fn records_that_cannot_be_loaded_are_damaged_and_never_overwritten() {
    for damage in [
        "UPDATE record SET body = 'nonsense' WHERE kind = 'player'",
        "UPDATE record SET body = '{}' WHERE kind = 'settings'",
        "DELETE FROM record WHERE kind = 'settings'",
        "UPDATE record SET kind = 'dealer' WHERE kind = 'player'",
        "UPDATE record SET id = 'other' WHERE kind = 'player' AND position = 0",
        "UPDATE record SET id = 'other' WHERE kind = 'cash_game'",
        "UPDATE record SET id = 'other' WHERE kind = 'cash_tourney'",
        "UPDATE record SET id = 'other' WHERE kind = 'elimination'",
        "UPDATE record SET id = 'other' WHERE kind = 'settings'",
    ] {
        let (_dir, path) = temp();
        let mut store = open(&path);
        store.replace_all(&sample()).unwrap();
        // The second import leaves a backup of the sample's records.
        store.replace_all(&sample()).unwrap();
        sql(&path, damage);
        let before = fs::read(&path).unwrap();

        assert_damaged(open(&path).load());
        assert_damaged(store.apply(add_player(9, "Zoe"), 1_000));
        assert_damaged(store.replace_all(&AppData::default()));
        assert_eq!(fs::read(&path).unwrap(), before, "{damage}");
    }
}

#[test]
fn load_does_not_validate_the_data() {
    let (_dir, path) = temp();
    with_players(&path, &["Ana"]);
    sql(
        &path,
        "UPDATE record SET body = replace(body, 'Ana', '') WHERE kind = 'player'",
    );
    assert_eq!(names(&open(&path).load().unwrap()), [""]);
}

/// A database of a later version, in the given journal mode.
fn newer(path: &Path, journal: &str) -> Connection {
    let conn = raw(path);
    conn.execute_batch(&format!(
        "PRAGMA journal_mode = {journal};
         CREATE TABLE future (x); PRAGMA user_version = 3;"
    ))
    .unwrap();
    conn
}

#[test]
fn a_newer_database_is_left_untouched() {
    for journal in ["delete", "wal"] {
        let (dir, path) = temp();
        drop(newer(&path, journal));
        let before = fs::read(&path).unwrap();
        let result = Store::open(&path);
        assert!(matches!(result, Err(StoreError::NewerDatabase)));
        assert_eq!(fs::read(&path).unwrap(), before);
        assert_eq!(files(&dir), ["poker.db"], "{journal}");
    }
}

/// Closes a WAL database as a crash would, leaving its log behind.
fn abandon(conn: Connection) {
    conn.set_db_config(DbConfig::SQLITE_DBCONFIG_NO_CKPT_ON_CLOSE, true)
        .unwrap();
}

#[test]
fn a_database_with_an_unfinished_log_that_is_refused_is_left_untouched() {
    // A newer version that only the log holds, and a database of another's.
    let newer = "CREATE TABLE future (x); PRAGMA user_version = 3;";
    let other = "CREATE TABLE other (x);";
    for (statements, is_newer) in [(newer, true), (other, false)] {
        for keep_index in [true, false] {
            let (dir, path) = temp();
            let conn = raw(&path);
            conn.execute_batch(&format!("PRAGMA journal_mode = wal; {statements}"))
                .unwrap();
            abandon(conn);
            if !keep_index {
                let _ = fs::remove_file(dir.path().join("poker.db-shm"));
            }
            let before = snapshot(&dir);
            assert!(files(&dir).contains(&"poker.db-wal".to_string()));

            let result = Store::open(&path).map(|_| ());
            match result {
                Err(StoreError::NewerDatabase) if is_newer => {}
                Err(StoreError::Damaged(_)) if !is_newer => {}
                _ => panic!("{statements} {result:?}"),
            }
            assert!(snapshot(&dir) == before, "{statements} {keep_index}");
        }
    }
}

/// The files a crash in the middle of a large transaction leaves of the
/// database at `path`: partly overwritten, with a journal to undo it.
fn crashed_during(path: &Path, change: &str) -> (TempDir, PathBuf) {
    sql(
        path,
        "CREATE TABLE filler (x);
         WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 100)
         INSERT INTO filler SELECT zeroblob(1000) FROM n;",
    );
    let committed = fs::read(path).unwrap();
    let conn = raw(path);
    // With no room in the cache, pages reach the file before the commit.
    conn.execute_batch(&format!(
        "PRAGMA cache_size = 1; BEGIN; {change}; UPDATE filler SET x = randomblob(1000);"
    ))
    .unwrap();
    let (dir, copy) = temp();
    fs::copy(path, &copy).unwrap();
    let journal = |path: &Path| path.with_file_name("poker.db-journal");
    fs::copy(journal(path), journal(&copy)).unwrap();
    assert!(fs::read(&copy).unwrap() != committed, "nothing was written");
    (dir, copy)
}

#[test]
fn a_newer_database_with_a_hot_journal_is_left_untouched() {
    let (_source, path) = temp();
    drop(newer(&path, "delete"));
    let (dir, path) = crashed_during(&path, "CREATE TABLE more (x)");
    let before = snapshot(&dir);
    let result = Store::open(&path).map(|_| ());
    assert!(
        matches!(result, Err(StoreError::NewerDatabase)),
        "{result:?}"
    );
    assert!(snapshot(&dir) == before);
}

#[test]
fn a_hot_journal_of_our_database_is_recovered() {
    let (_source, path) = temp();
    let before = with_players(&path, &["Ana"]).load().unwrap();
    let (dir, path) = crashed_during(&path, "DELETE FROM record");
    assert_eq!(open(&path).load().unwrap(), before);
    assert_eq!(files(&dir), ["poker.db"]);
}

#[test]
fn a_database_left_in_wal_mode_goes_back_to_the_rollback_journal() {
    for unfinished in [true, false] {
        let (dir, path) = temp();
        drop(with_players(&path, &["Ana"]));
        let conn = raw(&path);
        conn.execute_batch(
            "PRAGMA journal_mode = wal;
             UPDATE record SET body = replace(body, 'Ana', 'Anna');",
        )
        .unwrap();
        if unfinished {
            abandon(conn);
        } else {
            drop(conn);
        }

        let store = open(&path);
        assert_eq!(names(&store.load().unwrap()), ["Anna"]);
        assert_eq!(files(&dir), ["poker.db"]);
        // Bytes 18 and 19 of the header are 2 in WAL mode.
        assert_eq!(fs::read(&path).unwrap()[18..20], [1, 1]);
    }
}

#[test]
fn a_database_that_is_not_ours_is_damaged_and_untouched() {
    for statements in ["CREATE TABLE other (x)", "PRAGMA user_version = -1"] {
        let (dir, path) = temp();
        sql(&path, statements);
        let before = fs::read(&path).unwrap();
        assert_damaged(Store::open(&path).map(|_| ()));
        assert_eq!(fs::read(&path).unwrap(), before);
        assert_eq!(files(&dir), ["poker.db"]);
    }
}

#[test]
fn errors_describe_themselves() {
    let errors: [Box<dyn std::error::Error>; 6] = [
        Box::new(StoreError::Rule(RuleError::NameTaken)),
        Box::new(StoreError::NoBackup),
        Box::new(StoreError::NewerDatabase),
        Box::new(StoreError::Damaged("no settings".to_string())),
        Box::new(StoreError::OutdatedPreview),
        Box::new(StoreError::NotSetAside(std::io::Error::other("full"))),
    ];
    let texts: Vec<String> = errors.iter().map(|error| error.to_string()).collect();
    assert!(texts[0].contains("NameTaken"), "{texts:?}");
    assert!(texts.iter().all(|text| !text.is_empty()));
    assert!(texts[3].contains("no settings"), "{texts:?}");
}

/// Names the database of the crash test's child process.
const CRASH_DB: &str = "POKER_STORE_CRASH_DB";
/// How many actions that database already holds.
const CRASH_DONE: &str = "POKER_STORE_CRASH_DONE";

/// The `i`th action of the crash test. Deleting a cash tourney also takes its
/// six games out of it, so that action writes many rows, and a part of them
/// alone would show in the data.
fn crash_action(data: &AppData, i: u128) -> Action {
    let new = id(i + 1);
    let Some(player) = data.players.first() else {
        return add_player(i + 1, "Ana");
    };
    let Some(tourney) = data.cash_tourneys.first() else {
        return Action::CreateCashTourney {
            id: new,
            name: "Winter".to_string(),
        };
    };
    let games = data.cash_games.iter();
    if games.filter(|g| g.tourney == Some(tourney.id)).count() == 6 {
        return Action::DeleteCashTourney { id: tourney.id };
    }
    Action::CreateCashGame {
        id: new,
        date: NaiveDate::from_ymd_opt(2026, 12, 20).unwrap(),
        name: String::new(),
        bank: player.id,
        tourney: Some(tourney.id),
        chip_set: data.settings.chip_set.clone(),
        usual_buy_in: data.settings.usual_buy_in,
        players: vec![player.id],
    }
}

/// Run by the crash test in a process of its own, until it is killed. Does
/// nothing in a normal test run.
#[test]
fn crash_child() {
    let Ok(path) = std::env::var(CRASH_DB) else {
        return;
    };
    let done: u128 = std::env::var(CRASH_DONE).unwrap().parse().unwrap();
    let mut store = open(Path::new(&path));
    let mut data = store.load().unwrap();
    // Bounded, so an orphaned child ends by itself.
    for i in done..done + 2_000 {
        data = apply(&mut store, crash_action(&data, i));
        println!("saved {}", i + 1);
        std::io::stdout().flush().unwrap();
    }
}

/// Names the database of the child that stops in the middle of a save.
const STALL_DB: &str = "POKER_STORE_STALL_DB";
/// Set if that child stops just before its first commit, instead of in a trigger.
const STALL_COMMIT: &str = "POKER_STORE_STALL_COMMIT";
/// What that child says once it has stopped.
const STALLED: &str = "mid-save";

/// Reports and then waits to be killed.
fn stall() {
    println!("{STALLED}");
    std::io::stdout().flush().unwrap();
    // Bounded, so an orphaned child ends by itself.
    thread::sleep(Duration::from_secs(30));
}

/// Gives a connection the SQL function `stall`.
fn add_stall(conn: Connection) -> rusqlite::Result<()> {
    conn.create_scalar_function("stall", 0, FunctionFlags::SQLITE_UTF8, |_| {
        stall();
        Ok(0)
    })
}

unsafe extern "C" fn stall_commit(_: *mut c_void) -> c_int {
    stall();
    0
}

/// `add_stall` in the form SQLite runs for every new connection.
unsafe extern "C" fn stall_extension(
    db: *mut ffi::sqlite3,
    error: *mut *mut c_char,
    _: *const ffi::sqlite3_api_routines,
) -> c_int {
    if std::env::var(STALL_COMMIT).is_ok() {
        // SAFETY: `db` is the connection being opened, and the hook uses no data.
        unsafe { ffi::sqlite3_commit_hook(db, Some(stall_commit), ptr::null_mut()) };
    }
    // SAFETY: passes on what SQLite gave; `add_stall` opens and closes nothing.
    unsafe { auto_extension::init_auto_extension(db, error, add_stall) }
}

/// Run by the stall test in a process of its own. Does nothing in a normal
/// test run.
#[test]
fn crash_child_stalls() {
    let Ok(path) = std::env::var(STALL_DB) else {
        return;
    };
    // SAFETY: the extension only adds a function.
    unsafe { auto_extension::register_auto_extension(stall_extension) }.unwrap();
    let mut store = open(Path::new(&path));
    let id = store.load().unwrap().cash_tourneys[0].id;
    apply(&mut store, Action::DeleteCashTourney { id });
}

#[test]
fn a_process_killed_in_the_middle_of_a_save_changes_nothing() {
    let (dir, path) = temp();
    let mut store = open(&path);
    let mut data = store.load().unwrap();
    // A tourney with its six games.
    for i in 0.. {
        let action = crash_action(&data, i);
        if matches!(action, Action::DeleteCashTourney { .. }) {
            break;
        }
        data = apply(&mut store, action);
    }
    drop(store);
    // Deleting the tourney takes the games out of it first, then removes its
    // row: stop there, before the commit.
    sql(
        &path,
        "CREATE TRIGGER stop AFTER DELETE ON record WHEN old.kind = 'cash_tourney'
         BEGIN SELECT stall(); END;",
    );

    let mut child = Command::new(std::env::current_exe().unwrap())
        .args(["crash_child_stalls", "--exact", "--nocapture"])
        .env(STALL_DB, &path)
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut lines = BufReader::new(child.stdout.take().unwrap()).lines();
    let stalled = lines.any(|line| line.unwrap().contains(STALLED));
    let journal = dir.path().join("poker.db-journal").exists();
    child.kill().unwrap();
    child.wait().unwrap();

    assert!(stalled, "the child never reached the middle of the save");
    assert!(journal, "no transaction was open");
    assert_eq!(open(&path).load().unwrap(), data);
}

const ROUNDS: u128 = 40;

#[test]
fn a_killed_process_leaves_every_saved_action_and_no_half_written_one() {
    // On the disk the build is on: /tmp may be memory, where syncing is free.
    let dir = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    let path = dir.path().join("poker.db");
    let journal = dir.path().join("poker.db-journal");
    let mut expected = AppData::default();
    let mut done: u128 = 0;
    let mut interrupted = 0;

    for round in 0..ROUNDS {
        let mut child = Command::new(std::env::current_exe().unwrap())
            .args(["crash_child", "--exact", "--nocapture"])
            .env(CRASH_DB, &path)
            .env(CRASH_DONE, done.to_string())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let output = BufReader::new(child.stdout.take().unwrap());
        let mut saved = output.lines().filter_map(|line| {
            let line = line.unwrap();
            line.split_once("saved ")?.1.parse::<u128>().ok()
        });

        let target = done + 3 + round % 8;
        let mut reported = saved
            .find(|&n| n >= target)
            .expect("the child stopped early");
        // A different moment of the next actions each round.
        thread::sleep(Duration::from_micros(round as u64 * 730 % 9_000));
        child.kill().unwrap();
        child.wait().unwrap();
        reported = saved.last().unwrap_or(reported);
        interrupted += u32::from(journal.exists());

        let data = open(&path).load().unwrap();
        assert_eq!(validate(&data), Ok(()));
        while done < reported {
            let action = crash_action(&expected, done);
            expected.apply(action, 1_000).unwrap();
            done += 1;
        }
        // The action in progress may have been committed but not reported.
        if data != expected {
            let action = crash_action(&expected, done);
            expected.apply(action, 1_000).unwrap();
            done += 1;
        }
        assert_eq!(data, expected, "round {round}, {reported} reported");
    }
    println!("{done} actions saved, {interrupted} of {ROUNDS} kills left a journal behind");
}

/// The backup in the database: `data` before the games.
fn previous_v1() -> AppData {
    AppData {
        cash_games: vec![],
        eliminations: vec![],
        settings: Settings {
            theme: Theme::Light,
            ..Settings::default()
        },
        ..v1::data()
    }
}

/// A database that a friend may have from the first release.
const DATABASE_V1: &[u8] = include_bytes!("data/v1.db");
/// The same of version 2.
const DATABASE_V2: &[u8] = include_bytes!("data/v2.db");

fn version(path: &Path) -> i64 {
    let version = |row: &rusqlite::Row| row.get(0);
    raw(path)
        .query_row("PRAGMA user_version", [], version)
        .unwrap()
}

/// A database of version 1, changed by `statements`.
fn version_1(statements: &str) -> (TempDir, PathBuf) {
    let (dir, path) = temp();
    fs::write(&path, DATABASE_V1).unwrap();
    sql(&path, statements);
    (dir, path)
}

/// `kind`, `id`, `position` and `body` of every record.
fn records(path: &Path) -> Vec<(String, String, i64, String)> {
    let conn = raw(path);
    let mut statement = conn
        .prepare("SELECT * FROM record ORDER BY kind, id")
        .unwrap();
    let row = |row: &rusqlite::Row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?));
    let rows = statement.query_map([], row).unwrap();
    rows.map(Result::unwrap).collect()
}

#[test]
fn a_database_of_version_1_opens_for_good() {
    let (dir, path) = version_1("");
    let before = records(&path);
    let mut store = open(&path);
    assert_eq!(store.load().unwrap(), v1::data());
    assert_eq!(version(&path), 2);
    // The backup changed with it.
    assert_eq!(both(&store, &path), (v1::data(), Some(previous_v1())));
    // No record is lost, nor written again without need.
    let after = records(&path);
    assert_eq!(before.len(), after.len());
    for (before, after) in before.iter().zip(&after) {
        assert_eq!(
            (&before.0, &before.1, before.2),
            (&after.0, &after.1, after.2)
        );
        let changes = ["cash_game", "elimination"].contains(&before.0.as_str());
        assert_eq!(before.3 != after.3, changes, "{}", before.0);
    }
    assert_eq!(files(&dir), ["poker.db"]);
    // It can be changed, and its backup restored, there and back.
    let changed = apply(&mut store, add_player(9, "Zoe"));
    assert_eq!(restore(&mut store).unwrap().data, previous_v1());
    assert_eq!(restore(&mut store).unwrap().data, changed);
    drop(store);
    assert_eq!(open(&path).load().unwrap(), changed);
}

#[test]
fn a_database_of_version_2_opens_for_good() {
    let (_dir, path) = temp();
    fs::write(&path, DATABASE_V2).unwrap();
    let mut store = open(&path);
    assert_eq!(
        fs::read(&path).unwrap(),
        DATABASE_V2,
        "opening changes nothing"
    );
    assert_eq!(both(&store, &path), (v2::data(), Some(v1::data())));
    let changed = apply(&mut store, add_player(9, "Zoe"));
    assert_eq!(restore(&mut store).unwrap().data, v1::data());
    assert_eq!(restore(&mut store).unwrap().data, changed);
}

/// The games of the backup have the fields of version 1 too.
#[test]
fn a_backup_of_version_1_with_games_is_changed_too() {
    let (_dir, path) = version_1("");
    let file: serde_json::Value =
        serde_json::from_str(include_str!("../../core/tests/data/export-v1.json")).unwrap();
    raw(&path)
        .execute("UPDATE backup SET body = ?1", [file["data"].to_string()])
        .unwrap();
    let mut store = open(&path);
    assert_eq!(both(&store, &path), (v1::data(), Some(v1::data())));
    assert_eq!(restore(&mut store).unwrap().data, v1::data());
}

/// Each makes the change fail, the last ones at its very end.
#[test]
fn a_change_to_version_2_that_fails_leaves_version_1_complete() {
    for (fail, undo) in [
        (
            "CREATE TRIGGER fail BEFORE UPDATE ON record WHEN new.kind = 'elimination'
             BEGIN SELECT RAISE(ABORT, 'no'); END;",
            "DROP TRIGGER fail",
        ),
        (
            "CREATE TRIGGER fail BEFORE INSERT ON backup
             BEGIN SELECT RAISE(ABORT, 'no'); END;",
            "DROP TRIGGER fail",
        ),
    ] {
        let (dir, path) = version_1(fail);
        let before = snapshot(&dir);
        let mut store = open(&path);
        // The history can be seen, but nothing is saved in an old database.
        assert_eq!(store.load().unwrap(), v1::data());
        assert_eq!(
            store.preview_restore().unwrap().previous,
            summarize(&previous_v1())
        );
        let result = store.apply(add_player(9, "Zoe"), 0);
        assert!(matches!(result, Err(StoreError::Sql(_))), "{result:?}");
        let result = store.replace_all(&sample());
        assert!(matches!(result, Err(StoreError::Sql(_))), "{result:?}");
        assert!(restore(&mut store).is_err());
        assert!(snapshot(&dir) == before);

        // The next change tries again, and so does the next start.
        sql(&path, undo);
        let old = fs::read(&path).unwrap();
        let changed = apply(&mut store, add_player(9, "Zoe"));
        assert_eq!(changed.players.len(), v1::data().players.len() + 1);
        assert_eq!((version(&path), store.load().unwrap()), (2, changed));
        drop(store);
        fs::write(&path, old).unwrap();
        assert_eq!(open(&path).load().unwrap(), v1::data());
        assert_eq!(version(&path), 2);
    }
}

const DAMAGE: [&str; 6] = [
    "UPDATE record SET body = 'nonsense' WHERE kind = 'player' AND position = 1",
    "UPDATE record SET body = replace(body, '\"paid\"', '\"payd\"') WHERE kind = 'cash_game'",
    "UPDATE record SET body = replace(body, '\"closed\"', '\"handovers\":[],\"closed\"')
     WHERE kind = 'cash_game' AND position = 1",
    "UPDATE record SET body = '{}' WHERE kind = 'elimination' AND position = 2",
    "UPDATE record SET id = 'other' WHERE kind = 'cash_game' AND position = 0",
    "DELETE FROM record WHERE kind = 'settings'",
];

#[test]
fn a_damaged_database_of_version_1_is_left_as_it_is() {
    for damage in DAMAGE {
        let (dir, path) = version_1(damage);
        let before = snapshot(&dir);
        let mut store = open(&path);
        assert_damaged(store.load());
        assert_damaged(store.apply(add_player(9, "Zoe"), 0));
        assert_damaged(store.replace_all(&sample()));
        assert!(snapshot(&dir) == before, "{damage}");

        // Its backup, of version 1 too, can be restored.
        let preview = store.preview_restore().unwrap();
        assert_eq!(preview.previous, summarize(&previous_v1()));
        assert_eq!(preview.current, None);
        assert!(snapshot(&dir) == before, "{damage}");
        let replaced = restore(&mut store).unwrap();
        assert_eq!((replaced.data, replaced.has_backup), (previous_v1(), false));
        assert_eq!(files(&dir), ["poker.db", "unreadable-77.db"]);
        let copy = fs::read(dir.path().join("unreadable-77.db")).unwrap();
        assert!(copy == before[0].1);
        apply(&mut store, add_player(9, "Zoe"));
        drop(store);
        assert_eq!(version(&path), 2);
        assert_eq!(open(&path).load().unwrap().players.len(), 5);
    }
}

#[test]
fn a_damaged_backup_of_version_1_does_not_stop_the_change() {
    for damage in ["", "nonsense", "{}", "[]"] {
        let (dir, path) = version_1(&format!("UPDATE backup SET body = '{damage}'"));
        let mut store = open(&path);
        assert_eq!(store.load().unwrap(), v1::data());
        assert_eq!((version(&path), backup_body(&path).as_str()), (2, damage));
        // It is still there, and still can't be restored.
        assert!(store.has_backup().unwrap());
        let before = snapshot(&dir);
        let result = store.preview_restore();
        assert!(matches!(result, Err(StoreError::DamagedBackup(_))));
        let result = store.restore(0, 0);
        assert!(matches!(result, Err(StoreError::DamagedBackup(_))));
        assert!(snapshot(&dir) == before);
        apply(&mut store, add_player(9, "Zoe"));
    }
    // Nor does having none.
    let (_dir, path) = version_1("DELETE FROM backup");
    let store = open(&path);
    assert_eq!(both(&store, &path), (v1::data(), None));
    assert_eq!(version(&path), 2);
}

#[test]
fn a_corrupt_page_of_version_1_harms_only_the_data_or_the_backup() {
    // The page of the records, and that of the backup.
    for table in ["record", "backup"] {
        let (_dir, path) = version_1("");
        let query = format!("SELECT rootpage FROM sqlite_schema WHERE name = '{table}'");
        let root: i64 = raw(&path).query_row(&query, [], |row| row.get(0)).unwrap();
        let mut bytes = fs::read(&path).unwrap();
        let page = 4096;
        let root = usize::try_from(root).unwrap();
        bytes[(root - 1) * page..root * page].fill(0xAA);
        fs::write(&path, &bytes).unwrap();
        let mut store = open(&path);
        if table == "record" {
            assert!(store.load().is_err());
            assert!(fs::read(&path).unwrap() == bytes);
            assert_eq!(restore(&mut store).unwrap().data, previous_v1());
        } else {
            assert_eq!(store.load().unwrap(), v1::data());
            assert_eq!(version(&path), 2);
            assert!(store.preview_restore().is_err());
            apply(&mut store, add_player(9, "Zoe"));
        }
    }
}

#[test]
fn a_log_or_journal_of_version_1_is_recovered_before_the_change() {
    let (dir, path) = version_1("");
    let conn = raw(&path);
    conn.execute_batch(
        "PRAGMA journal_mode = wal;
         UPDATE record SET body = replace(body, 'Dani', 'Dana') WHERE kind = 'player'",
    )
    .unwrap();
    abandon(conn);
    let store = open(&path);
    assert_eq!(names(&store.load().unwrap())[3], "Dana");
    assert_eq!((version(&path), files(&dir)), (2, vec!["poker.db".into()]));

    let (_source, path) = version_1("");
    let (dir, path) = crashed_during(&path, "DELETE FROM record");
    let store = open(&path);
    assert_eq!(both(&store, &path), (v1::data(), Some(previous_v1())));
    assert_eq!((version(&path), files(&dir)), (2, vec!["poker.db".into()]));
}

#[test]
fn a_process_killed_during_the_change_leaves_version_1_complete() {
    // At the first record, at the last one, when the backup is written, and once all
    // of it is written, just before the commit.
    for (stop, at_commit) in [
        ("AFTER UPDATE ON record", false),
        (
            "AFTER UPDATE ON record WHEN new.kind = 'elimination' AND new.position = 2",
            false,
        ),
        ("AFTER INSERT ON backup", false),
        ("", true),
    ] {
        let trigger = format!("CREATE TRIGGER stop {stop} BEGIN SELECT stall(); END;");
        let (dir, path) = version_1(if at_commit { "" } else { &trigger });
        let mut child = Command::new(std::env::current_exe().unwrap());
        if at_commit {
            child.env(STALL_COMMIT, "1");
        }
        let mut child = child
            .args(["crash_child_stalls", "--exact", "--nocapture"])
            .env(STALL_DB, &path)
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let mut lines = BufReader::new(child.stdout.take().unwrap()).lines();
        let stalled = lines.any(|line| line.unwrap().contains(STALLED));
        let journal = dir.path().join("poker.db-journal").exists();
        child.kill().unwrap();
        child.wait().unwrap();
        assert!(stalled && journal, "the child never got there: {stop}");

        assert_eq!(version(&path), 1, "{stop}");
        sql(&path, "DROP TRIGGER IF EXISTS stop");
        let store = open(&path);
        let expected = (v1::data(), Some(previous_v1()));
        assert_eq!(both(&store, &path), expected, "{stop}");
        assert_eq!(version(&path), 2);
    }
}

/// Names the database that the child below keeps locked.
const LOCK_DB: &str = "POKER_STORE_LOCK_DB";
const LOCKED: &str = "locked now";

/// Run by the test below in a process of its own: a second connection in the same one
/// would lose its lock as soon as the store looks at the file. Does nothing in a
/// normal test run.
#[test]
fn lock_child() {
    let Ok(path) = std::env::var(LOCK_DB) else {
        return;
    };
    let conn = raw(Path::new(&path));
    conn.execute_batch("BEGIN IMMEDIATE").unwrap();
    println!("{LOCKED}");
    std::io::stdout().flush().unwrap();
    // Bounded, so an orphaned child ends by itself.
    thread::sleep(Duration::from_secs(60));
}

#[test]
fn a_locked_database_of_version_1_is_changed_once_the_lock_is_gone() {
    let (_dir, path) = version_1("");
    let mut child = Command::new(std::env::current_exe().unwrap())
        .args(["lock_child", "--exact", "--nocapture"])
        .env(LOCK_DB, &path)
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut lines = BufReader::new(child.stdout.take().unwrap()).lines();
    assert!(lines.any(|line| line.unwrap().contains(LOCKED)));

    let mut store = open(&path);
    let shown = store.load();
    let saved = store.apply(add_player(9, "Zoe"), 0);
    let unchanged = fs::read(&path).unwrap() == DATABASE_V1;
    child.kill().unwrap();
    child.wait().unwrap();
    assert_eq!(shown.unwrap(), v1::data());
    let Err(StoreError::Sql(error)) = saved else {
        panic!("{saved:?}");
    };
    assert_eq!(error.sqlite_error_code(), Some(ErrorCode::DatabaseBusy));
    assert!(unchanged);

    let changed = apply(&mut store, add_player(9, "Zoe"));
    assert_eq!(changed.players.len(), v1::data().players.len() + 1);
    assert_eq!(version(&path), 2);
    assert_eq!(both(&store, &path), (changed, Some(previous_v1())));
}
