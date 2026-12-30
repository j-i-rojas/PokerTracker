//! The bank leaving a cash game: it hands the money over to a new bank.

use std::collections::{HashMap, HashSet};

use crate::{
    AppData, CashGame, CashOut, Cents, Handover, Id, RuleError, Seat, SeatMark,
    cash::{
        bought_in, cashed_out, check_leaving, check_left_table, in_bank, latest, seat_mut, total,
        value_of,
    },
};

/// What a transfer would be if the bank left now.
#[derive(Clone, Debug, PartialEq)]
pub struct HandoverPreview {
    /// What the bank holds.
    pub held: Cents,
    /// What it keeps: the value of all its cash-outs, with the one it would make.
    pub kept: Cents,
    /// What it sends to the new bank: `held - kept`.
    pub amount: Cents,
}

/// The money the bank holds: all buy-ins minus what was marked as sent to anyone
/// else, which includes what earlier banks kept. Below zero if more was sent.
pub fn bank_holds(game: &CashGame) -> Cents {
    let others = game.seats.iter().filter(|seat| seat.player != game.bank);
    in_bank(game) - total(others.map(|seat| latest(&seat.sent)))
}

/// What the bank would transfer if it left with these chips of each color. They are
/// given exactly when it is in play.
pub fn preview_handover(
    game: &CashGame,
    counts: Option<&[u32]>,
) -> Result<HandoverPreview, RuleError> {
    let seat = game.seats.iter().find(|seat| seat.player == game.bank);
    let in_play = seat.is_some_and(Seat::in_play);
    let last = match counts {
        Some(counts) if in_play => check_leaving(game, game.bank, counts)?,
        Some(_) => return Err(RuleError::NotInPlay),
        None if in_play => return Err(RuleError::BadCount),
        None => 0,
    };
    let held = bank_holds(game);
    let kept = seat
        .map_or(0, |seat| cashed_out(game, seat))
        .saturating_add(last);
    transfer(held, kept)
}

fn transfer(held: Cents, kept: Cents) -> Result<HandoverPreview, RuleError> {
    let amount = held.saturating_sub(kept);
    if amount < 0 {
        return Err(RuleError::BankIsShort);
    }
    Ok(HandoverPreview { held, kept, amount })
}

/// What the bank gives back to the one before if the latest handover is undone now,
/// or `None` without handovers. It is all that the bank holds, except what it had
/// been sent as a player, which stays theirs. So it is the handover's `amount`, plus
/// buy-ins and minus payments since. Below zero, the bank paid that much with its own
/// money, and the one before owes it. `Action::UndoHandover` can still be refused.
pub fn undo_handover_returns(game: &CashGame) -> Option<Cents> {
    game.handovers.last()?;
    let mut seats = game.seats.iter();
    let own = seats.find(|seat| seat.player == game.bank);
    let own = own.map_or(0, |seat| latest(&seat.sent));
    Some(bank_holds(game).saturating_sub(own))
}

/// How many of the player's entries the latest handover counted, always the first
/// ones. They can't change, since its amount came from them. Those counted by the
/// handovers before are among them.
pub(crate) fn locked(game: &CashGame, player: Id) -> SeatMark {
    let marks = game.handovers.last().map(|last| last.before.iter());
    let mark = marks.and_then(|mut marks| marks.find(|mark| mark.player == player));
    mark.cloned().unwrap_or(no_mark(player))
}

/// Why what the latest handover counted can't change.
pub(crate) fn before_handover(game: &CashGame) -> RuleError {
    let last = game.handovers.last();
    RuleError::BeforeHandover {
        from: last.map_or(game.bank, |last| last.from),
        closed: game.closed,
    }
}

/// What `player` kept the last time they left as the bank. It is part of what they
/// were sent, though nobody sent it.
pub(crate) fn kept(game: &CashGame, player: Id) -> Cents {
    let mut handovers = game.handovers.iter();
    let last = handovers.rfind(|handover| handover.from == player);
    last.map_or(0, |last| last.kept)
}

fn no_mark(player: Id) -> SeatMark {
    SeatMark {
        player,
        buy_ins: 0,
        cash_outs: 0,
        sent: 0,
    }
}

fn mark(seat: &Seat) -> SeatMark {
    SeatMark {
        player: seat.player,
        buy_ins: seat.buy_ins.len(),
        cash_outs: seat.cash_outs.len(),
        sent: seat.sent.len(),
    }
}

/// Someone without buy-ins can still have been sent money.
fn is_recorded(mark: &SeatMark) -> bool {
    mark.buy_ins > 0 || mark.sent > 0
}

