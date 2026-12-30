//! Players who leave a cash game before it ends.

mod common;

use common::{BUY_IN, GAME, Table, friday};
use poker_core::*;

/// $26,000
const CAROS: [u32; 4] = [0, 0, 1, 5];

/// What is in play counted, so that `friday` closes after Caro left with $26,000.
fn count_the_rest(t: &mut Table) {
    t.count("Ana", [0, 0, 2, 2]); // $12,000
    t.count("Beto", [0; 4]);
    t.count("Dani", [10, 6, 3, 1]); // $12,000
}

#[test]
fn paid_leaves_returns_and_leaves_again() {
    let mut t = friday(); // $50,000 in
    t.cash_out("Caro", CAROS).unwrap(); // $26,000
    assert_eq!(on_table(t.game()), 2_400_000);
    t.pay("Caro", true).unwrap(); // while open
    t.buy_in("Caro", 1_000_000).unwrap(); // returns
    t.cash_out("Caro", [0, 0, 0, 1]).unwrap(); // $5,000
    let row = t.left("Caro");
    assert_eq!((row.amount, row.sent), (3_100_000, 2_600_000));
    assert_eq!(row.correction, Some(Correction::SendMore(500_000)));
    t.pay("Caro", true).unwrap();
    assert!(t.left("Caro").paid);
    t.pay("Caro", false).unwrap();
    assert_eq!(t.left("Caro").sent, 2_600_000); // the first payment stands
    // Said again, it must not take that one back too.
    t.unmark("Caro", 2).unwrap();
    assert_eq!(t.seat("Caro").sent, [2_600_000]);
}

#[test]
fn closes_without_asking_who_left() {
    let mut t = friday();
    t.cash_out("Caro", CAROS).unwrap();
    count_the_rest(&mut t);
    t.close().unwrap();
    assert_eq!(t.nets(), [200_000, -2_000_000, 1_600_000, 200_000]);
}

#[test]
fn a_cash_out_is_recorded_with_what_the_seat_had() {
    let mut t = friday();
    let first = t.cash_out("Beto", [0, 0, 0, 1]).unwrap();
    t.buy_in("Beto", BUY_IN).unwrap();
    let second = t.cash_out("Beto", [0; 4]).unwrap();
    let cash_out = |id, counts: [u32; 4], buy_ins| CashOut {
        id,
        counts: counts.to_vec(),
        at_ms: 1_234,
        buy_ins,
    };
    assert_eq!(
        t.seat("Beto").cash_outs,
        [
            cash_out(first, [0, 0, 0, 1], 2),
            cash_out(second, [0; 4], 3)
        ]
    );
}

#[test]
fn the_summary_counts_what_left() {
    let mut t = friday();
    t.cash_out("Caro", CAROS).unwrap();
    let s = cash_summary(t.game());
    assert_eq!((s.in_bank, s.counted), (5_000_000, 2_600_000));
    assert_eq!(s.difference, on_table(t.game()));
    assert_eq!(s.uncounted, ["Ana", "Beto", "Dani"].map(|p| t.id(p)));
    let row = t.row("Caro");
    assert!(row.left && !t.row("Ana").left);
    assert_eq!((row.payout, row.net), (Some(2_600_000), Some(1_600_000)));

    // Back in play, their result is open again but the chips stay out.
    t.buy_in("Caro", BUY_IN).unwrap();
    let row = t.row("Caro");
    assert_eq!((row.left, row.payout, row.net), (false, None, None));
    let s = cash_summary(t.game());
    assert_eq!((s.counted, s.uncounted.len()), (2_600_000, 4));
    t.count("Caro", [0, 0, 0, 1]);
    assert_eq!(t.row("Caro").payout, Some(3_100_000));
    assert_eq!(on_table(t.game()), 3_400_000, "a count takes no chips away");
}

#[test]
fn nobody_leaves_with_more_than_is_on_the_table() {
    let mut t = friday();
    let counts = [0, 0, 1, 10]; // $51,000
    let over = RuleError::MoreThanOnTable { over: 100_000 };
    assert_eq!(
        check_cash_out(t.game(), t.id("Caro"), &counts),
        Err(over.clone())
    );
    assert_eq!(t.cash_out("Caro", counts), Err(over));

    t.cash_out("Dani", [0, 0, 0, 8]).unwrap(); // $40,000 of $50,000
    let over = RuleError::MoreThanOnTable { over: 500_000 };
    assert_eq!(t.cash_out("Caro", [0, 0, 0, 3]), Err(over));
    let caro = t.id("Caro");
    assert_eq!(
        check_cash_out(t.game(), caro, &[0, 0, 0, 2]),
        Ok(1_000_000),
        "all that is left"
    );
    t.cash_out("Caro", [0, 0, 0, 2]).unwrap();
    assert_eq!(on_table(t.game()), 0);
}

