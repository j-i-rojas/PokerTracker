//! Cash games: what each player put in, what their chips are worth and who the
//! bank pays.

use chrono::NaiveDate;

use crate::{
    AppData, BuyIn, CashGame, CashOut, Cents, ChipKind, Id, MAX_CHIP_COUNT, MAX_NAME_CHARS,
    MAX_POT, RuleError, Seat,
    action::{check_date, check_time},
    handover::{before_handover, kept, locked},
    money::{check_buy_in, take_chip_set},
};

/// Where a cash game stands: money received against chips counted.
#[derive(Clone, Debug, PartialEq)]
pub struct CashSummary {
    pub in_bank: Cents,
    /// Value of the chips that left the game, and of those counted so far.
    pub counted: Cents,
    /// `in_bank - counted`
    pub difference: Cents,
    /// The players still to be counted, in seat order: those in play and without a
    /// count.
    pub uncounted: Vec<Id>,
    /// Someone has bought in, so the chips can't change.
    pub chips_locked: bool,
    /// The game is open and closing it would succeed.
    pub can_close: bool,
    /// One per seat, in seat order.
    pub rows: Vec<CashRow>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CashRow {
    pub player: Id,
    pub total_in: Cents,
    /// All the player's cash-outs and their final count. `None` while they have
    /// chips that aren't counted.
    pub payout: Option<Cents>,
    /// `payout - total_in`
    pub net: Option<Cents>,
    /// The value of all the times they left.
    pub cashed_out: Cents,
    /// The player cashed out and hasn't bought in again.
    pub left: bool,
}

/// What the bank sends, and what it keeps.
#[derive(Clone, Debug, PartialEq)]
pub struct PayoutList {
    /// Players other than the bank with something to receive, and anyone else who
    /// ever had money marked as sent, also if it all came back. In seat order for a
    /// cash game, best place first for an elimination tourney.
    ///
    /// The bank isn't among them after a handover: the money it had been sent counts
    /// in what it holds, so there is nothing to put back, nor any mark to undo.
    pub rows: Vec<Payout>,
    /// The bank's own payout, if it is playing: with a buy-in in a cash game,
    /// as an entrant in an elimination tourney. In `left_payouts`, only if it
    /// has cashed out.
    pub bank_keeps: Option<Cents>,
    /// Everything marked as sent to those in `rows`, whatever the payouts are now.
    /// Without what earlier banks kept, which nobody sent.
    pub sent: Cents,
    /// Total of all payouts, sent or not. Without what earlier banks kept.
    pub to_send: Cents,
    /// What the bank still has to send. It is `to_send - sent + to_get_back`.
    pub still_to_send: Cents,
    /// What was sent and has to come back to the bank, as far as is known: in an
    /// open game also what waits for a count.
    pub to_get_back: Cents,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Payout {
    pub player: Id,
    /// What the player should have got from the bank in all. Zero for the bank.
    pub amount: Cents,
    /// What was marked as sent in all, the latest time. Zero if nothing was.
    pub sent: Cents,
    /// How many times something was marked as sent. Undoing the latest takes this.
    pub marks: usize,
    /// What was marked as sent in all, each time before the latest, in order.
    pub earlier: Vec<Cents>,
    /// The latest mark can be undone: no handover of the bank counted it.
    pub can_undo: bool,
    /// The part of `sent` that the player kept as the bank, when they left.
    pub kept: Cents,
    /// Exactly `amount` was sent.
    pub paid: bool,
    /// What to do about money that was sent, if it isn't `amount`.
    pub correction: Option<Correction>,
}

/// How to put right a payout that changed after money was sent.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Correction {
    /// Send this much more.
    SendMore(Cents),
    /// Ask for this much back.
    GetBack(Cents),
    /// The player is the bank now, so this much goes with the bank's money.
    ReturnToBank(Cents),
    /// More was sent than they left with, but they have chips that aren't counted.
    WhenCounted,
}

impl Payout {
    /// A payout of `amount`, and what was marked as sent each time. `None` if both
    /// are nothing. If it all came back the row stays, so that this can be undone.
    pub(crate) fn new(player: Id, is_bank: bool, amount: Cents, sent: &[Cents]) -> Option<Self> {
        let amount = if is_bank { 0 } else { amount };
        let marks = sent.len();
        let earlier = sent[..marks.saturating_sub(1)].to_vec();
        let sent = latest(sent);
        let correction = match amount - sent {
            _ if sent == 0 => None,
            0 => None,
            more if more > 0 => Some(Correction::SendMore(more)),
            less if is_bank => Some(Correction::ReturnToBank(-less)),
            less => Some(Correction::GetBack(-less)),
        };
        (amount > 0 || marks > 0).then_some(Self {
            player,
            amount,
            sent,
            marks,
            earlier,
            can_undo: marks > 0,
            kept: 0,
            paid: sent == amount,
            correction,
        })
    }

