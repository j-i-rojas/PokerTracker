//! The export file and the checks an imported one must pass. Importing replaces
//! everything, so nothing the actions could not have produced gets through.

use std::{
    collections::{BTreeMap, HashSet},
    fmt,
    hash::Hash,
};

use chrono::NaiveDate;
use serde::{
    Deserialize, Deserializer, Serialize,
    de::{DeserializeOwned, MapAccess, SeqAccess, Visitor},
};
use serde_json::Value;

use crate::{
    AppData, CashGame, Cents, Elimination, Id, MAX_POT, RuleError, Settings, Stage,
    action::{check_date, check_time, take_settings},
    cash::{check_cash_outs, check_closable, check_count, game_name, in_bank},
    elimination::{
        UNSTARTED_TIMER, check_stakes, check_start, check_timer, is_possible_prize, pot,
    },
    handover::check_handovers,
    money::{check_buy_in, take_chip_set},
    players::{name_key, required_name},
    v1,
};

/// The version of the export file written, and the newest one read.
///
/// Any new stored field needs a higher version, and code that reads the older ones:
/// `from_export` refuses a file of this version that lacks a field, and an older app
/// would drop a field it doesn't know. `tests/data` holds a file of each version,
/// which must be read for good. The same goes for `SCHEMA_VERSION` in the store.
///
/// Version 2 added cash-outs and handovers, and keeps every amount marked as sent.
/// `v1` has what version 1 held.
pub const FORMAT_VERSION: u32 = 2;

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

impl DataSummary {
    /// There are no players and no games of either kind, so no history. There may
    /// still be cash tourneys without games, and other settings than the usual ones.
    pub fn is_empty(&self) -> bool {
        self.players + self.cash_games + self.eliminations == 0
    }
}

/// What an import would bring, and what it would replace.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ImportPreview {
    pub incoming: DataSummary,
    pub current: DataSummary,
    /// Whether the phone also keeps previous data. The import erases it for good,
    /// unless `current` is empty. `None` if it can't tell.
    pub has_backup: Option<bool>,
}

/// What restoring the backup would bring back, and what it would replace.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RestorePreview {
    pub previous: DataSummary,
    /// `None` if it can't be read.
    pub current: Option<DataSummary>,
    /// Goes back with the confirmation, which counts only for this preview.
    pub turn: u32,
}

/// The data after an import or a restore.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Replaced {
    pub data: AppData,
    /// Whether there is previous data to restore now.
    pub has_backup: bool,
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
    /// Wide, so that a version too large for `u32` still counts as newer. The
    /// parser takes only whole numbers of zero or more here.
    format_version: u128,
}

/// The rest of a file of our version.
#[derive(Deserialize)]
struct Body<T> {
    #[serde(rename = "exported_at_ms")]
    _exported_at_ms: i64,
    data: T,
}

/// The name of an export file made on `day`.
pub fn export_file_name(day: NaiveDate) -> String {
    format!("{APP}-{day}.json")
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

    let header: Header = parse(text)?;
    let version = u32::try_from(header.format_version).unwrap_or(u32::MAX);
    if header.app != APP || version == 0 {
        return Err(ImportError::NotOurFile);
    }
    if version > FORMAT_VERSION {
        return Err(ImportError::NewerVersion { found: version });
    }

    let data = match version {
        1 => {
            let (old, written, read) = read::<v1::AppData>(text)?;
            let data = AppData::from(old);
            if has_newer(&written, &read, &json(&data)) {
                return Err(ImportError::NotOurFile);
            }
            data
        }
        _ => read(text)?.0,
    };
    validate(&data).map_err(ImportError::Damaged)?;
    Ok(data)
}

/// The data as `T`, as it is written, and as `T` would write it.
fn read<T: DeserializeOwned + Serialize>(text: &str) -> Result<(T, Json, Value), ImportError> {
    // Read straight into the data, which refuses a key written twice, and again
    // as plain JSON to see that nothing was filled in or reshaped on the way.
    let data = parse::<Body<T>>(text)?.data;
    let written = parse::<Body<Json>>(text)?.data;
    let read = json(&data);
    if !holds(&written, &read) {
        return Err(ImportError::NotOurFile);
    }
    Ok((data, written, read))
}

