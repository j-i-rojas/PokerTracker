use chrono::{Datelike, NaiveDate};
use serde::{Deserialize, Serialize};

use crate::{
    AppData, BuyIn, CashGame, CashOut, Cents, ChipKind, EliminationSetup, Handover, Id,
    MAX_CURRENCY_CHARS, MAX_TIME_MS, RuleError, Settings, YEARS,
    money::{check_buy_in, take_chip_set},
};

/// A change to the data.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Action {
    AddPlayer {
        id: Id,
        name: String,
    },
    RenamePlayer {
        id: Id,
        name: String,
    },
    SetPlayerHidden {
        id: Id,
        hidden: bool,
    },
    DeletePlayer {
        id: Id,
    },
    UpdateSettings {
        settings: Settings,
    },
    CreateCashGame {
        id: Id,
        date: NaiveDate,
        name: String,
        bank: Id,
        tourney: Option<Id>,
        chip_set: Vec<ChipKind>,
        usual_buy_in: Cents,
        players: Vec<Id>,
    },
    /// Allowed whether the game is open or closed.
    EditCashGame {
        id: Id,
        date: NaiveDate,
        name: String,
    },
    /// Moves the game to a cash tourney, or out of the one it is in. Allowed
    /// whether the game is open or closed.
    SetCashGameTourney {
        game: Id,
        tourney: Option<Id>,
    },
    /// Corrects who the bank is, and moves no money. Refused after a handover.
    SetCashBank {
        game: Id,
        bank: Id,
    },
    /// Both at once, since each must fit the other. After a buy-in the chips
    /// must be the ones the game has.
    SetChipsAndBuyIn {
        game: Id,
        chip_set: Vec<ChipKind>,
        usual_buy_in: Cents,
    },
    AddSeat {
        game: Id,
        player: Id,
    },
    /// Refused while the player has buy-ins, or money marked as sent, and if a
    /// handover of the bank counted anything of theirs.
    RemoveSeat {
        game: Id,
        player: Id,
    },
    AddBuyIn {
        game: Id,
        player: Id,
        buy_in: Id,
        amount: Cents,
    },
    /// Refused if a handover of the bank came later, as is undoing a cash-out or a
    /// mark of money sent.
    DeleteBuyIn {
        game: Id,
        buy_in: Id,
    },
    /// Chips of each color, or `None` to clear the count.
    SetCount {
        game: Id,
        player: Id,
        counts: Option<Vec<u32>>,
    },
    /// The player leaves an open game with these chips of each color. It replaces
    /// their count. Not for the bank.
    CashOut {
        game: Id,
        player: Id,
        cash_out: Id,
        counts: Vec<u32>,
    },
    /// Only for a player's latest one, and while they haven't bought in again.
    /// What was marked as sent stays.
    UndoCashOut {
        game: Id,
        cash_out: Id,
    },
    /// The bank `from` leaves an open game, and `to` is the bank from now on. It says
    /// that `amount` was sent to them, so it is refused if `from` isn't the bank by
    /// now, or if `preview_handover` gives another amount. `counts` are the bank's
    /// chips, present exactly when it is in play. They make a cash-out with the ID of
    /// the handover.
    HandOverBank {
        game: Id,
        handover: Id,
        from: Id,
        to: Id,
        counts: Option<Vec<u32>>,
        amount: Cents,
    },
    /// Only for the latest one, and while the bank that left did nothing since.
    /// Their cash-out and what they kept go too. It says that `returns` went back to
    /// them, so it is refused if `undo_handover_returns` gives another sum by now.
    ///
    /// A repeat after it was undone is refused with `NotFound`. It never undoes
    /// another handover, since it names the one it is for.
    UndoHandover {
        game: Id,
        handover: Id,
        returns: Cents,
    },
    CloseCashGame {
        game: Id,
    },
    ReopenCashGame {
        game: Id,
    },
    /// Says that the player has got exactly their payout by now, whatever was marked
    /// as sent before. It changes nothing if that is so already. While the game is
    /// open it is for `left_payouts`, and then for `cash_payouts`.
    MarkPayoutPaid {
        game: Id,
        player: Id,
    },
    /// Undoes the latest mark of money sent to the player, and brings back the one
    /// before, whatever the payout is now. `marks` is how many there are, as in
    /// `Payout::marks`, so that a repeat doesn't undo another one. Only if the payout
    /// was marked again in between, a late repeat removes that newer mark.
    UnmarkPayout {
        game: Id,
        player: Id,
        marks: usize,
    },
    DeleteCashGame {
        game: Id,
    },
    CreateCashTourney {
        id: Id,
        name: String,
    },
    RenameCashTourney {
        id: Id,
        name: String,
    },
    /// Its games are kept.
    DeleteCashTourney {
        id: Id,
    },
    CreateElimination {
        id: Id,
        setup: EliminationSetup,
    },
    /// Allowed until the event starts.
    EditElimination {
        id: Id,
        setup: EliminationSetup,
    },
    /// Allowed at any stage.
    EditEliminationDetails {
        id: Id,
        date: NaiveDate,
        name: String,
    },
    SetBuyInPaid {
        event: Id,
        player: Id,
        paid: bool,
    },
    StartElimination {
        event: Id,
    },
    KnockOut {
        event: Id,
        player: Id,
    },
    UndoKnockOut {
        event: Id,
    },
    PauseTimer {
        event: Id,
    },
    ResumeTimer {
        event: Id,
    },
    /// `level` is an index into the event's levels.
    SetLevel {
        event: Id,
        level: usize,
    },
    SetSplit {
        event: Id,
        split: Vec<u8>,
    },
    CloseElimination {
        event: Id,
    },
    ReopenElimination {
        event: Id,
    },
    /// Like `MarkPayoutPaid`, for a closed event.
    MarkPrizePaid {
        event: Id,
        player: Id,
    },
    /// Like `UnmarkPayout`, for a closed event.
    UnmarkPrize {
        event: Id,
        player: Id,
        marks: usize,
    },
    DeleteElimination {
        event: Id,
    },
}

