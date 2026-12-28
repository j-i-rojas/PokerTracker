//! The export file and the checks an imported one must pass. Importing replaces
//! everything, so nothing the actions could not have produced gets through.

use std::{collections::HashSet, hash::Hash};

use chrono::NaiveDate;
use serde::{Deserialize, Serialize};

use crate::{
    AppData, CashGame, Elimination, Id, RuleError, Settings, Stage,
    action::take_settings,
    cash::{check_closable, check_count, game_name},
    cash_payouts,
    elimination::{UNSTARTED_TIMER, check_places, check_stakes},
    elimination_payouts,
    money::{check_buy_in, take_chip_set},
    players::{name_key, required_name},
};

/// The version of the export file written, and the newest one read.
pub const FORMAT_VERSION: u32 = 1;

/// The `app` of our export files.
const APP: &str = "poker-tracker";

/// Why a file cannot be imported.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum ImportError {
    NotOurFile,
    NewerVersion {
        found: u32,
    },
    /// Ours, but its data breaks a rule.
    Damaged(RuleError),
}

/// How much a set of data holds.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DataSummary {
    pub players: usize,
    pub cash_games: usize,
    pub cash_tourneys: usize,
    pub eliminations: usize,
    /// The latest date of any cash game or elimination tourney.
    pub latest: Option<NaiveDate>,
}

/// What an import would bring, and what it would replace.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ImportPreview {
    pub incoming: DataSummary,
    pub current: DataSummary,
}

#[derive(Serialize)]
struct ExportFile<'a> {
    app: &'a str,
    format_version: u32,
    exported_at_ms: i64,
    data: &'a AppData,
}

/// Read first: a newer version may hold `data` of another shape.
#[derive(Deserialize)]
struct Header {
    app: String,
    format_version: u32,
}

#[derive(Deserialize)]
struct Body {
    data: AppData,
}

/// The export file of `data`.
pub fn to_export(data: &AppData, now_ms: i64) -> String {
    let file = ExportFile {
        app: APP,
        format_version: FORMAT_VERSION,
        exported_at_ms: now_ms,
        data,
    };
    serde_json::to_string(&file).expect("the data has nothing JSON cannot hold")
}

/// The data of an export file, checked.
pub fn from_export(text: &str) -> Result<AppData, ImportError> {
    let text = text.trim();
    let text = text.strip_prefix('\u{feff}').unwrap_or(text).trim();
    // serde would also read the fields of a struct from an array.
    if !text.starts_with('{') {
        return Err(ImportError::NotOurFile);
    }

    let header: Header = serde_json::from_str(text).map_err(|_| ImportError::NotOurFile)?;
    if header.app != APP || header.format_version == 0 {
        return Err(ImportError::NotOurFile);
    }
    if header.format_version > FORMAT_VERSION {
        return Err(ImportError::NewerVersion {
            found: header.format_version,
        });
    }

    let body: Body = serde_json::from_str(text).map_err(|_| ImportError::NotOurFile)?;
    validate(&body.data).map_err(ImportError::Damaged)?;
    Ok(body.data)
}

/// Checks that `data` is something the actions could have produced.
pub fn validate(data: &AppData) -> Result<(), RuleError> {
    check_settings(&data.settings)?;

    unique(
        data.players.iter().map(|player| player.id),
        RuleError::DuplicateId,
    )?;
    for player in &data.players {
        check_name(&player.name)?;
    }
    unique(
        data.players.iter().map(|player| name_key(&player.name)),
        RuleError::NameTaken,
    )?;

    unique(
        data.cash_tourneys.iter().map(|tourney| tourney.id),
        RuleError::DuplicateId,
    )?;
    for tourney in &data.cash_tourneys {
        check_name(&tourney.name)?;
    }

    let players: HashSet<Id> = data.players.iter().map(|player| player.id).collect();
    let tourneys: HashSet<Id> = data
        .cash_tourneys
        .iter()
        .map(|tourney| tourney.id)
        .collect();

    unique(
        data.cash_games.iter().map(|game| game.id),
        RuleError::DuplicateId,
    )?;
    for game in &data.cash_games {
        check_cash_game(game, &players, &tourneys)?;
    }

    unique(
        data.eliminations.iter().map(|event| event.id),
        RuleError::DuplicateId,
    )?;
    for event in &data.eliminations {
        check_elimination(event, &players)?;
    }
    Ok(())
}

pub fn summarize(data: &AppData) -> DataSummary {
    let cash_dates = data.cash_games.iter().map(|game| game.date);
    let elimination_dates = data.eliminations.iter().map(|event| event.date);
    DataSummary {
        players: data.players.len(),
        cash_games: data.cash_games.len(),
        cash_tourneys: data.cash_tourneys.len(),
        eliminations: data.eliminations.len(),
        latest: cash_dates.chain(elimination_dates).max(),
    }
}

/// `taken` is `kept` as an action would store it, so they differ only if `kept`
/// was not trimmed.
fn stored<T: PartialEq>(taken: T, kept: &T, error: RuleError) -> Result<(), RuleError> {
    if taken != *kept {
        return Err(error);
    }
    Ok(())
}

fn unique<T: Eq + Hash>(
    items: impl IntoIterator<Item = T>,
    error: RuleError,
) -> Result<(), RuleError> {
    let mut seen = HashSet::new();
    if !items.into_iter().all(|item| seen.insert(item)) {
        return Err(error);
    }
    Ok(())
}

