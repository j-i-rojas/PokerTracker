//! All user-facing text.

use chrono::{Datelike, NaiveDate};
use poker_core::{
    Cents, CommandError, Correction, ImportError, Level, MAX_BUY_IN, MAX_CHIP_KINDS,
    MAX_CHIP_VALUE, MAX_CURRENCY_CHARS, MAX_LEVEL_MINUTES, MAX_LEVELS, MAX_NAME_CHARS, MAX_POT,
    Payout, RuleError, format_money,
};

// Places
pub const GAMES: &str = "Games";
pub const TOURNEYS: &str = "Tourneys";
pub const PLAYERS: &str = "Players";
pub const SETTINGS: &str = "Settings";

// Updates, and the two apps
/// Beside the title of the main screens of that app.
pub const PRE: &str = "PRE";
pub const DOWNLOAD: &str = "Download";
pub const LATER: &str = "Later";
pub const UPDATE_HELP: &str =
    "Your browser downloads it; open the file and choose Update. Your data stays.";
pub const NO_BROWSER: &str = "Your browser couldn't be opened. Try again.";
pub const THIS_APP: &str = "This app";
pub const TRY_PRE: &str = "Try the pre-release";
pub const DOWNLOAD_PRE: &str = "Download PRE";
pub const PRE_MAY_BREAK: &str = "This version may break.";
pub const PRE_MAY_BREAK_HELP: &str = "It is where new things are tested, and it can lose what you \
                                      record in it. It installs as a separate app, Poker Tracker \
                                      PRE, with its own data. This app and your history stay as \
                                      they are. Record real nights here. To try it with your \
                                      games, export here and import there.";
pub const LOOKING: &str = "Looking for the download…";
pub const NO_PRE: &str =
    "There is no pre-release to download right now. Check your connection, or try later.";
pub const THIS_IS_PRE: &str = "This is the pre-release.";
pub const THIS_IS_PRE_HELP: &str = "To go back, open Poker Tracker: it still has its own data. You \
                                    can uninstall this app; that erases only what you recorded \
                                    here. To take games with you, export here and import there. \
                                    That replaces everything there, and works only if that \
                                    version can already read them.";
pub const DOWNLOAD_STABLE: &str = "Download the stable app";
pub const NO_STABLE: &str =
    "There is no stable app to download right now. Check your connection, or try later.";

pub fn version(version: &str) -> String {
    format!("Version {version}")
}

pub fn version_available(version: &str) -> String {
    format!("Version {version} is available.")
}

// Shared
pub const ADD: &str = "Add";
pub const CANCEL: &str = "Cancel";
pub const CHANGE: &str = "Change";
pub const CLOSE: &str = "Close";
pub const DONE: &str = "Done";
pub const EDIT: &str = "Edit";
pub const NAME: &str = "Name";
pub const SAVE: &str = "Save";
pub const DELETE: &str = "Delete";
pub const AMOUNT_BLANK: &str = "Type an amount";
pub const AMOUNT_UNREADABLE: &str = "Can't read this. Type it like 10,000";
/// The hint of an amount out of range.
pub fn amount_up_to(max: &str) -> String {
    format!("Above zero, {max} at most")
}
pub const COUNT_UNREADABLE: &str = "Whole number, 100,000 at most";
pub const CHOOSE_PLAYER: &str = "Choose a player";
pub const NONE: &str = "None";

// Something that is no longer there
pub const NOT_HERE_HELP: &str = "It may have been deleted.";
pub const GAME_NOT_HERE: &str = "This game isn't here";
pub const GO_TO_GAMES: &str = "Go to Games";
pub const TOURNEY_NOT_HERE: &str = "This tourney isn't here";
pub const GO_TO_TOURNEYS: &str = "Go to Tourneys";
pub const PLAYER_NOT_HERE: &str = "This player isn't here";
pub const PLAYER_NOT_HERE_HELP: &str = "They may have been deleted.";
pub const GO_TO_PLAYERS: &str = "Go to Players";

const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

/// Such as `25 Dec`, or `25 Dec 2025` outside `this_year`.
pub fn day(date: NaiveDate, this_year: i32) -> String {
    let month = MONTHS[date.month0() as usize];
    if date.year() == this_year {
        format!("{} {month}", date.day())
    } else {
        format!("{} {month} {}", date.day(), date.year())
    }
}

/// A number of chips, with its thousands apart. Money looks the same but for the
/// symbol.
fn number(chips: u32) -> String {
    format_money(Cents::from(chips) * 100, "")
}

// Games
pub const NO_GAMES: &str = "No games yet";
pub const NO_GAMES_HELP: &str = "Start one, and add the people you play with on the way.";
pub const NEW_GAME: &str = "New game";
pub const CASH_GAME: &str = "Cash game";
pub const OPEN: &str = "Open";

pub fn players_open(count: usize) -> String {
    match count {
        1 => "1 player, open".into(),
        _ => format!("{count} players, open"),
    }
}

pub fn cash_game_on(day: &str) -> String {
    format!("{day}, cash game")
}

// Setting up and editing a cash game
pub const NEW_CASH_GAME: &str = "New cash game";
pub const DATE: &str = "Date";
pub const OPTIONAL_NAME: &str = "Name (optional)";
pub const NAME_AND_DATE: &str = "Name and date";
pub const BANK: &str = "Bank";
pub const CHANGE_BANK: &str = "Change bank";
pub const CHANGE_BANK_HELP: &str = "Only to fix a wrong choice. No money moves.";
pub const BANK_HELP: &str = "Who holds the money and pays at the end. They don't have to play.";
pub const BANK_MISSING: &str = "Choose who holds the money.";
pub const WHO_PLAYS: &str = "Who plays";
pub const NOBODY_TO_PICK: &str = "Nobody to pick yet. Add the first player below.";
pub const NEW_PLAYER: &str = "New player";
pub const CHIPS: &str = "Chips";
pub const CHIPS_UNREADABLE: &str = "Some values need fixing";
pub const START_GAME: &str = "Start game";
pub const EDIT_GAME: &str = "Edit game";
pub const SAVE_CHANGES: &str = "Save changes";
pub const CHANGES_SAVED: &str = "Changes saved.";
pub const DELETE_GAME: &str = "Delete game";
pub const DELETE_GAME_HELP: &str =
    "Its buy-ins, counts, results and payments are erased. This can't be undone.";

pub fn chips_summary(colors: usize, smallest: &str) -> String {
    match colors {
        1 => format!("1 color, worth {smallest}"),
        _ => format!("{colors} colors, the smallest worth {smallest}"),
    }
}

pub fn delete_game(name: &str) -> String {
    format!("Delete {name}?")
}

// Cash game
pub const IN_THE_BANK: &str = "In the bank";
pub const ADD_MONEY: &str = "Add money";
pub const COUNT_CHIPS: &str = "Count chips";
pub const NOBODY_SEATED: &str = "Nobody is playing yet";
pub const NOBODY_SEATED_HELP: &str = "Add the players first, then the money each one hands over.";
pub const EVERYONE_SEATED: &str = "Everyone on your list is already in this game.";
pub const NO_MONEY_IN: &str = "No money in yet";
pub const CASH_OUT: &str = "Cash out";
pub const CASH_OUT_HELP: &str = "For someone who leaves now: count their chips.";
pub const BANK_CASH_OUT_HELP: &str =
    "If the bank leaves now, someone else becomes the bank and gets the money.";
