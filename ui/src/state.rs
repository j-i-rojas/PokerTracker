use std::{
    collections::VecDeque,
    mem::{Discriminant, discriminant},
};

use futures_channel::oneshot;
use leptos::{prelude::*, task::spawn_local};
use poker_core::{Action, AppData, Cents, CommandError, Id, RuleError, format_money};

use crate::backend;

/// Why a change was not saved.
#[derive(Clone, Debug, PartialEq)]
pub enum SaveError {
    Command(CommandError),
    /// A tick before it failed, so it was not even sent. The notice about the
    /// tick has the reason.
    Stopped,
}

/// Something ticked or unticked, for `AppState::save_in_turn`.
#[derive(Clone)]
pub struct Tick {
    /// The game or tourney, and the player. With the kind of action, this says
    /// which ticks are the same one.
    pub of: (Id, Id),
    /// What to say if it fails, such as `Caro's payment couldn't be marked as sent`.
    pub failed: String,
    /// The name and date of the game or tourney.
    pub event: String,
}

/// A tick that was not saved. `Notice` shows it, on every screen, until the
/// user dismisses it or the same tick is saved.
#[derive(Clone)]
pub struct FailedTick {
    kind: Discriminant<Action>,
    pub tick: Tick,
    pub error: CommandError,
}

/// A change that waits to be saved.
struct Queued {
    action: Action,
    origin: Origin,
}

enum Origin {
    Tick(Tick),
    /// `save`, which waits for the result.
    Save {
        asker: Id,
        done: oneshot::Sender<Result<(), SaveError>>,
    },
}

/// What every screen shares. Get it with `expect_context::<AppState>()`.
#[derive(Clone, Copy)]
pub struct AppState {
    pub data: RwSignal<AppData>,
    /// A change that `save` was asked for is saving or waiting.
    saving: StoredValue<bool>,
    /// Changes that wait for the one being saved, oldest first.
    queue: StoredValue<VecDeque<Queued>>,
    /// The changes of `queue` are being saved.
    queue_runs: StoredValue<bool>,
    /// Why the last action of the screen failed, or that of a sheet that is
    /// already closed. `Screen` shows it. Opening a screen or a sheet clears it.
    pub error: RwSignal<Option<SaveError>>,
    /// Oldest first.
    pub failed_ticks: RwSignal<Vec<FailedTick>>,
    /// Whether a sheet covers the screen.
    pub sheet_open: RwSignal<bool>,
}

impl AppState {
    pub fn new(data: AppData) -> Self {
        Self {
            data: RwSignal::new(data),
            saving: StoredValue::new(false),
            queue: StoredValue::default(),
            queue_runs: StoredValue::new(false),
            error: RwSignal::new(None),
            failed_ticks: RwSignal::new(Vec::new()),
            sheet_open: RwSignal::new(false),
        }
    }

    /// Saves a change made on a screen. Returns whether it was saved: if not,
    /// `error` says why, and what was typed must stay. In a sheet, use
    /// `SheetHandle::save` instead: the sheet may be gone when this finishes.
    pub async fn run(&self, action: Action) -> bool {
        let Some(result) = self.save(action, Id::new_v4()).await else {
            return false;
        };
        let saved = result.is_ok();
        self.error.set(result.err());
        saved
    }

    /// Saves a change and shows the new data, after any ticks still being
    /// saved. If one of those fails, this change is not sent, since the user may
    /// count on the tick.
    ///
    /// Does nothing and returns `None` while another change like this one is
    /// saving or waiting, so a double tap counts once. Also returns `None` if it
    /// is dropped with `drop_waiting(asker)`.
    pub async fn save(&self, action: Action, asker: Id) -> Option<Result<(), SaveError>> {
        if self.saving.get_value() {
            return None;
        }
        self.saving.set_value(true);
        let (done, result) = oneshot::channel();
        let origin = Origin::Save { asker, done };
        self.add_to_queue(Queued { action, origin });
        let result = result.await.ok();
        self.saving.set_value(false);
        result
    }

    /// Drops the change that `asker` wants saved, if it still waits its turn.
    /// One that is being saved is left alone.
    pub fn drop_waiting(&self, asker: Id) {
        self.queue.update_value(|queue| {
            queue.retain(|queued| {
                !matches!(queued.origin, Origin::Save { asker: other, .. } if other == asker)
            });
        });
    }

    /// Saves a change made on a screen after those already being saved, so that
    /// none is lost however quickly they come. For ticks and the like: a double
    /// tap must be harmless, since both count. If one fails, `failed_ticks` has
    /// it. The ticks after it are still saved, but not what waits in `save`.
    pub fn save_in_turn(self, action: Action, tick: Tick) {
        let origin = Origin::Tick(tick);
        self.add_to_queue(Queued { action, origin });
    }

    fn add_to_queue(self, queued: Queued) {
        self.queue.update_value(|queue| queue.push_back(queued));
        if !self.queue_runs.get_value() {
            self.queue_runs.set_value(true);
            spawn_local(self.save_queue());
        }
    }

    async fn save_queue(self) {
        let next = || self.queue.try_update_value(VecDeque::pop_front).flatten();
        while let Some(Queued { action, origin }) = next() {
            let kind = discriminant(&action);
            let result = backend::apply(action).await;
            let result = result.map(|data| self.data.set(data));
            match origin {
                Origin::Save { done, .. } => {
                    // Only fails if nobody waits, and `save` always does.
                    let _ = done.send(result.map_err(SaveError::Command));
                }
                Origin::Tick(tick) => self.ticked(kind, tick, result.err()),
            }
        }
        self.queue_runs.set_value(false);
    }

    /// Brings `failed_ticks` up to date with a tick that was saved, or not.
    fn ticked(self, kind: Discriminant<Action>, tick: Tick, error: Option<CommandError>) {
        let is_same = |other: &FailedTick| other.kind == kind && other.tick.of == tick.of;
        if self.failed_ticks.read_untracked().iter().any(is_same) {
            self.failed_ticks
                .update(|ticks| ticks.retain(|other| !is_same(other)));
        }
        let Some(error) = error else { return };
        self.failed_ticks
            .update(|ticks| ticks.push(FailedTick { kind, tick, error }));
        self.stop_waiting();
    }

    /// Stops the change that waits in `save`, and leaves the ticks.
    fn stop_waiting(self) {
        let queue = self.queue.try_update_value(std::mem::take);
        for queued in queue.unwrap_or_default() {
            match queued.origin {
                Origin::Save { done, .. } => {
                    let _ = done.send(Err(SaveError::Stopped));
                }
                Origin::Tick(_) => self.queue.update_value(|queue| queue.push_back(queued)),
            }
        }
    }

    /// Shows why a change made on a screen was not even sent.
    pub fn refuse(&self, error: RuleError) {
        self.error
            .set(Some(SaveError::Command(CommandError::Rule(error))));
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
