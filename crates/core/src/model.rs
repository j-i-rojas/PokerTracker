use std::ops::RangeInclusive;

use chrono::NaiveDate;
use serde::{Deserialize, Serialize};

/// Money in whole cents.
pub type Cents = i64;
pub type Id = uuid::Uuid;

/// Longest player or chip name, in characters. The shortest is 1.
pub const MAX_NAME_CHARS: usize = 30;
/// Longest currency symbol, in characters. The shortest is 1.
pub const MAX_CURRENCY_CHARS: usize = 5;
/// Most chip colors in a chip set. The fewest is 1.
pub const MAX_CHIP_KINDS: usize = 20;
/// Highest value of one chip. The lowest is 1 cent.
pub const MAX_CHIP_VALUE: Cents = 10_000_000_000;
/// Most chips of one color in a count.
pub const MAX_CHIP_COUNT: u32 = 100_000;
/// Largest buy-in. The smallest is 1 cent.
pub const MAX_BUY_IN: Cents = 1_000_000_000_000;
/// Most money in one cash game or elimination tourney. No payout can be larger,
/// so every stored amount stays below 2^53, the limit of the page's numbers.
pub const MAX_POT: Cents = 1_000_000_000_000_000;
/// The latest time stored, the last millisecond of the year 9999 in UTC. The
/// earliest is 0. The page can show no more of them, nor of the dates.
pub const MAX_TIME_MS: i64 = 253_402_300_799_999;
/// The years a date can be in. They are the ones written with four digits.
pub const YEARS: RangeInclusive<i32> = 1..=9999;
/// Starting chips of a new elimination tourney.
pub const DEFAULT_STARTING_CHIPS: u32 = 5_000;
/// Most starting chips. The fewest is 1.
pub const MAX_STARTING_CHIPS: u32 = 1_000_000_000;
/// Most blind levels. The fewest is 1.
pub const MAX_LEVELS: usize = 50;
/// Longest blind level, in minutes. The shortest is 1.
pub const MAX_LEVEL_MINUTES: u32 = 600;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct AppData {
    pub players: Vec<Player>,
    pub cash_games: Vec<CashGame>,
    pub cash_tourneys: Vec<CashTourney>,
    pub eliminations: Vec<Elimination>,
    pub settings: Settings,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Player {
    pub id: Id,
    pub name: String,
    pub hidden: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ChipKind {
    pub name: String,
    /// `#rrggbb`
    pub color: String,
    pub value: Cents,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Settings {
    pub currency: String,
    pub theme: Theme,
    pub chip_set: Vec<ChipKind>,
    pub usual_buy_in: Cents,
}

impl Default for Settings {
    fn default() -> Self {
        let chip = |name: &str, color: &str, value| ChipKind {
            name: name.to_string(),
            color: color.to_string(),
            value,
        };
        Self {
            currency: "$".to_string(),
            theme: Theme::System,
            chip_set: vec![
                chip("White", "#d9d9d9", 10_000),
                chip("Red", "#ff2d4d", 50_000),
                chip("Blue", "#1560ff", 100_000),
                chip("Black", "#222222", 500_000),
            ],
            usual_buy_in: 1_000_000,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Theme {
    System,
    Light,
    Dark,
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
    /// Each time the bank left and another player became the bank, in order.
    pub handovers: Vec<Handover>,
    pub closed: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Seat {
    pub player: Id,
    pub buy_ins: Vec<BuyIn>,
    /// Chips of each color, in the order of the game's `chip_set`. `None` means
    /// not counted yet.
    pub count: Option<Vec<u32>>,
    /// Each time the player left the game with their chips, in order.
    pub cash_outs: Vec<CashOut>,
    /// What was marked as sent to the player: the total each time, the latest last.
    /// None means nothing yet, and a zero that all of it came back. A payout is
    /// ticked if the latest is that amount.
    pub sent: Vec<Cents>,
}

impl Seat {
    /// The player has a buy-in newer than their last cash-out, so there may be
    /// chips to count.
    pub fn in_play(&self) -> bool {
        self.buy_ins.len() > self.cashed_buy_ins()
    }

    /// How many buy-ins, the first ones, came before the last cash-out.
    pub(crate) fn cashed_buy_ins(&self) -> usize {
        self.cash_outs.last().map_or(0, |last| last.buy_ins)
    }

    /// The player left with their chips and hasn't bought in again.
    pub(crate) fn has_left(&self) -> bool {
        !self.cash_outs.is_empty() && !self.in_play()
    }
}

/// A player leaving an open game with their chips.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CashOut {
    pub id: Id,
    /// Chips of each color, like `Seat::count`.
    pub counts: Vec<u32>,
    pub at_ms: i64,
    /// How many buy-ins the seat had then. The order of buy-ins and cash-outs
    /// comes from this, since the clock can go back.
    pub buy_ins: usize,
}

/// The bank leaving an open game, and sending the money to the next bank.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Handover {
    pub id: Id,
    pub from: Id,
    pub to: Id,
    /// The value of all the cash-outs of `from`, which became the latest of their
    /// `sent`.
    pub kept: Cents,
    /// What was sent to `to`: all that `from` held, minus `kept`.
    pub amount: Cents,
    pub at_ms: i64,
    /// The cash-out made with it, if `from` was in play. It has the same ID.
    pub cash_out: Option<Id>,
    /// How many entries the `sent` of `from` had before.
    pub from_sent: usize,
    /// What existed once this was recorded, for the seats with buy-ins or money
    /// marked as sent. `amount` came from it, so it can't change while this stands.
    pub before: Vec<SeatMark>,
}

/// How many entries of each kind a seat had.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SeatMark {
    pub player: Id,
    pub buy_ins: usize,
    pub cash_outs: usize,
    pub sent: usize,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BuyIn {
    pub id: Id,
    pub amount: Cents,
    pub at_ms: i64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CashTourney {
    pub id: Id,
    pub name: String,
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
    /// Percentage of the pot for each paid place, first place first.
    pub split: Vec<u8>,
    pub stage: Stage,
    pub timer: Timer,
    /// First out first.
    pub knocked_out: Vec<Id>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Entrant {
    pub player: Id,
    pub buy_in_paid: bool,
    /// What was marked as sent, like `Seat::sent`.
    pub prize_sent: Vec<Cents>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Level {
    pub small: u32,
    pub big: u32,
    pub minutes: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Stage {
    Setup,
    Running,
    Closed,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Timer {
    pub level: usize,
    pub elapsed_ms: i64,
    pub running_since: Option<i64>,
}
