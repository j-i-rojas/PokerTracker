//! The app's data in SQLite, the only copy there is. Every change is one
//! transaction, so it is saved whole or not at all. An import or a restore keeps
//! what it replaces as the one backup, unless that has no players and no games.

mod pending;
mod save;

use std::{
    collections::BTreeMap,
    error::Error,
    fmt,
    fs::{self, File},
    io::{self, Read, Write},
    path::{Path, PathBuf},
};

use poker_core::{
    Action, AppData, Id, Replaced, RestorePreview, RuleError, Settings, summarize, validate,
};
use rusqlite::{Connection, OpenFlags, OptionalExtension, TransactionBehavior, config::DbConfig};
use serde::{Serialize, de::DeserializeOwned};

pub use pending::{PendingImport, Pick};
/// Tells apart what is inside [`StoreError::Sql`].
pub use rusqlite::ErrorCode;
pub use save::{SaveTarget, Unsaved, save_checked};

/// The `user_version` of the databases written, and the newest one opened.
///
/// Any new stored field needs a higher version: without one, a database of this
/// version that lacks the field counts as damaged, and an older app would open the
/// new one and drop the field. Raise `poker_core::FORMAT_VERSION` too. The migration
/// must convert the row of `backup` as well as those of `record`: it is an `AppData`
/// in the same format. `tests/data/v1.db` is a database of version 1, which must
/// open for good.
const SCHEMA_VERSION: i64 = 1;

const SCHEMA: &str = "
CREATE TABLE record (kind TEXT NOT NULL, id TEXT NOT NULL, position INTEGER NOT NULL, body TEXT NOT NULL,
  PRIMARY KEY (kind, id)) STRICT;
CREATE TABLE backup (id INTEGER PRIMARY KEY CHECK (id = 1), body TEXT NOT NULL) STRICT;
";

const PLAYER: &str = "player";
const CASH_GAME: &str = "cash_game";
const CASH_TOURNEY: &str = "cash_tourney";
const ELIMINATION: &str = "elimination";
const SETTINGS: &str = "settings";
/// The `id` of the one settings row.
const SETTINGS_ID: &str = "settings";

#[derive(Debug)]
pub enum StoreError {
    /// The action or the incoming data was refused.
    Rule(RuleError),
    /// There is no previous data to restore.
    NoBackup,
    /// The restore was confirmed for a preview that no longer holds, because
    /// everything was replaced since.
    OutdatedPreview,
    /// No checked file waits to be imported.
    NothingToImport,
    /// The database was written by a newer version of the app.
    NewerDatabase,
    Sql(rusqlite::Error),
    /// The database holds something that cannot be read. It is left as it is.
    Damaged(String),
    /// The backup cannot be read. The data itself is not affected.
    DamagedBackup(String),
    /// Data that cannot be read could not be set aside, so it was not replaced.
    NotSetAside(io::Error),
}

impl fmt::Display for StoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Rule(error) => write!(f, "refused: {error:?}"),
            Self::NoBackup => f.write_str("there is no backup"),
            Self::OutdatedPreview => f.write_str("everything was replaced since the preview"),
            Self::NotSetAside(error) => write!(f, "could not set the data aside: {error}"),
            Self::NothingToImport => f.write_str("there is no file to import"),
            Self::NewerDatabase => f.write_str("the database is from a newer version"),
            Self::Sql(error) => write!(f, "database error: {error}"),
            Self::DamagedBackup(what) => write!(f, "damaged backup: {what}"),
            Self::Damaged(what) => write!(f, "damaged database: {what}"),
        }
    }
}

impl Error for StoreError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Sql(error) => Some(error),
            Self::NotSetAside(error) => Some(error),
            _ => None,
        }
    }
}

impl From<rusqlite::Error> for StoreError {
    fn from(error: rusqlite::Error) -> Self {
        Self::Sql(error)
    }
}

impl From<RuleError> for StoreError {
    fn from(error: RuleError) -> Self {
        Self::Rule(error)
    }
}

pub struct Store {
    conn: Connection,
    path: PathBuf,
    /// Counts how often everything was replaced since the store was opened.
    turn: u32,
}