#[test]
fn only_players_in_play_who_are_not_the_bank_leave() {
    let mut t = friday();
    assert_eq!(t.cash_out("Ana", [0; 4]), Err(RuleError::IsTheBank));
    assert_eq!(t.cash_out("Eva", [0; 4]), Err(RuleError::NotFound));
    let player = t.id("Eva");
    t.apply(Action::AddSeat { game: GAME, player }).unwrap();
    assert!(!t.seat("Eva").in_play());
    assert_eq!(t.cash_out("Eva", [0; 4]), Err(RuleError::NotInPlay));

    assert!(t.seat("Caro").in_play());
    t.cash_out("Caro", CAROS).unwrap();
    assert!(!t.seat("Caro").in_play());
    assert_eq!(t.cash_out("Caro", [0; 4]), Err(RuleError::NotInPlay));
    t.buy_in("Caro", BUY_IN).unwrap();
    assert!(t.seat("Caro").in_play());
}

#[test]
fn a_cash_out_needs_a_good_count_and_an_open_game() {
    let mut t = friday();
    let player = t.id("Caro");
    for counts in [vec![], vec![0; 3], vec![0; 5], vec![MAX_CHIP_COUNT + 1; 4]] {
        let action = Action::CashOut {
            game: GAME,
            player,
            cash_out: Id::from_u128(7),
            counts,
        };
        assert_eq!(t.apply(action), Err(RuleError::BadCount));
    }
    let cash_out = t.cash_out("Caro", CAROS).unwrap();
    count_the_rest(&mut t);
    t.close().unwrap();
    assert_eq!(t.cash_out("Dani", [0; 4]), Err(RuleError::GameClosed));
    assert_eq!(t.undo_cash_out(cash_out), Err(RuleError::GameClosed));
}

#[test]
fn leaving_with_nothing_leaves_no_payout() {
    let mut t = friday();
    t.cash_out("Caro", [0; 4]).unwrap();
    assert_eq!(t.find_left("Caro"), None);
    assert_eq!(t.pay("Caro", true), Err(RuleError::NotAPayout));
    let row = t.row("Caro");
    assert!(row.left);
    assert_eq!((row.payout, row.net), (Some(0), Some(-1_000_000)));
}

#[test]
fn who_left_is_not_counted() {
    let mut t = friday();
    t.cash_out("Caro", CAROS).unwrap();
    assert_eq!(t.set_count("Caro", Some([0; 4])), Err(RuleError::NotInPlay));
    assert_eq!(t.set_count("Caro", None), Err(RuleError::NotInPlay));
}

#[test]
fn a_cash_out_replaces_the_count() {
    let mut t = friday();
    t.count("Caro", [0, 0, 0, 1]);
    t.cash_out("Caro", CAROS).unwrap();
    assert_eq!(t.seat("Caro").count, None);
    assert_eq!(cash_summary(t.game()).counted, 2_600_000);
}

#[test]
fn undoing_a_cash_out_puts_the_player_back_in_play() {
    let mut t = friday();
    let before = t.data.clone();
    let cash_out = t.cash_out("Caro", CAROS).unwrap();
    t.undo_cash_out(cash_out).unwrap();
    assert!(t.seat("Caro").in_play());
    assert_eq!(t.data, before);
    assert_eq!(t.undo_cash_out(cash_out), Err(RuleError::NotFound));
}

#[test]
fn only_the_latest_cash_out_is_undone_and_not_after_a_new_buy_in() {
    let mut t = friday();
    let first = t.cash_out("Caro", CAROS).unwrap();
    let rebuy = t.buy_in("Caro", BUY_IN).unwrap();
    assert_eq!(t.undo_cash_out(first), Err(RuleError::LeftSince));
    let second = t.cash_out("Caro", [0; 4]).unwrap();
    assert_eq!(t.undo_cash_out(first), Err(RuleError::LeftSince));

    // Another player's don't matter.
    t.cash_out("Dani", [0; 4]).unwrap();
    t.undo_cash_out(second).unwrap();
    t.delete_buy_in(rebuy).unwrap();
    t.undo_cash_out(first).unwrap();
    assert_eq!(t.seat("Caro").cash_outs, []);
}

