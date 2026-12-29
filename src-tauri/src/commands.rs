//! The commands behind the screens' data. They are not `async` but marked
//! `(async)`, which keeps the waiting for the disk off the main thread.

use std::{
    io::ErrorKind,
    sync::{Mutex, OnceLock, PoisonError},
    time::{SystemTime, UNIX_EPOCH},
};

use poker_core::{Action, AppData, CommandError};
use poker_store::{ErrorCode, Store, StoreError};
use tauri::{AppHandle, Manager, State};

/// The store, or why it could not be opened. A database that cannot be opened
/// is left as it is, and not tried again until the app restarts.
#[derive(Default)]
pub struct Database(OnceLock<Mutex<Result<Store, CommandError>>>);

impl Database {
    /// Opens the store. Only the first call does anything: there must never be
    /// a second connection.
    pub fn open(&self, app: &AppHandle) {
        self.0.get_or_init(|| {
            Mutex::new(match app.path().app_data_dir() {
                Ok(dir) => Store::open(&dir.join("poker.db")).map_err(describe),
                Err(error) => {
                    eprintln!("no app data folder: {error}");
                    Err(CommandError::Storage(STORAGE.into()))
                }
            })
        });
    }

    pub fn with<T>(
        &self,
        run: impl FnOnce(&mut Store) -> Result<T, StoreError>,
    ) -> Result<T, CommandError> {
        // The page starts loading before `setup` runs, so its first command
        // may have to wait for `open`.
        let store = self.0.wait().lock();
        // A panic cannot leave the store half changed: changes are transactions.
        match &mut *store.unwrap_or_else(PoisonError::into_inner) {
            Ok(store) => run(store).map_err(describe),
            Err(error) => Err(error.clone()),
        }
    }
}

#[tauri::command(async)]
pub fn load(database: State<'_, Database>) -> Result<AppData, CommandError> {
    database.with(|store| store.load())
}

#[tauri::command(async)]
pub fn apply(database: State<'_, Database>, action: Action) -> Result<AppData, CommandError> {
    database.with(|store| store.apply(action, now_ms()))
}

pub fn now_ms() -> i64 {
    // A clock set before 1970 counts as 1970.
    let since_1970 = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    since_1970.as_millis() as i64
}

// The codes the UI turns into messages. The details go to the log.
const NEWER_DATABASE: &str = "newer_database";
const DAMAGED: &str = "damaged";
const DAMAGED_BACKUP: &str = "damaged_backup";
const DISK_FULL: &str = "disk_full";
const STORAGE: &str = "storage";
const NO_BACKUP: &str = "no_backup";
const OUTDATED_PREVIEW: &str = "outdated_preview";
const NOT_SET_ASIDE: &str = "not_set_aside";
const NOTHING_TO_IMPORT: &str = "nothing_to_import";

fn describe(error: StoreError) -> CommandError {
    let code = match &error {
        StoreError::Rule(rule) => return CommandError::Rule(rule.clone()),
        StoreError::NewerDatabase => NEWER_DATABASE,
        StoreError::Damaged(_) => DAMAGED,
        StoreError::DamagedBackup(_) => DAMAGED_BACKUP,
        StoreError::Sql(sql) => match sql.sqlite_error_code() {
            Some(ErrorCode::NotADatabase | ErrorCode::DatabaseCorrupt) => DAMAGED,
            Some(ErrorCode::DiskFull) => DISK_FULL,
            _ => STORAGE,
        },
        StoreError::NotSetAside(error) => match error.kind() {
            ErrorKind::StorageFull | ErrorKind::QuotaExceeded => DISK_FULL,
            _ => NOT_SET_ASIDE,
        },
        StoreError::NoBackup => NO_BACKUP,
        StoreError::OutdatedPreview => OUTDATED_PREVIEW,
        StoreError::NothingToImport => NOTHING_TO_IMPORT,
    };
    eprintln!("{code}: {error}");
    CommandError::Storage(code.into())
}
