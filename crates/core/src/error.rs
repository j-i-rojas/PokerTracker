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
    ChipSetLocked,
    HasBuyIns,
    BadCount,
    /// The player has nothing to receive.
    NotAPayout,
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
    /// A paid tick that no payout explains.
    BadPaidTick,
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
