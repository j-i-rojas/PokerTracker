//! Cash-outs and handovers in the export file: what an import takes and refuses.

mod common;

use common::*;
use poker_core::*;

fn import(data: &AppData) -> Result<AppData, ImportError> {
    from_export(&to_export(data, 0))
}

#[track_caller]
fn accepted(t: &Table) {
    assert_eq!(validate(&t.data), Ok(()));
    assert_eq!(import(&t.data).as_ref(), Ok(&t.data));
}

#[track_caller]
fn refused(t: &Table, change: impl FnOnce(&mut CashGame), error: RuleError) {
    let mut data = t.data.clone();
    change(&mut data.cash_games[0]);
    assert_ne!(data, t.data, "nothing was changed");
    assert_eq!(import(&data), Err(ImportError::Damaged(error)));
}

const ANA: usize = 0;
const BETO: usize = 1;
const CARO: usize = 2;
const DANI: usize = 3;

/// Caro leaves twice and is paid each time. Ana hands the bank over to Beto in
/// between, and Beto to Eva, who isn't playing. Then Ana returns.
fn night() -> Table {
    let mut t = friday();
    t.cash_out("Caro", [0, 0, 1, 5]).unwrap();
    t.pay("Caro", true).unwrap();
    t.hand_over("Beto", Some([0, 0, 2, 2])).unwrap();
    t.buy_in("Caro", BUY_IN).unwrap();
    t.cash_out("Caro", [0, 0, 0, 1]).unwrap();
    t.pay("Caro", true).unwrap();
    t.hand_over("Eva", Some([0, 0, 0, 1])).unwrap();
    t.buy_in("Ana", BUY_IN).unwrap();
    accepted(&t);
    let amounts = t.game().handovers.iter().map(|h| (h.kept, h.amount));
    let amounts: Vec<_> = amounts.collect();
    assert_eq!(amounts, [(1_200_000, 1_200_000), (500_000, 1_200_000)]);
    t
}

#[test]
fn accepts_what_the_actions_leave_after_a_handover() {
    // Settled to nothing, with the buy-in gone: a mark without buy-ins.
    let mut t = friday();
    let out = t.cash_out("Caro", [0, 0, 1, 5]).unwrap();
    t.pay("Caro", true).unwrap();
    t.undo_cash_out(out).unwrap();
    t.pay("Caro", true).unwrap();
    assert_eq!(t.seat("Caro").sent, [2_600_000, 0]);
    accepted(&t);
    let buy_in = t.seat("Caro").buy_ins[0].id;
    t.delete_buy_in(buy_in).unwrap();
    accepted(&t);
    t.hand_over("Beto", Some([0, 0, 2, 2])).unwrap();
    assert_eq!(t.game().handovers[0].before[CARO].buy_ins, 0);
    accepted(&t);

    // The first bank is the bank again, and leaves again.
    let mut t = night();
    t.hand_over("Ana", None).unwrap();
    accepted(&t);
    t.hand_over("Dani", Some([0; 4])).unwrap();
    accepted(&t);
    // Closed, paid, reopened, corrected and closed again.
    t.count("Dani", [0, 0, 2, 4]);
    t.close().unwrap();
    accepted(&t);
    t.reopen();
    t.buy_in("Beto", BUY_IN).unwrap();
    t.cash_out("Beto", [0, 0, 5, 1]).unwrap();
    t.pay("Beto", true).unwrap();
    accepted(&t);
    t.close().unwrap();
    accepted(&t);
    t.reopen();
    // Each handover undone, as far as they can be.
    while let Some(last) = t.game().handovers.last().cloned() {
        if t.undo_handover(last.id).is_err() {
            break;
        }
        accepted(&t);
    }
    // Empty seats that go, come back and get other places.
    let mut t = night();
    let id = t.id("Eva");
    for action in [
        Action::AddSeat {
            game: GAME,
            player: id,
        },
        Action::RemoveSeat {
            game: GAME,
            player: id,
        },
        Action::AddSeat {
            game: GAME,
            player: id,
        },
    ] {
        t.apply(action).unwrap();
        accepted(&t);
    }
    // A handover before anyone bought in.
    let mut t = friday();
    for buy_in in t.game().seats.clone().into_iter().flat_map(|s| s.buy_ins) {
        t.delete_buy_in(buy_in.id).unwrap();
    }
    t.hand_over("Eva", None).unwrap();
    accepted(&t);
    t.buy_in("Ana", BUY_IN).unwrap();
    accepted(&t);
}

