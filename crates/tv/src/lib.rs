//! What the phone tells the page on the TV.
//!
//! Every message has all that a screen needs, so a lost one heals with the next.
//! Words and amounts come ready to show. Phones update later than the page, so
//! it must understand every version that a released app sends. A new field needs
//! `#[serde(default)]`; anything else needs a new `VERSION`, and keeps this one.

use poker_core::{Cents, Level, Timer};
use serde::{Deserialize, Serialize};

pub const VERSION: u32 = 1;
/// Below Google's limit of 64 KB, to leave room for what its library adds.
pub const MAX_BYTES: usize = 60_000;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Message {
    pub v: u32,
    /// Which cast this belongs to, so that a page can tell two phones apart.
    pub cast: String,
    /// The phone's clock when it was sent.
    pub now_ms: i64,
    pub screen: Screen,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Screen {
    Empty,
    Elimination(Playing),
    End(End),
    Ranking(Ranking),
    Awards(AwardCards),
}

/// An elimination until one player is left.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Playing {
    pub levels: Vec<LevelText>,
    pub timer: Timer,
    /// `Paused` or `Not started`. None while it runs.
    pub tag: Option<String>,
    pub still_in: String,
    pub players: Vec<PlayerRow>,
    pub more: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LevelText {
    pub level: Level,
    pub title: String,
    pub blinds: String,
    pub next: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PlayerRow {
    pub name: String,
    /// None while still in.
    pub place: Option<String>,
}

/// An elimination that one player won.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct End {
    pub name: String,
    pub winner: String,
    pub prize: String,
    pub pot: String,
    pub played: String,
    pub rows: Vec<EndRow>,
    pub more: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct EndRow {
    pub place: String,
    pub name: String,
    pub prize: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Ranking {
    pub name: String,
    pub after: String,
    pub race: Race,
    pub rows: Vec<RankRow>,
    pub more: Option<String>,
}

/// Everyone's total after each night.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Race {
    /// The number of the first night in `lines`, from 1.
    pub first: usize,
    /// The amounts to mark, from the lowest, with their labels.
    pub ticks: Vec<(Cents, String)>,
    pub lines: Vec<RaceLine>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RaceLine {
    pub color: usize,
    /// None before the player's first night.
    pub amounts: Vec<Option<Cents>>,
    pub played: Vec<bool>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RankRow {
    pub place: String,
    /// The color of their line, if they have one.
    pub color: Option<usize>,
    pub name: String,
    pub amount: String,
    pub net: Cents,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AwardCards {
    pub name: String,
    pub after: String,
    pub best: Option<Award>,
    pub cards: Vec<Award>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Award {
    pub title: String,
    pub who: String,
    pub about: Option<String>,
}

/// As JSON of up to `MAX_BYTES`. A longer race loses its oldest nights.
pub fn encode(message: Message) -> String {
    let whole = json(&message);
    let nights = match &message.screen {
        Screen::Ranking(ranking) => ranking.race.lines.first(),
        _ => None,
    };
    let nights = nights.map_or(0, |line| line.amounts.len());
    if whole.len() <= MAX_BYTES || nights == 0 {
        return whole;
    }
    // Between losing none, which is too long, and losing all.
    let (mut too_few, mut enough) = (0, nights);
    while enough - too_few > 1 {
        let middle = too_few + (enough - too_few) / 2;
        if json(&without_oldest(&message, middle)).len() <= MAX_BYTES {
            enough = middle;
        } else {
            too_few = middle;
        }
    }
    json(&without_oldest(&message, enough))
}

fn json(message: &Message) -> String {
    serde_json::to_string(message).expect("a message has only text, numbers and lists")
}

fn without_oldest(message: &Message, nights: usize) -> Message {
    let mut message = message.clone();
    if let Screen::Ranking(ranking) = &mut message.screen {
        ranking.race.first += nights;
        for line in &mut ranking.race.lines {
            line.amounts.drain(..nights.min(line.amounts.len()));
            line.played.drain(..nights.min(line.played.len()));
        }
    }
    message
}

#[derive(Clone, Debug, PartialEq)]
#[expect(
    clippy::large_enum_variant,
    reason = "one at a time, and almost always a message"
)]
pub enum Read {
    Message(Message),
    /// From an app newer than this page.
    TooNew,
    Unreadable,
}

pub fn read(text: &str) -> Read {
    #[derive(Deserialize)]
    struct Version {
        v: u32,
    }
    match serde_json::from_str(text) {
        Ok(Version { v }) if v > VERSION => Read::TooNew,
        Ok(Version { v: VERSION }) => {
            serde_json::from_str(text).map_or(Read::Unreadable, Read::Message)
        }
        _ => Read::Unreadable,
    }
}