impl Store {
    /// Opens the database at `path`, creating it if there is none. A database
    /// that is refused is not written to. No other connection to it may exist
    /// yet: looking at the file first would drop that connection's locks.
    pub fn open(path: &Path) -> Result<Store, StoreError> {
        check_untouched(path)?;
        let mut conn = Connection::open(path)?;
        // Again, now that an unfinished transaction has been rolled back.
        let version = check_version(&conn)?;
        // EXTRA also syncs the directory once the journal is deleted, so a
        // power cut cannot undo a commit.
        conn.pragma_update(None, "synchronous", "EXTRA")?;
        conn.pragma_update(None, "journal_mode", "DELETE")?;
        if version == 0 {
            create(&mut conn)?;
        }
        Ok(Store {
            conn,
            path: path.to_path_buf(),
            turn: 0,
        })
    }

    pub fn load(&self) -> Result<AppData, StoreError> {
        read(&self.conn)
    }

    pub fn apply(&mut self, action: Action, now_ms: i64) -> Result<AppData, StoreError> {
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let old = read(&tx)?;
        let mut new = old.clone();
        new.apply(action, now_ms)?;
        write(&tx, &old, &new)?;
        tx.commit()?;
        Ok(new)
    }

    /// Replaces everything with `incoming`. The old data becomes the backup, in the
    /// place of the one there was. If it has no players and no games, it does not,
    /// and the backup there was stays.
    pub fn replace_all(&mut self, incoming: &AppData) -> Result<Replaced, StoreError> {
        validate(incoming)?;
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let old = read(&tx)?;
        if !summarize(&old).is_empty() {
            write_backup(&tx, &old)?;
        }
        write(&tx, &old, incoming)?;
        let has_backup = has_backup(&tx)?;
        tx.commit()?;
        self.turn += 1;
        Ok(Replaced {
            data: incoming.clone(),
            has_backup,
        })
    }

    pub fn has_backup(&self) -> Result<bool, StoreError> {
        has_backup(&self.conn)
    }

    /// What `restore` would do now. Works too if the current data cannot be read.
    pub fn preview_restore(&self) -> Result<RestorePreview, StoreError> {
        Ok(RestorePreview {
            previous: summarize(&read_backup(&self.conn)?),
            current: read_if_readable(&self.conn)?.as_ref().map(summarize),
            turn: self.turn,
        })
    }

    /// Swaps the data and the backup, so that doing it again brings everything back.
    /// Data without players and games does not become the backup, and then there is
    /// none. `turn` is that of the preview the user saw, so confirming it twice
    /// swaps once.
    ///
    /// Data that breaks a rule may be what keeps the app from starting, so first the
    /// whole database is copied to another file. That is also where data goes that
    /// cannot be read at all, as it cannot become the backup. Without the copy
    /// nothing is restored.
    pub fn restore(&mut self, turn: u32, now_ms: i64) -> Result<Replaced, StoreError> {
        if turn != self.turn {
            return Err(StoreError::OutdatedPreview);
        }
        read_backup(&self.conn)?;
        let is_sound = |data: AppData| validate(&data).is_ok();
        if !read_if_readable(&self.conn)?.is_some_and(is_sound) {
            // Outside of a transaction: closing the file drops SQLite's locks on it.
            self.set_aside(now_ms).map_err(StoreError::NotSetAside)?;
        }

        let backup = read_backup(&self.conn)?;
        let has_backup = match read_if_readable(&self.conn)? {
            Some(_) => self.swap(&backup)?,
            None => {
                self.rebuild(&backup)?;
                false
            }
        };
        self.turn += 1;
        Ok(Replaced {
            data: backup,
            has_backup,
        })
    }

    /// Makes `backup` the data and the data the backup. Returns whether there is a
    /// backup now.
    fn swap(&mut self, backup: &AppData) -> Result<bool, StoreError> {
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let old = read(&tx)?;
        write(&tx, &old, backup)?;
        if summarize(&old).is_empty() {
            tx.execute("DELETE FROM backup", [])?;
        } else {
            write_backup(&tx, &old)?;
        }
        let has_backup = has_backup(&tx)?;
        tx.commit()?;
        Ok(has_backup)
    }

