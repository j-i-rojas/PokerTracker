//! Saving, opening and sharing files through Android's own pickers.
//!
//! Errors are strings. The ones a user can cause are the `CODES` below, which
//! the UI turns into messages; anything else is the plugin's own description,
//! which is for the log.

use std::{
    fs::File,
    io::{self, Read, Write},
    time::Duration,
};

use poker_store::{SaveTarget, Unsaved, save_checked};
use tauri::AppHandle;
use tauri_plugin_android_fs::{AndroidFsExt, FileAccessMode, FsUri};

const MAX_BYTES: u64 = 20 * 1024 * 1024;
const TOO_LARGE: &str = "too_large";
const NOT_TEXT: &str = "not_text";
const NOT_OPENED: &str = "not_opened";
/// It was removed.
const NOT_SAVED: &str = "not_saved";
const NOT_REMOVED: &str = "not_removed";
/// It is still there.
const NOT_CHECKED: &str = "not_checked";
pub const CODES: [&str; 6] = [
    TOO_LARGE,
    NOT_TEXT,
    NOT_OPENED,
    NOT_SAVED,
    NOT_REMOVED,
    NOT_CHECKED,
];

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
    let file = Picked { app, uri };
    match save_checked(&file, text).await {
        Ok(()) => Ok(Some(file.uri)),
        Err(unsaved) => Err(match unsaved {
            Unsaved::NotOpened => NOT_OPENED,
            Unsaved::Removed => NOT_SAVED,
            Unsaved::NotRemoved => NOT_REMOVED,
            Unsaved::NotChecked => NOT_CHECKED,
        }
        .into()),
    }
}

/// The file the user picked to save to.
///
/// How the plugin (31.0.1) goes about it, from its source: `write` opens the
/// file with the first mode of `wt`, `rwt` and `w` that works, cutting it off
/// itself after `w`, and then writes and closes it. It doesn't flush, and one
/// error stands for all of it. So here its parts are used one by one.
struct Picked<'a> {
    app: &'a AppHandle,
    uri: FsUri,
}

impl SaveTarget for Picked<'_> {
    type Open = File;

    async fn open(&self) -> Result<File, String> {
        let fs = self.app.android_fs_async();
        let file = fs.open_file_writable(&self.uri).await;
        file.map_err(|e| e.to_string())
    }

    async fn write(&self, mut file: File, text: &str) -> Result<io::Result<()>, String> {
        let text = text.to_string();
        let flushed = in_background(move || {
            file.write_all(text.as_bytes())?;
            Ok(file.sync_all())
        })
        .await?;
        // The plugin detaches the file descriptor, so the provider sees the open
        // but not the finished write, and Downloads goes on listing "0 B".
        // Opening again for append makes it record the size. A failure here only
        // leaves that label wrong, so it is ignored.
        if !is_google_drive(&self.uri) {
            let fs = self.app.android_fs_async();
            let _ = fs.open_file(&self.uri, FileAccessMode::WriteAppend).await;
        }
        Ok(flushed)
    }

    async fn read(&self) -> Result<Vec<u8>, String> {
        read_bounded(self.app, &self.uri).await
    }

    async fn remove(&self) -> Result<(), String> {
        let fs = self.app.android_fs_async();
        fs.remove_file(&self.uri).await.map_err(|e| e.to_string())
    }

    async fn wait(&self) {
        let _ = in_background(|| {
            std::thread::sleep(Duration::from_secs(1));
            Ok(())
        })
        .await;
    }

    /// For Drive the plugin passes the data on through a stream, which it closes
    /// on another thread after the file here is closed, and it ignores errors.
    fn closes_late(&self) -> bool {
        is_google_drive(&self.uri)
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
    let bytes = in_background(move || {
        let mut bytes = Vec::new();
        file.take(MAX_BYTES + 1).read_to_end(&mut bytes)?;
        Ok(bytes)
    })
    .await?;
    check_size(bytes.len() as u64)?;
    Ok(bytes)
}

/// Runs what waits for the disk.
async fn in_background<T: Send + 'static>(
    run: impl FnOnce() -> io::Result<T> + Send + 'static,
) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(run)
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| e.to_string())
}

fn check_size(len: u64) -> Result<(), String> {
    if len > MAX_BYTES {
        return Err(TOO_LARGE.into());
    }
    Ok(())
}
