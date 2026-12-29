//! The bank leaving a cash game: it hands the money over to a new bank.

use crate::{
    AppData, CashGame, CashOut, Cents, Handover, Id, RuleError, Seat, SeatMark,
    cash::{cashed_out, check_leaving, in_bank, latest, seat_mut, total},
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
    Some(bank_holds(game) - own.map_or(0, |seat| latest(&seat.sent)))
}

/// How many of the player's entries the latest handover counted, always the first
/// ones. They can't change, since its amount came from them. Those counted by the
/// handovers before are among them.
pub(crate) fn locked(game: &CashGame, player: Id) -> SeatMark {
    let marks = game.handovers.last().map(|last| last.before.iter());
    let mark = marks.and_then(|mut marks| marks.find(|mark| mark.player == player));
    mark.cloned().unwrap_or(SeatMark {
        player,
        buy_ins: 0,
        cash_outs: 0,
        sent: 0,
    })
}

fn mark(seat: &Seat) -> SeatMark {
    SeatMark {
        player: seat.player,
        buy_ins: seat.buy_ins.len(),
        cash_outs: seat.cash_outs.len(),
        sent: seat.sent.len(),
    }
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
        // Someone without buy-ins can still have been sent money.
        let recorded = |seat: &&Seat| !seat.buy_ins.is_empty() || !seat.sent.is_empty();
        new.before = game.seats.iter().filter(recorded).map(mark).collect();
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
                return Err(RuleError::LeftSince);
            }
            if now.sent != then.sent {
                return Err(RuleError::PaidSince);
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