pub const CHANGE_COUNT: &str = "Change count";
pub const CLEAR_COUNT: &str = "Clear count";
pub const COUNTED_HELP: &str = "Clear the count to add money or delete a buy-in.";
pub const CLEAR_COUNT_HELP: &str =
    "Clear the count to add money. Their chips will have to be counted again at the end.";
pub const CLEAR_ONLY_HELP: &str = "Their chips will have to be counted again.";
pub const LEFT: &str = "Left";
pub const BUY_IN_AGAIN: &str = "Buy in again";
pub const UNDO_CASH_OUT: &str = "Undo cash-out";
pub const LEFT_WITH_TRANSFER: &str =
    "Their cash-out is part of a bank transfer. To undo it, undo that transfer.";
pub const LEFT_WITH_OLDER_TRANSFER: &str = "Their cash-out is part of a bank transfer. To undo it, \
                                            undo the later transfers first, then that one.";
pub const UNDO_EARLIER_CASH_OUT: &str = "To undo an earlier cash-out, undo the last one first.";
pub const REMOVE_FROM_GAME: &str = "Remove from game";
pub const DELETE_BUY_IN: &str = "Delete buy-in";

pub fn is_the_bank(name: &str) -> String {
    format!("{name} is the bank")
}

pub fn add_money_for(name: &str) -> String {
    format!("Add money for {name}")
}

/// What a player has put in, for a list. `out` is what they left with, all the
/// times, and `counted` the value of the chips they have now.
pub fn put_in(buy_ins: usize, total: &str, out: Option<&str>, counted: Option<&str>) -> String {
    if buy_ins == 0 {
        return NO_MONEY_IN.into();
    }
    let mut text = format!("{total} in");
    match (buy_ins, counted) {
        (1, _) | (_, Some(_)) => {}
        (2, None) if out.is_none() => text += ", 1 rebuy",
        (_, None) if out.is_none() => text += &format!(", {} rebuys", buy_ins - 1),
        _ => {}
    }
    if let Some(out) = out {
        text += &format!(", {out} out");
    }
    if let Some(counted) = counted {
        text += &format!(", counted {counted}");
    }
    text
}

pub fn left_at(time: &str, value: &str) -> String {
    format!("Left at {time} with {value}.")
}

/// For someone who came back: `buy_ins` is how many times they bought in since, and
/// `several` if they left more than once.
pub fn undo_after_return(buy_ins: usize, counted: bool, several: bool) -> String {
    let which = if several { "the last" } else { "that" };
    let clear = if counted { "clear the count and " } else { "" };
    let last = match buy_ins {
        1 => "buy-in".into(),
        _ => format!("{buy_ins} buy-ins"),
    };
    format!("To undo {which} cash-out, {clear}delete the last {last} first.")
}

pub fn undo_cash_out(name: &str) -> String {
    format!("Undo {name}'s cash-out?")
}

pub fn undo_cash_out_help(name: &str, sent: Option<&str>) -> String {
    let back = format!("{name} is in the game again, with chips to count.");
    match sent {
        Some(sent) => format!("{back} The {sent} marked as sent stays marked."),
        None => back,
    }
}

// Cashing out
pub const CHIPS_COUNTED: &str = "Chips counted";
pub const LEFT_WITH_BEFORE: &str = "Left with before";
pub const SENT_BEFORE: &str = "Sent before";
pub const NO_CHIPS_HELP: &str = "If they have chips, cancel and count them first.";

pub fn cashes_out(name: &str) -> String {
    format!("{name} cashes out")
}

/// Goes before an amount.
pub fn sends(from: &str, to: &str) -> String {
    format!("{from} sends {to}")
}

pub fn nothing_to_send(name: &str) -> String {
    format!("Nothing to send to {name}")
}

pub fn leaves_with_nothing(name: &str) -> String {
    format!("Does {name} leave with no chips?")
}

// The bank leaving
pub const HAND_OVER_BANK: &str = "Hand over the bank";
pub const BANK_HOLDS: &str = "Bank holds";
pub const NEW_BANK: &str = "New bank";
pub const THE_NEW_BANK: &str = "the new bank";
pub const MONEY_SENT: &str = "Money sent";
pub const MONEY_SENT_HELP: &str = "Send the money first. The bank changes once you tap Money sent.";
pub const CHOOSE_NEW_BANK: &str = "Choose the new bank.";
pub const BANK_TRANSFERS: &str = "Bank transfers";
pub const COUNTS_WHAT_CAME_SINCE: &str =
    "This includes the buy-ins and payments since the transfer.";

pub fn not_playing(name: &str) -> String {
    format!("{name} has no chips to count.")
}

pub fn was_before(amount: &str) -> String {
    format!("It was {amount} when you tapped Money sent.")
}

pub fn transfer(from: &str, to: &str) -> String {
    format!("{from} → {to}")
}

pub fn undo_transfer(from: &str, to: &str) -> String {
    format!("Undo the transfer from {from} to {to}")
}

/// `returns` is what goes back. Below zero, it is the old bank that sends.
pub fn undo_transfer_help(returns: Cents, from: &str, to: &str, cashed_out: bool) -> String {
    let money = match returns {
        0 => "There is no money to send back.".into(),
        1.. => format!("{to} has to send the money back to {from}."),
        _ => format!("{to} paid more than they got, so {from} has to send them the rest."),
    };
    if cashed_out {
        format!("{money} {from} is the bank again, and {from}'s cash-out is undone.")
    } else {
        format!("{money} {from} is the bank again.")
    }
}

/// `from` is the bank that left.
pub fn before_handover(from: &str, closed: bool) -> String {
    let first = if closed {
        "Reopen the game and undo that transfer first."
    } else {
        "Undo that transfer first."
    };
    format!("This was recorded before {from} handed over the bank. {first}")
}

/// Why a transfer can't be undone. `from` is the bank that left in it.
pub fn old_bank_left_since(from: &str) -> String {
    format!("{from} left or bought in again after that. Undo that first.")
}

pub fn old_bank_paid_since(from: &str) -> String {
    format!("{from} was marked as paid after that. Undo that payment first.")
}

pub fn already_counted(name: &str) -> String {
    format!("{name} is already counted")
}

pub fn clear_count(name: &str) -> String {
    format!("Clear {name}'s count?")
}

pub fn delete_amount_from(amount: &str, time: &str) -> String {
    format!("Delete {amount} from {time}")
}

pub fn delete_buy_in(amount: &str, name: &str) -> String {
    format!("Delete {amount} from {name}?")
}

pub fn delete_buy_in_help(amount: &str, time: &str) -> String {
    format!("Recorded at {time}. The bank will hold {amount} less.")
}

// Buy-in
pub fn adds_money(name: &str) -> String {
    format!("{name} adds money")
}

pub fn money_received(currency: &str) -> String {
    format!("Money received ({currency})")
}

pub fn not_a_multiple(smallest: &str) -> String {
    format!("Must be a multiple of {smallest}, the smallest chip.")
}