impl AppData {
    /// Applies `action`. On error the data is left unchanged. A time that can't be
    /// stored counts as the nearest that can.
    pub fn apply(&mut self, action: Action, now_ms: i64) -> Result<(), RuleError> {
        let now_ms = now_ms.clamp(0, MAX_TIME_MS);
        let mut next = self.clone();
        match action {
            Action::AddPlayer { id, name } => next.add_player(id, &name)?,
            Action::RenamePlayer { id, name } => next.rename_player(id, &name)?,
            Action::SetPlayerHidden { id, hidden } => next.player_mut(id)?.hidden = hidden,
            Action::DeletePlayer { id } => next.delete_player(id)?,
            Action::UpdateSettings { settings } => next.update_settings(settings)?,
            Action::CreateCashGame {
                id,
                date,
                name,
                bank,
                tourney,
                chip_set,
                usual_buy_in,
                players,
            } => {
                let game = CashGame {
                    id,
                    date,
                    name: None,
                    bank,
                    tourney,
                    chip_set,
                    usual_buy_in,
                    seats: Vec::new(),
                    handovers: Vec::new(),
                    closed: false,
                };
                next.create_cash_game(game, &name, players)?;
            }
            Action::EditCashGame { id, date, name } => next.edit_cash_game(id, date, &name)?,
            Action::SetCashGameTourney { game, tourney } => {
                next.set_cash_game_tourney(game, tourney)?;
            }
            Action::SetCashBank { game, bank } => next.set_cash_bank(game, bank)?,
            Action::SetChipsAndBuyIn {
                game,
                chip_set,
                usual_buy_in,
            } => next.set_chips_and_buy_in(game, chip_set, usual_buy_in)?,
            Action::AddSeat { game, player } => next.add_cash_seat(game, player)?,
            Action::RemoveSeat { game, player } => next.remove_cash_seat(game, player)?,
            Action::AddBuyIn {
                game,
                player,
                buy_in,
                amount,
            } => {
                let buy_in = BuyIn {
                    id: buy_in,
                    amount,
                    at_ms: now_ms,
                };
                next.add_buy_in(game, player, buy_in)?;
            }
            Action::DeleteBuyIn { game, buy_in } => next.delete_buy_in(game, buy_in)?,
            Action::SetCount {
                game,
                player,
                counts,
            } => next.set_count(game, player, counts)?,
            Action::CashOut {
                game,
                player,
                cash_out,
                counts,
            } => {
                let cash_out = CashOut {
                    id: cash_out,
                    counts,
                    at_ms: now_ms,
                    // Set once the seat is known.
                    buy_ins: 0,
                };
                next.cash_out(game, player, cash_out)?;
            }
            Action::UndoCashOut { game, cash_out } => next.undo_cash_out(game, cash_out)?,
            Action::HandOverBank {
                game,
                handover,
                from,
                to,
                counts,
                amount,
            } => {
                let handover = Handover {
                    id: handover,
                    from,
                    to,
                    amount,
                    at_ms: now_ms,
                    // Set once the seats are known.
                    kept: 0,
                    cash_out: None,
                    from_sent: 0,
                    before: Vec::new(),
                };
                next.hand_over_bank(game, handover, counts)?;
            }
            Action::UndoHandover {
                game,
                handover,
                returns,
            } => next.undo_handover(game, handover, returns)?,
            Action::CloseCashGame { game } => next.close_cash_game(game)?,
            Action::ReopenCashGame { game } => next.reopen_cash_game(game)?,
            Action::MarkPayoutPaid { game, player } => next.mark_payout_paid(game, player)?,
            Action::UnmarkPayout {
                game,
                player,
                marks,
            } => next.unmark_payout(game, player, marks)?,
            Action::DeleteCashGame { game } => next.delete_cash_game(game)?,
            Action::CreateCashTourney { id, name } => next.create_cash_tourney(id, &name)?,
            Action::RenameCashTourney { id, name } => next.rename_cash_tourney(id, &name)?,
            Action::DeleteCashTourney { id } => next.delete_cash_tourney(id)?,
            Action::CreateElimination { id, setup } => next.create_elimination(id, setup)?,
            Action::EditElimination { id, setup } => next.edit_elimination(id, setup)?,
            Action::EditEliminationDetails { id, date, name } => {
                next.edit_elimination_details(id, date, &name)?;
            }
            Action::SetBuyInPaid {
                event,
                player,
                paid,
            } => next.set_buy_in_paid(event, player, paid)?,
            Action::StartElimination { event } => next.start_elimination(event, now_ms)?,
            Action::KnockOut { event, player } => next.knock_out(event, player, now_ms)?,
            Action::UndoKnockOut { event } => next.undo_knock_out(event)?,
            Action::PauseTimer { event } => next.pause_timer(event, now_ms)?,
            Action::ResumeTimer { event } => next.resume_timer(event, now_ms)?,
            Action::SetLevel { event, level } => next.set_level(event, level, now_ms)?,
            Action::SetSplit { event, split } => next.set_split(event, split)?,
            Action::CloseElimination { event } => next.close_elimination(event)?,
            Action::ReopenElimination { event } => next.reopen_elimination(event, now_ms)?,
            Action::MarkPrizePaid { event, player } => next.mark_prize_paid(event, player)?,
            Action::UnmarkPrize {
                event,
                player,
                marks,
            } => next.unmark_prize(event, player, marks)?,
            Action::DeleteElimination { event } => next.delete_elimination(event)?,
        }
        *self = next;
        Ok(())
    }

