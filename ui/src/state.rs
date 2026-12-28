use leptos::prelude::*;
use poker_core::{Action, AppData, Cents, CommandError, Id, RuleError, format_money};

use crate::backend;

/// What every screen shares. Get it with `expect_context::<AppState>()`.
#[derive(Clone, Copy)]
pub struct AppState {
    pub data: RwSignal<AppData>,
    pub saving: RwSignal<bool>,
    /// Why the last action of the screen failed, or that of a sheet that is
    /// already closed. `Screen` shows it. Opening a screen or a sheet clears it.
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

    /// Saves a change made on a screen. Returns whether it was saved: if not,
    /// `error` says why, and what was typed must stay. In a sheet, use
    /// `SheetHandle::save` instead: the sheet may be gone when this finishes.
    pub async fn run(&self, action: Action) -> bool {
        let Some(result) = self.save(action).await else {
            return false;
        };
        let saved = result.is_ok();
        self.error.set(result.err());
        saved
    }

    /// Saves a change and shows the new data. Does nothing and returns `None`
    /// while another change is saving, so a double tap counts once.
    pub async fn save(&self, action: Action) -> Option<Result<(), CommandError>> {
        if self.saving.get_untracked() {
            return None;
        }
        self.saving.set(true);
        let result = backend::apply(action).await;
        self.saving.set(false);
        Some(result.map(|data| self.data.set(data)))
    }

    /// Shows why a change made on a screen was not even sent.
    pub fn refuse(&self, error: RuleError) {
        self.error.set(Some(CommandError::Rule(error)));
    }

    /// Money that is neither won nor lost, such as `$10,000`.
    pub fn money(&self, cents: Cents) -> String {
        format_money(cents, &self.data.read().settings.currency)
    }

    pub fn player_name(&self, id: Id) -> String {
        let data = self.data.read();
        let player = data.players.iter().find(|player| player.id == id);
        player.map(|player| player.name.clone()).unwrap_or_default()
    }

    /// The players to pick from, by name. The hidden ones are left out, except
    /// `also`, for a field that already holds one.
    pub fn players_to_pick(&self, also: Option<Id>) -> Vec<(Id, String)> {
        let data = self.data.read();
        let mut players: Vec<(Id, String)> = data
            .players
            .iter()
            .filter(|player| !player.hidden || Some(player.id) == also)
            .map(|player| (player.id, player.name.clone()))
            .collect();
        players.sort_by_key(|(_, name)| name.to_lowercase());
        players
    }

    /// The currency symbol.
    pub fn currency(&self) -> String {
        self.data.read().settings.currency.clone()
    }
}
