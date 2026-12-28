//! All user-facing text.

use poker_core::{
    CommandError, MAX_BUY_IN, MAX_CHIP_KINDS, MAX_CHIP_VALUE, MAX_CURRENCY_CHARS,
    MAX_LEVEL_MINUTES, MAX_LEVELS, MAX_NAME_CHARS, RuleError, format_money,
};

// Places
pub const GAMES: &str = "Games";
pub const TOURNEYS: &str = "Tourneys";
pub const PLAYERS: &str = "Players";
pub const SETTINGS: &str = "Settings";

// Shared
pub const ADD: &str = "Add";
pub const CANCEL: &str = "Cancel";
pub const CHANGE: &str = "Change";
pub const CLOSE: &str = "Close";
pub const DONE: &str = "Done";
pub const EDIT: &str = "Edit";
pub const NAME: &str = "Name";
pub const AMOUNT_BLANK: &str = "Type an amount";
pub const AMOUNT_UNREADABLE: &str = "Can't read this. Type it like 10,000";

// Games and tourneys
pub const NO_GAMES: &str = "No games yet";
pub const NO_GAMES_HELP: &str = "Start by adding the people you play with, in Players.";
pub const NO_TOURNEYS: &str = "No tourneys yet";
pub const NO_TOURNEYS_HELP: &str = "Start by adding the people you play with, in Players.";

// Players
pub const ALL_TIME: &str = "All-time results";
pub const NO_PLAYERS: &str = "No players yet";
pub const NO_PLAYERS_HELP: &str =
    "Add everyone who plays with you. You will pick from this list for each game.";
pub const NO_RESULTS: &str = "No results yet";
pub const FIRST: &str = "1st";
pub const HIDDEN: &str = "Hidden";
pub const SHOW_HIDDEN: &str = "Show hidden players";
pub const CONCEAL_HIDDEN: &str = "Don't show hidden players";
pub const ADD_PLAYER: &str = "Add player";
pub const ADD_A_PLAYER: &str = "Add a player";
pub const SAVE_NAME: &str = "Save name";
pub const HIDE_PLAYER: &str = "Hide player";
pub const HIDE_HELP: &str =
    "Hidden players can't be picked for new games. Their results stay here.";
pub const UNHIDE_PLAYER: &str = "Unhide player";
pub const UNHIDE_HELP: &str = "Puts them back on the list to pick from.";
pub const DELETE_PLAYER: &str = "Delete player";
pub const DELETE_PLAYER_HELP: &str = "They have not played yet, so no results are lost.";

pub fn leads_with(name: &str) -> String {
    format!("{name} leads with")
}

pub fn games(count: u32) -> String {
    match count {
        1 => "1 game".into(),
        _ => format!("{count} games"),
    }
}

pub fn player_added(name: &str) -> String {
    format!("{name} added. Add another, or close.")
}

pub fn edit_player(name: &str) -> String {
    format!("Edit {name}")
}

pub fn delete_player(name: &str) -> String {
    format!("Delete {name}?")
}

// Settings
pub const THEME: &str = "Theme";
pub const THEME_SYSTEM: &str = "As phone";
pub const THEME_LIGHT: &str = "Light";
pub const THEME_DARK: &str = "Dark";
pub const CURRENCY: &str = "Currency symbol";
pub const USUAL_CHIPS: &str = "Usual chips";
pub const USUAL_CHIPS_HELP: &str = "What each color is worth. New games start with these.";
pub const USUAL_BUY_IN: &str = "Usual buy-in";
pub const SAVE_SETTINGS: &str = "Save settings";
pub const SETTINGS_SAVED: &str = "Settings saved.";
pub const UNSAVED: &str = "Not saved yet.";

// Chips
pub const ADD_COLOR: &str = "Add a color";
pub const CHANGE_CHIP: &str = "Change chip";
pub const REMOVE_CHIP: &str = "Remove chip";
pub const COLOR: &str = "Color";
pub const WHITE: &str = "White";
pub const RED: &str = "Red";
pub const BLUE: &str = "Blue";
pub const BLACK: &str = "Black";
pub const GREEN: &str = "Green";
pub const YELLOW: &str = "Yellow";
pub const ORANGE: &str = "Orange";
pub const PURPLE: &str = "Purple";
pub const PINK: &str = "Pink";
pub const BROWN: &str = "Brown";

pub fn chip_value(name: &str) -> String {
    format!("{name} value")
}

// Errors
pub const CANNOT_OPEN: &str = "Your data can't be opened";

/// What went wrong and how to fix it.
pub fn error_message(error: &CommandError, currency: &str) -> String {
    match error {
        CommandError::Rule(rule) => rule_message(rule, currency),
        CommandError::Storage(code) => storage_message(code).into(),
        CommandError::File(code) => file_message(code).into(),
    }
}

fn storage_message(code: &str) -> &'static str {
    match code {
        "newer_database" => {
            "It was saved by a newer version of Poker Tracker. Install the newest version to open \
             it. Don't uninstall this one first: that would erase the data."
        }
        "damaged" => {
            "The file with your data is damaged. The app has left it as it is. Don't uninstall the \
             app or clear its data: that would erase what can still be rescued. Ask for help where \
             you got the app."
        }
        "disk_full" => "The phone is full, so this wasn't saved. Free some space and try again.",
        _ => {
            "The phone couldn't read or save your data. Check that it has free space, then close \
             the app and open it again."
        }
    }
}

