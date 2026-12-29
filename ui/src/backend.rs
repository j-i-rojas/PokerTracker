//! Calls to the Rust side of the app.

use chrono::NaiveDate;
use poker_core::{Action, AppData, CommandError, ImportPreview, Replaced, RestorePreview};
use poker_update::AppInfo;
use serde::{Serialize, de::DeserializeOwned};
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(catch, js_namespace = ["window", "__TAURI__", "core"])]
    async fn invoke(command: &str, args: JsValue) -> Result<JsValue, JsValue>;
}

pub async fn load() -> Result<AppData, CommandError> {
    call("load", &()).await
}

pub async fn apply(action: Action) -> Result<AppData, CommandError> {
    #[derive(Serialize)]
    struct Args {
        action: Action,
    }
    call("apply", &Args { action }).await
}

/// Saves a file with all the data, named after `today`. `false` means that the
/// user cancelled.
pub async fn export_data(today: NaiveDate) -> Result<bool, CommandError> {
    #[derive(Serialize)]
    struct Args {
        today: NaiveDate,
    }
    call("export_data", &Args { today }).await
}

pub async fn share_last_export() -> Result<(), CommandError> {
    call("share_last_export", &()).await
}

/// Has the user pick a file, which then waits for `confirm_import`. `None`
/// means that they cancelled.
pub async fn pick_import() -> Result<Option<ImportPreview>, CommandError> {
    call("pick_import", &()).await
}

pub async fn confirm_import() -> Result<Replaced, CommandError> {
    call("confirm_import", &()).await
}

/// Drops the file that waits for `confirm_import`.
pub async fn cancel_import() -> Result<(), CommandError> {
    call("cancel_import", &()).await
}

pub async fn has_backup() -> Result<bool, CommandError> {
    call("has_backup", &()).await
}

/// What `restore_backup` would bring back and replace. Fails if there is no backup.
pub async fn preview_restore() -> Result<RestorePreview, CommandError> {
    call("preview_restore", &()).await
}

/// Swaps the data and the backup. `turn` is that of the preview the user saw.
pub async fn restore_backup(turn: u32) -> Result<Replaced, CommandError> {
    #[derive(Serialize)]
    struct Args {
        turn: u32,
    }
    call("restore_backup", &Args { turn }).await
}

pub async fn app_info() -> Result<AppInfo, CommandError> {
    call("app_info", &()).await
}

/// Opens the address of a release's APK in the browser. Any other is refused.
pub async fn open_link(url: String) -> Result<(), CommandError> {
    #[derive(Serialize)]
    struct Args {
        url: String,
    }
    call("open_link", &Args { url }).await
}

async fn call<T: DeserializeOwned>(
    command: &str,
    args: &impl Serialize,
) -> Result<T, CommandError> {
    // Makes the values JSON would, such as null for `None`.
    let args = args
        .serialize(&serde_wasm_bindgen::Serializer::json_compatible())
        .map_err(unexpected)?;
    match invoke(command, args).await {
        Ok(value) => serde_wasm_bindgen::from_value(value).map_err(unexpected),
        Err(error) => Err(serde_wasm_bindgen::from_value(error).unwrap_or_else(unexpected)),
    }
}

/// The two sides of the app misunderstood each other.
fn unexpected(error: serde_wasm_bindgen::Error) -> CommandError {
    leptos::logging::error!("{error}");
    CommandError::Storage("unexpected".into())
}