    /// Puts a new database with `data` in the place of one that cannot be read, which
    /// may be too damaged to write to. Until the new one is complete, the old one
    /// stays, and then it is replaced in one step.
    fn rebuild(&mut self, data: &AppData) -> Result<(), StoreError> {
        let new = beside(&self.path, ".new");
        for leftover in [&new, &beside(&new, "-journal")] {
            match fs::remove_file(leftover) {
                Err(error) if error.kind() != io::ErrorKind::NotFound => {
                    return Err(StoreError::NotSetAside(error));
                }
                _ => {}
            }
        }
        let mut store = Store::open(&new)?;
        let tx = store
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        write(&tx, &read(&tx)?, data)?;
        tx.commit()?;
        if store.load()? != *data {
            return Err(damaged("the new database reads back different"));
        }
        store.conn.close().map_err(|(_, error)| error)?;

        // Never two connections to one file, so the old one is closed first.
        self.conn = Connection::open_in_memory()?;
        // A journal of the old database would be applied to the new one.
        let replaced = if beside(&self.path, "-journal").exists() {
            Err(io::Error::other("the old database has a journal"))
        } else {
            fs::rename(&new, &self.path)
        };
        // Whichever is there now.
        self.conn = Store::open(&self.path)?.conn;
        replaced.map_err(StoreError::NotSetAside)?;
        // If this fails, a power cut may bring back the old database, whole.
        let _ = sync_folder(&self.path);
        Ok(())
    }

    /// Copies the database to a new file beside it, for someone to rescue the data
    /// from, and checks the copy.
    fn set_aside(&self, now_ms: i64) -> io::Result<()> {
        let copy = self.path.with_file_name(format!("unreadable-{now_ms}.db"));
        let bytes = fs::read(&self.path)?;
        let mut file = File::create_new(&copy)?;
        let write = |file: &mut File| {
            file.write_all(&bytes)?;
            file.sync_all()?;
            if fs::read(&copy)? != bytes {
                return Err(io::Error::other("the copy reads back different"));
            }
            sync_folder(&copy)
        };
        write(&mut file).inspect_err(|_| {
            // Part of a copy is of no use, and takes room that may be missing.
            let _ = fs::remove_file(&copy);
        })
    }
}

/// `path` with `suffix` after its name.
fn beside(path: &Path, suffix: &str) -> PathBuf {
    let mut file = path.as_os_str().to_owned();
    file.push(suffix);
    file.into()
}

/// Has the phone store the names in the folder of `path`, so that a power cut can't
/// lose a new one.
fn sync_folder(path: &Path) -> io::Result<()> {
    match path.parent() {
        Some(folder) => File::open(folder)?.sync_all(),
        None => Ok(()),
    }
}

fn has_backup(conn: &Connection) -> Result<bool, StoreError> {
    let query = "SELECT EXISTS (SELECT 1 FROM backup)";
    Ok(conn.query_row(query, [], |row| row.get(0))?)
}

fn write_backup(conn: &Connection, data: &AppData) -> Result<(), StoreError> {
    conn.execute(
        "INSERT OR REPLACE INTO backup (id, body) VALUES (1, ?1)",
        [json(data)],
    )?;
    Ok(())
}

fn read_backup(conn: &Connection) -> Result<AppData, StoreError> {
    let body: Option<Result<String, _>> = conn
        .query_row("SELECT body FROM backup", [], |row| Ok(row.get(0)))
        .optional()?;
    let body = body
        .ok_or(StoreError::NoBackup)?
        .map_err(|error| StoreError::DamagedBackup(error.to_string()))?;
    serde_json::from_str(&body).map_err(|error| StoreError::DamagedBackup(error.to_string()))
}

/// The stored data, or `None` if it is there but cannot be read. Any other failure,
/// such as of the disk, may pass, so it is an error.
fn read_if_readable(conn: &Connection) -> Result<Option<AppData>, StoreError> {
    match read(conn) {
        Ok(data) => Ok(Some(data)),
        Err(StoreError::Damaged(_)) => Ok(None),
        Err(StoreError::Sql(error))
            if matches!(
                error.sqlite_error_code(),
                Some(ErrorCode::NotADatabase | ErrorCode::DatabaseCorrupt)
            ) =>
        {
            Ok(None)
        }
        Err(error) => Err(error),
    }
}