    /// Ticks the payout in `sent`, the player's amounts marked as sent. Ticking it
    /// again changes nothing.
    pub(crate) fn mark(&self, sent: &mut Vec<Cents>) {
        if !self.paid {
            sent.push(self.amount);
        }
    }
}

/// Removes the latest of `marks` amounts marked as sent. If it isn't there any more
/// this is a repeat, and an older one must not go too.
pub(crate) fn unmark(sent: &mut Vec<Cents>, marks: usize) -> Result<(), RuleError> {
    if marks == 0 || marks != sent.len() && marks != sent.len() + 1 {
        return Err(RuleError::MarksChanged);
    }
    sent.truncate(marks - 1);
    Ok(())
}

impl PayoutList {
    pub(crate) fn new(rows: Vec<Payout>, bank_keeps: Option<Cents>) -> Self {
        let sum = |of: fn(&Payout) -> Cents| total(rows.iter().map(of));
        Self {
            bank_keeps,
            sent: sum(|row| row.sent - row.kept),
            to_send: sum(|row| row.amount - row.kept),
            still_to_send: sum(|row| (row.amount - row.sent).max(0)),
            to_get_back: sum(|row| (row.sent - row.amount).max(0)),
            rows,
        }
    }

    pub(crate) fn row(&self, player: Id) -> Result<&Payout, RuleError> {
        let mut rows = self.rows.iter();
        rows.find(|row| row.player == player)
            .ok_or(RuleError::NotAPayout)
    }
}

/// What was marked as sent in all, given each time that something was.
pub(crate) fn latest(sent: &[Cents]) -> Cents {
    sent.last().copied().unwrap_or(0)
}

/// The value of `counts` chips of each color, in the order of `chips`.
pub fn chips_value(chips: &[ChipKind], counts: &[u32]) -> Cents {
    total(
        chips
            .iter()
            .zip(counts)
            .map(|(chip, &count)| chip.value.saturating_mul(count.into())),
    )
}

pub fn cash_summary(game: &CashGame) -> CashSummary {
    let in_bank = in_bank(game);
    let counted = counted(game);
    let rows = game
        .seats
        .iter()
        .map(|seat| {
            let total_in = total_in(seat);
            let payout = payout(game, seat);
            CashRow {
                player: seat.player,
                total_in,
                payout,
                net: payout.map(|payout| payout - total_in),
                cashed_out: cashed_out(game, seat),
                left: seat.has_left(),
            }
        })
        .collect();
    CashSummary {
        in_bank,
        counted,
        difference: in_bank - counted,
        uncounted: uncounted(game).collect(),
        chips_locked: has_buy_ins(game),
        can_close: !game.closed && check_closable(game).is_ok(),
        rows,
    }
}

/// The payouts of `game`: cash-outs and final counts. For an open game use
/// `left_payouts`, since here players not yet counted have too little to receive.
pub fn cash_payouts(game: &CashGame) -> PayoutList {
    let mut rows = Vec::new();
    let mut bank_keeps = None;
    for seat in &game.seats {
        let amount = cashed_out(game, seat).saturating_add(count_value(game, seat));
        let is_bank = seat.player == game.bank;
        if is_bank && !seat.buy_ins.is_empty() {
            bank_keeps = Some(amount);
        }
        rows.extend(payout_row(game, seat, amount));
    }
    PayoutList::new(rows, bank_keeps)
}

/// The payouts of an open game: the cash-outs of everyone who left, also if they
/// came back, and what was sent to anyone else before the game was reopened.
///
/// Counted chips are paid once the game is closed. But if they were paid before a
/// reopening, that money isn't asked back. While they aren't counted, nobody knows
/// how much of it that is.
pub fn left_payouts(game: &CashGame) -> PayoutList {
    let mut rows = Vec::new();
    let mut bank_keeps = None;
    for seat in &game.seats {
        let cashed_out = cashed_out(game, seat);
        let is_bank = seat.player == game.bank;
        if is_bank && !seat.cash_outs.is_empty() {
            bank_keeps = Some(cashed_out);
        }
        let most = cashed_out.saturating_add(count_value(game, seat));
        let amount = latest(&seat.sent).clamp(cashed_out, most);
        let mut row = payout_row(game, seat, amount);
        if let Some(row) = &mut row
            && matches!(row.correction, Some(Correction::GetBack(_)))
            && seat.in_play()
            && seat.count.is_none()
        {
            row.correction = Some(Correction::WhenCounted);
        }
        rows.extend(row);
    }
    PayoutList::new(rows, bank_keeps)
}

/// The row of a seat with a payout of `amount`, if it has one.
fn payout_row(game: &CashGame, seat: &Seat, amount: Cents) -> Option<Payout> {
    let is_bank = seat.player == game.bank;
    if is_bank && !game.handovers.is_empty() {
        return None;
    }
    let row = Payout::new(seat.player, is_bank, amount, &seat.sent)?;
    Some(Payout {
        can_undo: row.marks > locked(game, seat.player).sent,
        // The payout and what was sent never get below it while the handover stands.
        kept: kept(game, seat.player),
        ..row
    })
}

/// The money for the chips still on the table: buy-ins minus cash-outs. No action
/// takes it below zero.
pub fn on_table(game: &CashGame) -> Cents {
    let left = game.seats.iter().map(|seat| cashed_out(game, seat));
    in_bank(game) - total(left)
}

/// Sums amounts, none negative. It stops at the largest `Cents` instead of
/// overflowing. Real amounts are far too small to get there.
pub(crate) fn total(amounts: impl Iterator<Item = Cents>) -> Cents {
    amounts.fold(0, Cents::saturating_add)
}

fn total_in(seat: &Seat) -> Cents {
    bought_in(&seat.buy_ins)
}

pub(crate) fn bought_in(buy_ins: &[BuyIn]) -> Cents {
    total(buy_ins.iter().map(|buy_in| buy_in.amount))
}

/// The value of all the player's cash-outs.
pub(crate) fn cashed_out(game: &CashGame, seat: &Seat) -> Cents {
    value_of(game, &seat.cash_outs)
}

pub(crate) fn value_of(game: &CashGame, cash_outs: &[CashOut]) -> Cents {
    let values = cash_outs.iter();
    total(values.map(|cash_out| chips_value(&game.chip_set, &cash_out.counts)))
}

/// The value of the player's final count. Zero without one.
fn count_value(game: &CashGame, seat: &Seat) -> Cents {
    let count = seat.count.as_deref().unwrap_or_default();
    chips_value(&game.chip_set, count)
}

fn payout(game: &CashGame, seat: &Seat) -> Option<Cents> {
    let known = seat.count.is_some() || seat.has_left();
    known.then(|| cashed_out(game, seat).saturating_add(count_value(game, seat)))
}

pub(crate) fn in_bank(game: &CashGame) -> Cents {
    total(game.seats.iter().map(total_in))
}

fn counted(game: &CashGame) -> Cents {
    let seats = game.seats.iter();
    total(seats.flat_map(|seat| [cashed_out(game, seat), count_value(game, seat)]))
}

fn has_buy_ins(game: &CashGame) -> bool {
    game.seats.iter().any(|seat| !seat.buy_ins.is_empty())
}

fn uncounted(game: &CashGame) -> impl Iterator<Item = Id> {
    game.seats
        .iter()
        .filter(|seat| seat.in_play() && seat.count.is_none())
        .map(|seat| seat.player)
}

/// Checks an amount before it is added to `game`: a good buy-in, and not more
/// than the game can hold.
pub fn check_new_buy_in(game: &CashGame, amount: Cents) -> Result<(), RuleError> {
    check_buy_in(&game.chip_set, amount)?;
    if in_bank(game).saturating_add(amount) > MAX_POT {
        return Err(RuleError::TooMuchMoney);
    }
    Ok(())
}

/// Checks that `player` can leave the open `game` with these chips, and gives
/// their value.
pub fn check_cash_out(game: &CashGame, player: Id, counts: &[u32]) -> Result<Cents, RuleError> {
    if player == game.bank {
        return Err(RuleError::IsTheBank);
    }
    check_leaving(game, player, counts)
}

/// What follows if a player leaves.
#[derive(Clone, Debug, PartialEq)]
pub struct CashOutPreview {
    /// What their chips are worth.
    pub value: Cents,
    /// What they left with the times before.
    pub before: Cents,
    /// What was marked as sent to them by now.
    pub sent: Cents,
    /// What the bank has to send them then: `value + before - sent`. Below zero, they
    /// have to send that much back.
    pub to_send: Cents,
}

/// What follows if `player` leaves the open `game` with these chips of each color.
pub fn preview_cash_out(
    game: &CashGame,
    player: Id,
    counts: &[u32],
) -> Result<CashOutPreview, RuleError> {
    let value = check_cash_out(game, player, counts)?;
    let mut seats = game.seats.iter();
    let seat = seats
        .find(|seat| seat.player == player)
        .ok_or(RuleError::NotFound)?;
    let before = cashed_out(game, seat);
    let sent = latest(&seat.sent);
    Ok(CashOutPreview {
        value,
        before,
        sent,
        to_send: value.saturating_add(before).saturating_sub(sent),
    })
}

/// `check_cash_out`, for the bank too.
pub(crate) fn check_leaving(
    game: &CashGame,
    player: Id,
    counts: &[u32],
) -> Result<Cents, RuleError> {
    let mut seats = game.seats.iter();
    let seat = seats
        .find(|seat| seat.player == player)
        .ok_or(RuleError::NotFound)?;
    if !seat.in_play() {
        return Err(RuleError::NotInPlay);
    }
    check_count(seat, game.chip_set.len(), counts)?;
    let value = chips_value(&game.chip_set, counts);
    check_left_table(on_table(game) - value)?;
    Ok(value)
}

/// `on_table` is what a change would leave on the table.
pub(crate) fn check_left_table(on_table: Cents) -> Result<(), RuleError> {
    if on_table < 0 {
        return Err(RuleError::MoreThanOnTable { over: -on_table });
    }
    Ok(())
}

/// The closing rules: why `game` can't be closed yet, if so.
pub fn check_closable(game: &CashGame) -> Result<(), RuleError> {
    if !has_buy_ins(game) {
        return Err(RuleError::NoBuyIns);
    }
    if uncounted(game).next().is_some() {
        return Err(RuleError::NotEveryoneCounted);
    }
    let difference = in_bank(game) - counted(game);
    if difference != 0 {
        return Err(RuleError::ChipsDoNotMatch { difference });
    }
    Ok(())
}

/// The trimmed name of a game, if it has one.
pub(crate) fn game_name(name: &str) -> Result<Option<String>, RuleError> {
    let name = name.trim();
    if name.chars().count() > MAX_NAME_CHARS {
        return Err(RuleError::BadName);
    }
    Ok((!name.is_empty()).then(|| name.to_string()))
}

/// Checks the count of a seat in a game with `colors` chip colors.
pub(crate) fn check_count(seat: &Seat, colors: usize, counts: &[u32]) -> Result<(), RuleError> {
    if seat.buy_ins.is_empty() {
        return Err(RuleError::NoBuyIns);
    }
    if !seat.in_play() {
        return Err(RuleError::NotInPlay);
    }
    check_chips(colors, counts)
}

fn check_chips(colors: usize, counts: &[u32]) -> Result<(), RuleError> {
    if counts.len() != colors || counts.iter().any(|&count| count > MAX_CHIP_COUNT) {
        return Err(RuleError::BadCount);
    }
    Ok(())
}

/// Checks the cash-outs of an imported `game`, except for their IDs. The order in
/// which different players left isn't known, and one who bought in before may have
/// had it deleted since, so only what is on the table now counts.
pub(crate) fn check_cash_outs(game: &CashGame) -> Result<(), RuleError> {
    for seat in &game.seats {
        let mut before = 0;
        for cash_out in &seat.cash_outs {
            // Each needs a buy-in newer than the one before.
            if cash_out.buy_ins <= before || cash_out.buy_ins > seat.buy_ins.len() {
                return Err(RuleError::NotInPlay);
            }
            before = cash_out.buy_ins;
            check_chips(game.chip_set.len(), &cash_out.counts)?;
            check_time(cash_out.at_ms)?;
        }
    }
    check_left_table(on_table(game))
}

fn add_seat(game: &mut CashGame, player: Id) -> Result<(), RuleError> {
    if game.seats.iter().any(|seat| seat.player == player) {
        return Err(RuleError::AlreadySeated);
    }
    game.seats.push(Seat {
        player,
        buy_ins: Vec::new(),
        count: None,
        cash_outs: Vec::new(),
        sent: Vec::new(),
    });
    Ok(())
}

pub(crate) fn seat_mut(game: &mut CashGame, player: Id) -> Result<&mut Seat, RuleError> {
    game.seats
        .iter_mut()
        .find(|seat| seat.player == player)
        .ok_or(RuleError::NotFound)
}

impl AppData {
    /// Adds `game`, which arrives without a name or seats.
    pub(crate) fn create_cash_game(
        &mut self,
        mut game: CashGame,
        name: &str,
        players: Vec<Id>,
    ) -> Result<(), RuleError> {
        if self.cash_games.iter().any(|other| other.id == game.id) {
            return Err(RuleError::DuplicateId);
        }
        game.name = game_name(name)?;
        check_date(game.date)?;
        self.player_mut(game.bank)?;
        self.check_tourney(game.tourney)?;
        for player in players {
            self.player_mut(player)?;
            add_seat(&mut game, player)?;
        }
        game.chip_set = take_chip_set(game.chip_set)?;
        check_buy_in(&game.chip_set, game.usual_buy_in)?;
        self.cash_games.push(game);
        Ok(())
    }

