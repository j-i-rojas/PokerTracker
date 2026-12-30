use serde::{Deserialize, Serialize};

use crate::{Cents, Id, ImportError};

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
    /// Without this buy-in, more chips would have left the table than came in.
    MoreLeftThanCameIn {
        /// Undoing cash-outs of other players makes enough room.
        others: bool,
    },
    /// The player left, or bought in again, after what would change.
    LeftSince,
    /// The latest handover of the bank came from this, or the bank would change
    /// without one. `from` is the bank that left in it.
    BeforeHandover {
        from: Id,
        /// The game has to be reopened to undo it.
        closed: bool,
    },
    /// The bank that handed over left, or bought in again, after that.
    OldBankLeftSince {
        from: Id,
    },
    /// The bank that handed over was marked as paid after that.
    PaidSince {
        from: Id,
    },
    /// The bank that would leave isn't the bank, maybe since another handover.
    NotTheBank,
    /// The new bank is the bank already.
    SameBank,
    /// The bank would keep more than it holds.
    BankIsShort,
    /// The amount to transfer, or to give back, isn't the one that was shown.
    AmountChanged,
    /// Only the latest handover can be undone.
    NotTheLatest,
    ChipSetLocked,
    HasBuyIns,
    /// Money is marked as sent to the player and not settled yet.
    HasSentMoney,
    BadCount,
    /// Nothing was ever to be sent to the player, nor marked as sent.
    NotAPayout,
    /// The latest mark of money sent isn't the one to undo.
    MarksChanged,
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
    /// A handover of the bank that doesn't match the rest of the game.
    BadHandover,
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
