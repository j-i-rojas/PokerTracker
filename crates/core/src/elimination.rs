//! Elimination tourneys: knockouts until one player is left, the blind timer
//! and the prizes.

use std::sync::OnceLock;

use chrono::NaiveDate;
use serde::{Deserialize, Serialize};

use crate::{
    AppData, Cents, Elimination, Entrant, Id, Level, MAX_BUY_IN, MAX_LEVEL_MINUTES, MAX_LEVELS,
    MAX_POT, MAX_STARTING_CHIPS, MAX_TIME_MS, Payout, PayoutList, RuleError, Stage, Timer,
    action::check_date, cash::unmark, players::required_name,
};

const MINUTE_MS: i64 = 60_000;

/// The timer of an event that has not started.
pub(crate) const UNSTARTED_TIMER: Timer = Timer {
    level: 0,
    elapsed_ms: 0,
    running_since: None,
};

/// Everything about an event that can change until it starts.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct EliminationSetup {
    pub date: NaiveDate,
    pub name: String,
    pub bank: Id,
    pub players: Vec<Id>,
    pub buy_in: Cents,
    pub starting_chips: u32,
    pub levels: Vec<Level>,
    /// Percentage of the pot for each paid place, first place first.
    pub split: Vec<u8>,
}

/// The blinds of a new event.
pub fn default_levels() -> Vec<Level> {
    [
        (25, 50),
        (50, 100),
        (100, 200),
        (150, 300),
        (200, 400),
        (300, 600),
        (500, 1_000),
        (1_000, 2_000),
    ]
    .into_iter()
    .map(|(small, big)| Level {
        small,
        big,
        minutes: 15,
    })
    .collect()
}

/// The split of a new event with `players` players.
pub fn default_split(players: usize) -> Vec<u8> {
    if players >= 3 {
        vec![50, 30, 20]
    } else {
        vec![100]
    }
}

/// A level to add after `levels`, which people can then change: blinds that go
/// up by a third or more to the next round number, as the default ones do, with
/// the same proportion and minutes as the last level.
pub fn next_level(levels: &[Level]) -> Level {
    let Some(last) = levels.last() else {
        return Level {
            small: 25,
            big: 50,
            minutes: 15,
        };
    };
    let last_small = u64::from(last.small.max(1));
    let raised = || {
        let small = u32::try_from(round_blind_from((last_small * 4).div_ceil(3))).ok()?;
        let big = u64::from(small) * u64::from(last.big) / last_small;
        Some((small, u32::try_from(big).ok()?))
    };
    // Blinds that can't go any higher stay.
    let (small, big) = raised().unwrap_or((last.small, last.big));
    Level {
        small,
        big,
        minutes: last.minutes,
    }
}

/// The smallest of 1, 2, 3, 5, 10, 15, 20, 30, 50, 100, 150 and so on that is
/// `least` or more.
fn round_blind_from(least: u64) -> u64 {
    let mut ten = 10;
    if let Some(small) = [1, 2, 3, 5].into_iter().find(|&round| round >= least) {
        return small;
    }
    loop {
        let round = [ten, ten / 2 * 3, ten * 2, ten * 3, ten * 5];
        if let Some(round) = round.into_iter().find(|&round| round >= least) {
            return round;
        }
        ten *= 10;
    }
}

/// The buy-ins of all the players, paid or not. They have all paid once the
/// event starts.
pub fn pot(e: &Elimination) -> Cents {
    e.buy_in.saturating_mul(e.entrants.len() as Cents)
}

/// The prize of each place in `split`, rounded down to the cent. What is left
/// over goes to first place.
pub fn prizes(pot: Cents, split: &[u8]) -> Vec<Cents> {
    let mut left = pot;
    let mut prizes: Vec<Cents> = split
        .iter()
        .map(|&percent| {
            let share = i128::from(pot) * i128::from(percent) / 100;
            // Only a split over 100%, never saved by an action, reaches `left`.
            let share = share.min(left.into()) as Cents;
            left -= share;
            share
        })
        .collect();
    if let Some(first) = prizes.first_mut() {
        *first += left;
    }
    prizes
}

/// What the timer shows.
#[derive(Clone, Debug, PartialEq)]
pub struct TimerView {
    /// Index of the current level.
    pub level: usize,
    pub remaining_ms: i64,
    pub running: bool,
}

