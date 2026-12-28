use std::collections::VecDeque;

use futures_channel::oneshot;
use leptos::{prelude::*, task::spawn_local};
use poker_core::{Action, AppData, Cents, CommandError, Id, RuleError, format_money};

use crate::backend;

/// Takes the result of a saved change to whoever waits for it.
type Done = oneshot::Sender<Result<(), CommandError>>;

/// What every screen shares. Get it with `expect_context::<AppState>()`.
#[derive(Clone, Copy)]
pub struct AppState {
    pub data: RwSignal<AppData>,
    /// A change that `save` was asked for is saving or waiting.
    saving: StoredValue<bool>,
    /// Changes that wait for the one being saved, oldest first. Each may have
    /// someone waiting for its result.
    queue: StoredValue<VecDeque<(Action, Option<Done>)>>,
    /// The changes of `queue` are being saved.
    queue_runs: StoredValue<bool>,
    /// Why the last action of the screen failed, or that of a sheet that is
    /// already closed. `Screen` shows it. Opening a screen or a sheet clears it.
    pub error: RwSignal<Option<CommandError>>,
}

impl AppState {
    pub fn new(data: AppData) -> Self {
        Self {
            data: RwSignal::new(data),
            saving: StoredValue::new(false),
            queue: StoredValue::default(),
            queue_runs: StoredValue::new(false),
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

    /// Saves a change and shows the new data, after any ticks still being
    /// saved. Does nothing and returns `None` while another change like this
    /// one is saving or waiting, so a double tap counts once.
    pub async fn save(&self, action: Action) -> Option<Result<(), CommandError>> {
        if self.saving.get_value() {
            return None;
        }
        self.saving.set_value(true);
        let (done, result) = oneshot::channel();
        self.add_to_queue(action, Some(done));
        // The queue always answers.
        let result = result.await.ok();
        self.saving.set_value(false);
        result
    }

    /// Saves a change made on a screen after those already being saved, so that
    /// none is lost however quickly they come. For ticks and the like: a double
    /// tap must be harmless, since both count. If one fails, `error` says why
    /// until the user makes another change, and the rest are still saved.
    pub fn save_in_turn(self, action: Action) {
        if !self.queue_runs.get_value() {
            self.error.set(None);
        }
        self.add_to_queue(action, None);
    }

    fn add_to_queue(self, action: Action, done: Option<Done>) {
        self.queue
            .update_value(|queue| queue.push_back((action, done)));
        if !self.queue_runs.get_value() {
            self.queue_runs.set_value(true);
            spawn_local(self.save_queue());
        }
    }

    async fn save_queue(self) {
        let next = || self.queue.try_update_value(VecDeque::pop_front).flatten();
        while let Some((action, done)) = next() {
            let result = backend::apply(action).await;
            let result = result.map(|data| self.data.set(data));
            match done {
                // Only fails if nobody waits any more, and `save` always does.
                Some(done) => drop(done.send(result)),
                None => {
                    if let Err(error) = result {
                        self.error.set(Some(error));
                    }
                }
            }
        }
        self.queue_runs.set_value(false);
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

    pub fn tourney_name(&self, id: Id) -> Option<String> {
        let data = self.data.read();
        let mut tourneys = data.cash_tourneys.iter();
        let tourney = tourneys.find(|tourney| tourney.id == id)?;
        Some(tourney.name.clone())
    }

    /// The cash tourneys to pick from, the one created last first.
    pub fn tourneys_to_pick(&self) -> Vec<(Id, String)> {
        let data = self.data.read();
        let tourneys = data.cash_tourneys.iter().rev();
        tourneys
            .map(|tourney| (tourney.id, tourney.name.clone()))
            .collect()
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
