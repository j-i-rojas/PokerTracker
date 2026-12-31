//! A cash tourney night by night, and the awards that come from it.

use std::cmp::Reverse;

use chrono::NaiveDate;

use crate::{AppData, Cents, Id, cash_summary};

/// One closed game of a cash tourney.
#[derive(Clone, Debug, PartialEq)]
pub struct Night {
    pub game: Id,
    pub date: NaiveDate,
    pub name: Option<String>,
    /// Those with a buy-in, in the order of their seats.
    pub results: Vec<NightResult>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct NightResult {
    pub player: Id,
    pub net: Cents,
    /// The buy-ins after the first.
    pub rebuys: usize,
}

impl Night {
    /// What `player` won or lost, if they played.
    pub fn net(&self, player: Id) -> Option<Cents> {
        let mut results = self.results.iter();
        results.find(|one| one.player == player).map(|one| one.net)
    }
}

/// Everyone who holds each award, in the order they played first. An award that
/// nobody has earned is empty. Nights are positions in the list they came from.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Awards {
    /// The most won in a night.
    pub best: Vec<OneNight>,
    /// The most lost in a night.
    pub worst: Vec<OneNight>,
    pub rebuys: Vec<Rebuys>,
    /// The most nights in a row that were won, of those the player was at. At
    /// least two.
    pub streak: Vec<Streak>,
    /// The most nights won.
    pub won: Vec<NightsWon>,
    /// The largest climb of a running total from below zero to zero or more.
    pub comeback: Vec<Comeback>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct OneNight {
    pub player: Id,
    pub night: usize,
    pub net: Cents,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Rebuys {
    pub player: Id,
    pub count: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Streak {
    pub player: Id,
    pub nights: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub struct NightsWon {
    pub player: Id,
    pub won: usize,
    pub played: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Comeback {
    pub player: Id,
    /// The running total after the night it started from, and that night.
    pub from: Cents,
    pub from_night: usize,
    pub to: Cents,
    pub to_night: usize,
}

/// The closed games of a cash tourney that someone played, from the oldest date.
/// On the same date, the one created earlier comes first.
pub fn tourney_nights(data: &AppData, tourney: Id) -> Vec<Night> {
    let mut nights: Vec<Night> = data
        .cash_games
        .iter()
        .filter(|game| game.closed && game.tourney == Some(tourney))
        .map(|game| {
            let rows = cash_summary(game).rows;
            let results = game.seats.iter().zip(rows).filter_map(|(seat, row)| {
                Some(NightResult {
                    player: seat.player,
                    // Nobody with a seat but no buy-in has played.
                    rebuys: seat.buy_ins.len().checked_sub(1)?,
                    net: row.net?,
                })
            });
            Night {
                game: game.id,
                date: game.date,
                name: game.name.clone(),
                results: results.collect(),
            }
        })
        .filter(|night| !night.results.is_empty())
        .collect();
    nights.sort_by_key(|night| night.date);
    nights
}

/// The total of `player` after each night. It stays the same on those they
/// missed, and there is none before their first.
pub fn running_totals(nights: &[Night], player: Id) -> Vec<Option<Cents>> {
    let mut total = None::<Cents>;
    nights
        .iter()
        .map(|night| {
            if let Some(net) = night.net(player) {
                total = Some(total.unwrap_or(0).saturating_add(net));
            }
            total
        })
        .collect()
}

pub fn awards(nights: &[Night]) -> Awards {
    let mut players: Vec<Id> = Vec::new();
    for result in nights.iter().flat_map(|night| &night.results) {
        if !players.contains(&result.player) {
            players.push(result.player);
        }
    }
    let mut awards = Awards::default();
    let (mut rebuys, mut streak, mut won) = (Vec::new(), Vec::new(), Vec::new());
    let (mut single, mut comeback) = (Vec::new(), Vec::new());
    for player in players {
        let played: Vec<OneNight> = nights
            .iter()
            .enumerate()
            .filter_map(|(at, night)| {
                Some(OneNight {
                    player,
                    night: at,
                    net: night.net(player)?,
                })
            })
            .collect();
        let results = nights.iter().flat_map(|night| &night.results);
        rebuys.push(Rebuys {
            player,
            count: results
                .filter(|result| result.player == player)
                .map(|result| result.rebuys)
                .sum(),
        });
        streak.push(Streak {
            player,
            nights: longest_streak(&played),
        });
        won.push(NightsWon {
            player,
            won: played.iter().filter(|night| night.net > 0).count(),
            played: played.len(),
        });
        comeback.extend(best_comeback(nights, &played));
        single.extend(played);
    }
    awards.best = top(&single, |night| night.net, 1);
    awards.worst = top(&single, |night| night.net.saturating_neg(), 1);
    awards.rebuys = top(&rebuys, |one| one.count, 1);
    awards.streak = top(&streak, |one| one.nights, 2);
    awards.won = top(&won, |one| one.won, 1);
    awards.comeback = top(&comeback, climb, 1);
    awards
}

/// All with the highest `score`, if that is `least` or more.
fn top<T: Clone, S: Ord + Copy>(all: &[T], score: impl Fn(&T) -> S, least: S) -> Vec<T> {
    let highest = all.iter().map(&score).max().filter(|&most| most >= least);
    all.iter()
        .filter(|one| Some(score(one)) == highest)
        .cloned()
        .collect()
}

fn longest_streak(played: &[OneNight]) -> usize {
    let (mut longest, mut current) = (0, 0);
    for night in played {
        current = if night.net > 0 { current + 1 } else { 0 };
        longest = longest.max(current);
    }
    longest
}

fn climb(comeback: &Comeback) -> Cents {
    comeback.to.saturating_sub(comeback.from)
}

/// The largest one of the player of `played`, and of equal ones the first.
fn best_comeback(nights: &[Night], played: &[OneNight]) -> Option<Comeback> {
    let player = played.first()?.player;
    let totals = running_totals(nights, player);
    // The lowest total so far, below zero, and its night.
    let mut lowest = None::<(Cents, usize)>;
    let mut climbs = Vec::new();
    for at in played.iter().map(|night| night.night) {
        let total = totals[at]?;
        if let Some((from, from_night)) = lowest.filter(|_| total >= 0) {
            climbs.push(Comeback {
                player,
                from,
                from_night,
                to: total,
                to_night: at,
            });
        }
        if total < lowest.map_or(0, |(least, _)| least) {
            lowest = Some((total, at));
        }
    }
    climbs.into_iter().min_by_key(|one| Reverse(climb(one)))
}