    fn update_settings(&mut self, settings: Settings) -> Result<(), RuleError> {
        self.settings = take_settings(settings)?;
        Ok(())
    }
}

/// Checks settings before they are saved.
pub fn check_settings(settings: &Settings) -> Result<(), RuleError> {
    take_settings(settings.clone()).map(|_| ())
}

pub(crate) fn check_date(date: NaiveDate) -> Result<(), RuleError> {
    if !YEARS.contains(&date.year()) {
        return Err(RuleError::BadDate);
    }
    Ok(())
}

/// Checks a stored time.
pub(crate) fn check_time(at_ms: i64) -> Result<(), RuleError> {
    if !(0..=MAX_TIME_MS).contains(&at_ms) {
        return Err(RuleError::BadTime);
    }
    Ok(())
}

/// Settings as they are stored: checked, with the texts trimmed.
pub(crate) fn take_settings(mut settings: Settings) -> Result<Settings, RuleError> {
    settings.chip_set = take_chip_set(settings.chip_set)?;

    settings.currency = settings.currency.trim().to_string();
    if !(1..=MAX_CURRENCY_CHARS).contains(&settings.currency.chars().count()) {
        return Err(RuleError::BadCurrency);
    }

    check_buy_in(&settings.chip_set, settings.usual_buy_in)?;
    Ok(settings)
}