#[test]
fn a_buy_in_from_before_a_cash_out_stays() {
    let mut t = friday();
    let old = t.seat("Caro").buy_ins[0].id;
    let cash_out = t.cash_out("Caro", [0; 4]).unwrap();
    assert_eq!(t.delete_buy_in(old), Err(RuleError::LeftSince));
    let new = t.buy_in("Caro", BUY_IN).unwrap();
    assert_eq!(t.delete_buy_in(old), Err(RuleError::LeftSince));
    t.delete_buy_in(new).unwrap();
    assert!(!t.seat("Caro").in_play());
    t.undo_cash_out(cash_out).unwrap();
    t.delete_buy_in(old).unwrap();
}

#[test]
fn a_buy_in_stays_if_more_would_have_left_than_came_in() {
    let mut t = friday();
    t.cash_out("Caro", [0, 0, 5, 8]).unwrap(); // $45,000 of $50,000
    let betos = t.seat("Beto").buy_ins[1].id;
    let more = Err(RuleError::MoreLeftThanCameIn { others: true });
    assert_eq!(t.delete_buy_in(betos), more);

    // With exactly that much left it can go.
    t.buy_in("Dani", 500_000).unwrap();
    t.delete_buy_in(betos).unwrap();
    assert_eq!(on_table(t.game()), 0);
}

/// What the app tells the host to do about it: each step works, in this order.
#[test]
fn a_wrong_cash_out_from_before_a_return_can_be_put_right() {
    let mut t = friday();
    let wrong = t.cash_out("Caro", [0, 0, 0, 5]).unwrap(); // $25,000
    let again = t.buy_in("Caro", BUY_IN).unwrap();
    let betos = t.cash_out("Beto", [0, 0, 0, 6]).unwrap(); // $30,000 of $35,000
    t.count("Caro", [0, 0, 2, 0]);
    assert_eq!(t.undo_cash_out(wrong), Err(RuleError::LeftSince));
    t.set_count("Caro", None).unwrap();
    let more = Err(RuleError::MoreLeftThanCameIn { others: true });
    assert_eq!(t.delete_buy_in(again), more);
    t.undo_cash_out(betos).unwrap();
    t.delete_buy_in(again).unwrap();
    t.undo_cash_out(wrong).unwrap();

    t.cash_out("Caro", CAROS).unwrap();
    t.buy_in("Caro", BUY_IN).unwrap();
    t.cash_out("Beto", [0, 0, 0, 6]).unwrap();
    t.count("Ana", [0, 0, 1, 0]);
    t.count("Caro", [0, 0, 2, 0]);
    t.count("Dani", [0, 0, 1, 0]);
    t.close().unwrap();
}

/// The app then doesn't tell the host to undo the cash-outs of others.
#[test]
fn a_buy_in_that_stays_because_of_their_own_cash_out_needs_another() {
    for others_leave in [false, true] {
        let mut t = friday(); // $50,000 in
        let wrong = t.cash_out("Beto", [2, 0, 0, 8]).unwrap(); // $40,200
        let again = t.buy_in("Beto", 700_000).unwrap();
        if others_leave {
            // Without this $100 it is still too much.
            t.cash_out("Caro", [1, 0, 0, 0]).unwrap();
        }
        let danis = t.seat("Dani").buy_ins[0].id;
        t.delete_buy_in(danis).unwrap();
        let more = Err(RuleError::MoreLeftThanCameIn { others: false });
        assert_eq!(t.delete_buy_in(again), more);

        t.buy_in("Dani", BUY_IN).unwrap();
        t.delete_buy_in(again).unwrap();
        t.undo_cash_out(wrong).unwrap();
    }
}

#[test]
fn undoing_after_a_payment_keeps_what_was_sent() {
    let mut t = friday();
    let cash_out = t.cash_out("Caro", CAROS).unwrap();
    t.pay("Caro", true).unwrap();
    t.undo_cash_out(cash_out).unwrap();
    assert_eq!(t.seat("Caro").sent, [2_600_000]);
    let row = t.left("Caro");
    assert_eq!((row.amount, row.sent), (0, 2_600_000));
    assert_eq!(row.correction, Some(Correction::WhenCounted));

    // Counted again, and it was $1,000 less.
    t.cash_out("Caro", [0, 0, 0, 5]).unwrap();
    let back = Some(Correction::GetBack(100_000));
    assert_eq!(t.left("Caro").correction, back);
    t.pay("Caro", true).unwrap();
    assert_eq!(t.seat("Caro").sent, [2_600_000, 2_500_000]);
}

