use serde::{Deserialize, Serialize};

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
}

/// Why a command of the app failed.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum CommandError {
    Rule(RuleError),
    Storage(String),
    File(String),
}
