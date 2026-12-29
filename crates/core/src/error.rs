use serde::{Deserialize, Serialize};

use crate::{Cents, ImportError};

/// Why an action or value was refused. The UI words the message.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum RuleError {
    /// The ID matches nothing.
    NotFound,
    /// Something with this ID already exists.
    DuplicateId,
    BadName,
    NameTaken,
    PlayerHasHistory,
    BadCurrency,
    BadAmount,
    /// More than one game can hold.
    TooMuchMoney,
    BadDate,
    NotAChipMultiple,
    BadChipSet,
    ChipValuesNotMultiples,
    AlreadySeated,
    /// The action needs an open game.
    GameClosed,
    /// The action needs a closed game.
    GameOpen,
    NoBuyIns,
    NotEveryoneCounted,
    /// `difference` is the money in the bank minus the value of the chips.
    ChipsDoNotMatch {
        difference: Cents,
    },
    AlreadyCounted,
    /// The player has no chips: they never bought in, or they left.
    NotInPlay,
    /// The bank can't leave like any other player.
    IsTheBank,
    /// Chips worth `over` more than those on the table would have left.
    MoreThanOnTable {
        over: Cents,
    },
    /// The player left, or bought in again, after what would change.
    LeftSince,
    ChipSetLocked,
    HasBuyIns,
    /// Money is marked as sent to the player and not settled yet.
    HasSentMoney,
    BadCount,
    /// Nothing was ever to be sent to the player, nor marked as sent.
    NotAPayout,
    /// What was sent for a final count can be unticked only once the game is closed
    /// again.
    PaidForCount,
    BadLevels,
    BadSplit,
    NotEnoughPlayers,
    BuyInsNotPaid,
    /// The action needs an event that has not started.
    NotInSetup,
    /// The action needs a running event.
    NotRunning,
    /// The action needs a closed event.
    NotClosed,
    AlreadyOut,
    OnePlayerLeft,
    NothingToUndo,
    /// More than one player is left.
    StillPlaying,
    /// An amount marked as sent that no payout could have been.
    BadPaidTick,
    /// A time out of range.
    BadTime,
    /// A timer in a state no action leads to.
    BadTimer,
}

/// Why a command of the app failed.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum CommandError {
    Rule(RuleError),
    Storage(String),
    File(String),
    /// A picked file cannot be imported.
    Import(ImportError),
}