fn json(data: &impl Serialize) -> Value {
    serde_json::to_value(data).expect("the data has nothing JSON cannot hold")
}

fn parse<'a, T: Deserialize<'a>>(text: &'a str) -> Result<T, ImportError> {
    serde_json::from_str(text).map_err(|_| ImportError::NotOurFile)
}

/// A file's JSON as it is written. `Value` would not do: with serde_json's
/// `raw_value` feature, which Tauri turns on for the whole app, it reads an
/// object with a certain key as JSON hidden in a string.
enum Json {
    Scalar(Value),
    Array(Vec<Json>),
    Object(BTreeMap<String, Json>),
}

/// Nesting stays within serde_json's limit, which covers any visitor.
impl<'de> Deserialize<'de> for Json {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_any(JsonVisitor)
    }
}

struct JsonVisitor;

impl<'de> Visitor<'de> for JsonVisitor {
    type Value = Json;

    fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        formatter.write_str("JSON")
    }

    fn visit_unit<E>(self) -> Result<Json, E> {
        Ok(Json::Scalar(Value::Null))
    }

    fn visit_bool<E>(self, value: bool) -> Result<Json, E> {
        Ok(Json::Scalar(value.into()))
    }

    fn visit_i64<E>(self, value: i64) -> Result<Json, E> {
        Ok(Json::Scalar(value.into()))
    }

    fn visit_u64<E>(self, value: u64) -> Result<Json, E> {
        Ok(Json::Scalar(value.into()))
    }

    fn visit_f64<E>(self, value: f64) -> Result<Json, E> {
        Ok(Json::Scalar(value.into()))
    }

    fn visit_str<E>(self, value: &str) -> Result<Json, E> {
        Ok(Json::Scalar(value.into()))
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut items: A) -> Result<Json, A::Error> {
        let mut array = Vec::new();
        while let Some(item) = items.next_element()? {
            array.push(item);
        }
        Ok(Json::Array(array))
    }

    fn visit_map<A: MapAccess<'de>>(self, mut entries: A) -> Result<Json, A::Error> {
        let mut object = BTreeMap::new();
        while let Some((key, value)) = entries.next_entry()? {
            object.insert(key, value);
        }
        Ok(Json::Object(object))
    }
}

/// `written` has everything in `ours`: every key of each object, maybe among
/// others, the same items in each array and the same values. serde alone would
/// read a missing optional field as empty, and a struct from an array.
fn holds(written: &Json, ours: &Value) -> bool {
    match (written, ours) {
        (Json::Object(written), Value::Object(ours)) => ours
            .iter()
            .all(|(key, ours)| written.get(key).is_some_and(|value| holds(value, ours))),
        (Json::Array(written), Value::Array(ours)) => {
            written.len() == ours.len() && written.iter().zip(ours).all(|(w, o)| holds(w, o))
        }
        (Json::Scalar(written), ours) => written == ours,
        _ => false,
    }
}

/// `written`, a file of an older version read as `old`, also has a key that only came
/// with `new`, the same data in today's version. It would be dropped without a word,
/// unlike one that no version knows.
fn has_newer(written: &Json, old: &Value, new: &Value) -> bool {
    match (written, old, new) {
        (Json::Object(written), Value::Object(old), Value::Object(new)) => {
            new.iter().any(|(key, new)| {
                let written = written.get(key);
                written.is_some_and(|written| match old.get(key) {
                    Some(old) => has_newer(written, old, new),
                    None => true,
                })
            })
        }
        (Json::Array(written), Value::Array(old), Value::Array(new)) => {
            let mut items = written.iter().zip(old).zip(new);
            items.any(|((written, old), new)| has_newer(written, old, new))
        }
        _ => false,
    }
}