/// Checks the handovers of an imported `game` whose seats have been checked.
///
/// What a handover counted can't change while it stands, so the marks of each give
/// back the game as it was then, and its sums must come out again. Running totals
/// go from one to the next: adding everything up each time would let a file with
/// many handovers keep the phone busy for minutes.
pub(crate) fn check_handovers(game: &CashGame) -> Result<(), RuleError> {
    let Some(last) = game.handovers.last() else {
        return Ok(());
    };
    let bad = RuleError::BadHandover;
    let places = game.seats.iter().enumerate();
    let places: HashMap<Id, usize> = places.map(|(at, seat)| (seat.player, at)).collect();
    let cash_outs = game.seats.iter().flat_map(|seat| &seat.cash_outs);
    let cash_outs: HashSet<Id> = cash_outs.map(|cash_out| cash_out.id).collect();

    // As of the handover before: what each seat had, the value of its cash-outs, and
    // how many seats had something.
    let mut marks: Vec<SeatMark> = game.seats.iter().map(|seat| no_mark(seat.player)).collect();
    let mut cashed = vec![0; game.seats.len()];
    let mut recorded = 0;
    // Totals of all seats. What was sent may not fit in `Cents`.
    let (mut bought, mut left, mut sent) = (0, 0, 0_i128);

    let mut previous: Option<&Handover> = None;
    for handover in &game.handovers {
        if handover.from == handover.to || previous.is_some_and(|other| other.to != handover.from) {
            return Err(bad);
        }
        let from = places.get(&handover.from).copied();
        let from_before = from.map(|at| marks[at].clone());

        let (mut next, mut again) = (0, 0);
        for mark in &handover.before {
            // In the order of the seats, which stay once they are marked.
            let at = places.get(&mark.player).copied();
            let at = at.filter(|&at| at >= next).ok_or(bad.clone())?;
            next = at + 1;
            let (seat, before) = (&game.seats[at], &marks[at]);
            if !is_recorded(mark)
                || !(before.buy_ins..=seat.buy_ins.len()).contains(&mark.buy_ins)
                || !(before.cash_outs..=seat.cash_outs.len()).contains(&mark.cash_outs)
                || !(before.sent..=seat.sent.len()).contains(&mark.sent)
            {
                return Err(bad);
            }
            let new = &seat.cash_outs[before.cash_outs..mark.cash_outs];
            // Their buy-ins go up, so the first and the last are enough.
            if new.first().is_some_and(|c| c.buy_ins < before.buy_ins)
                || new.last().is_some_and(|c| c.buy_ins > mark.buy_ins)
            {
                return Err(bad);
            }
            let value = value_of(game, new);
            cashed[at] += value;
            left += value;
            bought += bought_in(&seat.buy_ins[before.buy_ins..mark.buy_ins]);
            sent += i128::from(latest(&seat.sent[..mark.sent]));
            sent -= i128::from(latest(&seat.sent[..before.sent]));
            again += usize::from(is_recorded(before));
            marks[at] = mark.clone();
        }
        if again != recorded {
            return Err(bad);
        }
        recorded = handover.before.len();

        let (mut kept, mut own_sent) = (0, 0);
        let mut own = None;
        let mut from_sent = 0;
        if let (Some(at), Some(before)) = (from, from_before) {
            let (seat, now) = (&game.seats[at], &marks[at]);
            let had_left = seat.cash_outs[..now.cash_outs].last();
            // The bank has no chips once it has handed over.
            if had_left.map_or(0, |cash_out| cash_out.buy_ins) != now.buy_ins {
                return Err(bad);
            }
            own = had_left.filter(|cash_out| cash_out.id == handover.id);
            kept = cashed[at];
            own_sent = latest(&seat.sent[..now.sent]);
            from_sent = handover.from_sent;
            if !(before.sent..=now.sent).contains(&from_sent) {
                return Err(bad);
            }
            // A bank that got it by a handover can't be paid, nor leave otherwise.
            if previous.is_some()
                && (from_sent != before.sent
                    || now.cash_outs != before.cash_outs + usize::from(own.is_some()))
            {
                return Err(bad);
            }
            // As in `hand_over_bank`: what they keep is marked, unless it was already.
            let marked = latest(&seat.sent[..from_sent]) != kept;
            if now.sent != from_sent + usize::from(marked) || own_sent != kept {
                return Err(bad);
            }
        }
        if handover.from_sent != from_sent
            || handover.cash_out != own.map(|cash_out| cash_out.id)
            || own.is_some_and(|cash_out| cash_out.at_ms != handover.at_ms)
            || own.is_none() && cash_outs.contains(&handover.id)
        {
            return Err(bad);
        }

        check_left_table(bought - left)?;
        let held = i128::from(bought) - (sent - i128::from(own_sent));
        let held = Cents::try_from(held).unwrap_or(Cents::MIN);
        let shown = transfer(held, kept)?;
        if (shown.kept, shown.amount) != (handover.kept, handover.amount) {
            return Err(bad);
        }
        previous = Some(handover);
    }

    if last.to != game.bank {
        return Err(bad);
    }
    for (seat, mark) in game.seats.iter().zip(&marks) {
        let since = seat.cash_outs.get(mark.cash_outs);
        if since.is_some_and(|cash_out| cash_out.buy_ins < mark.buy_ins) {
            return Err(bad);
        }
        let is_bank = seat.player == game.bank;
        if is_bank && (since.is_some() || seat.sent.len() > mark.sent) {
            return Err(bad);
        }
    }
    Ok(())
}