#[test]
fn refuses_impossible_cash_outs() {
    use RuleError::*;
    let mut t = friday();
    t.cash_out("Caro", [0, 0, 1, 5]).unwrap();
    t.buy_in("Caro", BUY_IN).unwrap();
    t.cash_out("Caro", [0, 0, 0, 1]).unwrap();
    accepted(&t);
    let refused = |change: fn(&mut CashGame), error| refused(&t, change, error);

    // Without buy-ins.
    refused(
        |g| {
            let cash_out = g.seats[CARO].cash_outs[0].clone();
            g.seats[CARO].cash_outs.clear();
            g.seats.push(Seat {
                player: Id::from_u128(5),
                buy_ins: vec![],
                count: None,
                cash_outs: vec![cash_out],
                sent: vec![],
            });
        },
        NotInPlay,
    );
    // Before any buy-in, out of order, twice for the same ones, and beyond the list.
    refused(|g| g.seats[CARO].cash_outs[0].buy_ins = 0, NotInPlay);
    refused(|g| g.seats[CARO].cash_outs.reverse(), NotInPlay);
    refused(|g| g.seats[CARO].cash_outs[0].buy_ins = 2, NotInPlay);
    refused(|g| g.seats[CARO].cash_outs[1].buy_ins = 3, NotInPlay);
    refused(
        |g| g.seats[CARO].cash_outs[1].buy_ins = usize::MAX,
        NotInPlay,
    );
    // A count for someone who left.
    refused(|g| g.seats[CARO].count = Some(vec![0; 4]), NotInPlay);

    refused(|g| g.seats[CARO].cash_outs[0].counts = vec![0; 3], BadCount);
    refused(|g| g.seats[CARO].cash_outs[0].counts = vec![0; 5], BadCount);
    refused(
        |g| g.seats[CARO].cash_outs[0].counts[0] = MAX_CHIP_COUNT + 1,
        BadCount,
    );
    refused(|g| g.seats[CARO].cash_outs[0].at_ms = -1, BadTime);
    refused(
        |g| g.seats[CARO].cash_outs[0].at_ms = MAX_TIME_MS + 1,
        BadTime,
    );
    refused(
        |g| g.seats[CARO].cash_outs[1].id = g.seats[CARO].cash_outs[0].id,
        DuplicateId,
    );
    // $60,000 came in and $31,000 left.
    refused(
        |g| g.seats[CARO].cash_outs[1].counts = vec![0, 0, 5, 6],
        MoreThanOnTable { over: 100_000 },
    );
}

