use std::collections::VecDeque;

use leptos::{prelude::*, task::spawn_local};
use poker_core::{Action, AppData, Cents, CommandError, Id, RuleError, format_money};

use crate::backend;

/// What every screen shares. Get it with `expect_context::<AppState>()`.
#[derive(Clone, Copy)]
pub struct AppState {
    pub data: RwSignal<AppData>,
    saving: RwSignal<bool>,
    /// Changes that wait for the one being saved, oldest first.
    waiting: StoredValue<VecDeque<Action>>,
    /// Why the last action of the screen failed, or that of a sheet that is
    /// already closed. `Screen` shows it. Opening a screen or a sheet clears it.
    pub error: RwSignal<Option<CommandError>>,
}

impl AppState {
    pub fn new(data: AppData) -> Self {
        Self {
            data: RwSignal::new(data),
            saving: RwSignal::new(false),
            waiting: StoredValue::default(),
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
        let result = result.map(|data| self.data.set(data));
        if self.waiting.with_value(VecDeque::is_empty) {
            self.saving.set(false);
        } else {
            spawn_local(self.save_waiting());
        }
        Some(result)
    }

    /// Saves a change made on a screen after those already being saved, so that
    /// none is lost however quickly they come. For ticks and the like: a double
    /// tap must be harmless, since both count. If one fails, `error` says why
    /// until the user makes another change, and the rest are still saved.
    pub fn save_in_turn(self, action: Action) {
        self.waiting
            .update_value(|waiting| waiting.push_back(action));
        if !self.saving.get_untracked() {
            self.saving.set(true);
            self.error.set(None);
            spawn_local(self.save_waiting());
        }
    }

    async fn save_waiting(self) {
        let next = || self.waiting.try_update_value(VecDeque::pop_front).flatten();
        while let Some(action) = next() {
            match backend::apply(action).await {
                Ok(data) => self.data.set(data),
                Err(error) => self.error.set(Some(error)),
            }
        }
        self.saving.set(false);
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