#[test]
fn money_that_all_came_back_is_recorded_as_nothing_sent() {
    let mut t = friday();
    let cash_out = t.cash_out("Caro", CAROS).unwrap();
    t.pay("Caro", true).unwrap();
    t.undo_cash_out(cash_out).unwrap();
    t.pay("Caro", true).unwrap();
    t.pay("Caro", true).unwrap();
    assert_eq!(t.seat("Caro").sent, [2_600_000, 0]);
    assert_settled(&t.left("Caro"));

    // They leave again, and get all of it again.
    t.cash_out("Caro", CAROS).unwrap();
    let row = t.left("Caro");
    assert_eq!((row.amount, row.sent, row.correction), (2_600_000, 0, None));
    t.pay("Caro", true).unwrap();
    t.pay("Caro", true).unwrap();
    assert_eq!(t.seat("Caro").sent, [2_600_000, 0, 2_600_000]);
}

/// Everything came back. The row stays, so that a tick by mistake can be undone.
fn assert_settled(row: &Payout) {
    assert_eq!((row.amount, row.sent), (0, 0));
    assert!(row.paid && row.correction.is_none());
}

#[test]
fn a_payment_settled_by_mistake_after_an_undo_comes_back() {
    let mut t = friday();
    let cash_out = t.cash_out("Caro", CAROS).unwrap();
    t.pay("Caro", true).unwrap();
    t.undo_cash_out(cash_out).unwrap();
    t.pay("Caro", true).unwrap(); // by mistake: nothing came back
    assert_settled(&t.left("Caro"));
    for _ in 0..2 {
        t.unmark("Caro", 2).unwrap();
        assert_eq!(t.seat("Caro").sent, [2_600_000]);
    }
    assert_eq!(t.left("Caro").correction, Some(Correction::WhenCounted));
    t.cash_out("Caro", CAROS).unwrap();
    assert!(t.left("Caro").paid, "not to be paid again");
}

#[test]
fn a_payment_settled_by_mistake_as_the_bank_comes_back() {
    let mut t = friday();
    t.cash_out("Caro", CAROS).unwrap();
    t.pay("Caro", true).unwrap();
    t.set_bank("Caro");
    t.pay("Caro", true).unwrap(); // by mistake: they aren't the bank
    assert_settled(&t.left("Caro"));
    t.pay("Caro", false).unwrap();
    t.set_bank("Ana");
    assert!(t.left("Caro").paid, "not to be paid again");
    assert_eq!(left_payouts(t.game()).still_to_send, 0);
}

#[test]
fn a_repeated_cash_out_is_recorded_once() {
    let mut t = friday();
    let cash_out = t.cash_out("Caro", CAROS).unwrap();
    let repeat = |t: &mut Table| {
        let before = t.data.clone();
        t.cash_out_as(cash_out, "Caro", CAROS).unwrap();
        assert_eq!(t.data, before);
    };
    repeat(&mut t);
    t.pay("Caro", true).unwrap();
    repeat(&mut t);
    t.buy_in("Caro", BUY_IN).unwrap();
    repeat(&mut t);
    t.cash_out("Caro", [0; 4]).unwrap();
    repeat(&mut t);
    t.set_bank("Caro");
    repeat(&mut t);

    // The same ID for anything else is refused.
    let duplicate = Err(RuleError::DuplicateId);
    assert_eq!(t.cash_out_as(cash_out, "Caro", [0; 4]), duplicate);
    assert_eq!(t.cash_out_as(cash_out, "Dani", CAROS), duplicate);
}

#[test]
fn two_cash_outs_and_a_final_count_are_one_result() {
    let mut t = friday();
    t.cash_out("Caro", CAROS).unwrap(); // $26,000
    t.pay("Caro", true).unwrap();
    t.buy_in("Caro", BUY_IN).unwrap();
    t.cash_out("Caro", [0, 0, 0, 1]).unwrap(); // $5,000
    t.buy_in("Caro", BUY_IN).unwrap();
    t.count("Ana", [0, 0, 2, 2]); // $12,000
    t.count("Beto", [0; 4]);
    t.count("Caro", [0, 0, 0, 3]); // $15,000
    t.count("Dani", [0, 0, 2, 2]); // $12,000
    t.close().unwrap();
    assert_eq!(t.nets(), [200_000, -2_000_000, 1_600_000, 200_000]);

    let row = t.payout("Caro");
    assert_eq!((row.amount, row.sent), (4_600_000, 2_600_000));
    assert_eq!(row.correction, Some(Correction::SendMore(2_000_000)));

    let caro = t.id("Caro");
    let board = leaderboard(&t.data, Scope::AllTime);
    let rows: Vec<_> = board.iter().filter(|row| row.player == caro).collect();
    assert_eq!((rows.len(), rows[0].games), (1, 1));
    assert_eq!(rows[0].net, 1_600_000);
    let history = player_history(&t.data, caro);
    assert_eq!(
        (history.total_in, history.total_out),
        (3_000_000, 4_600_000)
    );
}