pub fn hand_over(amount: &str) -> String {
    format!("Hand over chips worth {amount}")
}

pub fn add_amount(amount: &str) -> String {
    format!("Add {amount}")
}

// Counting
pub const COUNT_THE_CHIPS: &str = "Count the chips";
pub const COUNTED: &str = "Counted";
pub const NOT_COUNTED: &str = "Not counted";
pub const SAVE_COUNT: &str = "Save count";
pub const WHOLE_NUMBERS: &str = "Whole numbers only";
pub const NOT_FINISHED: &str = "Not finished";
pub const CAN_CLOSE: &str = "You can close the game.";
pub const CLOSE_GAME: &str = "Close game";

pub fn is_in_the_bank(amount: &str) -> String {
    format!("{amount} is in the bank")
}

/// Once some of it was sent to players who left.
pub fn was_bought_in(amount: &str) -> String {
    format!("{amount} was bought in")
}

/// `about`, for someone who left before and came back.
pub fn and_left_before(about: &str, amount: &str) -> String {
    format!("{about}. Left with {amount} before.")
}

pub fn chips_of(name: &str) -> String {
    format!("{name}'s chips")
}

pub fn chips_colored(color: &str) -> String {
    format!("{color} chips")
}

pub fn player_has(name: &str) -> String {
    format!("{name} has")
}

pub fn still_to_count(players: usize, counted: &str) -> String {
    let players = match players {
        1 => "1 player".into(),
        _ => format!("{players} players"),
    };
    format!("{players} still to count. {counted} counted so far.")
}

/// `difference` is the money in the bank minus the value of the chips.
pub fn difference(difference: Cents, currency: &str) -> String {
    let amount = format_money(difference.saturating_abs(), currency);
    if difference > 0 {
        format!("{amount} missing")
    } else {
        format!("{amount} too much")
    }
}

pub fn all_match(amount: &str) -> String {
    format!("All {amount} match")
}

pub fn counted(amount: &str) -> String {
    format!("{amount} counted.")
}

/// Who could be behind chips that don't match.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Suspects {
    /// Nobody cashed out.
    Counts,
    CountsAndCashOuts,
    /// Nobody has chips any more.
    CashOuts,
}

/// Why a game can't be closed yet, next to the figures that show it.
pub fn cannot_close(error: &RuleError, suspects: Suspects, currency: &str) -> String {
    match error {
        RuleError::NoBuyIns => "Nobody has bought in yet.".into(),
        RuleError::NotEveryoneCounted => "Count everyone before closing.".into(),
        RuleError::ChipsDoNotMatch { .. } => match suspects {
            Suspects::Counts => "Recount before closing.",
            Suspects::CountsAndCashOuts => {
                "Recount before closing. Or undo a wrong cash-out: go back and tap the player in \
                 the game."
            }
            Suspects::CashOuts => {
                "Nobody is left to recount. Undo the wrong cash-out: go back and tap the player in \
                 the game."
            }
        }
        .into(),
        _ => rule_message(error, currency),
    }
}

// Payouts
pub const NOBODY_TO_PAY: &str = "Nobody to pay";
pub const EARNINGS_TONIGHT: &str = "Earnings tonight";
pub const REOPEN_GAME: &str = "Reopen game";
pub const REOPEN_TITLE: &str = "Reopen this game?";
pub const REOPEN_HELP: &str = "It leaves the results until you close it again. The app remembers \
                               the money you marked as sent. If a payout is different after that, \
                               it says how much more to send, or how much to ask back.";
pub const KEPT: &str = "Kept";
pub const WHEN_COUNTED: &str = "Settled once their chips are counted.";
pub const UNDO_CAME_BACK: &str = "Undo: money came back";

pub fn pays_out(bank: &str) -> String {
    format!("{bank} pays out")
}

pub fn keeps(bank: &str) -> String {
    format!("{bank} keeps")
}

/// Marking a payment as sent, or as not `sent`, failed. The message stays, so it
/// says what happened and not how things are.
pub fn payment_not_saved(name: &str, sent: bool) -> String {
    let marked = if sent { "marked" } else { "unmarked" };
    format!("{name}'s payment couldn't be {marked} as sent")
}

pub fn sent(sent: &str, to_send: &str) -> String {
    format!("{sent} of {to_send} sent")
}

/// Like `sent`, when some of what was sent is not what the payouts are now. In short
/// lines, so that a tick that changes an amount doesn't move the rows below.
pub fn sent_with_corrections(
    sent: &str,
    to_send: &str,
    still_to_send: &str,
    to_get_back: &str,
) -> String {
    format!(
        "{sent} marked as sent.\nThe payouts are {to_send} in all.\nStill to send: \
         {still_to_send}.\nTo get back: {to_get_back}."
    )
}

/// What there is to know about money sent before, if anything.
pub fn payment_note(row: &Payout, currency: &str) -> Option<String> {
    let money = |cents| format_money(cents, currency);
    let sent = money(row.sent);
    let mut notes = Vec::new();
    // Or a mistaken "it came back" could have them paid twice.
    let most = row.earlier.iter().copied().max().unwrap_or(0);
    if row.sent == 0 && most > 0 {
        notes.push(format!("{} was sent before and came back.", money(most)));
    } else if most > row.sent {
        notes.push(format!(
            "{} was sent before, and part of it came back.",
            money(most)
        ));
    }
    let before = if most > row.sent {
        format!("Now {sent} counts as sent.")
    } else if row.sent == row.kept {
        format!("{sent} kept before.")
    } else {
        format!("{sent} sent before.")
    };
    match row.correction {
        Some(Correction::SendMore(more)) => {
            notes.push(format!("{before} Send {} more.", money(more)));
        }
        Some(Correction::GetBack(less)) => {
            notes.push(format!("{before} Ask for {} back.", money(less)));
        }
        Some(Correction::ReturnToBank(_)) => notes.push(format!(
            "{before} This player is the bank now, so it goes back to the bank's money."
        )),
        Some(Correction::WhenCounted) => notes.push(WHEN_COUNTED.into()),
        None if row.kept > 0 && row.sent > row.kept => {
            notes.push(format!("{} of it kept as the bank.", money(row.kept)));
        }
        None => {}
    }
    (!notes.is_empty()).then(|| notes.join(" "))
}

/// A payment in an open game, before its amount: who sends money to whom, or did.
pub fn payment(row: &Payout, name: &str, bank: &str) -> (String, Cents) {
    match row.correction {
        Some(Correction::SendMore(more)) => (sends(bank, name), more),
        Some(Correction::GetBack(less)) => (sends(name, bank), less),
        Some(Correction::ReturnToBank(all)) => (format!("{name} puts back in the bank"), all),
        Some(Correction::WhenCounted) => (sent_to(name), row.sent),
        None if !row.paid => (sends(bank, name), row.amount),
        None if row.sent == 0 => (nothing_to_send(name), 0),
        None => (sent_to(name), row.sent),
    }
}

fn sent_to(name: &str) -> String {
    format!("Sent to {name}")
}

/// Whether the latest mark says that money came back, all of it or a part.
fn came_back(row: &Payout) -> bool {
    row.earlier.last().is_some_and(|before| *before > row.sent)
}

