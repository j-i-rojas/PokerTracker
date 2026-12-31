use std::collections::VecDeque;

use futures_channel::oneshot;
use leptos::{prelude::*, task::spawn_local};
use poker_core::{
    Action, AppData, Cents, CommandError, Id, ImportPreview, Replaced, RuleError, format_money,
};

use crate::{backend, text};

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
    /// The game or tourney, and the player. With the `TickKind`, this says which
    /// ticks are the same one.
    pub of: (Id, Id),
    /// What to say if it fails, such as `Caro's payment couldn't be marked as sent`.
    pub failed: String,
    /// The name and date of the game or tourney.
    pub event: String,
}

/// What a tick says. Setting and removing it is the same.
#[derive(Clone, Copy, Debug, PartialEq)]
enum TickKind {
    /// The money for a payout or a prize was sent.
    Sent,
    /// A buy-in was paid.
    BuyIn,
}

impl TickKind {
    fn of(action: &Action) -> Self {
        match action {
            Action::SetBuyInPaid { .. } => Self::BuyIn,
            _ => Self::Sent,
        }
    }
}

/// A tick that was not saved. `Notice` shows it, on every screen, until the
/// user dismisses it or the same tick is saved.
#[derive(Clone)]
pub struct FailedTick {
    kind: TickKind,
    pub tick: Tick,
    pub error: CommandError,
}

/// What `AppState::save` can do.
pub enum Change {
    Action(Action),
    /// Replaces everything.
    Replace(Replacement),
}

impl From<Action> for Change {
    fn from(action: Action) -> Self {
        Self::Action(action)
    }
}

impl From<Replacement> for Change {
    fn from(replacement: Replacement) -> Self {
        Self::Replace(replacement)
    }
}

/// Where other data than the phone's comes from.
#[derive(Clone, Copy, PartialEq)]
pub enum Replacement {
    /// The file whose preview was shown last.
    Import,
    /// The backup, whose preview has this `turn`.
    Restore(u32),
}