#[test]
fn players_still_in_the_game_are_not_paid_yet() {
    let mut t = friday();
    t.count("Dani", [0, 0, 0, 2]);
    assert_eq!(left_payouts(t.game()).rows, []);
    assert_eq!(t.pay("Dani", true), Err(RuleError::NotAPayout));

    // Not even when they left before: what they have now waits for the closing.
    t.cash_out("Caro", CAROS).unwrap();
    t.buy_in("Caro", BUY_IN).unwrap();
    t.count("Caro", [0, 0, 0, 1]);
    assert_eq!(t.left("Caro").amount, 2_600_000);
    t.pay("Caro", true).unwrap();
    assert_eq!(t.seat("Caro").sent, [2_600_000]);
    let list = left_payouts(t.game());
    assert_eq!((list.sent, list.still_to_send), (2_600_000, 0));
    assert_eq!(list.bank_keeps, None);
}

#[test]
fn a_payment_that_waits_can_be_made_after_the_closing() {
    let mut t = friday();
    t.cash_out("Caro", CAROS).unwrap();
    count_the_rest(&mut t);
    t.close().unwrap();
    assert_eq!(t.payout("Caro").amount, 2_600_000);
    t.pay("Caro", true).unwrap();
    assert!(t.payout("Caro").paid);
}

/// `friday` closed with nobody gone, Caro with $26,000 and paid, and reopened.
fn reopened() -> Table {
    let mut t = friday();
    t.count("Caro", CAROS);
    count_the_rest(&mut t);
    t.close().unwrap();
    t.pay("Caro", true).unwrap();
    t.reopen();
    t
}

#[test]
fn a_reopened_game_asks_nobody_for_the_money_of_their_chips() {
    let mut t = reopened();
    let row = t.left("Caro");
    assert_eq!((row.amount, row.paid), (2_600_000, true));
    assert_eq!(row.correction, None);
    assert_eq!(left_payouts(t.game()).rows.len(), 1, "Dani got nothing yet");

    // More chips are paid once it is closed. With fewer, some comes back.
    t.count("Caro", [0, 0, 2, 5]);
    assert_eq!(t.left("Caro").correction, None);
    t.count("Caro", [0, 0, 0, 5]);
    let back = Some(Correction::GetBack(100_000));
    assert_eq!(t.left("Caro").correction, back);
}

/// For a rebuy that was forgotten, say. Nobody knows yet what they should have.
#[test]
fn a_reopened_game_asks_for_money_only_once_it_is_counted() {
    let mut t = reopened(); // Caro was sent $26,000
    let holds = bank_holds(t.game());
    let before = t.left("Caro");
    t.set_count("Caro", None).unwrap();
    let row = t.left("Caro");
    assert_eq!(row.correction, Some(Correction::WhenCounted));
    assert_eq!((row.sent, row.marks), (before.sent, before.marks));
    assert!(row.can_undo && !row.paid);
    assert_eq!(bank_holds(t.game()), holds);
    t.buy_in("Caro", BUY_IN).unwrap();
    assert_eq!(t.left("Caro").correction, Some(Correction::WhenCounted));
    assert_eq!(bank_holds(t.game()), holds + BUY_IN);

    let mut undone = t.clone();
    undone.unmark("Caro", 1).unwrap();
    assert!(undone.seat("Caro").sent.is_empty());

    // Counted or gone, the right sum is asked for.
    let back = Some(Correction::GetBack(100_000));
    let mut counted = t.clone();
    counted.count("Caro", [0, 0, 0, 5]);
    assert_eq!(counted.left("Caro").correction, back);
    t.cash_out("Caro", [0, 0, 0, 5]).unwrap();
    assert_eq!(t.left("Caro").correction, back);

    // Who came back after being paid too much waits too.
    t.buy_in("Caro", BUY_IN).unwrap();
    let row = t.left("Caro");
    assert_eq!((row.amount, row.sent), (2_500_000, 2_600_000));
    assert_eq!(row.correction, Some(Correction::WhenCounted));
    // The bank has no count to wait for.
    t.set_bank("Caro");
    let all = Some(Correction::ReturnToBank(2_600_000));
    assert_eq!(t.left("Caro").correction, all);
}

