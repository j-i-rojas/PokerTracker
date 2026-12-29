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
    /// Records that the bank leaves and sent `amount` to `to`, the new bank.
    /// Sending a recorded one again changes nothing.
    pub(crate) fn hand_over_bank(
        &mut self,
        game: Id,
        id: Id,
        to: Id,
        counts: Option<Vec<u32>>,
        amount: Cents,
        now_ms: i64,
    ) -> Result<(), RuleError> {
        self.open_game_mut(game)?;
        self.player_mut(to)?;
        let game = self.open_game_mut(game)?;
        let mut cash_outs = game.seats.iter().flat_map(|seat| &seat.cash_outs);
        let cash_out = cash_outs.find(|cash_out| cash_out.id == id);
        if let Some(recorded) = game.handovers.iter().find(|other| other.id == id) {
            let recorded_counts = cash_out.map(|cash_out| &cash_out.counts);
            return if recorded.to == to
                && recorded.amount == amount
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
        if to == game.bank {
            return Err(RuleError::SameBank);
        }
        let shown = preview_handover(game, counts.as_deref())?;
        if shown.amount != amount {
            return Err(RuleError::AmountChanged);
        }

        let from = game.bank;
        let cash_out = counts.is_some().then_some(id);
        let mut from_sent = 0;
        // A bank that isn't playing may have no seat, and then it keeps nothing.
        if let Ok(seat) = seat_mut(game, from) {
            if let Some(counts) = counts {
                seat.cash_outs.push(CashOut {
                    id,
                    counts,
                    at_ms: now_ms,
                    buy_ins: seat.buy_ins.len(),
                });
                seat.count = None;
            }
            from_sent = seat.sent.len();
            // They have what they keep, so nobody is to send it to them.
            if latest(&seat.sent) != shown.kept {
                seat.sent.push(shown.kept);
            }
        }
        game.bank = to;
        // Someone without buy-ins can still have been sent money.
        let recorded = |seat: &&Seat| !seat.buy_ins.is_empty() || !seat.sent.is_empty();
        let before = game.seats.iter().filter(recorded).map(mark).collect();
        game.handovers.push(Handover {
            id,
            from,
            to,
            kept: shown.kept,
            amount,
            at_ms: now_ms,
            cash_out,
            from_sent,
            before,
        });
        Ok(())
    }

    /// Undoes the latest handover, if the old bank did nothing since. What others
    /// did stays.
    pub(crate) fn undo_handover(&mut self, game: Id, id: Id) -> Result<(), RuleError> {
        let game = self.open_game_mut(game)?;
        if !game.handovers.iter().any(|handover| handover.id == id) {
            return Err(RuleError::NotFound);
        }
        let last = game.handovers.last().filter(|last| last.id == id);
        let last = last.cloned().ok_or(RuleError::NotTheLatest)?;
        let then = locked(game, last.from);
        if let Ok(seat) = seat_mut(game, last.from) {
            if mark(seat) != then {
                return Err(RuleError::LeftSince);
            }
            seat.cash_outs
                .retain(|cash_out| Some(cash_out.id) != last.cash_out);
            seat.sent.truncate(last.from_sent);
        }
        game.bank = last.from;
        game.handovers.pop();
        Ok(())
    }
}