fn file_message(code: &str) -> &'static str {
    match code {
        "too_large" => "That file is larger than 20 MB, so it isn't from this app. Pick another.",
        "not_text" => "That file isn't from this app. Pick another.",
        "not_saved" => "The file was not saved correctly. Save it again somewhere else.",
        _ => "The phone couldn't use that file. Try again, or pick another place.",
    }
}

pub fn rule_message(error: &RuleError, currency: &str) -> String {
    let money = |cents| format_money(cents, currency);
    match error {
        RuleError::NotFound => "This is no longer here. Go back and try again.".into(),
        RuleError::DuplicateId => "This was already saved. Go back to see it.".into(),
        RuleError::BadName => format!("Type a name of 1 to {MAX_NAME_CHARS} characters."),
        RuleError::NameTaken => {
            "Another player, maybe a hidden one, already has that name. Type a different one."
                .into()
        }
        RuleError::PlayerHasHistory => {
            "This player is part of a game, so they can't be deleted. Hide them instead.".into()
        }
        RuleError::BadCurrency => {
            format!("Type a currency symbol of 1 to {MAX_CURRENCY_CHARS} characters, such as $.")
        }
        RuleError::BadAmount => format!(
            "Check the amounts. Each must be a number like 10,000, from {} to {}.",
            money(1),
            money(MAX_BUY_IN)
        ),
        RuleError::NotAChipMultiple => {
            "The buy-in can't be paid out in chips. Make it a multiple of the smallest chip value."
                .into()
        }
        RuleError::BadChipSet => format!(
            "Check the chips. You need 1 to {MAX_CHIP_KINDS} colors, each with a name of 1 to \
             {MAX_NAME_CHARS} characters and a value from {} to {}.",
            money(1),
            money(MAX_CHIP_VALUE)
        ),
        RuleError::ChipValuesNotMultiples => {
            "Every chip value must be a multiple of the smallest one. Change the values that are \
             not."
                .into()
        }
        RuleError::AlreadySeated => "This player is already in the game.".into(),
        RuleError::GameClosed => "This game is closed. Reopen it to change it.".into(),
        RuleError::GameOpen => "This game is still open. Close it first.".into(),
        RuleError::NoBuyIns => "Nobody has bought in yet. Add money for a player first.".into(),
        RuleError::NotEveryoneCounted => {
            "Some players are not counted yet. Count everyone's chips first, even those with none."
                .into()
        }
        RuleError::ChipsDoNotMatch { difference } => {
            let amount = format_money(difference.saturating_abs(), currency);
            let problem = if *difference > 0 {
                "missing"
            } else {
                "too much"
            };
            format!("{amount} {problem}. Recount the chips before closing.")
        }
        RuleError::AlreadyCounted => {
            "This player's chips are already counted. Clear the count first.".into()
        }
        RuleError::ChipSetLocked => {
            "Chip values can't change once someone has bought in. Delete the buy-ins first.".into()
        }
        RuleError::HasBuyIns => {
            "This player has bought in. Delete their buy-ins before removing them.".into()
        }
        RuleError::BadCount => "Type whole numbers of chips, up to 100,000 of each color.".into(),
        RuleError::NotAPayout => "There is nothing to pay this player.".into(),
        RuleError::BadLevels => format!(
            "Check the blinds and starting chips. You need 1 to {MAX_LEVELS} levels of 1 to \
             {MAX_LEVEL_MINUTES} minutes, with no zeros and no big blind below its small blind."
        ),
        RuleError::BadSplit => {
            "Check the prizes. Each must be above 0%, they must add up to 100%, and there can't be \
             more of them than players."
                .into()
        }
        RuleError::NotEnoughPlayers => "Add at least two players first.".into(),
        RuleError::BuyInsNotPaid => "Tick everyone's buy-in as paid before starting.".into(),
        RuleError::NotInSetup => "This tourney has already started, so this can't change.".into(),
        RuleError::NotRunning => "This tourney is not running. Start or reopen it first.".into(),
        RuleError::NotClosed => "Close the tourney first.".into(),
        RuleError::AlreadyOut => "This player is already out.".into(),
        RuleError::OnePlayerLeft => {
            "Only one player is left. Close the tourney, or undo the last knockout.".into()
        }
        RuleError::NothingToUndo => "Nobody has been knocked out yet.".into(),
        RuleError::StillPlaying => {
            "More than one player is still in. Knock out the others first.".into()
        }
        RuleError::BadPaidTick | RuleError::BadTimer => {
            "This doesn't match the rest of the data. Go back and try again.".into()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn messages_give_amounts_in_the_chosen_currency() {
        let message = |difference| rule_message(&RuleError::ChipsDoNotMatch { difference }, "€");
        assert!(message(100_000).starts_with("€1,000 missing"));
        assert!(message(-100_000).starts_with("€1,000 too much"));
        assert!(rule_message(&RuleError::BadAmount, "€").contains("€0.01 to €10,000,000,000"));
    }

    #[test]
    fn storage_codes_have_their_own_messages() {
        let codes = ["newer_database", "damaged", "disk_full", "storage"];
        for (i, code) in codes.iter().enumerate() {
            for other in &codes[i + 1..] {
                assert_ne!(storage_message(code), storage_message(other));
            }
        }
        assert_eq!(storage_message("unexpected"), storage_message("storage"));
    }
}