/// Without buy-ins there is nothing to count.
#[test]
fn money_sent_to_someone_without_buy_ins_is_asked_back_at_once() {
    let mut t = reopened();
    t.set_count("Caro", None).unwrap();
    let buy_in = t.seat("Caro").buy_ins[0].id;
    t.delete_buy_in(buy_in).unwrap();
    let back = Some(Correction::GetBack(2_600_000));
    assert_eq!(t.left("Caro").correction, back);
}

#[test]
fn a_repeated_undo_never_takes_back_an_older_payment() {
    let mut t = friday();
    t.cash_out("Caro", [0, 0, 0, 4]).unwrap(); // $20,000
    t.pay("Caro", true).unwrap();
    t.buy_in("Caro", BUY_IN).unwrap();
    t.count("Caro", [0, 0, 1, 1]); // $6,000
    t.count("Ana", [0, 0, 2, 4]); // $22,000
    t.count("Beto", [0; 4]);
    t.count("Dani", [10, 6, 3, 1]); // $12,000
    t.close().unwrap();
    t.pay("Caro", true).unwrap();
    t.reopen();
    assert_eq!(t.seat("Caro").sent, [2_000_000, 2_600_000]);
    assert_eq!(t.left("Caro").marks, 2);

    // The older payment is ticked now, so a repeat can't go by the tick.
    for _ in 0..2 {
        t.unmark("Caro", 2).unwrap();
        let row = t.left("Caro");
        assert_eq!((row.sent, row.paid, row.marks), (2_000_000, true, 1));
    }
    t.close().unwrap();
    let more = Some(Correction::SendMore(600_000));
    assert_eq!(t.payout("Caro").correction, more);

    // On purpose, that one can be taken back too.
    for _ in 0..2 {
        t.unmark("Caro", 1).unwrap();
        assert!(t.seat("Caro").sent.is_empty());
    }
    assert_eq!(t.payout("Caro").amount, 2_600_000);
}

#[test]
fn an_undo_must_name_the_latest_mark() {
    let mut t = friday();
    let cash_out = t.cash_out("Caro", CAROS).unwrap();
    t.pay("Caro", true).unwrap();
    t.undo_cash_out(cash_out).unwrap();
    t.pay("Caro", true).unwrap();
    t.cash_out("Caro", CAROS).unwrap();
    t.pay("Caro", true).unwrap();
    assert_eq!(t.left("Caro").marks, 3);
    for marks in [0, 1, 2, 5, usize::MAX] {
        assert_eq!(t.unmark("Caro", marks), Err(RuleError::MarksChanged));
    }
    // Nothing was ever sent to Dani, and Eva is not in the game.
    assert_eq!(t.unmark("Dani", 0), Err(RuleError::MarksChanged));
    assert_eq!(t.unmark("Dani", 2), Err(RuleError::MarksChanged));
    assert_eq!(t.unmark("Eva", 1), Err(RuleError::NotFound));
}

type Step = fn(&mut Table);

/// In `t` Caro got $26,000 and then something else was ticked by mistake. `steps`
/// lead to a closed game where they should have $26,000. Whenever the mistake is
/// undone, that is what counts as sent.
#[track_caller]
fn undone_at_any_point(t: Table, steps: &[Step]) {
    assert_eq!(t.seat("Caro").sent.len(), 2);
    for at in 0..=steps.len() {
        let mut t = t.clone();
        for step in &steps[..at] {
            step(&mut t);
        }
        for _ in 0..2 {
            t.unmark("Caro", 2).unwrap();
            assert_eq!(t.seat("Caro").sent, [2_600_000], "after {at} steps");
        }
        for step in &steps[at..] {
            step(&mut t);
        }
        assert!(t.payout("Caro").paid, "after {at} steps");
    }
}