/// The timer at `now_ms`. The last level stays at zero once its time is up.
pub fn timer_view(levels: &[Level], timer: &Timer, now_ms: i64) -> TimerView {
    let (level, elapsed_ms) = position(levels, timer, now_ms);
    let remaining_ms = levels.get(level).map_or(0, |level| {
        duration_ms(level).saturating_sub(elapsed_ms).max(0)
    });
    TimerView {
        level,
        remaining_ms,
        running: timer.running_since.is_some(),
    }
}

/// The level at `now_ms` and the time spent in it. Time never counts as
/// negative, even if the clock moved back.
fn position(levels: &[Level], timer: &Timer, now_ms: i64) -> (usize, i64) {
    let running_ms = timer
        .running_since
        .map_or(0, |since| now_ms.saturating_sub(since).max(0));
    let mut elapsed_ms = timer.elapsed_ms.max(0).saturating_add(running_ms);
    let last = levels.len().saturating_sub(1);
    let mut level = timer.level.min(last);
    while level < last && elapsed_ms >= duration_ms(&levels[level]) {
        elapsed_ms -= duration_ms(&levels[level]);
        level += 1;
    }
    (level, elapsed_ms)
}

fn duration_ms(level: &Level) -> i64 {
    i64::from(level.minutes) * MINUTE_MS
}

/// A player's result so far.
#[derive(Clone, Debug, PartialEq)]
pub struct Standing {
    pub player: Id,
    /// `None` while still playing.
    pub place: Option<u32>,
    pub prize: Cents,
    /// `prize - buy_in`, once the place is decided.
    pub net: Option<Cents>,
}

/// The fewest places after the first that take `percent` of the pot in all and lose
/// `lost` cents to rounding, as `[percent][lost]`. `NO_WAY` if none do.
type LeastPlaces = [[u8; 100]; 100];
const NO_WAY: u8 = u8::MAX;

/// `LeastPlaces` for a pot that has `left` cents over a multiple of 100, which is
/// all it depends on.
fn least_places(left: usize) -> &'static LeastPlaces {
    static ALL: [OnceLock<Box<LeastPlaces>>; 100] = [const { OnceLock::new() }; 100];
    ALL[left].get_or_init(|| {
        let mut least = Box::new([[NO_WAY; 100]; 100]);
        least[0][0] = 0;
        for percent in 1..100 {
            let lost = left * percent / 100;
            for all in percent..100 {
                for all_lost in lost..100 {
                    let before = least[all - percent][all_lost - lost];
                    let places = before.saturating_add(1);
                    least[all][all_lost] = least[all][all_lost].min(places);
                }
            }
        }
        least
    })
}

/// Whether `prize` is what some place gets in some split of `pot` among
/// `players`, of whom there are two or more.
pub(crate) fn is_possible_prize(pot: Cents, players: usize, prize: Cents) -> bool {
    if !(1..=pot).contains(&prize) {
        return false;
    }
    let (each, left) = (pot / 100, pot % 100);
    let after_first = |percent| each * percent + left * percent / 100;
    if (1..100).any(|percent| after_first(percent) == prize) {
        return true;
    }
    // First place gets the pot without what the other places get.
    let least = least_places(left as usize);
    (0..100).any(|others: usize| {
        let lost = pot - each * others as Cents - prize;
        usize::try_from(lost)
            .ok()
            .and_then(|lost| least[others].get(lost))
            .is_some_and(|&places| places != NO_WAY && usize::from(places) < players)
    })
}

/// Players still in, in entry order, then the others, best place first. The
/// last player left has first place once the event has started.
pub fn standings(e: &Elimination) -> Vec<Standing> {
    let still_in: Vec<Id> = still_in(e).collect();
    let prizes = prizes(pot(e), &e.split);
    let placed = |player, place: usize| {
        let prize = prizes.get(place - 1).copied().unwrap_or(0);
        Standing {
            player,
            place: Some(place as u32),
            prize,
            net: Some(prize - e.buy_in),
        }
    };
    let mut standings: Vec<Standing> = match still_in[..] {
        [winner] if e.stage != Stage::Setup => vec![placed(winner, 1)],
        _ => still_in
            .iter()
            .map(|&player| Standing {
                player,
                place: None,
                prize: 0,
                net: None,
            })
            .collect(),
    };
    // The last one out finished just behind those still in.
    let out = e.knocked_out.iter().rev().enumerate();
    standings.extend(out.map(|(i, &player)| placed(player, still_in.len() + i + 1)));
    standings
}

