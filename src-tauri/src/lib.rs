mod files;

use std::sync::Mutex;

use tauri::{AppHandle, State};
use tauri_plugin_android_fs::FsUri;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_android_fs::init())
        .manage(LastSaved::default())
        .invoke_handler(tauri::generate_handler![save_test, open_test, share_test])
        .run(tauri::generate_context!())
        .expect("failed to run the app");
}

// TEMPORARY: everything below only drives the test buttons that prove `files`
// works on a device. Task 13 removes it, along with `LastSaved` above.

#[derive(Default)]
struct LastSaved(Mutex<Option<FsUri>>);

/// `false` means cancelled.
#[tauri::command]
async fn save_test(app: AppHandle, last: State<'_, LastSaved>) -> Result<bool, String> {
    let saved = files::save_text(&app, "poker-test.json", r#"{"test":"áé−"}"#).await?;
    let Some(uri) = saved else {
        return Ok(false);
    };
    *last.0.lock().map_err(|e| e.to_string())? = Some(uri);
    Ok(true)
}

#[tauri::command]
async fn open_test(app: AppHandle) -> Result<Option<String>, String> {
    files::pick_text(&app).await
}

#[tauri::command]
async fn share_test(app: AppHandle, last: State<'_, LastSaved>) -> Result<(), String> {
    let uri = last.0.lock().map_err(|e| e.to_string())?.clone();
    let uri = uri.ok_or("nothing_saved")?;
    files::share(&app, &uri).await
}
