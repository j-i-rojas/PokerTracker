use poker_core::{AppData, Replaced};

use crate::{Store, StoreError};

/// The checked file that waits for the user to confirm its import. There is at
/// most one, that of the last pick.
#[derive(Default)]
pub struct PendingImport {
    /// Changes whenever what waits, or is being picked, no longer counts.
    turn: u64,
    data: Option<AppData>,
}

/// One go at picking a file.
pub struct Pick(u64);

impl PendingImport {
    /// Call it before the user picks a file. Drops the one that waited.
    pub fn start(&mut self) -> Pick {
        self.cancel();
        Pick(self.turn)
    }

    /// Has the picked file wait. `false` if `pick` was cancelled or followed by
    /// another in the meantime: then its file is dropped, and must not be shown.
    pub fn finish(&mut self, pick: Pick, data: AppData) -> bool {
        let counts = pick.0 == self.turn;
        if counts {
            self.data = Some(data);
        }
        counts
    }

    /// Drops the file that waits, and the one that is being picked.
    pub fn cancel(&mut self) {
        self.turn += 1;
        self.data = None;
    }

    /// Replaces everything in `store` with the file that waits. Only once, since
    /// a second time would replace the backup with the imported data. If it
    /// fails, the file goes on waiting.
    pub fn confirm(&mut self, store: &mut Store) -> Result<Replaced, StoreError> {
        let incoming = self.data.as_ref().ok_or(StoreError::NothingToImport)?;
        let replaced = store.replace_all(incoming)?;
        self.cancel();
        Ok(replaced)
    }
}