    pub(crate) fn edit_cash_game(
        &mut self,
        id: Id,
        date: NaiveDate,
        name: &str,
    ) -> Result<(), RuleError> {
        let game = self.game_mut(id)?;
        check_date(date)?;
        game.name = game_name(name)?;
        game.date = date;
        Ok(())
    }

    pub(crate) fn set_cash_game_tourney(
        &mut self,
        game: Id,
        tourney: Option<Id>,
    ) -> Result<(), RuleError> {
        self.check_tourney(tourney)?;
        self.game_mut(game)?.tourney = tourney;
        Ok(())
    }

    pub(crate) fn delete_cash_game(&mut self, id: Id) -> Result<(), RuleError> {
        self.game_mut(id)?;
        self.cash_games.retain(|game| game.id != id);
        Ok(())
    }

    pub(crate) fn set_cash_bank(&mut self, game: Id, bank: Id) -> Result<(), RuleError> {
        self.open_game_mut(game)?;
        self.player_mut(bank)?;
        let game = self.open_game_mut(game)?;
        if !game.handovers.is_empty() {
            return Err(before_handover(game));
        }
        game.bank = bank;
        Ok(())
    }

    pub(crate) fn set_chips_and_buy_in(
        &mut self,
        game: Id,
        chip_set: Vec<ChipKind>,
        usual_buy_in: Cents,
    ) -> Result<(), RuleError> {
        let game = self.open_game_mut(game)?;
        let chip_set = take_chip_set(chip_set)?;
        // Without buy-ins there are no counts that depend on the chips either.
        if has_buy_ins(game) && chip_set != game.chip_set {
            return Err(RuleError::ChipSetLocked);
        }
        check_buy_in(&chip_set, usual_buy_in)?;
        game.chip_set = chip_set;
        game.usual_buy_in = usual_buy_in;
        Ok(())
    }