fn damaged(what: impl Into<String>) -> StoreError {
    StoreError::Damaged(what.into())
}

/// The version of a database that is new or ours.
fn check_version(conn: &Connection) -> Result<i64, StoreError> {
    let version = conn.query_row("PRAGMA user_version", [], |row| row.get(0))?;
    match version {
        0 if count_tables(conn)? == 0 => Ok(version),
        SCHEMA_VERSION => Ok(version),
        v if v > SCHEMA_VERSION => Err(StoreError::NewerDatabase),
        v => Err(damaged(format!("not our database (version {v})"))),
    }
}

/// Refuses what can be refused without SQLite's usual recovery, which writes:
/// it would roll back a journal, and fold a log into the file.
fn check_untouched(path: &Path) -> Result<(), StoreError> {
    // The file alone can lag behind a log, but never be ahead of this app: a
    // newer version in it is enough, whatever journal or log there is.
    if header_version(path).is_some_and(|version| version > SCHEMA_VERSION) {
        return Err(StoreError::NewerDatabase);
    }
    let exists = |suffix| beside(path, suffix).exists();
    // With a journal to roll back, a read-only connection cannot read at all.
    if exists("-wal") && !exists("-journal") {
        check_version(&peek(path)?)?;
    }
    Ok(())
}

/// The `user_version` written in the database file itself, if it is one.
fn header_version(path: &Path) -> Option<i64> {
    let mut header = [0; 64];
    File::open(path).ok()?.read_exact(&mut header).ok()?;
    if !header.starts_with(b"SQLite format 3\0") {
        return None;
    }
    let version = header[60..].try_into().expect("four bytes");
    Some(i32::from_be_bytes(version).into())
}

/// A connection that reads a database and its log and changes neither.
fn peek(path: &Path) -> Result<Connection, StoreError> {
    // Without locks, the exclusive mode keeps the index of the log in memory
    // instead of creating a `-shm` file. The VFS exists on Linux and Android.
    let flags = OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    let conn = Connection::open_with_flags_and_vfs(path, flags, "unix-none")?;
    conn.set_db_config(DbConfig::SQLITE_DBCONFIG_NO_CKPT_ON_CLOSE, true)?;
    conn.pragma_update(None, "locking_mode", "EXCLUSIVE")?;
    Ok(conn)
}

fn count_tables(conn: &Connection) -> Result<i64, StoreError> {
    let query = "SELECT count(*) FROM sqlite_schema";
    Ok(conn.query_row(query, [], |row| row.get(0))?)
}

/// Makes an empty database ours, all at once.
fn create(conn: &mut Connection) -> Result<(), StoreError> {
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    tx.execute_batch(SCHEMA)?;
    let settings = (0, json(&Settings::default()));
    insert(&tx, (SETTINGS, SETTINGS_ID), &settings)?;
    tx.pragma_update(None, "user_version", SCHEMA_VERSION)?;
    tx.commit()?;
    Ok(())
}

fn json(value: &impl Serialize) -> String {
    serde_json::to_string(value).expect("the data has nothing JSON cannot hold")
}

fn parse<T: DeserializeOwned>(what: &str, body: &str) -> Result<T, StoreError> {
    serde_json::from_str(body).map_err(|error| damaged(format!("{what}: {error}")))
}

/// A record whose body must carry the ID of its row.
fn record<T: DeserializeOwned>(
    kind: &str,
    id: &str,
    body: &str,
    id_of: impl FnOnce(&T) -> Id,
) -> Result<T, StoreError> {
    let record = parse(kind, body)?;
    if id_of(&record).to_string() != id {
        return Err(damaged(format!("{kind} {id}: the ID does not match")));
    }
    Ok(record)
}