impl AppData {
    /// Records `new`, in which the bank leaves with these chips. What follows from
    /// the game is filled in here. Sending a recorded one again changes nothing.
    pub(crate) fn hand_over_bank(
        &mut self,
        game: Id,
        mut new: Handover,
        counts: Option<Vec<u32>>,
    ) -> Result<(), RuleError> {
        self.open_game_mut(game)?;
        self.player_mut(new.to)?;
        let game = self.open_game_mut(game)?;
        let mut cash_outs = game.seats.iter().flat_map(|seat| &seat.cash_outs);
        let cash_out = cash_outs.find(|cash_out| cash_out.id == new.id);
        if let Some(recorded) = game.handovers.iter().find(|other| other.id == new.id) {
            let recorded_counts = cash_out.map(|cash_out| &cash_out.counts);
            return if (recorded.from, recorded.to) == (new.from, new.to)
                && recorded.amount == new.amount
                && recorded_counts == counts.as_ref()
            {
                Ok(())
            } else {
                Err(RuleError::DuplicateId)
            };
        }
        if cash_out.is_some() {
            return Err(RuleError::DuplicateId);
        }
        // A request from an old screen, or one that came late.
        if new.from != game.bank {
            return Err(RuleError::NotTheBank);
        }
        if new.to == game.bank {
            return Err(RuleError::SameBank);
        }
        let shown = preview_handover(game, counts.as_deref())?;
        if shown.amount != new.amount {
            return Err(RuleError::AmountChanged);
        }

        new.kept = shown.kept;
        new.cash_out = counts.is_some().then_some(new.id);
        // A bank that isn't playing may have no seat, and then it keeps nothing.
        if let Ok(seat) = seat_mut(game, new.from) {
            if let Some(counts) = counts {
                seat.cash_outs.push(CashOut {
                    id: new.id,
                    counts,
                    at_ms: new.at_ms,
                    buy_ins: seat.buy_ins.len(),
                });
                seat.count = None;
            }
            new.from_sent = seat.sent.len();
            // They have what they keep, so nobody is to send it to them.
            if latest(&seat.sent) != shown.kept {
                seat.sent.push(shown.kept);
            }
        }
        game.bank = new.to;
        new.before = game.seats.iter().map(mark).filter(is_recorded).collect();
        game.handovers.push(new);
        Ok(())
    }

    /// Undoes the latest handover, if the old bank did nothing since. What others
    /// did stays.
    pub(crate) fn undo_handover(
        &mut self,
        game: Id,
        id: Id,
        returns: Cents,
    ) -> Result<(), RuleError> {
        let game = self.open_game_mut(game)?;
        if !game.handovers.iter().any(|handover| handover.id == id) {
            return Err(RuleError::NotFound);
        }
        let last = game.handovers.last().filter(|last| last.id == id);
        let last = last.cloned().ok_or(RuleError::NotTheLatest)?;
        let then = locked(game, last.from);
        let current = undo_handover_returns(game);
        if let Ok(seat) = seat_mut(game, last.from) {
            let now = mark(seat);
            if (now.buy_ins, now.cash_outs) != (then.buy_ins, then.cash_outs) {
                return Err(RuleError::OldBankLeftSince { from: last.from });
            }
            if now.sent != then.sent {
                return Err(RuleError::PaidSince { from: last.from });
            }
        }
        if current != Some(returns) {
            return Err(RuleError::AmountChanged);
        }
        if let Ok(seat) = seat_mut(game, last.from) {
            seat.cash_outs
                .retain(|cash_out| Some(cash_out.id) != last.cash_out);
            seat.sent.truncate(last.from_sent);
        }
        game.bank = last.from;
        game.handovers.pop();
        Ok(())
    }
}
