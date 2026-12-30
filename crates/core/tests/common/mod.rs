//! The Friday game, for the tests of who leaves it early.

// Each test file uses its own part of this.
#![allow(dead_code)]

use chrono::NaiveDate;
use poker_core::*;

/// $10,000, the usual buy-in.
pub const BUY_IN: Cents = 1_000_000;
pub const GAME: Id = Id::from_u128(100);

/// Data with one cash game.
#[derive(Clone)]
pub struct Table {
    pub data: AppData,
    /// The time of the next action, and how much it changes after each.
    pub now_ms: i64,
    pub step_ms: i64,
    /// The last ID given to a buy-in, cash-out or handover.
    last_id: u128,
}

/// Ana (bank), Beto, Caro and Dani with a $10,000 buy-in each, and a $10,000
/// rebuy for Beto. Eva is not in the game.
pub fn friday() -> Table {
    let mut t = Table {
        data: AppData::default(),
        now_ms: 1_234,
        step_ms: 0,
        last_id: 1_000,
    };
    for (n, name) in ["Ana", "Beto", "Caro", "Dani", "Eva"].iter().enumerate() {
        let id = Id::from_u128(n as u128 + 1);
        let name = name.to_string();
        t.apply(Action::AddPlayer { id, name }).unwrap();
    }
    t.apply(Action::CreateCashGame {
        id: GAME,
        date: NaiveDate::from_ymd_opt(2026, 12, 25).unwrap(),
        name: String::new(),
        bank: t.id("Ana"),
        tourney: None,
        chip_set: Settings::default().chip_set,
        usual_buy_in: BUY_IN,
        players: ["Ana", "Beto", "Caro", "Dani"].map(|p| t.id(p)).to_vec(),
    })
    .unwrap();
    for player in ["Ana", "Beto", "Caro", "Dani", "Beto"] {
        t.buy_in(player, BUY_IN).unwrap();
    }
    t
}

impl Table {
    /// The first game of `data`, with an Eva who isn't in it.
    pub fn of(data: AppData) -> Table {
        let mut t = Table {
            data,
            now_ms: 1_234,
            step_ms: 0,
            last_id: 1_000,
        };
        let id = t.new_id();
        let name = "Eva".into();
        t.apply(Action::AddPlayer { id, name }).unwrap();
        t
    }

    pub fn game(&self) -> &CashGame {
        &self.data.cash_games[0]
    }

    pub fn id(&self, name: &str) -> Id {
        let player = self.data.players.iter().find(|p| p.name == name);
        player.unwrap().id
    }

    pub fn seat(&self, name: &str) -> &Seat {
        let id = self.id(name);
        let mut seats = self.game().seats.iter();
        seats.find(|seat| seat.player == id).unwrap()
    }

    pub fn new_id(&mut self) -> Id {
        self.last_id += 1;
        Id::from_u128(self.last_id)
    }

    /// Applies `action`. One that is refused must leave the data as it was.
    pub fn apply(&mut self, action: Action) -> Result<(), RuleError> {
        let before = self.data.clone();
        let result = self.data.apply(action.clone(), self.now_ms);
        self.now_ms += self.step_ms;
        if result.is_err() {
            assert_eq!(self.data, before, "{action:?}");
        }
        result
    }

    pub fn buy_in(&mut self, name: &str, amount: Cents) -> Result<Id, RuleError> {
        let buy_in = self.new_id();
        let player = self.id(name);
        self.apply(Action::AddBuyIn {
            game: self.game().id,
            player,
            buy_in,
            amount,
        })?;
        Ok(buy_in)
    }

    pub fn delete_buy_in(&mut self, buy_in: Id) -> Result<(), RuleError> {
        self.apply(Action::DeleteBuyIn {
            game: self.game().id,
            buy_in,
        })
    }

    pub fn cash_out(&mut self, name: &str, counts: [u32; 4]) -> Result<Id, RuleError> {
        let cash_out = self.new_id();
        self.cash_out_as(cash_out, name, counts)?;
        Ok(cash_out)
    }

    pub fn cash_out_as(
        &mut self,
        cash_out: Id,
        name: &str,
        counts: [u32; 4],
    ) -> Result<(), RuleError> {
        let player = self.id(name);
        self.apply(Action::CashOut {
            game: self.game().id,
            player,
            cash_out,
            counts: counts.to_vec(),
        })
    }