#[test]
fn refuses_impossible_handovers() {
    use RuleError::*;
    let t = night();
    let refused = |change: fn(&mut CashGame), error| refused(&t, change, error);
    let unknown = Id::from_u128(99);

    // The chain of banks.
    refused(|g| g.handovers[0].from = Id::from_u128(99), NotFound);
    refused(|g| g.handovers[1].to = Id::from_u128(99), NotFound);
    assert!(t.data.players.iter().all(|player| player.id != unknown));
    refused(|g| g.handovers[0].to = g.seats[DANI].player, BadHandover);
    refused(|g| g.handovers[0].to = g.handovers[0].from, BadHandover);
    refused(|g| g.bank = g.seats[DANI].player, BadHandover);
    refused(|g| g.handovers.reverse(), BadHandover);
    refused(
        |g| {
            g.handovers.pop();
        },
        BadHandover,
    );

    // Without the first, Ana left like any other player while Beto was the bank.
    let mut other = t.clone();
    other.data.cash_games[0].handovers.remove(0);
    accepted(&other);

    // The money.
    for at in [0, 1] {
        for by in [-1, 1, 100_000, Cents::MAX - 2_000_000, Cents::MIN] {
            let t = &t;
            let add = |sum: &mut Cents| *sum = sum.wrapping_add(by);
            self::refused(t, |g| add(&mut g.handovers[at].amount), BadHandover);
            self::refused(t, |g| add(&mut g.handovers[at].kept), BadHandover);
        }
    }
    // What came from the recorded data, changed there.
    refused(|g| g.seats[DANI].buy_ins[0].amount += 10_000, BadHandover);
    refused(|g| g.seats[ANA].cash_outs[0].counts[0] = 1, BadHandover);
    refused(|g| g.seats[CARO].sent[0] += 1, BadHandover);
    refused(|g| g.seats[ANA].sent[0] += 1, BadHandover);
    refused(|g| g.seats[CARO].sent[1] = 6_000_000, BankIsShort);

    // Times and IDs.
    refused(|g| g.handovers[0].at_ms = -1, BadTime);
    refused(|g| g.handovers[0].at_ms = MAX_TIME_MS + 1, BadTime);
    refused(|g| g.handovers[0].at_ms += 1, BadHandover);
    refused(|g| g.handovers[1].id = g.handovers[0].id, DuplicateId);
    refused(|g| g.handovers[0].id = Id::from_u128(77), BadHandover);
    refused(|g| g.handovers[0].cash_out = None, BadHandover);
    refused(
        |g| g.handovers[0].cash_out = Some(g.seats[CARO].cash_outs[0].id),
        BadHandover,
    );
    // The cash-out of a handover is someone else's.
    refused(
        |g| {
            let own = g.seats[ANA].cash_outs[0].id;
            g.seats[ANA].cash_outs[0].id = g.seats[CARO].cash_outs[0].id;
            g.seats[CARO].cash_outs[0].id = own;
        },
        BadHandover,
    );

    // Marks: beyond the lists, going down, of nobody seated, twice, missing, empty.
    refused(|g| g.handovers[0].before[DANI].buy_ins = 2, BadHandover);
    refused(|g| g.handovers[0].before[DANI].cash_outs = 1, BadHandover);
    refused(|g| g.handovers[0].before[DANI].sent = 1, BadHandover);
    refused(
        |g| g.handovers[0].before[DANI].sent = usize::MAX,
        BadHandover,
    );
    refused(|g| g.handovers[1].before[CARO].buy_ins = 1, BadHandover);
    refused(|g| g.handovers[1].before[BETO].buy_ins = 1, BadHandover);
    refused(|g| g.handovers[1].before[CARO].cash_outs = 0, BadHandover);
    refused(|g| g.handovers[1].before[CARO].sent = 0, BadHandover);
    refused(
        |g| g.handovers[0].before[DANI].player = Id::from_u128(5),
        BadHandover,
    );
    refused(
        |g| {
            let mark = g.handovers[0].before[DANI].clone();
            g.handovers[0].before.push(mark);
        },
        BadHandover,
    );
    refused(|g| g.handovers[0].before.reverse(), BadHandover);
    refused(
        |g| {
            g.handovers[0].before.pop();
        },
        BadHandover,
    );
    refused(
        |g| {
            g.handovers[1].before.pop();
        },
        BadHandover,
    );
    refused(
        |g| {
            g.handovers[1].before.remove(ANA);
        },
        BadHandover,
    );
    refused(
        |g| {
            g.seats.push(Seat {
                player: Id::from_u128(5),
                buy_ins: vec![],
                count: None,
                cash_outs: vec![],
                sent: vec![],
            });
            g.handovers[1].before.push(SeatMark {
                player: Id::from_u128(5),
                buy_ins: 0,
                cash_outs: 0,
                sent: 0,
            });
        },
        BadHandover,
    );

    // How much the bank had been sent before.
    refused(|g| g.handovers[0].from_sent = 2, BadHandover);
    refused(|g| g.handovers[1].from_sent = 1, BadHandover);
    refused(|g| g.handovers[1].from_sent = usize::MAX, BadHandover);
}

/// Each breaks a rule that the sums alone don't show.
#[test]
fn refuses_what_the_bank_could_not_have_done() {
    use RuleError::*;
    // The bank was marked as paid while it was the bank.
    let mut t = friday();
    t.hand_over("Beto", Some([0, 0, 2, 2])).unwrap();
    refused(&t, |g| g.seats[BETO].sent.push(5), BadHandover);
    t.hand_over("Eva", None).unwrap_err();
    t.hand_over("Eva", Some([0; 4])).unwrap();
    refused(
        &t,
        |g| {
            g.seats[BETO].sent = vec![5, 0];
            g.handovers[1].from_sent = 1;
            g.handovers[1].before[BETO].sent = 2;
        },
        BadHandover,
    );
    // It left like any other player.
    let mut t = friday();
    t.hand_over("Beto", Some([0; 4])).unwrap();
    refused(
        &t,
        |g| {
            g.seats[BETO].cash_outs.push(CashOut {
                id: Id::from_u128(77),
                counts: vec![0; 4],
                at_ms: 0,
                buy_ins: 2,
            });
        },
        BadHandover,
    );
    // It was in play, and handed over without counting.
    let mut t = friday();
    t.set_bank("Eva");
    t.hand_over("Beto", None).unwrap();
    refused(
        &t,
        |g| {
            g.handovers[0].from = g.seats[ANA].player;
        },
        BadHandover,
    );
    // A cash-out from before buy-ins that the handover counted was not there yet.
    let mut t = friday();
    t.hand_over("Eva", Some([0; 4])).unwrap();
    t.cash_out("Beto", [0; 4]).unwrap();
    refused(&t, |g| g.seats[BETO].cash_outs[0].buy_ins = 1, BadHandover);
}

#[test]
fn refuses_what_had_left_the_table_before_it_came_in() {
    // Caro leaves with more than was there at the handover, but not than is there now.
    let mut t = friday();
    t.cash_out("Caro", [0, 0, 0, 1]).unwrap();
    t.set_bank("Eva");
    t.hand_over("Ana", None).unwrap();
    t.buy_in("Dani", 10 * BUY_IN).unwrap();
    accepted(&t);
    refused(
        &t,
        |g| g.seats[CARO].cash_outs[0].counts = vec![0, 0, 0, 11],
        RuleError::MoreThanOnTable { over: 500_000 },
    );
}