/// The last player left, once there is only one.
pub fn winner(e: &Elimination) -> Option<Id> {
    let standings = standings(e);
    let first = standings.first()?;
    (first.place == Some(1)).then_some(first.player)
}

fn still_in(e: &Elimination) -> impl Iterator<Item = Id> {
    e.entrants
        .iter()
        .map(|entrant| entrant.player)
        .filter(|player| !e.knocked_out.contains(player))
}

/// The payouts of the places decided so far, best place first. While more than one
/// player is in, the corrections are not final.
pub fn elimination_payouts(e: &Elimination) -> PayoutList {
    let standings = standings(e);
    let entrant = |player| e.entrants.iter().find(|entrant| entrant.player == player);
    let rows = standings
        .iter()
        .filter_map(|row| {
            let sent = entrant(row.player).map_or(&[][..], |entrant| &entrant.prize_sent);
            Payout::new(row.player, row.player == e.bank, row.prize, sent)
        })
        .collect();
    let bank_keeps = entrant(e.bank).map(|_| {
        let own = standings.iter().find(|row| row.player == e.bank);
        own.map_or(0, |row| row.prize)
    });
    PayoutList::new(rows, bank_keeps)
}

/// What the percentages add up to. It must be 100.
pub fn split_total(split: &[u8]) -> u64 {
    split.iter().map(|&percent| u64::from(percent)).sum()
}

/// The split rules that do not depend on the players, who can still be added
/// until the start. `check_places` has the other.
fn check_split(split: &[u8]) -> Result<(), RuleError> {
    if split.contains(&0) || split_total(split) != 100 {
        return Err(RuleError::BadSplit);
    }
    Ok(())
}

/// Whether there are enough players for the paid places.
pub fn check_places(places: usize, players: usize) -> Result<(), RuleError> {
    if places > players {
        return Err(RuleError::BadSplit);
    }
    Ok(())
}

/// What an event needs to start, and keeps from then on.
pub fn check_start(event: &Elimination) -> Result<(), RuleError> {
    if event.entrants.len() < 2 {
        return Err(RuleError::NotEnoughPlayers);
    }
    check_places(event.split.len(), event.entrants.len())?;
    if !event.entrants.iter().all(|entrant| entrant.buy_in_paid) {
        return Err(RuleError::BuyInsNotPaid);
    }
    Ok(())
}

/// Checks the amounts, levels and split of a setup before it is saved. The action
/// checks the rest.
pub fn check_setup(setup: &EliminationSetup) -> Result<(), RuleError> {
    check_stakes(
        setup.buy_in,
        setup.players.len(),
        setup.starting_chips,
        &setup.levels,
        &setup.split,
    )
}

/// The setup rules for everything but the date, the name and who plays.
pub(crate) fn check_stakes(
    buy_in: Cents,
    players: usize,
    starting_chips: u32,
    levels: &[Level],
    split: &[u8],
) -> Result<(), RuleError> {
    if !(1..=MAX_BUY_IN).contains(&buy_in) || !(1..=MAX_STARTING_CHIPS).contains(&starting_chips) {
        return Err(RuleError::BadAmount);
    }
    if buy_in.saturating_mul(players as Cents) > MAX_POT {
        return Err(RuleError::TooMuchMoney);
    }
    check_levels(levels)?;
    check_split(split)
}

/// The rules for the blind levels: how many, their blinds and their minutes.
pub fn check_levels(levels: &[Level]) -> Result<(), RuleError> {
    let valid = |level: &Level| {
        level.small >= 1
            && level.big >= level.small
            && (1..=MAX_LEVEL_MINUTES).contains(&level.minutes)
    };
    if !(1..=MAX_LEVELS).contains(&levels.len()) || !levels.iter().all(valid) {
        return Err(RuleError::BadLevels);
    }
    Ok(())
}

/// Whether an action can leave the timer of a started event like this.
pub(crate) fn check_timer(levels: &[Level], timer: &Timer) -> Result<(), RuleError> {
    let level = levels.get(timer.level).ok_or(RuleError::BadLevels)?;
    let is_last = timer.level + 1 == levels.len();
    // Any other level goes on to the next one when its time is up.
    let longest = duration_ms(level) - i64::from(!is_last);
    let since = timer.running_since.unwrap_or(0);
    if !(0..=longest).contains(&timer.elapsed_ms) || !(0..=MAX_TIME_MS).contains(&since) {
        return Err(RuleError::BadTimer);
    }
    Ok(())
}