const CLOSE: Step = |t| t.close().unwrap();
const COUNT_THE_REST: Step = |t| count_the_rest(t);
const CARO_LEAVES: Step = |t| {
    t.cash_out("Caro", CAROS).unwrap();
};
const UNDO_CAROS: Step = |t| {
    let latest = t.seat("Caro").cash_outs.last().unwrap().id;
    t.undo_cash_out(latest).unwrap();
};
/// Caro with $1,000 too little, and Dani with it.
const MISCOUNT: Step = |t| {
    t.count("Caro", [0, 0, 0, 5]);
    t.count("Dani", [10, 6, 4, 1]);
};
const COUNT_RIGHT: Step = |t| {
    t.count("Caro", CAROS);
    count_the_rest(t);
};

#[test]
fn a_mistake_after_a_wrong_count_can_be_undone_at_any_point() {
    let mut t = reopened();
    MISCOUNT(&mut t);
    t.pay("Caro", true).unwrap();
    undone_at_any_point(t, &[COUNT_RIGHT, CLOSE]);

    // The same, noticed in the closed game.
    let mut t = reopened();
    MISCOUNT(&mut t);
    t.close().unwrap();
    t.pay("Caro", true).unwrap();
    undone_at_any_point(t, &[Table::reopen, COUNT_RIGHT, CLOSE]);
}

#[test]
fn a_mistake_after_a_cash_out_changed_can_be_undone_at_any_point() {
    let mut paid = friday();
    CARO_LEAVES(&mut paid);
    paid.pay("Caro", true).unwrap();

    let mut t = paid.clone();
    UNDO_CAROS(&mut t);
    t.pay("Caro", true).unwrap();
    undone_at_any_point(t, &[CARO_LEAVES, COUNT_THE_REST, CLOSE]);

    let mut t = paid;
    UNDO_CAROS(&mut t);
    t.cash_out("Caro", [0, 0, 0, 5]).unwrap();
    t.pay("Caro", true).unwrap();
    undone_at_any_point(t, &[UNDO_CAROS, CARO_LEAVES, COUNT_THE_REST, CLOSE]);
}

#[test]
fn a_mistake_after_the_bank_changed_can_be_undone_at_any_point() {
    let to_ana: Step = |t| t.set_bank("Ana");
    let mut t = friday();
    CARO_LEAVES(&mut t);
    t.pay("Caro", true).unwrap();
    t.set_bank("Caro");
    t.pay("Caro", true).unwrap();
    undone_at_any_point(t.clone(), &[to_ana, COUNT_THE_REST, CLOSE]);

    COUNT_THE_REST(&mut t);
    CLOSE(&mut t);
    undone_at_any_point(t, &[Table::reopen, to_ana, CLOSE]);
}

#[test]
fn money_that_comes_back_after_a_recount_is_recorded_before_closing() {
    let mut t = reopened();
    t.count("Caro", [0, 0, 0, 5]); // $25,000
    t.count("Dani", [10, 6, 4, 1]); // $13,000
    let back = Some(Correction::GetBack(100_000));
    assert_eq!(t.left("Caro").correction, back);
    t.pay("Caro", true).unwrap();
    t.pay("Caro", true).unwrap();
    assert_eq!(t.seat("Caro").sent, [2_600_000, 2_500_000]);
    let list = left_payouts(t.game());
    assert_eq!((list.sent, list.to_get_back), (2_500_000, 0));

    t.close().unwrap();
    assert!(t.payout("Caro").paid);
    let list = cash_payouts(t.game());
    assert_eq!((list.sent, list.to_send), (2_500_000, 3_800_000));
    assert_eq!((list.still_to_send, list.to_get_back), (1_300_000, 0));
}

#[test]
fn a_cash_out_of_a_reopened_game_can_be_corrected() {
    let mut t = friday();
    let cash_out = t.cash_out("Caro", CAROS).unwrap();
    t.pay("Caro", true).unwrap();
    count_the_rest(&mut t);
    t.close().unwrap();
    t.reopen();
    assert!(t.left("Caro").paid);
    t.undo_cash_out(cash_out).unwrap();
    t.cash_out("Caro", [0, 0, 2, 5]).unwrap();
    t.count("Dani", [0, 0, 1, 2]);
    t.close().unwrap();
    let more = Some(Correction::SendMore(100_000));
    assert_eq!(t.payout("Caro").correction, more);
}