    pub(crate) fn add_cash_seat(&mut self, game: Id, player: Id) -> Result<(), RuleError> {
        self.open_game_mut(game)?;
        self.player_mut(player)?;
        add_seat(self.open_game_mut(game)?, player)
    }

    pub(crate) fn remove_cash_seat(&mut self, game: Id, player: Id) -> Result<(), RuleError> {
        let game = self.open_game_mut(game)?;
        let locked = locked(game, player);
        let seat = seat_mut(game, player)?;
        // Those entries of the seat must keep their places.
        if locked.buy_ins > 0 || locked.sent > 0 {
            return Err(before_handover(game));
        }
        if !seat.buy_ins.is_empty() {
            return Err(RuleError::HasBuyIns);
        }
        // Without the seat nobody would know about it.
        if latest(&seat.sent) > 0 {
            return Err(RuleError::HasSentMoney);
        }
        game.seats.retain(|seat| seat.player != player);
        Ok(())
    }

    /// Records a buy-in. Sending a recorded one again changes nothing.
    pub(crate) fn add_buy_in(
        &mut self,
        game: Id,
        player: Id,
        buy_in: BuyIn,
    ) -> Result<(), RuleError> {
        let game = self.open_game_mut(game)?;
        let recorded = game
            .seats
            .iter()
            .flat_map(|seat| seat.buy_ins.iter().map(|other| (seat.player, other)))
            .find(|(_, other)| other.id == buy_in.id);
        if let Some((owner, other)) = recorded {
            return if owner == player && other.amount == buy_in.amount {
                Ok(())
            } else {
                Err(RuleError::DuplicateId)
            };
        }
        check_new_buy_in(game, buy_in.amount)?;
        let seat = seat_mut(game, player)?;
        if seat.count.is_some() {
            return Err(RuleError::AlreadyCounted);
        }
        seat.buy_ins.push(buy_in);
        Ok(())
    }

