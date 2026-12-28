use chrono::NaiveDate;
use serde::{Deserialize, Serialize};

use crate::{
    AppData, BuyIn, CashGame, Cents, ChipKind, Id, MAX_CURRENCY_CHARS, RuleError, Settings,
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
        tourney: Option<Id>,
    },
    SetCashBank {
        game: Id,
        bank: Id,
    },
    SetUsualBuyIn {
        game: Id,
        amount: Cents,
    },
    SetChipSet {
        game: Id,
        chip_set: Vec<ChipKind>,
    },
    AddSeat {
        game: Id,
        player: Id,
    },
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
    CloseCashGame {
        game: Id,
    },
    ReopenCashGame {
        game: Id,
    },
    SetPayoutPaid {
        game: Id,
        player: Id,
        paid: bool,
    },
    DeleteCashGame {
        game: Id,
    },
}

impl AppData {
    /// Applies `action`. On error the data is left unchanged.
    pub fn apply(&mut self, action: Action, now_ms: i64) -> Result<(), RuleError> {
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
                    closed: false,
                };
                next.create_cash_game(game, &name, players)?;
            }
            Action::EditCashGame {
                id,
                date,
                name,
                tourney,
            } => next.edit_cash_game(id, date, &name, tourney)?,
            Action::SetCashBank { game, bank } => next.set_cash_bank(game, bank)?,
            Action::SetUsualBuyIn { game, amount } => next.set_usual_buy_in(game, amount)?,
            Action::SetChipSet { game, chip_set } => next.set_chip_set(game, chip_set)?,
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
            Action::CloseCashGame { game } => next.close_cash_game(game)?,
            Action::ReopenCashGame { game } => next.reopen_cash_game(game)?,
            Action::SetPayoutPaid { game, player, paid } => {
                next.set_payout_paid(game, player, paid)?;
            }
            Action::DeleteCashGame { game } => next.delete_cash_game(game)?,
        }
        *self = next;
        Ok(())
    }

    fn update_settings(&mut self, mut settings: Settings) -> Result<(), RuleError> {
        settings.chip_set = take_chip_set(settings.chip_set)?;

        settings.currency = settings.currency.trim().to_string();
        if !(1..=MAX_CURRENCY_CHARS).contains(&settings.currency.chars().count()) {
            return Err(RuleError::BadCurrency);
        }

        check_buy_in(&settings.chip_set, settings.usual_buy_in)?;
        self.settings = settings;
        Ok(())
    }
}
