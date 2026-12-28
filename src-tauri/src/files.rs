//! Saving, opening and sharing files through Android's own pickers.
//!
//! Errors are strings. The ones a user can cause are the codes below, which
//! the UI turns into messages; anything else is the plugin's own description.

use tauri::AppHandle;
use tauri_plugin_android_fs::{AndroidFsExt, FsUri};

const MAX_BYTES: u64 = 20 * 1024 * 1024;
const TOO_LARGE: &str = "too_large";
const NOT_TEXT: &str = "not_text";

/// Asks where to save and writes `text` there. `None` means cancelled.
pub async fn save_text(
    app: &AppHandle,
    file_name: &str,
    text: &str,
) -> Result<Option<FsUri>, String> {
    let fs = app.android_fs_async();
    let picked = fs
        .picker()
        .save_file(None, file_name, Some("application/json"), false)
        .await
        .map_err(|e| e.to_string())?;
    let Some(uri) = picked else {
        return Ok(None);
    };
    if let Err(error) = fs.write(&uri, text).await {
        // Never leave a partly written file behind. The write error is the one
        // worth reporting, even if removing fails too.
        let _ = fs.remove_file(&uri).await;
        return Err(error.to_string());
    }
    Ok(Some(uri))
}

/// Asks for a file and reads it as UTF-8 text. `None` means cancelled.
pub async fn pick_text(app: &AppHandle) -> Result<Option<String>, String> {
    let fs = app.android_fs_async();
    let picked = fs
        .picker()
        .pick_file(None, &["*/*"], false)
        .await
        .map_err(|e| e.to_string())?;
    let Some(uri) = picked else {
        return Ok(None);
    };
    // Turn a large file away before loading it. Not every provider reports a
    // size, so what was actually read is checked as well.
    if let Ok(len) = fs.get_len(&uri).await {
        check_size(len)?;
    }
    let bytes = fs.read(&uri).await.map_err(|e| e.to_string())?;
    check_size(bytes.len() as u64)?;
    String::from_utf8(bytes)
        .map(Some)
        .map_err(|_| NOT_TEXT.into())
}

/// Opens Android's share menu for a file.
pub async fn share(app: &AppHandle, uri: &FsUri) -> Result<(), String> {
    app.android_fs_async()
        .opener()
        .share_file(uri)
        .await
        .map_err(|e| e.to_string())
}

fn check_size(len: u64) -> Result<(), String> {
    if len > MAX_BYTES {
        return Err(TOO_LARGE.into());
    }
    Ok(())
}