    pub(crate) fn delete_buy_in(&mut self, game: Id, buy_in: Id) -> Result<(), RuleError> {
        let game = self.open_game_mut(game)?;
        let position = |seat: &Seat| seat.buy_ins.iter().position(|other| other.id == buy_in);
        let mut seats = game.seats.iter();
        let (player, at) = seats
            .find_map(|seat| position(seat).map(|at| (seat.player, at)))
            .ok_or(RuleError::NotFound)?;
        if at < locked(game, player).buy_ins {
            return Err(before_handover(game));
        }
        let seat = seat_mut(game, player)?;
        if at < seat.cashed_buy_ins() {
            return Err(RuleError::LeftSince);
        }
        if seat.count.is_some() {
            return Err(RuleError::AlreadyCounted);
        }
        seat.buy_ins.remove(at);
        let on_table = on_table(game);
        check_left_table(on_table).map_err(|_| {
            let others = game.seats.iter().filter(|seat| seat.player != player);
            let left = total(others.map(|seat| cashed_out(game, seat)));
            RuleError::MoreLeftThanCameIn {
                others: on_table.saturating_add(left) >= 0,
            }
        })
    }

    /// Records that `player` leaves. Sending a recorded one again changes nothing.
    pub(crate) fn cash_out(
        &mut self,
        game: Id,
        player: Id,
        mut cash_out: CashOut,
    ) -> Result<(), RuleError> {
        let game = self.open_game_mut(game)?;
        let recorded = game
            .seats
            .iter()
            .flat_map(|seat| seat.cash_outs.iter().map(|other| (seat.player, other)))
            .find(|(_, other)| other.id == cash_out.id);
        if let Some((owner, other)) = recorded {
            return if owner == player && other.counts == cash_out.counts {
                Ok(())
            } else {
                Err(RuleError::DuplicateId)
            };
        }
        // A cash-out made by a handover has its ID.
        if game.handovers.iter().any(|other| other.id == cash_out.id) {
            return Err(RuleError::DuplicateId);
        }
        check_cash_out(game, player, &cash_out.counts)?;
        let seat = seat_mut(game, player)?;
        cash_out.buy_ins = seat.buy_ins.len();
        seat.cash_outs.push(cash_out);
        seat.count = None;
        Ok(())
    }