/// Checks that `data` is something the actions could have produced. So every
/// number, time and date in it is one that the page can read, and sums stay far
/// from the limits of `Cents`.
pub fn validate(data: &AppData) -> Result<(), RuleError> {
    check_stored_settings(&data.settings)?;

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

fn check_stored_settings(settings: &Settings) -> Result<(), RuleError> {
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
    check_date(game.date)?;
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
            check_time(buy_in.at_ms)?;
        }
        if let Some(counts) = &seat.count {
            check_count(seat, game.chip_set.len(), counts)?;
        }
        // Anyone's, and any amount one game can pay, whether it is open or closed:
        // since the money was sent, the game may have been reopened, and then its
        // chips, buy-ins, counts and bank can all have changed.
        check_sent(&seat.sent)?;
        if !seat.sent.iter().all(|sent| (0..=MAX_POT).contains(sent)) {
            return Err(RuleError::BadPaidTick);
        }
    }
    if in_bank(game) > MAX_POT {
        return Err(RuleError::TooMuchMoney);
    }

    let cash_outs = game.seats.iter().flat_map(|seat| &seat.cash_outs);
    unique(cash_outs.map(|other| other.id), RuleError::DuplicateId)?;
    check_cash_outs(game)?;
    let handovers = game.handovers.iter();
    unique(handovers.map(|other| other.id), RuleError::DuplicateId)?;
    for handover in &game.handovers {
        known(players, handover.from)?;
        known(players, handover.to)?;
        check_time(handover.at_ms)?;
    }
    check_handovers(game)?;
    if game.closed {
        check_closable(game)?;
    }
    Ok(())
}

/// Each amount marked as sent differs from the one before, and from nothing at
/// first.
fn check_sent(sent: &[Cents]) -> Result<(), RuleError> {
    let mut before = 0;
    for &sent in sent {
        if sent == before {
            return Err(RuleError::BadPaidTick);
        }
        before = sent;
    }
    Ok(())
}

fn check_elimination(event: &Elimination, players: &HashSet<Id>) -> Result<(), RuleError> {
    check_date(event.date)?;
    check_name(&event.name)?;
    known(players, event.bank)?;
    let entrants = event.entrants.iter().map(|entrant| entrant.player);
    unique(entrants.clone(), RuleError::AlreadySeated)?;
    for player in entrants.clone() {
        known(players, player)?;
    }
    check_stakes(
        event.buy_in,
        event.entrants.len(),
        event.starting_chips,
        &event.levels,
        &event.split,
    )?;

    let mut marked = event.entrants.iter().flat_map(|entrant| {
        let sent = entrant.prize_sent.iter();
        sent.map(|&sent| (entrant.player, sent))
    });
    if event.stage == Stage::Setup {
        if !event.knocked_out.is_empty() {
            return Err(RuleError::NotRunning);
        }
        if event.timer != UNSTARTED_TIMER {
            return Err(RuleError::BadTimer);
        }
        if marked.next().is_some() {
            return Err(RuleError::BadPaidTick);
        }
        return Ok(());
    }

    check_start(event)?;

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

    check_timer(&event.levels, &event.timer)?;
    if left == 1 && event.timer.running_since.is_some() {
        return Err(RuleError::OnePlayerLeft);
    }

    if event.stage == Stage::Closed && left > 1 {
        return Err(RuleError::StillPlaying);
    }

    // The bank, the players and the pot are fixed since the start, but the event may
    // have been reopened, and then the places and the split can have changed.
    let pot = pot(event);
    let players = event.entrants.len();
    let could_be = |(player, sent)| {
        player != event.bank && (sent == 0 || is_possible_prize(pot, players, sent))
    };
    if !marked.all(could_be) {
        return Err(RuleError::BadPaidTick);
    }
    let mut entrants = event.entrants.iter();
    entrants.try_for_each(|entrant| check_sent(&entrant.prize_sent))
}