#[test]
fn someone_who_left_can_become_the_bank() {
    // Not paid yet: they keep it.
    let mut t = friday();
    t.cash_out("Caro", CAROS).unwrap();
    t.set_bank("Caro");
    let list = left_payouts(t.game());
    assert_eq!((list.rows, list.bank_keeps), (vec![], Some(2_600_000)));
    assert_eq!(t.pay("Caro", true), Err(RuleError::NotAPayout));

    // Paid already: it goes back to the bank's money, and then they keep it.
    let mut t = friday();
    t.cash_out("Caro", CAROS).unwrap();
    t.pay("Caro", true).unwrap();
    t.set_bank("Caro");
    let row = t.left("Caro");
    let to_bank = Some(Correction::ReturnToBank(2_600_000));
    assert_eq!((row.amount, row.correction), (0, to_bank));
    assert_eq!(left_payouts(t.game()).bank_keeps, Some(2_600_000));
    t.pay("Caro", true).unwrap();
    assert_eq!(t.seat("Caro").sent, [2_600_000, 0]);
    assert_settled(&t.left("Caro"));

    count_the_rest(&mut t);
    t.close().unwrap();
    assert_eq!(t.nets(), [200_000, -2_000_000, 1_600_000, 200_000]);
    let list = cash_payouts(t.game());
    assert_eq!(list.bank_keeps, Some(2_600_000));
    assert_eq!((list.to_send, list.to_get_back), (2_400_000, 0));
}

#[test]
fn a_bank_who_left_before_can_return_and_be_counted() {
    let mut t = friday();
    let cash_out = t.cash_out("Caro", CAROS).unwrap();
    t.set_bank("Caro");
    assert_eq!(t.cash_out("Caro", [0; 4]), Err(RuleError::IsTheBank));
    let rebuy = t.buy_in("Caro", BUY_IN).unwrap();
    t.count("Caro", [0, 0, 0, 2]);
    count_the_rest(&mut t);
    let mut closed = t.clone();
    closed.close().unwrap();
    assert_eq!(cash_payouts(closed.game()).bank_keeps, Some(3_600_000));
    assert_eq!(closed.nets().iter().sum::<Cents>(), 0);

    t.set_count("Caro", None).unwrap();
    t.delete_buy_in(rebuy).unwrap();
    t.undo_cash_out(cash_out).unwrap();
    assert!(t.seat("Caro").in_play());
}

#[test]
fn the_preview_says_what_the_bank_sends() {
    let mut t = friday();
    let caro = t.id("Caro");
    let preview = |t: &Table, counts: [u32; 4]| preview_cash_out(t.game(), caro, &counts);
    let shown = |value, before, sent, to_send| {
        Ok(CashOutPreview {
            value,
            before,
            sent,
            to_send,
        })
    };
    assert_eq!(preview(&t, [0, 0, 1, 5]), shown(2_600_000, 0, 0, 2_600_000));
    t.cash_out("Caro", [0, 0, 1, 5]).unwrap();
    assert_eq!(preview(&t, [0; 4]), Err(RuleError::NotInPlay));
    t.buy_in("Caro", BUY_IN).unwrap();
    // They were not paid the first time, so it goes together.
    let five = [0, 0, 0, 1];
    assert_eq!(preview(&t, five), shown(500_000, 2_600_000, 0, 3_100_000));
    t.pay("Caro", true).unwrap();
    assert_eq!(
        preview(&t, five),
        shown(500_000, 2_600_000, 2_600_000, 500_000)
    );

    // More was sent than there is to get.
    let mut t = friday();
    let cash_out = t.cash_out("Caro", [0, 0, 1, 5]).unwrap();
    t.pay("Caro", true).unwrap();
    t.undo_cash_out(cash_out).unwrap();
    assert_eq!(preview(&t, five), shown(500_000, 0, 2_600_000, -2_100_000));
    let over = RuleError::MoreThanOnTable { over: 100_000 };
    assert_eq!(preview(&t, [0, 0, 1, 10]), Err(over));
}

#[test]
fn a_row_has_the_earlier_marks() {
    let mut t = friday();
    let cash_out = t.cash_out("Caro", [0, 0, 1, 5]).unwrap();
    assert_eq!(
        (t.left("Caro").earlier, t.left("Caro").can_undo),
        (vec![], false)
    );
    t.pay("Caro", true).unwrap();
    t.undo_cash_out(cash_out).unwrap();
    t.pay("Caro", true).unwrap(); // it came back
    t.cash_out("Caro", [0, 0, 1, 5]).unwrap();
    let row = t.left("Caro");
    assert_eq!((row.sent, row.paid, row.can_undo), (0, false, true));
    assert_eq!(row.earlier, [2_600_000]);
    assert_eq!(t.row("Caro").cashed_out, 2_600_000);
}
