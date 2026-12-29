use std::{
    future::Future,
    io::{self, ErrorKind},
};

/// How often a file is read back at most, waiting in between: whoever stores it
/// may still be busy with it.
const READS: usize = 4;

/// A file the user chose to save to. It may be an older one, to be replaced.
/// Errors are descriptions for the log.
pub trait SaveTarget: Sync {
    /// The file, open and without contents.
    type Open: Send;

    /// Opens the file for writing and empties it.
    fn open(&self) -> impl Future<Output = Result<Self::Open, String>> + Send;

    /// Writes all of `text`, flushes it to the disk and closes the file. The
    /// inner result is that of flushing, once everything was written.
    fn write(
        &self,
        file: Self::Open,
        text: &str,
    ) -> impl Future<Output = Result<io::Result<()>, String>> + Send;

    fn read(&self) -> impl Future<Output = Result<Vec<u8>, String>> + Send;

    fn remove(&self) -> impl Future<Output = Result<(), String>> + Send;

    /// Waits a moment before the next read.
    fn wait(&self) -> impl Future<Output = ()> + Send;

    /// Whether the contents are stored at some time after closing the file, so
    /// that reading something else proves nothing.
    fn closes_late(&self) -> bool;
}

/// Why a file does not count as saved, and what became of it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Unsaved {
    /// Nothing was written. An older file is still there.
    NotOpened,
    /// It was not saved right, so it is gone, and so is an older one: opening it
    /// had emptied it.
    Removed,
    /// Like `Removed`, but the remains could not be removed.
    NotRemoved,
    /// It was written and is still there. It may or may not be right.
    NotChecked,
}

/// Saves `text` and reads it back. Only removes a file that is empty or known to
/// be wrong.
pub async fn save_checked(file: &impl SaveTarget, text: &str) -> Result<(), Unsaved> {
    let open = match file.open().await {
        Ok(open) => open,
        Err(error) => {
            eprintln!("could not open the file: {error}");
            // The picker makes an empty file. An older one has something in it,
            // or cannot be read, and then it may have.
            if file.read().await.is_ok_and(|found| found.is_empty())
                && let Err(error) = file.remove().await
            {
                eprintln!("could not remove the empty file: {error}");
            }
            return Err(Unsaved::NotOpened);
        }
    };
    let flushed = match file.write(open, text).await {
        Ok(flushed) => flushed,
        Err(error) => {
            eprintln!("could not write all of the file: {error}");
            return Err(remove(file).await);
        }
    };
    if let Err(error) = &flushed
        && lost_contents(error)
    {
        // Reading it back would not show it: the phone still remembers what it
        // could not store.
        eprintln!("could not store the file: {error}");
        return Err(remove(file).await);
    }
    // Not every file can be flushed.
    let flushed = flushed.or_else(|error| match error.kind() {
        ErrorKind::InvalidInput | ErrorKind::Unsupported => Ok(()),
        _ => Err(error),
    });
    match read_back(file, text).await {
        Ok(true) => flushed.map_err(|error| {
            eprintln!("the file may not be stored yet: {error}");
            Unsaved::NotChecked
        }),
        Ok(false) if file.closes_late() => {
            eprintln!("the file is not stored yet");
            Err(Unsaved::NotChecked)
        }
        Ok(false) => {
            eprintln!("the file has something else in it");
            Err(remove(file).await)
        }
        Err(error) => {
            eprintln!("could not read the file back: {error}");
            Err(Unsaved::NotChecked)
        }
    }
}

/// Whether an error of flushing means that the contents were not stored.
fn lost_contents(error: &io::Error) -> bool {
    // An I/O error has no kind of its own.
    const EIO: i32 = 5;
    error.raw_os_error() == Some(EIO)
        || matches!(
            error.kind(),
            ErrorKind::StorageFull | ErrorKind::QuotaExceeded | ErrorKind::FileTooLarge
        )
}

/// Whether the file has `text` in it.
async fn read_back(file: &impl SaveTarget, text: &str) -> Result<bool, String> {
    let mut same = Ok(false);
    for turn in 0..READS {
        if turn > 0 {
            file.wait().await;
        }
        same = file.read().await.map(|found| found == text.as_bytes());
        if same == Ok(true) {
            break;
        }
    }
    same
}

async fn remove(file: &impl SaveTarget) -> Unsaved {
    match file.remove().await {
        Ok(()) => Unsaved::Removed,
        Err(error) => {
            eprintln!("could not remove the file: {error}");
            Unsaved::NotRemoved
        }
    }
}