    /// Undoes the latest cash-out of a player who hasn't bought in since.
    pub(crate) fn undo_cash_out(&mut self, game: Id, cash_out: Id) -> Result<(), RuleError> {
        let game = self.open_game_mut(game)?;
        let position = |seat: &Seat| {
            let mut cash_outs = seat.cash_outs.iter();
            cash_outs.position(|other| other.id == cash_out)
        };
        let mut seats = game.seats.iter();
        let (player, at) = seats
            .find_map(|seat| position(seat).map(|at| (seat.player, at)))
            .ok_or(RuleError::NotFound)?;
        if at < locked(game, player).cash_outs {
            return Err(before_handover(game));
        }
        let seat = seat_mut(game, player)?;
        if at + 1 < seat.cash_outs.len() || seat.in_play() {
            return Err(RuleError::LeftSince);
        }
        seat.cash_outs.pop();
        Ok(())
    }

    pub(crate) fn set_count(
        &mut self,
        game: Id,
        player: Id,
        counts: Option<Vec<u32>>,
    ) -> Result<(), RuleError> {
        let game = self.open_game_mut(game)?;
        let colors = game.chip_set.len();
        let seat = seat_mut(game, player)?;
        if seat.has_left() {
            return Err(RuleError::NotInPlay);
        }
        if let Some(counts) = &counts {
            check_count(seat, colors, counts)?;
        }
        seat.count = counts;
        Ok(())
    }