/// The stored data, readable but not validated.
fn read(conn: &Connection) -> Result<AppData, StoreError> {
    let mut data = AppData::default();
    let mut settings = None;
    let mut statement =
        conn.prepare("SELECT kind, id, body FROM record ORDER BY kind, position")?;
    let mut rows = statement.query([])?;
    while let Some(row) = rows.next()? {
        let text = |column| {
            row.get::<_, String>(column)
                .map_err(|error| damaged(format!("record: {error}")))
        };
        let (kind, id, body) = (text(0)?, text(1)?, text(2)?);
        match kind.as_str() {
            PLAYER => data
                .players
                .push(record(PLAYER, &id, &body, |r: &poker_core::Player| r.id)?),
            CASH_GAME => data.cash_games.push(record(
                CASH_GAME,
                &id,
                &body,
                |r: &poker_core::CashGame| r.id,
            )?),
            CASH_TOURNEY => data.cash_tourneys.push(record(
                CASH_TOURNEY,
                &id,
                &body,
                |r: &poker_core::CashTourney| r.id,
            )?),
            ELIMINATION => data.eliminations.push(record(
                ELIMINATION,
                &id,
                &body,
                |r: &poker_core::Elimination| r.id,
            )?),
            SETTINGS if id == SETTINGS_ID => settings = Some(parse(SETTINGS, &body)?),
            _ => return Err(damaged(format!("unknown record {kind} {id}"))),
        }
    }
    data.settings = settings.ok_or_else(|| damaged("no settings"))?;
    Ok(data)
}

/// Each row of `data`, as `(kind, id)` and `(position, body)`.
type Rows = BTreeMap<(&'static str, String), (i64, String)>;

fn rows(data: &AppData) -> Rows {
    fn list<T: Serialize>(rows: &mut Rows, kind: &'static str, items: &[T], id: fn(&T) -> Id) {
        for (position, item) in (0..).zip(items) {
            rows.insert((kind, id(item).to_string()), (position, json(item)));
        }
    }
    let mut all = Rows::new();
    list(&mut all, PLAYER, &data.players, |r| r.id);
    list(&mut all, CASH_GAME, &data.cash_games, |r| r.id);
    list(&mut all, CASH_TOURNEY, &data.cash_tourneys, |r| r.id);
    list(&mut all, ELIMINATION, &data.eliminations, |r| r.id);
    let settings = (0, json(&data.settings));
    all.insert((SETTINGS, SETTINGS_ID.to_string()), settings);
    all
}

fn insert(
    conn: &Connection,
    (kind, id): (&str, &str),
    (position, body): &(i64, String),
) -> Result<(), StoreError> {
    conn.execute(
        "INSERT INTO record (kind, id, position, body) VALUES (?1, ?2, ?3, ?4)
         ON CONFLICT (kind, id) DO UPDATE SET position = excluded.position, body = excluded.body",
        (kind, id, position, body),
    )?;
    Ok(())
}

/// Turns the rows of `old` into those of `new`, writing only what differs.
fn write(conn: &Connection, old: &AppData, new: &AppData) -> Result<(), StoreError> {
    let mut old = rows(old);
    for (key, row) in rows(new) {
        if old.remove(&key).as_ref() != Some(&row) {
            insert(conn, (key.0, &key.1), &row)?;
        }
    }
    // What is left is gone from the data.
    for (kind, id) in old.into_keys() {
        conn.execute("DELETE FROM record WHERE kind = ?1 AND id = ?2", (kind, id))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pragma<T: rusqlite::types::FromSql>(conn: &Connection, name: &str) -> T {
        conn.query_row(&format!("PRAGMA {name}"), [], |row| row.get(0))
            .unwrap()
    }

    #[test]
    fn every_open_syncs_fully_and_keeps_the_rollback_journal() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("poker.db");
        for _ in 0..2 {
            let store = Store::open(&path).unwrap();
            // 3 is EXTRA.
            assert_eq!(pragma::<i64>(&store.conn, "synchronous"), 3);
            assert_eq!(pragma::<String>(&store.conn, "journal_mode"), "delete");
        }
    }

    #[test]
    fn a_new_database_is_created_whole_or_not_at_all() {
        let dir = tempfile::tempdir().unwrap();
        let mut conn = Connection::open(dir.path().join("poker.db")).unwrap();
        // Room for the first table but not the second.
        let _: i64 = pragma(&conn, "max_page_count = 3");
        assert!(matches!(create(&mut conn), Err(StoreError::Sql(_))));
        assert_eq!(count_tables(&conn).unwrap(), 0);
        assert_eq!(pragma::<i64>(&conn, "user_version"), 0);
    }
}
