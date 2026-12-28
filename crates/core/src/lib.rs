//! Data model and rules of the poker tracker. Pure Rust: times arrive as
//! `now_ms` and IDs arrive inside actions.

mod action;
mod cash;
mod elimination;
mod error;
mod model;
mod money;
mod players;
mod stats;
mod transfer;

pub use action::Action;
pub use cash::{
    CashRow, CashSummary, Payout, PayoutList, cash_payouts, cash_summary, check_closable,
    chips_value,
};
pub use elimination::{
    EliminationSetup, Standing, TimerView, default_levels, default_split, elimination_payouts, pot,
    prizes, standings, timer_view,
};
pub use error::{CommandError, RuleError};
pub use model::*;
pub use money::{
    check_buy_in, check_chip_set, format_money, format_signed, parse_count, parse_money,
    quick_amounts, smallest_chip,
};
pub use stats::{
    EventRef, HistoryRow, LeaderRow, PlayerHistory, Scope, leaderboard, player_history,
};
pub use transfer::{
    DataSummary, FORMAT_VERSION, ImportError, ImportPreview, from_export, summarize, to_export,
    validate,
};