/// Stops the timer, keeping the level and time it has reached.
fn pause(event: &mut Elimination, now_ms: i64) {
    if event.timer.running_since.is_some() {
        let (level, elapsed_ms) = position(&event.levels, &event.timer, now_ms);
        event.timer = Timer {
            level,
            // Once the last level is over, more time changes nothing.
            elapsed_ms: elapsed_ms.min(duration_ms(&event.levels[level])),
            running_since: None,
        };
    }
}

fn entrant_mut(event: &mut Elimination, player: Id) -> Result<&mut Entrant, RuleError> {
    event
        .entrants
        .iter_mut()
        .find(|entrant| entrant.player == player)
        .ok_or(RuleError::NotFound)
}

impl AppData {
    pub(crate) fn create_elimination(
        &mut self,
        id: Id,
        setup: EliminationSetup,
    ) -> Result<(), RuleError> {
        if self.eliminations.iter().any(|event| event.id == id) {
            return Err(RuleError::DuplicateId);
        }
        let event = self.set_up(id, setup)?;
        self.eliminations.push(event);
        Ok(())
    }

    /// Replaces the setup, keeping the buy-in ticks of players who stay unless
    /// the buy-in changed.
    pub(crate) fn edit_elimination(
        &mut self,
        id: Id,
        setup: EliminationSetup,
    ) -> Result<(), RuleError> {
        self.event_at(id, Stage::Setup)?;
        let mut edited = self.set_up(id, setup)?;
        let event = self.event_at(id, Stage::Setup)?;
        if edited.buy_in == event.buy_in {
            for entrant in &mut edited.entrants {
                entrant.buy_in_paid = event
                    .entrants
                    .iter()
                    .any(|old| old.player == entrant.player && old.buy_in_paid);
            }
        }
        *event = edited;
        Ok(())
    }

    /// A checked event that has not started.
    fn set_up(&mut self, id: Id, setup: EliminationSetup) -> Result<Elimination, RuleError> {
        let name = required_name(&setup.name)?;
        check_date(setup.date)?;
        self.player_mut(setup.bank)?;
        let mut entrants: Vec<Entrant> = Vec::new();
        for player in setup.players {
            self.player_mut(player)?;
            if entrants.iter().any(|entrant| entrant.player == player) {
                return Err(RuleError::AlreadySeated);
            }
            entrants.push(Entrant {
                player,
                buy_in_paid: false,
                prize_sent: Vec::new(),
            });
        }
        check_stakes(
            setup.buy_in,
            entrants.len(),
            setup.starting_chips,
            &setup.levels,
            &setup.split,
        )?;
        Ok(Elimination {
            id,
            date: setup.date,
            name,
            bank: setup.bank,
            entrants,
            buy_in: setup.buy_in,
            starting_chips: setup.starting_chips,
            levels: setup.levels,
            split: setup.split,
            stage: Stage::Setup,
            timer: UNSTARTED_TIMER,
            knocked_out: Vec::new(),
        })
    }

    pub(crate) fn edit_elimination_details(
        &mut self,
        id: Id,
        date: NaiveDate,
        name: &str,
    ) -> Result<(), RuleError> {
        let event = self.event_mut(id)?;
        check_date(date)?;
        event.name = required_name(name)?;
        event.date = date;
        Ok(())
    }

    pub(crate) fn delete_elimination(&mut self, id: Id) -> Result<(), RuleError> {
        self.event_mut(id)?;
        self.eliminations.retain(|event| event.id != id);
        Ok(())
    }

    pub(crate) fn set_buy_in_paid(
        &mut self,
        event: Id,
        player: Id,
        paid: bool,
    ) -> Result<(), RuleError> {
        let event = self.event_at(event, Stage::Setup)?;
        entrant_mut(event, player)?.buy_in_paid = paid;
        Ok(())
    }

    pub(crate) fn start_elimination(&mut self, event: Id, now_ms: i64) -> Result<(), RuleError> {
        let event = self.event_at(event, Stage::Setup)?;
        check_start(event)?;
        event.stage = Stage::Running;
        event.timer = Timer {
            level: 0,
            elapsed_ms: 0,
            running_since: Some(now_ms),
        };
        Ok(())
    }