/// Takes back the latest mark.
pub fn undo_sent(row: &Payout, currency: &str) -> String {
    if came_back(row) {
        return UNDO_CAME_BACK.into();
    }
    format!("Undo {} sent", format_money(row.sent, currency))
}

pub fn undo_sent_title(row: &Payout, name: &str, currency: &str) -> String {
    if came_back(row) {
        return format!("Undo that {name}'s money came back?");
    }
    format!("Undo {} sent to {name}?", format_money(row.sent, currency))
}

pub fn undo_sent_help(row: &Payout, name: &str, currency: &str) -> String {
    let before = row.earlier.last().copied().unwrap_or(0);
    // Without a tick for it yet, undoing is how returned money is recorded.
    let when = if row.correction == Some(Correction::WhenCounted) && !came_back(row) {
        "Only if it was marked by mistake, or the money came back."
    } else {
        "Only if it was marked by mistake."
    };
    let then = if before == 0 {
        format!("Then nothing counts as sent to {name}.")
    } else {
        let before = format_money(before, currency);
        format!("Then {before} counts as sent to {name}, as before.")
    };
    format!("{when} {then}")
}

/// Money marked as sent to a player of an open game.
pub fn already_sent(amount: &str) -> String {
    format!("{amount} was marked as sent to this player.")
}

// Tourneys
pub const NO_TOURNEYS: &str = "No tourneys yet";
pub const NO_TOURNEYS_HELP: &str = "A cash tourney adds up the results of several cash games, such as all those of a summer. An \
     elimination tourney is one event, played until one player is left.";
pub const CASH_TOURNEYS: &str = "Cash tourneys";
pub const CASH_GAMES: &str = "Cash games";
pub const ELIMINATION_TOURNEYS: &str = "Elimination tourneys";
pub const NEW_TOURNEY: &str = "New tourney";
pub const NEW_CASH_TOURNEY: &str = "New cash tourney";
pub const CREATE_TOURNEY: &str = "Create tourney";
pub const NOBODY_AHEAD: &str = "Nobody is ahead";
pub const CASH_TOURNEY: &str = "Cash tourney";
pub const OPTIONAL_CASH_TOURNEY: &str = "Cash tourney (optional)";
pub const EMPTY_TOURNEY: &str = "No games here yet";
pub const EMPTY_TOURNEY_HELP: &str = "Add a new cash game, or one you already played.";
pub const OPEN_GAMES_HELP: &str = "Open games count once they are closed.";
pub const ADD_A_GAME: &str = "Add a game";
pub const EXISTING_GAME: &str = "Existing game";
pub const CHOOSE_GAME: &str = "Choose a game";
pub const NO_OTHER_GAMES: &str = "There are no other cash games.";
pub const MOVE_GAME: &str = "Move game";
pub const EDIT_TOURNEY: &str = "Edit tourney";
pub const DELETE_TOURNEY: &str = "Delete tourney";
pub const DELETE_TOURNEY_HELP: &str = "Its leaderboard goes away. Its games are kept.";

pub fn cash_tourney_with(games: usize) -> String {
    format!("Cash tourney, {}", self::games(games))
}

pub fn in_cash_tourney(name: &str) -> String {
    format!("Cash tourney: {name}")
}

/// When a game was, and the tourney it is in.
pub fn day_in(day: &str, tourney: &str) -> String {
    format!("{day}, in {tourney}")
}

pub fn move_game(name: &str) -> String {
    format!("Move {name}?")
}

pub fn move_game_help(from: &str, to: &str) -> String {
    format!("It is in {from} now. It will count in {to} instead.")
}

pub fn delete_tourney(name: &str) -> String {
    format!("Delete {name}?")
}

// The TV
/// What a screen reader says of the Cast button.
pub const SHOW_ON_TV: &str = "Show on a TV";
pub const WHAT_TV_SHOWS: &str = "What the TV shows";
pub const STOP: &str = "Stop";
pub const SHOW_THIS: &str = "Show this";
pub const RANKING: &str = "Ranking";
pub const CANT_FIND_TVS: &str = "Poker Tracker can't find TVs without access to nearby devices. \
                                 Allow it in Android's settings, under Apps.";

pub fn on_tv(tv: &str) -> String {
    format!("On {tv}")
}

/// `name` is that of a tourney.
pub fn tv_shows(tv: &str, name: &str) -> String {
    format!("{tv} shows {name}")
}

pub fn connecting_to(tv: &str) -> String {
    format!("Connecting to {tv}")
}

pub fn reconnecting_to(tv: &str, has_clock: bool) -> String {
    let clock = if has_clock {
        " Its clock keeps running."
    } else {
        ""
    };
    format!("Reconnecting to {tv}.{clock}")
}

pub fn tv_not_reached(tv: &str) -> String {
    format!("{tv} couldn't be reached. If it still shows the game, close it with the TV's remote.")
}

// The stats of a cash tourney
pub const BOARD: &str = "Board";
pub const STATS: &str = "Stats";
pub const BOARD_OR_STATS: &str = "What to show";
pub const WINNINGS_BY_GAME: &str = "Winnings by game";
pub const RUNNING_TOTAL: &str = "Running total";
pub const EACH_NIGHT: &str = "Each night";
pub const WHO_IS_SHOWN: &str = "Players in the chart";
pub const PREVIOUS_GAME: &str = "Previous game";
pub const NEXT_GAME: &str = "Next game";
/// Before the first game of a player.
pub const NOT_YET: &str = "No games yet";
pub const DID_NOT_PLAY: &str = "Didn't play";
pub const AWARDS: &str = "Awards";
pub const MOST_REBUYS: &str = "Most rebuys";
pub const WINNING_STREAK: &str = "Winning streak";
pub const MOST_NIGHTS_WON: &str = "Most nights won";
pub const BIGGEST_COMEBACK: &str = "Biggest comeback";

pub fn up_to_lines(most: usize) -> String {
    format!("The chart fits {most} players. Take one off to add another.")
}

/// What a screen reader says instead of the drawing.
pub fn race_chart<'a>(names: impl Iterator<Item = &'a str>) -> String {
    let names: Vec<&str> = names.collect();
    format!(
        "Chart of {}. The amounts of each game are below.",
        names.join(", ")
    )
}

pub fn after_game(number: usize, when: &str) -> String {
    format!("After game {number}: {when}")
}

pub fn game_number(number: usize, when: &str) -> String {
    format!("Game {number}: {when}")
}

pub fn rebuys(count: usize) -> String {
    match count {
        1 => "1 rebuy".into(),
        _ => format!("{count} rebuys"),
    }
}

pub fn in_a_row(nights: usize) -> String {
    format!("{nights} nights in a row")
}

pub fn ahead_on(won: usize, played: usize) -> String {
    format!("Ahead on {won} of {played}")
}

/// Too many hold an award to name them.
pub fn many_players(count: usize) -> String {
    format!("{count} players")
}

/// What several people won alike.
pub fn nights_each(nights: usize) -> String {
    match nights {
        1 => "1 night each".into(),
        _ => format!("{nights} nights each"),
    }
}