/// A change that waits to be saved.
enum Queued {
    Tick {
        action: Action,
        tick: Tick,
    },
    /// Whoever asked for it waits for the result.
    Save {
        /// `None` only waits for its turn.
        change: Option<Change>,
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
    /// Whether there is previous data to restore, or the phone can't tell.
    pub has_backup: RwSignal<bool>,
    /// Whether there is a file to share, exported since the app started and
    /// since the last import or restore.
    pub exported: RwSignal<bool>,
    /// What the file that waits to be imported holds, for its screen.
    pub preview: RwSignal<Option<ImportPreview>>,
    /// How often everything was replaced. A screen that outlives it must start
    /// again, since what it holds is from the old data.
    pub replacements: RwSignal<u32>,
    /// The last replacement, until Settings tells the user about it.
    pub just_replaced: StoredValue<Option<Replacement>>,
}

impl AppState {
    pub fn new(data: AppData, has_backup: bool) -> Self {
        Self {
            data: RwSignal::new(data),
            saving: StoredValue::new(false),
            queue: StoredValue::default(),
            queue_runs: StoredValue::new(false),
            error: RwSignal::new(None),
            failed_ticks: RwSignal::new(Vec::new()),
            sheet_open: RwSignal::new(false),
            has_backup: RwSignal::new(has_backup),
            exported: RwSignal::new(false),
            preview: RwSignal::new(None),
            replacements: RwSignal::new(0),
            just_replaced: StoredValue::new(None),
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
    pub async fn save(
        &self,
        change: impl Into<Change>,
        asker: Id,
    ) -> Option<Result<(), SaveError>> {
        if self.saving.get_value() {
            return None;
        }
        self.saving.set_value(true);
        let result = self.in_turn(Some(change.into()), asker).await;
        self.saving.set_value(false);
        result
    }

    /// Waits until everything asked for so far is saved. Fails if a tick among
    /// it does. `None` if everything was replaced in the meantime: whatever this
    /// was for was about the old data.
    pub async fn all_saved(&self) -> Option<Result<(), SaveError>> {
        self.in_turn(None, Id::new_v4()).await
    }

    async fn in_turn(&self, change: Option<Change>, asker: Id) -> Option<Result<(), SaveError>> {
        let (done, result) = oneshot::channel();
        self.add_to_queue(Queued::Save {
            change,
            asker,
            done,
        });
        result.await.ok()
    }

    /// Drops the change that `asker` wants saved, if it still waits its turn.
    /// One that is being saved is left alone.
    pub fn drop_waiting(&self, asker: Id) {
        self.queue.update_value(|queue| {
            queue.retain(
                |queued| !matches!(queued, Queued::Save { asker: other, .. } if *other == asker),
            );
        });
    }

    /// Saves a change made on a screen after those already being saved, so that
    /// none is lost however quickly they come. For ticks and the like: a double
    /// tap must be harmless, since both count. If one fails, `failed_ticks` has
    /// it. The ticks after it are still saved, but not what waits in `save`.
    pub fn save_in_turn(self, action: Action, tick: Tick) {
        self.add_to_queue(Queued::Tick { action, tick });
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
        while let Some(queued) = next() {
            match queued {
                Queued::Tick { action, tick } => {
                    let kind = TickKind::of(&action);
                    let result = self.apply(action).await;
                    self.ticked(kind, tick, result.err());
                }
                Queued::Save { change, done, .. } => {
                    let result = match change {
                        Some(Change::Action(action)) => self.apply(action).await,
                        Some(Change::Replace(with)) => self.replace(with).await,
                        None => Ok(()),
                    };
                    // Only fails if nobody waits, and `in_turn` always does.
                    let _ = done.send(result.map_err(SaveError::Command));
                }
            }
        }
        self.queue_runs.set_value(false);
    }

    async fn apply(self, action: Action) -> Result<(), CommandError> {
        self.data.set(backend::apply(action).await?);
        Ok(())
    }

    /// Replaces all the data. Nothing that is about the old data stays.
    async fn replace(self, with: Replacement) -> Result<(), CommandError> {
        let Replaced { data, has_backup } = match with {
            Replacement::Import => backend::confirm_import().await?,
            Replacement::Restore(turn) => backend::restore_backup(turn).await?,
        };
        // Whatever was ticked in the meantime was ticked in the old data.
        self.queue.update_value(VecDeque::clear);
        self.data.set(data);
        self.failed_ticks.set(Vec::new());
        self.has_backup.set(has_backup);
        self.exported.set(false);
        self.just_replaced.set_value(Some(with));
        self.replacements.update(|times| *times += 1);
        Ok(())
    }

    /// Brings `failed_ticks` up to date with a tick that was saved, or not.
    fn ticked(self, kind: TickKind, tick: Tick, error: Option<CommandError>) {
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

    /// Stops what waits in `save` or `all_saved`, and leaves the ticks.
    fn stop_waiting(self) {
        let queue = self.queue.try_update_value(std::mem::take);
        for queued in queue.unwrap_or_default() {
            match queued {
                Queued::Save { done, .. } => {
                    let _ = done.send(Err(SaveError::Stopped));
                }
                Queued::Tick { .. } => self.queue.update_value(|queue| queue.push_back(queued)),
            }
        }
    }

    /// Shows why a change made on a screen was not even sent.
    pub fn refuse(&self, error: RuleError) {
        self.error
            .set(Some(SaveError::Command(CommandError::Rule(error))));
    }

    /// `text::error_message`, with the names it needs.
    pub fn error_message(&self, error: &CommandError) -> String {
        match error {
            CommandError::Rule(RuleError::BeforeHandover { from, closed }) => {
                text::before_handover(&self.player_name(*from), *closed)
            }
            CommandError::Rule(RuleError::OldBankLeftSince { from }) => {
                text::old_bank_left_since(&self.player_name(*from))
            }
            CommandError::Rule(RuleError::PaidSince { from }) => {
                text::old_bank_paid_since(&self.player_name(*from))
            }
            _ => text::error_message(error, &self.currency()),
        }
    }

    pub fn save_error(&self, error: &SaveError) -> String {
        match error {
            SaveError::Command(error) => self.error_message(error),
            SaveError::Stopped => text::STOPPED.into(),
        }
    }

    /// Money that is neither won nor lost, such as `$10,000`.
    pub fn money(&self, cents: Cents) -> String {
        format_money(cents, &self.data.read().settings.currency)
    }

    pub fn player_name(&self, id: Id) -> String {
        name_of(&self.data.read(), id)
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
    /// `also`, for a field that already holds some.
    pub fn players_to_pick(&self, also: &[Id]) -> Vec<(Id, String)> {
        let data = self.data.read();
        let mut players: Vec<(Id, String)> = data
            .players
            .iter()
            .filter(|player| !player.hidden || also.contains(&player.id))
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

pub fn name_of(data: &AppData, player: Id) -> String {
    let player = data.players.iter().find(|other| other.id == player);
    player.map(|player| player.name.clone()).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ticking_and_unticking_are_the_same_tick() {
        let (game, event, player) = (Id::from_u128(1), Id::from_u128(2), Id::from_u128(3));
        let marks = 1;
        let kinds = [
            Action::MarkPayoutPaid { game, player },
            Action::UnmarkPayout {
                game,
                player,
                marks,
            },
            Action::MarkPrizePaid { event, player },
            Action::UnmarkPrize {
                event,
                player,
                marks,
            },
        ]
        .map(|action| TickKind::of(&action));
        assert_eq!(kinds, [TickKind::Sent; 4]);
        // Of the same event and player as a prize, but another tick.
        for paid in [true, false] {
            let action = Action::SetBuyInPaid {
                event,
                player,
                paid,
            };
            assert_eq!(TickKind::of(&action), TickKind::BuyIn);
        }
    }
}