    pub fn undo_cash_out(&mut self, cash_out: Id) -> Result<(), RuleError> {
        self.apply(Action::UndoCashOut {
            game: self.game().id,
            cash_out,
        })
    }

    pub fn set_count(&mut self, name: &str, counts: Option<[u32; 4]>) -> Result<(), RuleError> {
        let player = self.id(name);
        self.apply(Action::SetCount {
            game: self.game().id,
            player,
            counts: counts.map(Vec::from),
        })
    }

    pub fn count(&mut self, name: &str, counts: [u32; 4]) {
        self.set_count(name, Some(counts)).unwrap();
    }

    pub fn set_bank(&mut self, name: &str) {
        let bank = self.id(name);
        self.apply(Action::SetCashBank {
            game: self.game().id,
            bank,
        })
        .unwrap();
    }

    /// Hands the bank over with the amount that the preview shows.
    pub fn hand_over(&mut self, to: &str, counts: Option<[u32; 4]>) -> Result<Id, RuleError> {
        let shown = preview_handover(self.game(), counts.as_ref().map(<[u32; 4]>::as_slice))?;
        let handover = self.new_id();
        let bank = self.game().bank;
        self.hand_over_as(handover, bank, to, counts, shown.amount)?;
        Ok(handover)
    }

    pub fn hand_over_as(
        &mut self,
        handover: Id,
        from: Id,
        to: &str,
        counts: Option<[u32; 4]>,
        amount: Cents,
    ) -> Result<(), RuleError> {
        let to = self.id(to);
        self.apply(Action::HandOverBank {
            game: self.game().id,
            handover,
            from,
            to,
            counts: counts.map(Vec::from),
            amount,
        })
    }

    /// Undoes a handover with the sum that goes back now.
    pub fn undo_handover(&mut self, handover: Id) -> Result<(), RuleError> {
        let returns = undo_handover_returns(self.game()).unwrap_or(0);
        self.undo_handover_as(handover, returns)
    }

    pub fn undo_handover_as(&mut self, handover: Id, returns: Cents) -> Result<(), RuleError> {
        self.apply(Action::UndoHandover {
            game: self.game().id,
            handover,
            returns,
        })
    }

    pub fn close(&mut self) -> Result<(), RuleError> {
        self.apply(Action::CloseCashGame {
            game: self.game().id,
        })
    }

    pub fn reopen(&mut self) {
        let game = self.game().id;
        self.apply(Action::ReopenCashGame { game }).unwrap();
    }

    /// Ticks the player's payout, or takes the latest mark back.
    pub fn pay(&mut self, name: &str, paid: bool) -> Result<(), RuleError> {
        if !paid {
            return self.unmark(name, self.seat(name).sent.len());
        }
        let player = self.id(name);
        self.apply(Action::MarkPayoutPaid {
            game: self.game().id,
            player,
        })
    }

    pub fn unmark(&mut self, name: &str, marks: usize) -> Result<(), RuleError> {
        let player = self.id(name);
        self.apply(Action::UnmarkPayout {
            game: self.game().id,
            player,
            marks,
        })
    }

    /// The player's row while the game is open, if they have one.
    pub fn find_left(&self, name: &str) -> Option<Payout> {
        let id = self.id(name);
        let rows = left_payouts(self.game()).rows;
        rows.into_iter().find(|row| row.player == id)
    }

    pub fn left(&self, name: &str) -> Payout {
        self.find_left(name).unwrap()
    }

    /// The player's row once the game is closed.
    pub fn payout(&self, name: &str) -> Payout {
        assert!(self.game().closed);
        let id = self.id(name);
        let rows = cash_payouts(self.game()).rows;
        rows.into_iter().find(|row| row.player == id).unwrap()
    }

    pub fn row(&self, name: &str) -> CashRow {
        let id = self.id(name);
        let rows = cash_summary(self.game()).rows;
        rows.into_iter().find(|row| row.player == id).unwrap()
    }

    pub fn nets(&self) -> Vec<Cents> {
        let rows = cash_summary(self.game()).rows;
        rows.iter().map(|row| row.net.unwrap()).collect()
    }
}
