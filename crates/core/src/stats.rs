//! Cash tourneys, leaderboards and player history.

use std::{cmp::Reverse, collections::HashMap};

use chrono::NaiveDate;

use crate::{
    AppData, CashGame, CashTourney, Cents, Elimination, Id, RuleError, Stage, cash_summary,
    players::required_name, standings,
};

/// Which games a leaderboard counts.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Scope {
    /// Every cash game and elimination tourney.
    AllTime,
    /// The cash games of one cash tourney.
    CashTourney(Id),
    /// One cash game or elimination tourney.
    Event(EventRef),
}

#[derive(Clone, Debug, PartialEq)]
pub struct LeaderRow {
    pub player: Id,
    pub net: Cents,
    pub games: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PlayerHistory {
    /// Buy-ins and rebuys.
    pub total_in: Cents,
    /// Payouts and prizes.
    pub total_out: Cents,
    pub net: Cents,
    /// The game with the highest net, and of equal ones the first in `games`.
    pub best: Option<HistoryRow>,
    /// The game with the lowest net, chosen likewise.
    pub worst: Option<HistoryRow>,
    /// Newest date first. On the same date cash games come before eliminations,
    /// and in each the one created later comes first.
    pub games: Vec<HistoryRow>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct HistoryRow {
    pub event: EventRef,
    pub date: NaiveDate,
    pub name: Option<String>,
    pub net: Cents,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum EventRef {
    Cash(Id),
    Elimination(Id),
}

/// The players with a counted game in `scope`, ranked by net, then by fewer
/// games, then by name.
pub fn leaderboard(data: &AppData, scope: Scope) -> Vec<LeaderRow> {
    let mut nets: HashMap<Id, Vec<Cents>> = HashMap::new();
    for result in results(data, scope) {
        nets.entry(result.player).or_default().push(result.net);
    }
    let mut rows: Vec<LeaderRow> = nets
        .into_iter()
        .map(|(player, nets)| LeaderRow {
            player,
            games: nets.len() as u32,
            net: sum(nets.into_iter()),
        })
        .collect();
    let names: HashMap<Id, String> = data
        .players
        .iter()
        .map(|player| (player.id, player.name.to_lowercase()))
        .collect();
    // The ID keeps the order fixed even if two names match.
    rows.sort_by_key(|row| {
        (
            Reverse(row.net),
            row.games,
            names.get(&row.player),
            row.player,
        )
    });
    rows
}

/// The counted games of `player`, and their totals.
pub fn player_history(data: &AppData, player: Id) -> PlayerHistory {
    let mut results: Vec<PlayerResult> = results(data, Scope::AllTime)
        .into_iter()
        .filter(|result| result.player == player)
        .collect();
    // Stable, so games of one date keep the order of `results`.
    results.sort_by_key(|result| Reverse(result.date));
    let games: Vec<HistoryRow> = results
        .iter()
        .map(|result| HistoryRow {
            event: result.event,
            date: result.date,
            name: result.name.map(str::to_string),
            net: result.net,
        })
        .collect();
    PlayerHistory {
        total_in: sum(results.iter().map(|result| result.total_in)),
        total_out: sum(results.iter().map(|result| result.total_out)),
        net: sum(results.iter().map(|result| result.net)),
        // Both take the first of equal ones.
        best: games.iter().min_by_key(|game| Reverse(game.net)).cloned(),
        worst: games.iter().min_by_key(|game| game.net).cloned(),
        games,
    }
}

/// One player's result in one closed game.
struct PlayerResult<'a> {
    player: Id,
    event: EventRef,
    date: NaiveDate,
    name: Option<&'a str>,
    total_in: Cents,
    total_out: Cents,
    net: Cents,
}

/// The results that count in `scope`: cash games first, then eliminations,
/// each from the one created last.
fn results(data: &AppData, scope: Scope) -> Vec<PlayerResult<'_>> {
    let cash = data
        .cash_games
        .iter()
        .rev()
        .filter(|game| {
            game.closed
                && match scope {
                    Scope::AllTime => true,
                    Scope::CashTourney(id) => game.tourney == Some(id),
                    Scope::Event(event) => event == EventRef::Cash(game.id),
                }
        })
        .flat_map(cash_results);
    let eliminations = data
        .eliminations
        .iter()
        .rev()
        .filter(|event| {
            event.stage == Stage::Closed
                && match scope {
                    Scope::AllTime => true,
                    Scope::CashTourney(_) => false,
                    Scope::Event(only) => only == EventRef::Elimination(event.id),
                }
        })
        .flat_map(elimination_results);
    cash.chain(eliminations).collect()
}

/// The results of the players with a buy-in.
fn cash_results(game: &CashGame) -> impl Iterator<Item = PlayerResult<'_>> {
    cash_summary(game)
        .rows
        .into_iter()
        // A buy-in is at least a cent.
        .filter(|row| row.total_in > 0)
        .filter_map(|row| {
            Some(PlayerResult {
                player: row.player,
                event: EventRef::Cash(game.id),
                date: game.date,
                name: game.name.as_deref(),
                total_in: row.total_in,
                // A closed game has counted them all.
                total_out: row.payout?,
                net: row.net?,
            })
        })
}

/// The results of the entrants.
fn elimination_results(event: &Elimination) -> impl Iterator<Item = PlayerResult<'_>> {
    standings(event).into_iter().filter_map(|row| {
        Some(PlayerResult {
            player: row.player,
            event: EventRef::Elimination(event.id),
            date: event.date,
            name: Some(&event.name),
            total_in: event.buy_in,
            total_out: row.prize,
            // A closed event has placed them all.
            net: row.net?,
        })
    })
}

/// The sum, held at the limits of `Cents` instead of overflowing. Real amounts
/// are far too small to get there. Adding in `i128` makes the order irrelevant.
fn sum(amounts: impl Iterator<Item = Cents>) -> Cents {
    let total: i128 = amounts.map(i128::from).sum();
    total.clamp(Cents::MIN.into(), Cents::MAX.into()) as Cents
}

impl AppData {
    pub(crate) fn create_cash_tourney(&mut self, id: Id, name: &str) -> Result<(), RuleError> {
        if self.cash_tourneys.iter().any(|tourney| tourney.id == id) {
            return Err(RuleError::DuplicateId);
        }
        let name = required_name(name)?;
        self.cash_tourneys.push(CashTourney { id, name });
        Ok(())
    }

    pub(crate) fn rename_cash_tourney(&mut self, id: Id, name: &str) -> Result<(), RuleError> {
        let tourney = self
            .cash_tourneys
            .iter_mut()
            .find(|tourney| tourney.id == id)
            .ok_or(RuleError::NotFound)?;
        tourney.name = required_name(name)?;
        Ok(())
    }

    /// Deletes the tourney. Its games stay, in none.
    pub(crate) fn delete_cash_tourney(&mut self, id: Id) -> Result<(), RuleError> {
        self.check_tourney(Some(id))?;
        self.cash_tourneys.retain(|tourney| tourney.id != id);
        for game in &mut self.cash_games {
            if game.tourney == Some(id) {
                game.tourney = None;
            }
        }
        Ok(())
    }
}
