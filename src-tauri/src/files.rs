//! Saving, opening and sharing files through Android's own pickers.
//!
//! Errors are strings. The ones a user can cause are the `CODES` below, which
//! the UI turns into messages; anything else is the plugin's own description,
//! which is for the log.

use std::io::Read;

use tauri::AppHandle;
use tauri_plugin_android_fs::{AndroidFsExt, FileAccessMode, FsUri};

const MAX_BYTES: u64 = 20 * 1024 * 1024;
const TOO_LARGE: &str = "too_large";
const NOT_TEXT: &str = "not_text";
const NOT_SAVED: &str = "not_saved";
pub const CODES: [&str; 3] = [TOO_LARGE, NOT_TEXT, NOT_SAVED];

// Two more codes for the UI, for the commands to use.
pub const NOT_SHARED: &str = "not_shared";
/// Anything unexpected.
pub const FAILED: &str = "failed";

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
    if let Err(error) = write_verified(app, &uri, text).await {
        // Never leave a partly written file behind. The first error is the one
        // worth reporting, even if removing fails too.
        let _ = fs.remove_file(&uri).await;
        return Err(error);
    }
    Ok(Some(uri))
}

async fn write_verified(app: &AppHandle, uri: &FsUri, text: &str) -> Result<(), String> {
    let fs = app.android_fs_async();
    fs.write(uri, text).await.map_err(|e| e.to_string())?;
    // The plugin detaches the file descriptor, so the provider sees the open
    // but not the finished write, and Downloads goes on listing "0 B". Opening
    // again for append makes it record the size. A failure here only leaves
    // that label wrong, so it is ignored.
    if !is_google_drive(uri) {
        let _ = fs.open_file(uri, FileAccessMode::WriteAppend).await;
    }
    // A write can succeed without the provider having stored the data.
    match read_bounded(app, uri).await {
        Ok(stored) if stored == text.as_bytes() => Ok(()),
        _ => Err(NOT_SAVED.into()),
    }
}

/// The plugin writes to Drive through a stream it closes itself, so no reopen
/// is needed there, and an append with nothing written might replace the file.
/// Matches the plugin's own test (`needWriteViaOutputStream`), and also covers
/// another profile's Drive (`content://10@com.google...`).
fn is_google_drive(uri: &FsUri) -> bool {
    let authority = uri
        .uri
        .strip_prefix("content://")
        .and_then(|rest| rest.split('/').next())
        .unwrap_or_default();
    let host = authority.rsplit('@').next().unwrap_or_default();
    host.starts_with("com.google.android.apps.docs")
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
    // Turn a large file away early. A provider may report no size, or zero,
    // so the read is bounded as well.
    if let Ok(len) = fs.get_len(&uri).await {
        check_size(len)?;
    }
    let bytes = read_bounded(app, &uri).await?;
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

/// Reads a whole file, holding no more than one byte over the limit.
async fn read_bounded(app: &AppHandle, uri: &FsUri) -> Result<Vec<u8>, String> {
    let file = app
        .android_fs_async()
        .open_file_readable(uri)
        .await
        .map_err(|e| e.to_string())?;
    let bytes = tauri::async_runtime::spawn_blocking(move || {
        let mut bytes = Vec::new();
        file.take(MAX_BYTES + 1).read_to_end(&mut bytes)?;
        Ok::<_, std::io::Error>(bytes)
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(|e| e.to_string())?;
    check_size(bytes.len() as u64)?;
    Ok(bytes)
}

fn check_size(len: u64) -> Result<(), String> {
    if len > MAX_BYTES {
        return Err(TOO_LARGE.into());
    }
    Ok(())
}
