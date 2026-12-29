//! The commands that export, import and restore. Those that open Android's pickers
//! are `async`, and do their waiting for the disk in the background.

use std::sync::{Mutex, MutexGuard, PoisonError};

use chrono::NaiveDate;
use poker_core::{
    CommandError, ImportError, ImportPreview, Replaced, RestorePreview, export_file_name,
    from_export, summarize, to_export,
};
use poker_store::PendingImport;
use tauri::{AppHandle, Manager, State};
use tauri_plugin_android_fs::FsUri;

use crate::{
    commands::{Database, now_ms},
    files,
};

/// The file of the last export, for as long as the app runs.
#[derive(Default)]
pub struct LastExport(Mutex<Option<FsUri>>);

/// The file that waits between its preview and the confirmation.
#[derive(Default)]
pub struct Waiting(Mutex<PendingImport>);

impl Waiting {
    fn lock(&self) -> MutexGuard<'_, PendingImport> {
        lock(&self.0)
    }
}

/// Nothing here is left half changed by a panic.
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Saves an export where the user chooses. `false` means cancelled. `today` is
/// the date where the phone is, which only the page knows.
#[tauri::command]
pub async fn export_data(app: AppHandle, today: NaiveDate) -> Result<bool, CommandError> {
    let text = in_background(&app, |app| {
        let data = app.state::<Database>().with(|store| store.load())?;
        Ok(to_export(&data, now_ms()))
    })
    .await?;
    let saved = files::save_text(&app, &export_file_name(today), &text).await;
    let last = app.state::<LastExport>();
    match saved {
        Ok(Some(uri)) => {
            *lock(&last.0) = Some(uri);
            Ok(true)
        }
        Ok(None) => Ok(false),
        Err(error) => {
            // Sharing must not send an older file in its place.
            *lock(&last.0) = None;
            Err(describe(error))
        }
    }
}

/// Opens Android's share menu for the last export of this run.
#[tauri::command]
pub async fn share_last_export(app: AppHandle) -> Result<(), CommandError> {
    let uri = lock(&app.state::<LastExport>().0).clone();
    let not_shared = || CommandError::File(files::NOT_SHARED.into());
    let uri = uri.ok_or_else(not_shared)?;
    files::share(&app, &uri).await.map_err(|error| {
        eprintln!("could not share: {error}");
        not_shared()
    })
}

/// Lets the user pick a file, checks it and has it wait for `confirm_import`.
/// `None` means cancelled. A file that waited before is dropped either way.
#[tauri::command]
pub async fn pick_import(app: AppHandle) -> Result<Option<ImportPreview>, CommandError> {
    let pick = app.state::<Waiting>().lock().start();
    let Some(text) = files::pick_text(&app).await.map_err(describe)? else {
        return Ok(None);
    };
    in_background(&app, move |app| {
        let data = from_export(&text).map_err(|error| {
            // The user is told what to do, not what is wrong inside the file.
            if let ImportError::Damaged(rule) = &error {
                eprintln!("the file breaks a rule: {rule:?}");
            }
            CommandError::Import(error)
        })?;
        let database = app.state::<Database>();
        let current = database.with(|store| store.load())?;
        let preview = ImportPreview {
            incoming: summarize(&data),
            current: summarize(&current),
            // Already in the log if it failed.
            has_backup: database.with(|store| store.has_backup()).ok(),
        };
        let waits = app.state::<Waiting>().lock().finish(pick, data);
        Ok(waits.then_some(preview))
    })
    .await
}

/// Replaces everything with the file that waits, the one of the last preview.
#[tauri::command(async)]
pub fn confirm_import(
    database: State<'_, Database>,
    waiting: State<'_, Waiting>,
) -> Result<Replaced, CommandError> {
    let mut waiting = waiting.lock();
    database.with(|store| waiting.confirm(store))
}

/// Drops the file that waits, if any.
#[tauri::command(async)]
pub fn cancel_import(waiting: State<'_, Waiting>) {
    waiting.lock().cancel();
}

#[tauri::command(async)]
pub fn has_backup(database: State<'_, Database>) -> Result<bool, CommandError> {
    database.with(|store| store.has_backup())
}

/// What `restore_backup` would bring back and replace. Fails if there is no backup.
#[tauri::command(async)]
pub fn preview_restore(database: State<'_, Database>) -> Result<RestorePreview, CommandError> {
    database.with(|store| store.preview_restore())
}

/// Swaps the data and the backup. `turn` is that of the preview the user saw.
#[tauri::command(async)]
pub fn restore_backup(database: State<'_, Database>, turn: u32) -> Result<Replaced, CommandError> {
    database.with(|store| store.restore(turn, now_ms()))
}

/// Runs what takes a while, or waits for the disk, where that holds up nothing.
async fn in_background<T: Send + 'static>(
    app: &AppHandle,
    run: impl FnOnce(&AppHandle) -> Result<T, CommandError> + Send + 'static,
) -> Result<T, CommandError> {
    let app = app.clone();
    tauri::async_runtime::spawn_blocking(move || run(&app))
        .await
        .unwrap_or_else(|error| Err(describe(error.to_string())))
}

/// Passes on the codes the UI has a message for. Anything else goes to the log.
fn describe(error: String) -> CommandError {
    if files::CODES.contains(&error.as_str()) {
        return CommandError::File(error);
    }
    eprintln!("file error: {error}");
    CommandError::File(files::FAILED.into())
}