fn check_settings(settings: &Settings) -> Result<(), RuleError> {
    let taken = take_settings(settings.clone())?;
    stored(taken.chip_set, &settings.chip_set, RuleError::BadChipSet)?;
    stored(taken.currency, &settings.currency, RuleError::BadCurrency)
}

/// A name that must be there, trimmed.
fn check_name(name: &str) -> Result<(), RuleError> {
    stored(required_name(name)?.as_str(), &name, RuleError::BadName)
}

fn known(ids: &HashSet<Id>, id: Id) -> Result<(), RuleError> {
    if !ids.contains(&id) {
        return Err(RuleError::NotFound);
    }
    Ok(())
}

fn check_cash_game(
    game: &CashGame,
    players: &HashSet<Id>,
    tourneys: &HashSet<Id>,
) -> Result<(), RuleError> {
    let name = game_name(game.name.as_deref().unwrap_or(""))?;
    stored(name, &game.name, RuleError::BadName)?;
    known(players, game.bank)?;
    if let Some(tourney) = game.tourney {
        known(tourneys, tourney)?;
    }
    stored(
        take_chip_set(game.chip_set.clone())?,
        &game.chip_set,
        RuleError::BadChipSet,
    )?;
    check_buy_in(&game.chip_set, game.usual_buy_in)?;

    unique(
        game.seats.iter().map(|seat| seat.player),
        RuleError::AlreadySeated,
    )?;
    let buy_ins = game.seats.iter().flat_map(|seat| &seat.buy_ins);
    unique(buy_ins.map(|buy_in| buy_in.id), RuleError::DuplicateId)?;
    for seat in &game.seats {
        known(players, seat.player)?;
        for buy_in in &seat.buy_ins {
            check_buy_in(&game.chip_set, buy_in.amount)?;
        }
        if let Some(counts) = &seat.count {
            check_count(seat, game.chip_set.len(), counts)?;
        }
    }

    let ticks = game
        .seats
        .iter()
        .filter_map(|seat| Some((seat.player, seat.paid?)));
    if game.closed {
        check_closable(game)?;
        let payouts = cash_payouts(game).rows;
        let payouts: HashSet<_> = payouts.iter().map(|row| (row.player, row.amount)).collect();
        if !ticks.into_iter().all(|tick| payouts.contains(&tick)) {
            return Err(RuleError::BadPaidTick);
        }
    } else if ticks.into_iter().any(|(_, paid)| paid < 0) {
        // Stale ticks of a reopened game stay until it closes again.
        return Err(RuleError::BadAmount);
    }
    Ok(())
}

fn check_elimination(event: &Elimination, players: &HashSet<Id>) -> Result<(), RuleError> {
    check_name(&event.name)?;
    known(players, event.bank)?;
    let entrants = event.entrants.iter().map(|entrant| entrant.player);
    unique(entrants.clone(), RuleError::AlreadySeated)?;
    for player in entrants.clone() {
        known(players, player)?;
    }
    check_stakes(
        event.buy_in,
        event.starting_chips,
        &event.levels,
        &event.split,
    )?;

    let ticks = event
        .entrants
        .iter()
        .filter_map(|entrant| Some((entrant.player, entrant.prize_paid?)));
    if event.stage == Stage::Setup {
        if !event.knocked_out.is_empty() {
            return Err(RuleError::NotRunning);
        }
        if event.timer != UNSTARTED_TIMER {
            return Err(RuleError::BadTimer);
        }
        if ticks.into_iter().next().is_some() {
            return Err(RuleError::BadPaidTick);
        }
        return Ok(());
    }

    if event.entrants.len() < 2 {
        return Err(RuleError::NotEnoughPlayers);
    }
    if !event.entrants.iter().all(|entrant| entrant.buy_in_paid) {
        return Err(RuleError::BuyInsNotPaid);
    }
    check_places(&event.split, event.entrants.len())?;

    let entered: HashSet<Id> = entrants.collect();
    for &player in &event.knocked_out {
        known(&entered, player)?;
    }
    unique(event.knocked_out.iter(), RuleError::AlreadyOut)?;
    // They are distinct entrants, so this cannot go below zero.
    let left = event.entrants.len() - event.knocked_out.len();
    if left == 0 {
        return Err(RuleError::OnePlayerLeft);
    }

    if event.timer.level >= event.levels.len() {
        return Err(RuleError::BadLevels);
    }
    if event.timer.elapsed_ms < 0 {
        return Err(RuleError::BadTimer);
    }
    if left == 1 && event.timer.running_since.is_some() {
        return Err(RuleError::OnePlayerLeft);
    }

    if event.stage == Stage::Closed {
        if left > 1 {
            return Err(RuleError::StillPlaying);
        }
        let payouts = elimination_payouts(event).rows;
        let payouts: HashSet<_> = payouts.iter().map(|row| (row.player, row.amount)).collect();
        if !ticks.into_iter().all(|tick| payouts.contains(&tick)) {
            return Err(RuleError::BadPaidTick);
        }
    } else if ticks.into_iter().any(|(_, paid)| paid < 0) {
        return Err(RuleError::BadAmount);
    }
    Ok(())
}