pub fn climbed(from: &str, from_game: usize, to: &str, to_game: usize) -> String {
    format!("From {from} after game {from_game} to {to} after game {to_game}")
}

// Elimination tourneys in lists
pub const ELIMINATION_TOURNEY: &str = "Elimination tourney";
pub const NOT_STARTED: &str = "not started";

pub fn elimination_that_is(progress: &str) -> String {
    format!("Elimination, {progress}")
}

pub fn elimination_on(day: &str) -> String {
    format!("{day}, elimination")
}

pub fn day_and_progress(day: &str, progress: &str) -> String {
    format!("{day}, {progress}")
}

pub fn won(name: &str) -> String {
    format!("{name} won")
}

pub fn won_but_open(name: &str) -> String {
    format!("{name} won, not closed yet")
}

// Setting up and editing an elimination tourney
pub const NEW_ELIMINATION: &str = "New elimination tourney";
pub const BUY_IN: &str = "Buy-in";
pub const BUY_IN_HELP: &str = "Everyone pays it once, to the bank. There are no rebuys.";
pub const BUY_IN_CLEARS_TICKS: &str = "Saving a new buy-in clears the paid ticks.";
pub const STARTING_CHIPS: &str = "Starting chips";
pub const BLIND_LEVELS: &str = "Blind levels";
pub const LEVELS_UNREADABLE: &str = "Some levels need fixing";
pub const MINUTES_FOR_ALL: &str = "Minutes for every level";
pub const DIFFERENT: &str = "Different";
pub const SMALL_BLIND: &str = "Small blind";
pub const BIG_BLIND: &str = "Big blind";
pub const BIG_BLIND_TOO_LOW: &str = "Below the small blind";
pub const MINUTES: &str = "Minutes";
pub const ADD_LEVEL: &str = "Add a level";
pub const PRIZE_SPLIT: &str = "Prize split";
pub const DELETE_ELIMINATION_HELP: &str =
    "Its players, places, prizes and payments are erased. This can't be undone.";

/// Such as `8 levels, 15 minutes each`.
pub fn levels_summary(levels: &[Level]) -> String {
    let minutes = levels.iter().map(|level| level.minutes);
    let shortest = minutes.clone().min().unwrap_or_default();
    let longest = minutes.max().unwrap_or_default();
    let count = match levels.len() {
        1 => "1 level".into(),
        count => format!("{count} levels"),
    };
    match (shortest, longest) {
        (1, 1) => format!("{count}, 1 minute each"),
        _ if shortest == longest => format!("{count}, {longest} minutes each"),
        _ => format!("{count}, {shortest} to {longest} minutes each"),
    }
}

pub fn small_blind_of(level: usize) -> String {
    format!("Level {level} small blind")
}

pub fn big_blind_of(level: usize) -> String {
    format!("Level {level} big blind")
}

pub fn minutes_of(level: usize) -> String {
    format!("Level {level} minutes")
}

pub fn remove_level(level: usize) -> String {
    format!("Remove level {level}")
}

pub fn whole_number(max: u32) -> String {
    format!("Whole number from 1 to {}", number(max))
}

/// Such as `1st`, for a place.
pub fn place(place: usize) -> String {
    let ending = match (place % 10, place % 100) {
        (1, rest) if rest != 11 => "st",
        (2, rest) if rest != 12 => "nd",
        (3, rest) if rest != 13 => "rd",
        _ => "th",
    };
    format!("{place}{ending}")
}

/// The part of the pot for a place.
pub fn share_of(place: usize) -> String {
    format!("{} place, %", self::place(place))
}

pub fn add_place(place: usize) -> String {
    format!("Add {} place", self::place(place))
}

pub fn remove_place(place: usize) -> String {
    format!("Remove {} place", self::place(place))
}

pub fn split_total(total: u64) -> String {
    match total {
        100 => "Total 100%".into(),
        _ => format!("Total {total}%, but it must be 100%."),
    }
}

fn shares(split: &[u8]) -> String {
    let split: Vec<String> = split.iter().map(u8::to_string).collect();
    split.join(" / ")
}

/// Offers another split.
pub fn use_split(split: &[u8]) -> String {
    format!("Use {}", shares(split))
}

fn places_and_people(places: usize, players: usize) -> String {
    let places = match places {
        1 => "1 place".into(),
        _ => format!("{places} places"),
    };
    match players {
        1 => format!("{places}, but only 1 person plays"),
        _ => format!("{places}, but only {players} people play"),
    }
}

pub fn too_many_places(places: usize, players: usize) -> String {
    format!("This pays {}.", places_and_people(places, players))
}

// Before an elimination tourney starts
pub const POT: &str = "Pot";
pub const WHO_PAID: &str = "Who has paid the bank";
pub const START_TOURNEY: &str = "Start tourney";

pub fn each_paid(buy_in: &str, paid: usize, players: usize) -> String {
    format!("{buy_in} each, {paid} of {players} paid")
}

pub fn start_with_chips(chips: u32) -> String {
    format!("Everyone starts with {} chips", number(chips))
}

/// Why a tourney with `places` paid places and `players` players can't start.
pub fn cannot_start(error: &RuleError, places: usize, players: usize, currency: &str) -> String {
    match error {
        RuleError::BadSplit => format!(
            "The split pays {}. Edit the tourney to add players or remove places.",
            places_and_people(places, players)
        ),
        _ => rule_message(error, currency),
    }
}

/// Marking a buy-in as `paid`, or as not paid, failed.
pub fn buy_in_not_saved(name: &str, paid: bool) -> String {
    let marked = if paid { "marked" } else { "unmarked" };
    format!("{name}'s buy-in couldn't be {marked} as paid")
}

// Elimination tourney in progress
pub const LAST_LEVEL: &str = "Last level";
pub const LEVEL_BACK: &str = "Level back";
pub const LEVEL_FORWARD: &str = "Level forward";
pub const PAUSED: &str = "Paused";
pub const PAUSE_TIMER: &str = "Pause timer";
pub const RESUME_TIMER: &str = "Resume timer";
pub const KNOCK_OUT: &str = "Knock out";
pub const UNDO: &str = "Undo";

pub fn bank_and_pot(bank: &str, pot: &str) -> String {
    format!("{}. Pot {pot}", is_the_bank(bank))
}

pub fn level(level: usize) -> String {
    format!("Level {level}")
}

/// What screen readers say when a level starts.
pub fn level_starts(number: usize, level: &Level) -> String {
    format!("Level {number}, blinds {}", blinds(level))
}

pub fn still_in(still_in: usize, players: usize) -> String {
    format!("{still_in} of {players} still in")
}

fn blinds(level: &Level) -> String {
    format!("{} / {}", number(level.small), number(level.big))
}

pub fn blinds_now(level: &Level) -> String {
    format!("Blinds {}", blinds(level))
}

pub fn blinds_next(level: &Level) -> String {
    format!("Next {}", blinds(level))
}

pub fn knock_out(name: &str) -> String {
    format!("Knock out {name}")
}

/// The time left as minutes and seconds, such as `08:42`. It counts the second
/// that has begun, so `00:00` means that the time is up.
pub fn time_left(remaining_ms: i64) -> String {
    let seconds = remaining_ms.max(0).saturating_add(999) / 1_000;
    format!("{:02}:{:02}", seconds / 60, seconds % 60)
}

