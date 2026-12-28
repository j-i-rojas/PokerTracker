use leptos::prelude::*;
use poker_core::{Action, AppData, CommandError};

use crate::backend;

/// What every screen shares. Get it with `expect_context::<AppState>()`.
#[derive(Clone, Copy)]
pub struct AppState {
    pub data: RwSignal<AppData>,
    pub saving: RwSignal<bool>,
    /// Why the last action failed. `Actions` shows it above its buttons.
    /// Opening a screen or a sheet clears it.
    pub error: RwSignal<Option<CommandError>>,
}

impl AppState {
    pub fn new(data: AppData) -> Self {
        Self {
            data: RwSignal::new(data),
            saving: RwSignal::new(false),
            error: RwSignal::new(None),
        }
    }

    /// Saves a change and shows the new data. Returns whether it was saved: if
    /// not, keep what was typed. Does nothing while another change is saving,
    /// so a double tap counts once.
    pub async fn run(&self, action: Action) -> bool {
        if self.saving.get_untracked() {
            return false;
        }
        self.saving.set(true);
        self.error.set(None);
        let result = backend::apply(action).await;
        self.saving.set(false);
        match result {
            Ok(data) => {
                self.data.set(data);
                true
            }
            Err(error) => {
                self.error.set(Some(error));
                false
            }
        }
    }

    /// The currency symbol.
    pub fn currency(&self) -> String {
        self.data.read().settings.currency.clone()
    }
}