#[test]
fn sums_that_do_not_fit_neither_panic_nor_wrap() {
    let mut t = friday();
    t.hand_over("Eva", Some([0; 4])).unwrap();
    // Marked as sent to so many players that all of it doesn't fit in `Cents`.
    for n in 0..20_000 {
        let player = Id::from_u128(1_000_000 + n);
        t.data.players.push(Player {
            id: player,
            name: format!("Player {n}"),
            hidden: false,
        });
        t.data.cash_games[0].seats.push(Seat {
            player,
            buy_ins: vec![],
            count: None,
            cash_outs: vec![],
            sent: vec![MAX_POT],
        });
    }
    let eva = t.id("Eva");
    let seats = &mut t.data.cash_games[0].seats;
    seats.push(Seat {
        player: eva,
        buy_ins: vec![],
        count: None,
        cash_outs: vec![],
        sent: vec![],
    });
    accepted(&t);
    let game = t.game();
    assert!(bank_holds(game) < 0);
    assert!(undo_handover_returns(game).unwrap() < 0);
    assert_eq!(preview_handover(game, None), Err(RuleError::BankIsShort));
    let list = left_payouts(game);
    assert_eq!(list.sent, Cents::MAX);
    cash_summary(game);

    // Eva had been sent money too, and counted in a handover that can't have been.
    refused(
        &t,
        |g| {
            for seat in g.seats.iter().skip(4).take(20_000) {
                g.handovers[0].before.push(SeatMark {
                    player: seat.player,
                    buy_ins: 0,
                    cash_outs: 0,
                    sent: 1,
                });
            }
        },
        RuleError::BankIsShort,
    );
}

/// The sums are right in each of these, or would be.
#[test]
fn refuses_handovers_that_only_add_up() {
    let bad = |t: &Table, change: fn(&mut CashGame)| refused(t, change, RuleError::BadHandover);

    // Eva isn't playing, and hands over to Ana.
    let mut t = friday();
    t.set_bank("Eva");
    let caro = t.cash_out("Caro", [0; 4]).unwrap();
    t.hand_over("Ana", None).unwrap();
    accepted(&t);
    assert_eq!(caro, t.game().seats[CARO].cash_outs[0].id);
    // To the same bank.
    bad(&t, |g| {
        g.bank = g.handovers[0].from;
        g.handovers[0].to = g.bank;
    });
    bad(&t, |g| g.handovers[0].from_sent = 1);
    // With the ID of a cash-out that isn't its own.
    bad(&t, |g| g.handovers[0].id = g.seats[CARO].cash_outs[0].id);

    // Buy-ins that were there at the first handover, and not at the second.
    let mut t = friday();
    t.set_bank("Eva");
    t.hand_over("Ana", None).unwrap();
    t.hand_over("Eva", Some([0; 4])).unwrap();
    bad(&t, |g| g.handovers[0].before[BETO].buy_ins = 3);
    bad(&t, |g| {
        g.handovers[1].before[BETO].buy_ins = 1;
        g.handovers[1].amount -= BUY_IN;
    });
    // Beto left after the first one, which counted both of their buy-ins.
    let mut t = friday();
    t.set_bank("Eva");
    t.hand_over("Ana", None).unwrap();
    t.cash_out("Beto", [0; 4]).unwrap();
    t.hand_over("Eva", Some([0; 4])).unwrap();
    accepted(&t);
    bad(&t, |g| g.seats[BETO].cash_outs[0].buy_ins = 1);

    let t = night();
    // Caro's payment was there at the first handover, and not at the second.
    bad(&t, |g| {
        g.handovers[1].before[CARO].sent = 0;
        g.handovers[1].amount = 4_300_000;
    });
    // Caro left the second time before the buy-in for it.
    bad(&t, |g| {
        g.handovers[1].before[CARO].buy_ins = 1;
        g.handovers[1].amount = 200_000;
    });
    // Beto left like any other player while they were the bank.
    bad(&t, |g| {
        g.handovers[1].id = Id::from_u128(77);
        g.handovers[1].cash_out = None;
    });

    // What Ana keeps is marked once, and is what they have in all.
    let mut t = friday();
    t.hand_over("Beto", Some([0, 0, 2, 2])).unwrap();
    bad(&t, |g| g.seats[ANA].sent[0] += 1);
    bad(&t, |g| {
        g.seats[ANA].sent.insert(0, 5);
        g.handovers[0].before[ANA].sent = 2;
    });
}
