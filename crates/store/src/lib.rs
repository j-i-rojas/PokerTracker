//! The app's data in SQLite, the only copy there is. Every change is one
//! transaction, so it is saved whole or not at all.

use std::{collections::BTreeMap, error::Error, fmt, path::Path};

use poker_core::{Action, AppData, Id, RuleError, Settings, validate};
use rusqlite::{Connection, OptionalExtension, TransactionBehavior, config::DbConfig};
use serde::{Serialize, de::DeserializeOwned};

/// The `user_version` of the databases written, and the newest one opened.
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
    /// There is no import to undo.
    NoBackup,
    /// The database was written by a newer version of the app.
    NewerDatabase,
    Sql(rusqlite::Error),
    /// The database holds something that cannot be read. It is left as it is.
    Damaged(String),
}

impl fmt::Display for StoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Rule(error) => write!(f, "refused: {error:?}"),
            Self::NoBackup => f.write_str("there is no backup"),
            Self::NewerDatabase => f.write_str("the database is from a newer version"),
            Self::Sql(error) => write!(f, "database error: {error}"),
            Self::Damaged(what) => write!(f, "damaged database: {what}"),
        }
    }
}

impl Error for StoreError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Sql(error) => Some(error),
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
}

impl Store {
    /// Opens the database at `path`, creating it if there is none. A database
    /// that is refused is not written to.
    pub fn open(path: &Path) -> Result<Store, StoreError> {
        let mut log = path.as_os_str().to_owned();
        log.push("-wal");
        let had_log = Path::new(&log).exists();

        let mut conn = Connection::open(path)?;
        // Nothing may write before the version is known to be one of ours.
        let version: i64 = conn.query_row("PRAGMA user_version", [], |row| row.get(0))?;
        let refused = match version {
            0 if count_tables(&conn)? == 0 => None,
            SCHEMA_VERSION => None,
            v if v > SCHEMA_VERSION => Some(StoreError::NewerDatabase),
            v => Some(damaged(format!("not our database (version {v})"))),
        };
        if let Some(error) = refused {
            // Closing would otherwise fold a log left by another into the file.
            if had_log {
                conn.set_db_config(DbConfig::SQLITE_DBCONFIG_NO_CKPT_ON_CLOSE, true)?;
            }
            return Err(error);
        }

        conn.pragma_update(None, "synchronous", "FULL")?;
        if version == 0 {
            create(&mut conn)?;
        }
        Ok(Store { conn })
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

    /// Replaces everything with `incoming`, keeping the old data as the backup.
    pub fn replace_all(&mut self, incoming: &AppData) -> Result<AppData, StoreError> {
        validate(incoming)?;
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let old = read(&tx)?;
        tx.execute(
            "INSERT OR REPLACE INTO backup (id, body) VALUES (1, ?1)",
            [json(&old)],
        )?;
        write(&tx, &old, incoming)?;
        tx.commit()?;
        Ok(incoming.clone())
    }

    pub fn has_backup(&self) -> Result<bool, StoreError> {
        let query = "SELECT EXISTS (SELECT 1 FROM backup)";
        Ok(self.conn.query_row(query, [], |row| row.get(0))?)
    }

    /// Restores the data from before the last import and drops the backup.
    pub fn undo_import(&mut self) -> Result<AppData, StoreError> {
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let body: Option<Result<String, _>> = tx
            .query_row("SELECT body FROM backup", [], |row| Ok(row.get(0)))
            .optional()?;
        let body = body
            .ok_or(StoreError::NoBackup)?
            .map_err(|error| damaged(format!("backup: {error}")))?;
        let backup: AppData = parse("backup", &body)?;
        write(&tx, &read(&tx)?, &backup)?;
        tx.execute("DELETE FROM backup", [])?;
        tx.commit()?;
        Ok(backup)
    }
}

fn damaged(what: impl Into<String>) -> StoreError {
    StoreError::Damaged(what.into())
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
            // 2 is FULL.
            assert_eq!(pragma::<i64>(&store.conn, "synchronous"), 2);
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