/// The most room `time_left` can take in a level of `minutes`.
pub fn widest_time(minutes: u32) -> &'static str {
    if minutes < 100 { "00:00" } else { "000:00" }
}

// Elimination results
pub const CHANGE_SPLIT: &str = "Change split";
pub const UNDO_LAST: &str = "Undo last knockout";
pub const CLOSE_TOURNEY: &str = "Close tourney";
pub const REOPEN_TOURNEY: &str = "Reopen tourney";
pub const REOPEN_TOURNEY_TITLE: &str = "Reopen this tourney?";
pub const REOPEN_TOURNEY_HELP: &str = "It leaves the results until you close it again. The app \
                                       remembers the prizes you marked as sent. If a prize is \
                                       different after that, it says how much more to send, or how \
                                       much to ask back.";

pub fn wins(name: &str) -> String {
    format!("{name} wins")
}

pub fn pot_and_split(pot: &str, split: &[u8]) -> String {
    format!("{pot} pot, split {}", shares(split))
}

pub fn earnings_after(buy_in: &str) -> String {
    format!("Earnings after the {buy_in} buy-in")
}

/// What several people earned alike.
pub fn each(amount: &str) -> String {
    format!("{amount} each")
}

/// Marking a prize as `sent`, or as not sent, failed.
pub fn prize_not_saved(name: &str, sent: bool) -> String {
    let marked = if sent { "marked" } else { "unmarked" };
    format!("{name}'s prize couldn't be {marked} as sent")
}

// On the TV
pub const TV_NOT_STARTED: &str = "Not started";

/// Ends a list that is too long.
pub fn and_more(count: usize) -> String {
    format!("and {count} more")
}

pub fn played(players: usize) -> String {
    format!("{players} played")
}

pub fn after_games(count: usize) -> String {
    format!("After {}", games(count))
}

pub fn awards_after(count: usize) -> String {
    format!("Awards after {}", games(count))
}

pub fn best_night(day: Option<&str>) -> String {
    match day {
        Some(day) => format!("{BEST_NIGHT}, {day}"),
        None => BEST_NIGHT.into(),
    }
}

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

