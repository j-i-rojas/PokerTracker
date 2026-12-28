//! Cash games: what each player put in, what their chips are worth and who the
//! bank pays.

use chrono::NaiveDate;

use crate::{
    AppData, BuyIn, CashGame, Cents, ChipKind, Id, MAX_CHIP_COUNT, MAX_NAME_CHARS, RuleError, Seat,
    money::{check_buy_in, take_chip_set},
};

/// Where a cash game stands: money received against chips counted.
#[derive(Clone, Debug, PartialEq)]
pub struct CashSummary {
    pub in_bank: Cents,
    /// Value of the chips of the players counted so far.
    pub counted: Cents,
    /// `in_bank - counted`
    pub difference: Cents,
    /// The players still to be counted, in seat order: those with a buy-in and
    /// no count.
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
    /// Value of the player's chips, once counted.
    pub payout: Option<Cents>,
    /// `payout - total_in`
    pub net: Option<Cents>,
}

/// What the bank sends, and what it keeps.
#[derive(Clone, Debug, PartialEq)]
pub struct PayoutList {
    /// Players other than the bank with something to receive: in seat order for
    /// a cash game, best place first for an elimination tourney.
    pub rows: Vec<Payout>,
    /// The bank's own payout, if it is playing: with a buy-in in a cash game,
    /// as an entrant in an elimination tourney.
    pub bank_keeps: Option<Cents>,
    /// Total of the rows ticked as paid.
    pub sent: Cents,
    /// Total of all rows, ticked or not.
    pub to_send: Cents,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Payout {
    pub player: Id,
    pub amount: Cents,
    /// The amount ticked as paid is this one.
    pub paid: bool,
}

impl Payout {
    /// A payout of `amount`, with the amount ticked as paid, if any.
    pub(crate) fn new(player: Id, amount: Cents, ticked: Option<Cents>) -> Self {
        Self {
            player,
            amount,
            paid: ticked == Some(amount),
        }
    }
}

impl PayoutList {
    pub(crate) fn new(rows: Vec<Payout>, bank_keeps: Option<Cents>) -> Self {
        let sent = total(rows.iter().filter(|row| row.paid).map(|row| row.amount));
        let to_send = total(rows.iter().map(|row| row.amount));
        Self {
            rows,
            bank_keeps,
            sent,
            to_send,
        }
    }

    /// What `player` receives.
    pub(crate) fn amount(&self, player: Id) -> Result<Cents, RuleError> {
        self.rows
            .iter()
            .find(|row| row.player == player)
            .map(|row| row.amount)
            .ok_or(RuleError::NotAPayout)
    }

    /// `player` receives something and it is ticked. Other ticks are stale.
    pub(crate) fn is_paid(&self, player: Id) -> bool {
        self.rows.iter().any(|row| row.player == player && row.paid)
    }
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

/// The payouts of `game`. Players not yet counted have nothing to receive.
pub fn cash_payouts(game: &CashGame) -> PayoutList {
    let mut rows = Vec::new();
    let mut bank_keeps = None;
    for seat in &game.seats {
        let amount = payout(game, seat).unwrap_or(0);
        if seat.player == game.bank {
            if !seat.buy_ins.is_empty() {
                bank_keeps = Some(amount);
            }
        } else if amount > 0 {
            rows.push(Payout::new(seat.player, amount, seat.paid));
        }
    }
    PayoutList::new(rows, bank_keeps)
}

/// Sums amounts, none negative. It stops at the largest `Cents` instead of
/// overflowing. Real amounts are far too small to get there.
fn total(amounts: impl Iterator<Item = Cents>) -> Cents {
    amounts.fold(0, Cents::saturating_add)
}

fn total_in(seat: &Seat) -> Cents {
    total(seat.buy_ins.iter().map(|buy_in| buy_in.amount))
}

fn payout(game: &CashGame, seat: &Seat) -> Option<Cents> {
    let counts = seat.count.as_ref()?;
    Some(chips_value(&game.chip_set, counts))
}

fn in_bank(game: &CashGame) -> Cents {
    total(game.seats.iter().map(total_in))
}

fn counted(game: &CashGame) -> Cents {
    total(game.seats.iter().filter_map(|seat| payout(game, seat)))
}

fn has_buy_ins(game: &CashGame) -> bool {
    game.seats.iter().any(|seat| !seat.buy_ins.is_empty())
}

fn uncounted(game: &CashGame) -> impl Iterator<Item = Id> {
    game.seats
        .iter()
        .filter(|seat| !seat.buy_ins.is_empty() && seat.count.is_none())
        .map(|seat| seat.player)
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
    if counts.len() != colors || counts.iter().any(|&count| count > MAX_CHIP_COUNT) {
        return Err(RuleError::BadCount);
    }
    Ok(())
}

fn add_seat(game: &mut CashGame, player: Id) -> Result<(), RuleError> {
    if game.seats.iter().any(|seat| seat.player == player) {
        return Err(RuleError::AlreadySeated);
    }
    game.seats.push(Seat {
        player,
        buy_ins: Vec::new(),
        count: None,
        paid: None,
    });
    Ok(())
}

fn seat_mut(game: &mut CashGame, player: Id) -> Result<&mut Seat, RuleError> {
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
        self.open_game_mut(game)?.bank = bank;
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
        if !seat_mut(game, player)?.buy_ins.is_empty() {
            return Err(RuleError::HasBuyIns);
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
        check_buy_in(&game.chip_set, buy_in.amount)?;
        let seat = seat_mut(game, player)?;
        if seat.count.is_some() {
            return Err(RuleError::AlreadyCounted);
        }
        seat.buy_ins.push(buy_in);
        Ok(())
    }

    pub(crate) fn delete_buy_in(&mut self, game: Id, buy_in: Id) -> Result<(), RuleError> {
        let seat = self
            .open_game_mut(game)?
            .seats
            .iter_mut()
            .find(|seat| seat.buy_ins.iter().any(|other| other.id == buy_in))
            .ok_or(RuleError::NotFound)?;
        if seat.count.is_some() {
            return Err(RuleError::AlreadyCounted);
        }
        seat.buy_ins.retain(|other| other.id != buy_in);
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
        if let Some(counts) = &counts {
            check_count(seat, colors, counts)?;
        }
        seat.count = counts;
        Ok(())
    }

    /// Closes a game that balances, dropping the ticks of changed payouts.
    pub(crate) fn close_cash_game(&mut self, game: Id) -> Result<(), RuleError> {
        let game = self.open_game_mut(game)?;
        check_closable(game)?;
        let payouts = cash_payouts(game);
        for seat in &mut game.seats {
            if !payouts.is_paid(seat.player) {
                seat.paid = None;
            }
        }
        game.closed = true;
        Ok(())
    }

    pub(crate) fn reopen_cash_game(&mut self, game: Id) -> Result<(), RuleError> {
        self.closed_game_mut(game)?.closed = false;
        Ok(())
    }

    pub(crate) fn set_payout_paid(
        &mut self,
        game: Id,
        player: Id,
        paid: bool,
    ) -> Result<(), RuleError> {
        let game = self.closed_game_mut(game)?;
        let amount = cash_payouts(game).amount(player)?;
        seat_mut(game, player)?.paid = paid.then_some(amount);
        Ok(())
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

    fn open_game_mut(&mut self, id: Id) -> Result<&mut CashGame, RuleError> {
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