    /// Puts `player` out. The timer pauses once one player is left.
    pub(crate) fn knock_out(
        &mut self,
        event: Id,
        player: Id,
        now_ms: i64,
    ) -> Result<(), RuleError> {
        let event = self.event_at(event, Stage::Running)?;
        entrant_mut(event, player)?;
        if event.knocked_out.contains(&player) {
            return Err(RuleError::AlreadyOut);
        }
        if still_in(event).count() <= 1 {
            return Err(RuleError::OnePlayerLeft);
        }
        event.knocked_out.push(player);
        if still_in(event).count() == 1 {
            pause(event, now_ms);
        }
        Ok(())
    }

    pub(crate) fn undo_knock_out(&mut self, event: Id) -> Result<(), RuleError> {
        let event = self.event_at(event, Stage::Running)?;
        event.knocked_out.pop().ok_or(RuleError::NothingToUndo)?;
        Ok(())
    }

    pub(crate) fn pause_timer(&mut self, event: Id, now_ms: i64) -> Result<(), RuleError> {
        pause(self.event_at(event, Stage::Running)?, now_ms);
        Ok(())
    }

    pub(crate) fn resume_timer(&mut self, event: Id, now_ms: i64) -> Result<(), RuleError> {
        let event = self.event_at(event, Stage::Running)?;
        if still_in(event).count() <= 1 {
            return Err(RuleError::OnePlayerLeft);
        }
        event.timer.running_since.get_or_insert(now_ms);
        Ok(())
    }

    /// Goes to the start of `level`, running or paused as before.
    pub(crate) fn set_level(
        &mut self,
        event: Id,
        level: usize,
        now_ms: i64,
    ) -> Result<(), RuleError> {
        let event = self.event_at(event, Stage::Running)?;
        if level >= event.levels.len() {
            return Err(RuleError::BadLevels);
        }
        event.timer = Timer {
            level,
            elapsed_ms: 0,
            running_since: event.timer.running_since.map(|_| now_ms),
        };
        Ok(())
    }

    pub(crate) fn set_split(&mut self, event: Id, split: Vec<u8>) -> Result<(), RuleError> {
        let event = self.event_at(event, Stage::Running)?;
        check_split(&split)?;
        check_places(split.len(), event.entrants.len())?;
        event.split = split;
        Ok(())
    }

    /// Closes an event with a winner. What was marked as sent stays, also where the
    /// prize is another one now.
    pub(crate) fn close_elimination(&mut self, event: Id) -> Result<(), RuleError> {
        let event = self.event_at(event, Stage::Running)?;
        if still_in(event).count() > 1 {
            return Err(RuleError::StillPlaying);
        }
        event.stage = Stage::Closed;
        Ok(())
    }

    pub(crate) fn reopen_elimination(&mut self, event: Id, now_ms: i64) -> Result<(), RuleError> {
        let event = self.event_at(event, Stage::Closed)?;
        event.stage = Stage::Running;
        pause(event, now_ms);
        Ok(())
    }

    pub(crate) fn mark_prize_paid(&mut self, event: Id, player: Id) -> Result<(), RuleError> {
        let event = self.event_at(event, Stage::Closed)?;
        let payouts = elimination_payouts(event);
        let row = payouts.row(player)?;
        row.mark(&mut entrant_mut(event, player)?.prize_sent);
        Ok(())
    }

    pub(crate) fn unmark_prize(
        &mut self,
        event: Id,
        player: Id,
        marks: usize,
    ) -> Result<(), RuleError> {
        let event = self.event_at(event, Stage::Closed)?;
        unmark(&mut entrant_mut(event, player)?.prize_sent, marks)
    }

    fn event_mut(&mut self, id: Id) -> Result<&mut Elimination, RuleError> {
        self.eliminations
            .iter_mut()
            .find(|event| event.id == id)
            .ok_or(RuleError::NotFound)
    }

    /// The event, if it is at the stage an action needs.
    fn event_at(&mut self, id: Id, stage: Stage) -> Result<&mut Elimination, RuleError> {
        let event = self.event_mut(id)?;
        if event.stage != stage {
            return Err(match stage {
                Stage::Setup => RuleError::NotInSetup,
                Stage::Running => RuleError::NotRunning,
                Stage::Closed => RuleError::NotClosed,
            });
        }
        Ok(event)
    }
}