pub fn games(count: usize) -> String {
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

// One player
pub const NO_NIGHTS_HELP: &str = "The games they play show up here once they are closed.";
pub const TOTAL_EARNINGS: &str = "Total earnings";
pub const GAMES_PLAYED: &str = "Games played";
pub const TOTAL_IN: &str = "Total in";
pub const TOTAL_OUT: &str = "Total out";
pub const BEST_NIGHT: &str = "Best night";
pub const WORST_NIGHT: &str = "Worst night";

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

// Export, import and restore
pub const YOUR_DATA: &str = "Your data";
pub const YOUR_DATA_HELP: &str =
    "It is only on this phone. Export it now and then, and keep the file somewhere else.";
pub const EXPORT_DATA: &str = "Export data";
pub const EXPORT_UNSAVED: &str = "Export without your changes?";
pub const EXPORT_UNSAVED_HELP: &str =
    "Your changes in Settings aren't saved yet, so they won't be in the file.";
pub const EXPORT_ANYWAY: &str = "Export anyway";
pub const EXPORTED: &str = "Data exported";
pub const EXPORTED_HELP: &str = "Changes you make later won't be in that file.";
pub const SHARE_FILE: &str = "Share file";
pub const IMPORT_DATA: &str = "Import data";
pub const IMPORT_REPLACES: &str =
    "Everything on this phone will be replaced with what is in the file.";
pub const IMPORT_INTO_EMPTY: &str = "There are no players or games on this phone yet, so none are \
                                     lost. The settings come from the file too.";
/// Goes with `IMPORT_INTO_EMPTY`.
pub const IMPORT_KEEPS_BACKUP: &str = "The previous data that Settings can restore stays as it is.";
pub const IMPORT_ERASES_BACKUP: &str = "Only one set of previous data is kept. The one kept now \
                                        will be gone for good. To save it first, cancel, restore \
                                        it in Settings, export it, and restore again to come back.";
pub const IMPORT_MAY_ERASE_BACKUP: &str = "Only one set of previous data is kept. If this phone has \
                                           one now, it will be gone for good. To check, cancel and \
                                           tap Restore previous data in Settings.";
pub const IMPORT_DROPS_EDITS: &str = "Your unsaved changes in Settings will be lost.";
pub const IN_THE_FILE: &str = "In the file";
pub const ON_THIS_PHONE: &str = "On this phone";
pub const LATEST_GAME: &str = "Latest game";
pub const IMPORT_THIS_FILE: &str = "Import this file";
pub const REPLACE_TITLE: &str = "Replace everything?";
pub const REPLACE_HELP: &str = "What is on this phone now, settings too, is replaced with what is \
                                in the file. The app keeps it as the previous data, and Settings \
                                can restore it.";
pub const REPLACE_DATA: &str = "Replace data";
pub const IMPORTED: &str = "Import finished";
pub const IMPORTED_HELP: &str = "This phone now has everything from the file.";
pub const RESTORE_DATA: &str = "Restore previous data";
pub const RESTORE_TITLE: &str = "Restore previous data?";
pub const RESTORE_CONFIRM: &str = "Restore";
pub const PREVIOUS_DATA: &str = "Previous data";
pub const RESTORE_SWAPS: &str = "The two sets of data change places. What is on this phone now is \
                                 kept, and you can bring it back the same way.";
pub const RESTORE_INTO_EMPTY: &str = "There are no players or games on this phone right now, so \
                                      there is nothing to keep. The settings are replaced too.";
pub const RESTORE_SETS_ASIDE: &str = "The data that can't be opened is copied to another file on \
                                      this phone first. The app can't bring it back by itself, so \
                                      don't uninstall the app if you want it rescued.";
pub const RESTORED: &str = "Previous data restored";
pub const RESTORED_HELP: &str = "The data that was here is kept. To bring it back, restore again.";
pub const RESTORED_OVER_NOTHING: &str = "This phone has that data again.";
pub const CAN_RESTORE: &str = "This phone also has the data from before the last import or restore. \
                               You can go back to it.";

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
pub const STOPPED: &str =
    "This wasn't done, because the change before it couldn't be saved. Try again.";
pub const DISMISS: &str = "Dismiss message";
pub const CANNOT_OPEN: &str = "Your data can't be opened";

/// What went wrong and how to fix it.
pub fn error_message(error: &CommandError, currency: &str) -> String {
    match error {
        CommandError::Rule(rule) => rule_message(rule, currency),
        CommandError::Storage(code) => storage_message(code).into(),
        CommandError::File(code) => file_message(code).into(),
        CommandError::Import(error) => import_message(error).into(),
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
        "damaged_backup" => {
            "The previous data can't be read, so it can't be restored. The data on this phone now \
             was not changed."
        }
        "disk_full" => "The phone is full, so this wasn't saved. Free some space and try again.",
        "no_backup" => "There is no previous data to restore.",
        "outdated_preview" => {
            "The data changed after these totals were shown, so nothing was restored. Close this \
             and try again."
        }
        "not_set_aside" => {
            "The phone couldn't keep a copy of the data that can't be opened, so nothing was \
             restored. Check that there is free space and try again."
        }
        "nothing_to_import" => {
            "There is no file waiting to be imported. Go back and pick it again."
        }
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
        "not_opened" => {
            "The phone couldn't open that file, so nothing was exported. Try again, or pick \
             another place."
        }
        "not_saved" => {
            "The file was not saved correctly, so it was removed. Check that there is free space, \
             then export again or pick another place."
        }
        "not_removed" => {
            "The file was not saved correctly and may be incomplete. Don't rely on it. Delete it, \
             then export again somewhere else."
        }
        "not_checked" => {
            "The file was saved, but the phone couldn't check it. To be sure, tap Import data, \
             pick it and compare the totals, then tap Cancel. Or export again somewhere else."
        }
        "not_shared" => {
            "The file can't be shared. It may have been moved or deleted. Export your data again."
        }
        _ => "The phone couldn't use that file. Try again, or pick another place.",
    }
}

fn import_message(error: &ImportError) -> &'static str {
    match error {
        ImportError::NotOurFile => {
            "That file isn't from this app, or part of it is missing. Nothing was changed. Pick \
             another, or export it again."
        }
        ImportError::NewerVersion { .. } => {
            "That file is from a newer version of Poker Tracker. Nothing was changed. Install the \
             newest version on this phone, then import it again."
        }
        ImportError::Damaged(_) => {
            "The data in that file doesn't add up, so it can't be used. Nothing was changed. Pick \
             another, or export it again."
        }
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
        RuleError::TooMuchMoney => format!(
            "That is more money than one game can hold. The most is {}.",
            money(MAX_POT)
        ),
        RuleError::BadDate => "Pick a date with a year from 1 to 9999.".into(),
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
        RuleError::ChipsDoNotMatch { difference } => format!(
            "{}. Recount the chips before closing.",
            self::difference(*difference, currency)
        ),
        RuleError::AlreadyCounted => {
            "This player's chips are already counted. Clear the count first.".into()
        }
        RuleError::NotInPlay => {
            "This player has no chips in the game. Add money for them first.".into()
        }
        RuleError::IsTheBank => {
            "The bank can't leave like the other players, because they hold the money.".into()
        }
        RuleError::MoreThanOnTable { over } => format!(
            "That is {} more than the chips on the table. Count again, or check the buy-ins.",
            money(*over)
        ),
        RuleError::MoreLeftThanCameIn { others: true } => {
            "More would have left the table than came in. Undo another player's cash-out, or add \
             the missing buy-in first."
                .into()
        }
        RuleError::MoreLeftThanCameIn { others: false } => {
            "More would have left the table than came in. Add the missing buy-in first.".into()
        }
        RuleError::LeftSince => {
            "This player left or bought in again after that. Undo that first.".into()
        }
        // `AppState::error_message` names the bank in these three.
        RuleError::BeforeHandover { closed, .. } => before_handover("the last bank", *closed),
        RuleError::OldBankLeftSince { .. } => old_bank_left_since("The old bank"),
        RuleError::PaidSince { .. } => old_bank_paid_since("The old bank"),
        RuleError::NotTheBank => {
            "The bank has changed in the meantime. Check who it is and try again.".into()
        }
        RuleError::SameBank => {
            "This player is the bank already. Choose someone else as the new bank.".into()
        }
        RuleError::BankIsShort => {
            "The bank would keep more than it holds. Count again, or check what was marked as \
             sent."
                .into()
        }
        RuleError::AmountChanged => {
            "The amount has changed in the meantime. Check the new one, and try again.".into()
        }
        RuleError::NotTheLatest => {
            "The bank changed again after that transfer. Undo the latest one first.".into()
        }
        RuleError::ChipSetLocked => {
            "Chip values can't change once someone has bought in. Delete the buy-ins first.".into()
        }
        RuleError::HasBuyIns => {
            "This player has bought in. Delete their buy-ins before removing them.".into()
        }
        RuleError::HasSentMoney => {
            "Money is marked as sent to this player. If it came back, tick that in the game \
             before removing them."
                .into()
        }
        RuleError::BadCount => "Type whole numbers of chips, up to 100,000 of each color.".into(),
        RuleError::NotAPayout => "There is nothing to pay this player.".into(),
        RuleError::MarksChanged => {
            "This player's payments have changed in the meantime. Check them and try again.".into()
        }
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
        RuleError::BadPaidTick
        | RuleError::BadTime
        | RuleError::BadTimer
        | RuleError::BadHandover => {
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

    /// The row of someone marked as `sent`, each time, whose payout is `amount`.
    fn row(amount: Cents, sent: &[Cents], correction: Option<Correction>) -> Payout {
        let (last, earlier) = sent.split_last().unwrap_or((&0, &[]));
        Payout {
            player: poker_core::Id::from_u128(1),
            amount,
            sent: *last,
            marks: sent.len(),
            earlier: earlier.to_vec(),
            can_undo: true,
            kept: 0,
            paid: amount == *last,
            correction,
        }
    }

    #[test]
    fn a_payment_says_what_was_sent_and_what_to_do() {
        let owed = row(3_100_000, &[2_600_000], Some(Correction::SendMore(500_000)));
        let less = row(700_000, &[800_000], Some(Correction::GetBack(100_000)));
        let back = row(2_600_000, &[2_600_000, 0], None);
        let part = row(2_500_000, &[2_600_000, 2_500_000], None);
        let note = |row: &Payout| payment_note(row, "$");
        assert_eq!(
            note(&owed).unwrap(),
            "$26,000 sent before. Send $5,000 more."
        );
        assert_eq!(
            note(&less).unwrap(),
            "$8,000 sent before. Ask for $1,000 back."
        );
        assert_eq!(
            note(&back).unwrap(),
            "$26,000 was sent before and came back."
        );
        assert_eq!(
            note(&part).unwrap(),
            "$26,000 was sent before, and part of it came back."
        );
        let more = Some(Correction::SendMore(100_000));
        assert_eq!(
            note(&row(700_000, &[800_000, 600_000], more)).unwrap(),
            "$8,000 was sent before, and part of it came back. Now $6,000 counts as sent. Send \
             $1,000 more."
        );
        let waits = row(0, &[1_500_000], Some(Correction::WhenCounted));
        assert_eq!(
            note(&waits).unwrap(),
            "Settled once their chips are counted."
        );
        assert_eq!(note(&row(100, &[], None)), None);
        assert_eq!(note(&row(100, &[100], None)), None);
        // Sent more the second time: nothing came back.
        assert_eq!(note(&row(200, &[100, 200], None)), None);
        let kept = Payout {
            kept: 2_600_000,
            ..owed.clone()
        };
        assert_eq!(
            note(&kept).unwrap(),
            "$26,000 kept before. Send $5,000 more."
        );

        let line = |row: &Payout| payment(row, "Caro", "Ana");
        assert_eq!(line(&owed), ("Ana sends Caro".into(), 500_000));
        assert_eq!(line(&less), ("Caro sends Ana".into(), 100_000));
        assert_eq!(line(&back), ("Ana sends Caro".into(), 2_600_000));
        assert_eq!(line(&part), ("Sent to Caro".into(), 2_500_000));
        assert_eq!(line(&waits), ("Sent to Caro".into(), 1_500_000));
    }

    #[test]
    fn someone_who_returned_has_to_undo_that_first() {
        assert_eq!(
            undo_after_return(1, false, false),
            "To undo that cash-out, delete the last buy-in first."
        );
        assert_eq!(
            undo_after_return(2, true, false),
            "To undo that cash-out, clear the count and delete the last 2 buy-ins first."
        );
        // Below more than one, "that" could be any of them.
        assert_eq!(
            undo_after_return(1, false, true),
            "To undo the last cash-out, delete the last buy-in first."
        );
    }

    #[test]
    fn a_transfer_that_stays_says_who_did_something() {
        assert_eq!(
            old_bank_left_since("Ana"),
            "Ana left or bought in again after that. Undo that first."
        );
        assert_eq!(
            old_bank_paid_since("Ana"),
            "Ana was marked as paid after that. Undo that payment first."
        );
    }

    #[test]
    fn a_buy_in_that_stays_names_only_ways_out_that_exist() {
        let says = |others| rule_message(&RuleError::MoreLeftThanCameIn { others }, "$");
        assert_eq!(
            says(true),
            "More would have left the table than came in. Undo another player's cash-out, or add \
             the missing buy-in first."
        );
        assert_eq!(
            says(false),
            "More would have left the table than came in. Add the missing buy-in first."
        );
    }

    #[test]
    fn undoing_a_mark_says_if_it_was_money_that_came_back() {
        let texts = |sent: &[Cents]| {
            let row = row(0, sent, None);
            (undo_sent(&row, "$"), undo_sent_title(&row, "Caro", "$"))
        };
        for back in [&[1_200_000, 600_000][..], &[1_200_000, 0]] {
            let (button, title) = texts(back);
            assert_eq!(button, "Undo: money came back");
            assert_eq!(title, "Undo that Caro's money came back?");
        }
        for sent in [&[1_200_000][..], &[600_000, 1_200_000]] {
            let (button, title) = texts(sent);
            assert_eq!(button, "Undo $12,000 sent");
            assert_eq!(title, "Undo $12,000 sent to Caro?");
        }
    }

    #[test]
    fn undoing_a_mark_says_when_it_is_right() {
        let help =
            |sent: &[Cents], correction| undo_sent_help(&row(0, sent, correction), "Caro", "$");
        let waiting = Some(Correction::WhenCounted);
        assert_eq!(
            help(&[2_600_000], waiting),
            "Only if it was marked by mistake, or the money came back. Then nothing counts as sent \
             to Caro."
        );
        for other in [
            help(&[2_600_000], None),
            help(&[2_600_000], Some(Correction::GetBack(2_600_000))),
            // Here the undo takes back that money came back.
            help(&[2_600_000, 1_000_000], waiting),
        ] {
            assert!(
                other.starts_with("Only if it was marked by mistake. Then"),
                "{other}"
            );
        }
    }

    #[test]
    fn undoing_a_transfer_says_who_sends_what() {
        assert_eq!(
            undo_transfer_help(3_800_000, "Ana", "Beto", true),
            "Beto has to send the money back to Ana. Ana is the bank again, and Ana's cash-out is \
             undone."
        );
        let short = undo_transfer_help(-400_000, "Ana", "Beto", false);
        assert!(short.contains("Ana has to send them the rest. Ana is the bank again."));
    }

    #[test]
    fn a_day_has_its_year_when_it_is_another_one() {
        let date = NaiveDate::from_ymd_opt(2026, 12, 25).unwrap();
        assert_eq!(day(date, 2026), "25 Dec");
        assert_eq!(day(date, 2027), "25 Dec 2026");
    }

    #[test]
    fn the_time_left_is_up_only_at_zero() {
        for (ms, shown) in [
            (15 * 60_000, "15:00"),
            (15 * 60_000 - 1, "15:00"),
            (522_000, "08:42"),
            (1, "00:01"),
            (0, "00:00"),
            (-5, "00:00"),
            (600 * 60_000, "600:00"),
        ] {
            assert_eq!(time_left(ms), shown);
        }
    }

    #[test]
    fn places_have_their_endings() {
        let places = [1, 2, 3, 4, 11, 12, 13, 21, 22, 23, 101, 111].map(place);
        assert_eq!(
            places,
            [
                "1st", "2nd", "3rd", "4th", "11th", "12th", "13th", "21st", "22nd", "23rd",
                "101st", "111th"
            ]
        );
    }

    #[test]
    fn levels_are_summed_up() {
        let level = |minutes| Level {
            small: 25,
            big: 1_000,
            minutes,
        };
        let summary = |minutes: &[u32]| {
            levels_summary(&minutes.iter().copied().map(level).collect::<Vec<_>>())
        };
        assert_eq!(summary(&[15, 15]), "2 levels, 15 minutes each");
        assert_eq!(summary(&[20, 15, 30]), "3 levels, 15 to 30 minutes each");
        assert_eq!(summary(&[1]), "1 level, 1 minute each");
        assert_eq!(blinds_now(&level(1)), "Blinds 25 / 1,000");
    }

    #[test]
    fn what_a_player_put_in() {
        assert_eq!(put_in(0, "$0", None, None), NO_MONEY_IN);
        assert_eq!(put_in(1, "$10", None, None), "$10 in");
        assert_eq!(put_in(2, "$20", None, None), "$20 in, 1 rebuy");
        assert_eq!(put_in(3, "$30", None, None), "$30 in, 2 rebuys");
        assert_eq!(put_in(3, "$30", None, Some("$0")), "$30 in, counted $0");
        assert_eq!(put_in(1, "$10", Some("$0"), None), "$10 in, $0 out");
        let both = put_in(2, "$20", Some("$26"), Some("$5"));
        assert_eq!(both, "$20 in, $26 out, counted $5");
    }

    #[test]
    fn files_that_cannot_be_used_have_their_own_messages() {
        let files = [
            "too_large",
            "not_text",
            "not_opened",
            "not_saved",
            "not_removed",
            "not_checked",
            "not_shared",
            "failed",
        ]
        .map(|code| CommandError::File(code.into()));
        let imports = [
            ImportError::NotOurFile,
            ImportError::NewerVersion { found: 2 },
            ImportError::Damaged(RuleError::NameTaken),
        ]
        .map(CommandError::Import);
        let messages: Vec<_> = files
            .iter()
            .chain(&imports)
            .map(|error| error_message(error, "$"))
            .collect();
        for (at, message) in messages.iter().enumerate() {
            assert!(!messages[at + 1..].contains(message), "{message}");
        }
    }

    #[test]
    fn storage_codes_have_their_own_messages() {
        let codes = [
            "newer_database",
            "damaged",
            "damaged_backup",
            "disk_full",
            "no_backup",
            "outdated_preview",
            "not_set_aside",
            "nothing_to_import",
            "storage",
        ];
        for (i, code) in codes.iter().enumerate() {
            for other in &codes[i + 1..] {
                assert_ne!(storage_message(code), storage_message(other));
            }
        }
        assert_eq!(storage_message("unexpected"), storage_message("storage"));
    }
}
