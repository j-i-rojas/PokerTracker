//! The data of version 1 of the file and the database, which must be read for good.
//! Only what changed since is here. If another type of today's changes, the one that
//! version 1 had must be copied here first.

use chrono::NaiveDate;
use serde::{Deserialize, Serialize};

use crate::{
    BuyIn, CashTourney, Cents, ChipKind, Id, Level, Player, Settings, Stage, Timer, model,
};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AppData {
    pub players: Vec<Player>,
    pub cash_games: Vec<CashGame>,
    pub cash_tourneys: Vec<CashTourney>,
    pub eliminations: Vec<Elimination>,
    pub settings: Settings,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CashGame {
    pub id: Id,
    pub date: NaiveDate,
    pub name: Option<String>,
    pub bank: Id,
    pub tourney: Option<Id>,
    pub chip_set: Vec<ChipKind>,
    pub usual_buy_in: Cents,
    pub seats: Vec<Seat>,
    pub closed: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Seat {
    pub player: Id,
    pub buy_ins: Vec<BuyIn>,
    pub count: Option<Vec<u32>>,
    /// The total marked as sent, if anything was.
    pub paid: Option<Cents>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Elimination {
    pub id: Id,
    pub date: NaiveDate,
    pub name: String,
    pub bank: Id,
    pub entrants: Vec<Entrant>,
    pub buy_in: Cents,
    pub starting_chips: u32,
    pub levels: Vec<Level>,
    pub split: Vec<u8>,
    pub stage: Stage,
    pub timer: Timer,
    pub knocked_out: Vec<Id>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Entrant {
    pub player: Id,
    pub buy_in_paid: bool,
    /// Like `Seat::paid`.
    pub prize_paid: Option<Cents>,
}

impl From<AppData> for model::AppData {
    fn from(old: AppData) -> Self {
        Self {
            players: old.players,
            cash_games: old.cash_games.into_iter().map(Into::into).collect(),
            cash_tourneys: old.cash_tourneys,
            eliminations: old.eliminations.into_iter().map(Into::into).collect(),
            settings: old.settings,
        }
    }
}

impl From<CashGame> for model::CashGame {
    fn from(old: CashGame) -> Self {
        Self {
            id: old.id,
            date: old.date,
            name: old.name,
            bank: old.bank,
            tourney: old.tourney,
            chip_set: old.chip_set,
            usual_buy_in: old.usual_buy_in,
            seats: old.seats.into_iter().map(Into::into).collect(),
            handovers: Vec::new(),
            closed: old.closed,
        }
    }
}

impl From<Seat> for model::Seat {
    fn from(old: Seat) -> Self {
        Self {
            player: old.player,
            buy_ins: old.buy_ins,
            count: old.count,
            cash_outs: Vec::new(),
            sent: old.paid.into_iter().collect(),
        }
    }
}

impl From<Elimination> for model::Elimination {
    fn from(old: Elimination) -> Self {
        Self {
            id: old.id,
            date: old.date,
            name: old.name,
            bank: old.bank,
            entrants: old.entrants.into_iter().map(Into::into).collect(),
            buy_in: old.buy_in,
            starting_chips: old.starting_chips,
            levels: old.levels,
            split: old.split,
            stage: old.stage,
            timer: old.timer,
            knocked_out: old.knocked_out,
        }
    }
}

impl From<Entrant> for model::Entrant {
    fn from(old: Entrant) -> Self {
        Self {
            player: old.player,
            buy_in_paid: old.buy_in_paid,
            prize_sent: old.prize_paid.into_iter().collect(),
        }
    }
}