    /// Closes a game that balances. What was marked as sent stays, also where the
    /// payout is another one now.
    pub(crate) fn close_cash_game(&mut self, game: Id) -> Result<(), RuleError> {
        let game = self.open_game_mut(game)?;
        check_closable(game)?;
        game.closed = true;
        Ok(())
    }

    pub(crate) fn reopen_cash_game(&mut self, game: Id) -> Result<(), RuleError> {
        self.closed_game_mut(game)?.closed = false;
        Ok(())
    }

    pub(crate) fn mark_payout_paid(&mut self, game: Id, player: Id) -> Result<(), RuleError> {
        let game = self.game_mut(game)?;
        let payouts = if game.closed {
            cash_payouts(game)
        } else {
            left_payouts(game)
        };
        let row = payouts.row(player)?;
        row.mark(&mut seat_mut(game, player)?.sent);
        Ok(())
    }

    pub(crate) fn unmark_payout(
        &mut self,
        game: Id,
        player: Id,
        marks: usize,
    ) -> Result<(), RuleError> {
        let game = self.game_mut(game)?;
        let locked = locked(game, player).sent;
        let sent = &mut seat_mut(game, player)?.sent;
        // Otherwise it is a repeat, which changes nothing.
        if marks == sent.len() && (1..=locked).contains(&marks) {
            return Err(before_handover(game));
        }
        unmark(sent, marks)
    }

    pub(crate) fn check_tourney(&self, tourney: Option<Id>) -> Result<(), RuleError> {
        match tourney {
            Some(id) if !self.cash_tourneys.iter().any(|other| other.id == id) => {
                Err(RuleError::NotFound)
            }
            _ => Ok(()),
        }
    }

    fn game_mut(&mut self, id: Id) -> Result<&mut CashGame, RuleError> {
        self.cash_games
            .iter_mut()
            .find(|game| game.id == id)
            .ok_or(RuleError::NotFound)
    }

    pub(crate) fn open_game_mut(&mut self, id: Id) -> Result<&mut CashGame, RuleError> {
        let game = self.game_mut(id)?;
        if game.closed {
            return Err(RuleError::GameClosed);
        }
        Ok(game)
    }

    fn closed_game_mut(&mut self, id: Id) -> Result<&mut CashGame, RuleError> {
        let game = self.game_mut(id)?;
        if !game.closed {
            return Err(RuleError::GameOpen);
        }
        Ok(game)
    }
}
