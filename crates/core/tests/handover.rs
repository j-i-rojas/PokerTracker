//! The bank leaving a cash game and handing the money over.

mod common;
#[path = "data/v1.rs"]
mod v1;

use std::collections::HashMap;

use common::{BUY_IN, GAME, Table, friday};
use poker_core::*;

const ANA: Id = Id::from_u128(1);
/// $26,000
const CAROS: [u32; 4] = [0, 0, 1, 5];
/// $12,000
const TWELVE: [u32; 4] = [0, 0, 2, 2];

fn unmark_is_locked(t: &mut Table, name: &str) {
    let marks = t.seat(name).sent.len();
    assert_eq!(
        t.unmark(name, marks),
        Err(RuleError::BeforeHandover {
            from: ANA,
            closed: t.game().closed
        })
    );
}

#[test]
fn bank_leaves_and_hands_over_the_rest() {
    let mut t = friday();
    let id = t.hand_over("Beto", Some(TWELVE)).unwrap(); // Ana keeps $12,000
    let mark = |name, buy_ins, cash_outs, sent| SeatMark {
        player: t.id(name),
        buy_ins,
        cash_outs,
        sent,
    };
    assert_eq!(
        t.game().handovers,
        [Handover {
            id,
            from: t.id("Ana"),
            to: t.id("Beto"),
            kept: 1_200_000,
            amount: 3_800_000,
            at_ms: 1_234,
            cash_out: Some(id),
            from_sent: 0,
            before: vec![
                mark("Ana", 1, 1, 1),
                mark("Beto", 2, 0, 0),
                mark("Caro", 1, 0, 0),
                mark("Dani", 1, 0, 0),
            ],
        }]
    );
    assert_eq!(t.game().bank, t.id("Beto"));
    assert_eq!(bank_holds(t.game()), 3_800_000);
    assert_eq!(t.seat("Ana").cash_outs[0].id, id);
    assert_eq!(t.seat("Ana").sent, [1_200_000]);

    // Ana has her money, so there is nothing to send her or ask back.
    assert!(t.left("Ana").paid);
    let list = left_payouts(t.game());
    assert_eq!((list.still_to_send, list.to_get_back), (0, 0));
}

#[test]
fn the_preview_shows_what_is_held_kept_and_sent() {
    let mut t = friday();
    t.count("Ana", CAROS);
    let shown = preview_handover(t.game(), Some(&TWELVE)).unwrap();
    let expected = HandoverPreview {
        held: 5_000_000,
        kept: 1_200_000,
        amount: 3_800_000,
    };
    assert_eq!(shown, expected);
    t.hand_over("Beto", Some(TWELVE)).unwrap();
    assert_eq!(t.seat("Ana").count, None, "the cash-out replaces it");
}

#[test]
fn an_unpaid_leaver_becomes_the_new_banks_job() {
    let mut t = friday();
    t.cash_out("Caro", CAROS).unwrap(); // not paid yet
    t.hand_over("Beto", Some(TWELVE)).unwrap();
    assert_eq!(t.game().handovers[0].amount, 3_800_000);
    assert_eq!(left_payouts(t.game()).still_to_send, 2_600_000);
    t.pay("Caro", true).unwrap();
    assert_eq!(bank_holds(t.game()), 1_200_000);
    assert_eq!(left_payouts(t.game()).still_to_send, 0);
}

#[test]
fn a_paid_leaver_is_not_the_new_banks_job() {
    let mut t = friday();
    t.cash_out("Caro", CAROS).unwrap();
    t.pay("Caro", true).unwrap();
    t.hand_over("Beto", Some(TWELVE)).unwrap();
    assert_eq!(t.game().handovers[0].amount, 1_200_000);
    assert_eq!(left_payouts(t.game()).still_to_send, 0);
}

#[test]
fn a_bank_that_is_not_playing_hands_over_everything() {
    let mut t = friday();
    t.set_bank("Eva");
    assert_eq!(
        t.hand_over("Beto", Some([0; 4])),
        Err(RuleError::NotInPlay),
        "there are no chips to count"
    );
    let id = t.hand_over("Beto", None).unwrap();
    let h = &t.game().handovers[0];
    assert_eq!((h.kept, h.amount, h.cash_out), (0, 5_000_000, None));
    assert_eq!(t.game().seats.len(), 4);

    // Nothing but this transfer knows Eva now.
    let eva = t.id("Eva");
    let delete = Action::DeletePlayer { id: eva };
    assert_eq!(t.apply(delete.clone()), Err(RuleError::PlayerHasHistory));
    t.undo_handover(id).unwrap();
    assert_eq!(t.game().bank, eva);
    assert_eq!(bank_holds(t.game()), 5_000_000);
    t.set_bank("Ana");
    t.apply(delete).unwrap();
}

#[test]
fn a_bank_in_play_must_be_counted() {
    let mut t = friday();
    assert_eq!(t.hand_over("Beto", None), Err(RuleError::BadCount));
    let preview = |counts: &[u32]| preview_handover(t.game(), Some(counts));
    assert_eq!(preview(&[0; 3]), Err(RuleError::BadCount));
    let over = RuleError::MoreThanOnTable { over: 100_000 };
    assert_eq!(preview(&[0, 0, 1, 10]), Err(over));
}

#[test]
fn the_new_bank_is_another_known_player() {
    let mut t = friday();
    assert_eq!(t.hand_over("Ana", Some(TWELVE)), Err(RuleError::SameBank));
    let handover = t.new_id();
    let action = Action::HandOverBank {
        game: GAME,
        handover,
        from: t.id("Ana"),
        to: Id::from_u128(77),
        counts: Some(TWELVE.to_vec()),
        amount: 3_800_000,
    };
    assert_eq!(t.apply(action), Err(RuleError::NotFound));
    // Eva is not in the game.
    t.hand_over("Eva", Some(TWELVE)).unwrap();
    assert_eq!(bank_holds(t.game()), 3_800_000);
}

#[test]
fn three_banks_in_a_row_balance_at_closing() {
    let mut t = friday();
    t.hand_over("Beto", Some(TWELVE)).unwrap();
    t.hand_over("Caro", Some([0, 0, 0, 1])).unwrap(); // $5,000
    t.hand_over("Eva", Some([0, 0, 1, 4])).unwrap(); // $21,000
    let amounts: Vec<Cents> = t.game().handovers.iter().map(|h| h.amount).collect();
    assert_eq!(amounts, [3_800_000, 3_300_000, 1_200_000]);
    t.count("Dani", TWELVE);
    t.close().unwrap();
    assert_eq!(t.nets(), [200_000, -1_500_000, 1_100_000, 200_000]);
    assert_eq!(leaderboard(&t.data, Scope::AllTime).len(), 4);

    // Eva only sends Dani theirs. Nobody else sends or returns anything.
    let list = cash_payouts(t.game());
    assert_eq!((list.still_to_send, list.to_get_back), (1_200_000, 0));
    assert_eq!(list.bank_keeps, None);
    let unpaid: Vec<Id> = list
        .rows
        .iter()
        .filter(|r| !r.paid)
        .map(|r| r.player)
        .collect();
    assert_eq!(unpaid, [t.id("Dani")]);
    t.pay("Dani", true).unwrap();
    assert_eq!(bank_holds(t.game()), 0);
}

#[test]
fn a_new_bank_who_had_been_paid_holds_that_money_again() {
    let mut t = friday();
    t.cash_out("Caro", CAROS).unwrap();
    t.pay("Caro", true).unwrap();
    t.hand_over("Caro", Some(TWELVE)).unwrap();
    assert_eq!(t.game().handovers[0].amount, 1_200_000);
    assert_eq!(bank_holds(t.game()), 3_800_000);
    // It is with the bank's money already, so there is nothing to tick.
    assert_eq!(t.find_left("Caro"), None);
    assert_eq!(t.pay("Caro", true), Err(RuleError::NotAPayout));
    let list = left_payouts(t.game());
    assert_eq!((list.bank_keeps, list.to_get_back), (Some(2_600_000), 0));

    // They keep it when they hand over in turn.
    t.hand_over("Dani", None).unwrap();
    let h = &t.game().handovers[1];
    assert_eq!((h.kept, h.amount, h.from_sent), (2_600_000, 1_200_000, 1));
    assert_eq!(t.seat("Caro").sent, [2_600_000]);
    assert!(t.left("Caro").paid);
}

#[test]
fn a_new_bank_who_was_not_paid_keeps_theirs() {
    let mut t = friday();
    t.cash_out("Caro", CAROS).unwrap();
    t.hand_over("Caro", Some(TWELVE)).unwrap();
    assert_eq!(bank_holds(t.game()), 3_800_000);
    t.hand_over("Dani", None).unwrap();
    assert_eq!(t.game().handovers[1].amount, 1_200_000);
    assert_eq!(t.seat("Caro").sent, [2_600_000]);
}

#[test]
fn the_old_bank_returns_and_is_paid_only_the_difference() {
    let mut t = friday();
    t.hand_over("Beto", Some(TWELVE)).unwrap();
    t.buy_in("Ana", BUY_IN).unwrap(); // $60,000 in
    assert_eq!(bank_holds(t.game()), 4_800_000);
    t.count("Ana", [0, 0, 0, 3]); // $15,000
    t.count("Beto", [0; 4]);
    t.count("Caro", [0, 0, 1, 4]); // $21,000
    t.count("Dani", TWELVE);
    t.close().unwrap();
    let row = t.payout("Ana");
    assert_eq!((row.amount, row.sent), (2_700_000, 1_200_000));
    assert_eq!(row.correction, Some(Correction::SendMore(1_500_000)));
    let list = cash_payouts(t.game());
    assert_eq!((list.still_to_send, list.to_get_back), (4_800_000, 0));
    for name in ["Ana", "Caro", "Dani"] {
        t.pay(name, true).unwrap();
    }
    assert_eq!(bank_holds(t.game()), 0);
}

#[test]
fn an_old_bank_is_the_bank_again() {
    let mut t = friday();
    t.hand_over("Beto", Some(TWELVE)).unwrap();
    t.hand_over("Ana", Some([0, 0, 0, 1])).unwrap(); // Beto keeps $5,000
    assert_eq!(t.game().handovers[1].amount, 3_300_000);
    assert_eq!(bank_holds(t.game()), 4_500_000, "with what they had kept");
    t.count("Caro", [0, 0, 1, 4]);
    t.count("Dani", TWELVE);
    t.close().unwrap();
    // Ana isn't asked for the $12,000 they kept.
    let list = cash_payouts(t.game());
    assert_eq!(list.bank_keeps, Some(1_200_000));
    assert_eq!((list.still_to_send, list.to_get_back), (3_300_000, 0));
    assert!(list.rows.iter().all(|row| row.player != t.id("Ana")));
    t.reopen();

    t.hand_over("Dani", None).unwrap();
    let h = &t.game().handovers[2];
    assert_eq!((h.kept, h.amount), (1_200_000, 3_300_000));
    assert_eq!(t.seat("Ana").sent, [1_200_000]);
}

#[test]
fn a_transfer_that_is_not_the_one_shown_is_refused() {
    let mut t = friday();
    let id = t.new_id();
    let ana = t.id("Ana");
    let try_with = |t: &mut Table, amount| t.hand_over_as(id, ana, "Beto", Some(TWELVE), amount);
    t.buy_in("Dani", BUY_IN).unwrap(); // since the preview
    assert_eq!(try_with(&mut t, 3_800_000), Err(RuleError::AmountChanged));
    assert_eq!(try_with(&mut t, -4_800_000), Err(RuleError::AmountChanged));
    try_with(&mut t, 4_800_000).unwrap();
}

#[test]
fn a_bank_that_sent_too_much_is_short() {
    let mut t = friday();
    let cash_out = t.cash_out("Caro", [0, 0, 0, 8]).unwrap(); // $40,000
    t.pay("Caro", true).unwrap();
    t.undo_cash_out(cash_out).unwrap();
    assert_eq!(bank_holds(t.game()), 1_000_000);
    assert_eq!(
        t.hand_over("Beto", Some(TWELVE)),
        Err(RuleError::BankIsShort)
    );
    // Exactly nothing to transfer is fine.
    t.hand_over("Beto", Some([0, 0, 0, 2])).unwrap();
    assert_eq!(t.game().handovers[0].amount, 0);
    // Beto may still ask Caro for it, once it is known how much.
    assert_eq!(t.left("Caro").correction, Some(Correction::WhenCounted));
    t.count("Caro", [0; 4]);
    let back = Some(Correction::GetBack(4_000_000));
    assert_eq!(t.left("Caro").correction, back);
}

#[test]
fn a_bank_who_keeps_nothing_gets_no_entry() {
    let mut t = friday();
    t.hand_over("Beto", Some([0; 4])).unwrap();
    assert!(t.seat("Ana").sent.is_empty());
    assert_eq!(t.find_left("Ana"), None);
    assert_eq!(bank_holds(t.game()), 5_000_000);
}

#[test]
fn what_a_bank_was_sent_before_is_replaced_by_what_they_keep() {
    let mut t = friday();
    let cash_out = t.cash_out("Caro", CAROS).unwrap();
    t.pay("Caro", true).unwrap();
    t.undo_cash_out(cash_out).unwrap();
    t.set_bank("Caro");
    let id = t.hand_over("Beto", Some(TWELVE)).unwrap();
    assert_eq!(t.game().handovers[0].amount, 3_800_000);
    assert_eq!(t.seat("Caro").sent, [2_600_000, 1_200_000]);
    t.undo_handover(id).unwrap();
    assert_eq!(t.seat("Caro").sent, [2_600_000]);
}

#[test]
fn what_was_recorded_before_is_locked() {
    let mut t = friday();
    let locked = Err(RuleError::BeforeHandover {
        from: ANA,
        closed: false,
    });
    let caros = t.cash_out("Caro", CAROS).unwrap();
    t.pay("Caro", true).unwrap();
    let danis = t.seat("Dani").buy_ins[0].id;
    let caros_buy_in = t.seat("Caro").buy_ins[0].id;
    let id = t.hand_over("Beto", Some(TWELVE)).unwrap();

    t.count("Dani", [0; 4]); // a count changes nothing about it
    for buy_in in [danis, caros_buy_in] {
        assert_eq!(t.delete_buy_in(buy_in), locked);
    }
    t.set_count("Dani", None).unwrap();
    assert_eq!(t.undo_cash_out(caros), locked);
    assert_eq!(t.undo_cash_out(id), locked, "only with the transfer");
    unmark_is_locked(&mut t, "Caro");
    unmark_is_locked(&mut t, "Ana");
    for name in ["Ana", "Caro", "Dani"] {
        let player = t.id(name);
        assert_eq!(t.apply(Action::RemoveSeat { game: GAME, player }), locked);
    }
    let bank = t.id("Dani");
    let set_bank = Action::SetCashBank { game: GAME, bank };
    assert_eq!(t.apply(set_bank.clone()), locked);

    // What came later isn't.
    let rebuy = t.buy_in("Caro", BUY_IN).unwrap();
    t.delete_buy_in(rebuy).unwrap();
    t.buy_in("Caro", BUY_IN).unwrap();
    let later = t.cash_out("Caro", [0, 0, 0, 1]).unwrap();
    t.pay("Caro", true).unwrap();
    for _ in 0..2 {
        t.unmark("Caro", 2).unwrap();
        assert_eq!(t.seat("Caro").sent, [2_600_000]);
    }
    unmark_is_locked(&mut t, "Caro");
    t.undo_cash_out(later).unwrap();

    // Undone, all of it is free again.
    t.undo_handover(id).unwrap();
    t.pay("Caro", false).unwrap();
    t.delete_buy_in(danis).unwrap();
    t.apply(set_bank).unwrap();
}

#[test]
fn payments_from_before_stay_locked_once_closed() {
    let mut t = friday();
    t.cash_out("Caro", CAROS).unwrap();
    t.pay("Caro", true).unwrap();
    t.hand_over("Beto", Some(TWELVE)).unwrap();
    t.count("Beto", [0; 4]);
    t.count("Dani", TWELVE);
    t.close().unwrap();
    unmark_is_locked(&mut t, "Caro");
    unmark_is_locked(&mut t, "Ana");
    t.pay("Dani", true).unwrap();
    t.pay("Dani", false).unwrap();
}

/// Someone may have been sent money and have no buy-ins any more.
#[test]
fn money_sent_to_someone_without_buy_ins_is_locked_too() {
    let mut t = friday();
    let locked = Err(RuleError::BeforeHandover {
        from: ANA,
        closed: false,
    });
    let cash_out = t.cash_out("Caro", CAROS).unwrap();
    t.pay("Caro", true).unwrap();
    t.undo_cash_out(cash_out).unwrap();
    let buy_in = t.seat("Caro").buy_ins[0].id;
    t.delete_buy_in(buy_in).unwrap();
    let mut settled = t.clone();

    t.hand_over("Beto", Some(TWELVE)).unwrap();
    assert_eq!(t.game().handovers[0].amount, 200_000);
    unmark_is_locked(&mut t, "Caro");
    // The new bank gets it back.
    t.pay("Caro", true).unwrap();
    assert_eq!(bank_holds(t.game()), 2_800_000);

    // All of it came back before the transfer. Without the seat, that is lost.
    settled.pay("Caro", true).unwrap();
    settled.hand_over("Beto", Some(TWELVE)).unwrap();
    let player = settled.id("Caro");
    let remove = Action::RemoveSeat { game: GAME, player };
    assert_eq!(settled.apply(remove), locked);
}

#[test]
fn a_seat_without_anything_recorded_can_go() {
    let mut t = friday();
    let player = t.id("Eva");
    t.apply(Action::AddSeat { game: GAME, player }).unwrap();
    t.set_bank("Eva");
    let id = t.hand_over("Beto", None).unwrap();
    t.apply(Action::RemoveSeat { game: GAME, player }).unwrap();
    t.undo_handover(id).unwrap();
    assert_eq!(t.game().bank, player);
}

#[test]
fn undoing_brings_everything_back() {
    let mut t = friday();
    t.cash_out("Caro", CAROS).unwrap();
    t.pay("Caro", true).unwrap();
    let before = t.data.clone();
    let id = t.hand_over("Beto", Some(TWELVE)).unwrap();
    t.undo_handover(id).unwrap();
    assert_eq!(t.data, before);
    assert!(t.seat("Ana").in_play());
    assert_eq!(t.undo_handover(id), Err(RuleError::NotFound));
}

#[test]
fn undoing_keeps_what_others_did_since() {
    let mut t = friday();
    t.cash_out("Caro", CAROS).unwrap();
    let id = t.hand_over("Beto", Some(TWELVE)).unwrap();
    t.buy_in("Beto", BUY_IN).unwrap();
    t.pay("Caro", true).unwrap();
    t.cash_out("Dani", [0, 0, 0, 1]).unwrap();
    t.undo_handover(id).unwrap();
    assert_eq!(t.game().bank, t.id("Ana"));
    assert_eq!(t.seat("Beto").buy_ins.len(), 3);
    assert_eq!(t.seat("Caro").sent, [2_600_000]);
    assert_eq!(t.seat("Dani").cash_outs.len(), 1);
    assert_eq!(bank_holds(t.game()), 3_400_000);
}

#[test]
fn only_the_latest_handover_is_undone() {
    let mut t = friday();
    let first = t.hand_over("Beto", Some(TWELVE)).unwrap();
    let second = t.hand_over("Caro", Some([0; 4])).unwrap();
    assert_eq!(t.undo_handover(first), Err(RuleError::NotTheLatest));
    t.undo_handover(second).unwrap();
    assert_eq!(t.game().bank, t.id("Beto"));
    unmark_is_locked(&mut t, "Ana");
    t.undo_handover(first).unwrap();
    assert_eq!(t.game().bank, t.id("Ana"));
}

#[test]
fn a_handover_stays_once_the_old_bank_did_something() {
    let mut t = friday();
    let id = t.hand_over("Beto", Some(TWELVE)).unwrap();
    let left = Err(RuleError::OldBankLeftSince { from: ANA });
    let rebuy = t.buy_in("Ana", BUY_IN).unwrap();
    assert_eq!(t.undo_handover(id), left);
    let cash_out = t.cash_out("Ana", [0, 0, 0, 1]).unwrap();
    t.pay("Ana", true).unwrap();
    t.undo_cash_out(cash_out).unwrap();
    t.delete_buy_in(rebuy).unwrap();
    // Only the payment is left to undo.
    assert_eq!(t.undo_handover(id), Err(RuleError::PaidSince { from: ANA }));
    t.pay("Ana", false).unwrap();
    t.undo_handover(id).unwrap();

    // Also a bank that wasn't playing before.
    let mut t = friday();
    t.set_bank("Eva");
    let id = t.hand_over("Beto", None).unwrap();
    let player = t.id("Eva");
    t.apply(Action::AddSeat { game: GAME, player }).unwrap();
    t.buy_in("Eva", BUY_IN).unwrap();
    let left = Err(RuleError::OldBankLeftSince { from: player });
    assert_eq!(t.undo_handover(id), left);
}

#[test]
fn closing_and_reopening_keeps_handovers() {
    let mut t = friday();
    let id = t.hand_over("Beto", Some(TWELVE)).unwrap();
    t.count("Beto", [0; 4]);
    t.count("Caro", CAROS);
    t.count("Dani", TWELVE);
    let before = t.data.clone();
    t.close().unwrap();
    assert_eq!(t.undo_handover(id), Err(RuleError::GameClosed));
    assert_eq!(
        t.hand_over("Caro", Some([0; 4])),
        Err(RuleError::GameClosed)
    );
    t.reopen();
    assert_eq!(t.data, before);
    t.undo_handover(id).unwrap();
}

#[test]
fn a_repeated_handover_is_recorded_once() {
    let mut t = friday();
    let id = t.hand_over("Beto", Some(TWELVE)).unwrap();
    let (ana, dani) = (t.id("Ana"), t.id("Dani"));
    let repeat = |t: &mut Table| {
        let before = t.data.clone();
        t.hand_over_as(id, ana, "Beto", Some(TWELVE), 3_800_000)
            .unwrap();
        assert_eq!(t.data, before);
    };
    repeat(&mut t);
    t.buy_in("Ana", BUY_IN).unwrap();
    repeat(&mut t);
    let second = t.hand_over("Ana", Some([0; 4])).unwrap();
    repeat(&mut t);

    // The same ID for anything else is refused.
    let duplicate = Err(RuleError::DuplicateId);
    let mut other = |to, counts, amount| t.hand_over_as(id, ana, to, counts, amount);
    assert_eq!(other("Caro", Some(TWELVE), 3_800_000), duplicate);
    assert_eq!(other("Beto", Some(CAROS), 3_800_000), duplicate);
    assert_eq!(other("Beto", None, 3_800_000), duplicate);
    assert_eq!(other("Beto", Some(TWELVE), 3_700_000), duplicate);
    let from_dani = t.hand_over_as(id, dani, "Beto", Some(TWELVE), 3_800_000);
    assert_eq!(from_dani, duplicate);
    assert_eq!(t.cash_out_as(second, "Dani", [0; 4]), duplicate);

    // Nor does a handover take the ID of a cash-out, or the other way round.
    let mut t = friday();
    t.set_bank("Eva");
    let cash_out = t.cash_out("Caro", CAROS).unwrap();
    let eva = t.id("Eva");
    assert_eq!(
        t.hand_over_as(cash_out, eva, "Beto", None, 5_000_000),
        duplicate
    );
    let handover = t.hand_over("Beto", None).unwrap();
    assert_eq!(t.cash_out_as(handover, "Dani", [0; 4]), duplicate);
}

#[test]
fn a_late_request_does_not_hand_over_for_the_next_bank() {
    let mut t = friday();
    let ana = t.id("Ana");
    t.hand_over("Beto", Some([0; 4])).unwrap(); // $50,000
    // From the old screen, which still shows Ana as the bank. Beto holds as much.
    for counts in [None, Some([0; 4])] {
        for to in ["Caro", "Beto"] {
            let id = t.new_id();
            let late = t.hand_over_as(id, ana, to, counts, 5_000_000);
            assert_eq!(late, Err(RuleError::NotTheBank));
        }
    }
    assert_eq!(t.game().handovers.len(), 1);
    assert_eq!(t.game().bank, t.id("Beto"));
}

/// Undoes the handover from Ana to Beto, and checks that Ana has all that the bank
/// holds once Beto gave `returns` back.
#[track_caller]
fn undo_returning(mut t: Table, returns: Cents) {
    assert_eq!(undo_handover_returns(t.game()), Some(returns));
    let kept = t.game().handovers.last().unwrap().kept;
    let id = t.game().handovers.last().unwrap().id;
    t.undo_handover(id).unwrap();
    assert_eq!(bank_holds(t.game()), kept + returns);
}

#[test]
fn undoing_a_handover_returns_what_is_left_of_it() {
    assert_eq!(undo_handover_returns(friday().game()), None);
    let mut t = friday();
    t.cash_out("Caro", CAROS).unwrap();
    t.hand_over("Beto", Some(TWELVE)).unwrap(); // $38,000
    undo_returning(t.clone(), 3_800_000);

    // Buy-ins since went to Beto, also their own.
    let mut more = t.clone();
    more.buy_in("Dani", BUY_IN).unwrap();
    more.buy_in("Beto", BUY_IN).unwrap();
    undo_returning(more, 5_800_000);

    // Beto paid Caro out of it, and then Dani the rest.
    t.pay("Caro", true).unwrap();
    undo_returning(t.clone(), 1_200_000);
    let danis = t.cash_out("Dani", TWELVE).unwrap();
    t.pay("Dani", true).unwrap();
    undo_returning(t.clone(), 0);

    // Dani's was a mistake and hasn't come back, and Caro got $5,000 more. Beto
    // paid that with their own money, so Ana owes it to them.
    t.undo_cash_out(danis).unwrap();
    t.buy_in("Caro", 100_000).unwrap();
    t.cash_out("Caro", [0, 0, 0, 1]).unwrap();
    t.pay("Caro", true).unwrap();
    undo_returning(t, -400_000);
}

#[test]
fn a_new_bank_paid_before_keeps_that_when_it_is_undone() {
    let mut t = friday();
    t.cash_out("Beto", CAROS).unwrap();
    t.pay("Beto", true).unwrap();
    t.hand_over("Beto", Some(TWELVE)).unwrap();
    assert_eq!(bank_holds(t.game()), 3_800_000);
    undo_returning(t.clone(), 1_200_000);
    t.cash_out("Caro", [0, 0, 0, 1]).unwrap();
    t.pay("Caro", true).unwrap();
    undo_returning(t, 700_000);
}

#[test]
fn an_undo_that_returns_another_sum_than_the_one_shown_is_refused() {
    let mut t = friday();
    t.cash_out("Caro", CAROS).unwrap();
    let id = t.hand_over("Beto", Some(TWELVE)).unwrap();
    t.pay("Caro", true).unwrap(); // since it was shown
    let changed = Err(RuleError::AmountChanged);
    assert_eq!(t.undo_handover_as(id, 3_800_000), changed);
    assert_eq!(t.undo_handover_as(id, -1_200_000), changed);
    t.undo_handover_as(id, 1_200_000).unwrap();
}

#[test]
fn a_repeated_undo_never_undoes_the_handover_before() {
    let mut t = friday();
    // All three times the same sum would go back.
    let first = t.hand_over("Beto", Some([0; 4])).unwrap();
    let second = t.hand_over("Caro", Some([0; 4])).unwrap();
    t.undo_handover_as(second, 5_000_000).unwrap();
    assert_eq!(undo_handover_returns(t.game()), Some(5_000_000));
    let repeat = t.undo_handover_as(second, 5_000_000);
    assert_eq!(repeat, Err(RuleError::NotFound));
    assert_eq!(t.game().handovers.len(), 1);

    // Nor a later one.
    t.hand_over("Dani", Some([0; 4])).unwrap();
    let repeat = t.undo_handover_as(second, 5_000_000);
    assert_eq!(repeat, Err(RuleError::NotFound));
    let old = t.undo_handover_as(first, 5_000_000);
    assert_eq!(old, Err(RuleError::NotTheLatest));
    assert_eq!(t.game().handovers.len(), 2);
}

#[test]
fn the_clock_does_not_matter() {
    let play = |step_ms| {
        let mut t = friday();
        (t.now_ms, t.step_ms) = (1_000_000, step_ms);
        t.cash_out("Caro", CAROS).unwrap();
        t.pay("Caro", true).unwrap();
        t.hand_over("Beto", Some(TWELVE)).unwrap();
        t.buy_in("Ana", BUY_IN).unwrap();
        t.buy_in("Caro", BUY_IN).unwrap();
        t.cash_out("Caro", [0, 0, 0, 1]).unwrap();
        t.pay("Caro", true).unwrap();
        t.pay("Caro", false).unwrap();
        unmark_is_locked(&mut t, "Caro");
        let last = t.hand_over("Dani", Some([0; 4])).unwrap();
        t.undo_handover(last).unwrap();
        t.hand_over("Caro", Some([0; 4])).unwrap();
        let game = &mut t.data.cash_games[0];
        for seat in &mut game.seats {
            seat.buy_ins.iter_mut().for_each(|b| b.at_ms = 0);
            seat.cash_outs.iter_mut().for_each(|c| c.at_ms = 0);
        }
        game.handovers.iter_mut().for_each(|h| h.at_ms = 0);
        t.data
    };
    assert_eq!(play(1_000), play(-1_000));
}

#[test]
fn what_a_bank_kept_is_not_counted_as_sent() {
    let mut t = friday();
    t.hand_over("Beto", Some(TWELVE)).unwrap();
    let row = t.left("Ana");
    assert_eq!(
        (row.amount, row.sent, row.kept),
        (1_200_000, 1_200_000, 1_200_000)
    );
    assert!(row.paid && !row.can_undo);
    let list = left_payouts(t.game());
    assert_eq!((list.sent, list.to_send), (0, 0));

    // They return, and get only what is new.
    t.buy_in("Ana", BUY_IN).unwrap();
    t.cash_out("Ana", [0, 0, 0, 1]).unwrap();
    let list = left_payouts(t.game());
    assert_eq!(
        (list.sent, list.to_send, list.still_to_send),
        (0, 500_000, 500_000)
    );
    t.pay("Ana", true).unwrap();
    let row = t.left("Ana");
    assert_eq!(
        (row.sent, row.kept, row.can_undo),
        (1_700_000, 1_200_000, true)
    );
    let list = left_payouts(t.game());
    assert_eq!(
        (list.sent, list.to_send, list.still_to_send),
        (500_000, 500_000, 0)
    );

    // What others were sent before is locked, and nobody kept it.
    let mut t = friday();
    t.cash_out("Caro", CAROS).unwrap();
    t.pay("Caro", true).unwrap();
    assert!(t.left("Caro").can_undo);
    t.hand_over("Beto", Some(TWELVE)).unwrap();
    assert_eq!((t.left("Caro").kept, t.left("Caro").can_undo), (0, false));
}

/// Numbers that look random and are the same each time (xorshift).
struct Random(u64);

impl Random {
    fn below(&mut self, end: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as usize % end
    }

    fn pick<T: Copy>(&mut self, items: &[T]) -> Option<T> {
        (!items.is_empty()).then(|| items[self.below(items.len())])
    }
}

/// `value` in chips, as few as possible.
fn chips_worth(chips: &[ChipKind], mut value: Cents) -> Vec<u32> {
    let mut counts = vec![0; chips.len()];
    for (chip, count) in chips.iter().zip(&mut counts).rev() {
        *count = (value.max(0) / chip.value) as u32;
        value -= Cents::from(*count) * chip.value;
    }
    counts
}

/// Whole chips worth about `most` or less, all of it one time in three.
fn some_chips(random: &mut Random, chips: &[ChipKind], most: Cents) -> Vec<u32> {
    let smallest = most.max(0) as usize / chips[0].value as usize;
    let smallest = match random.below(3) {
        0 => smallest,
        1 => random.below(smallest + 1),
        _ => random.below(smallest / 4 + 1),
    };
    chips_worth(chips, smallest as Cents * chips[0].value)
}

/// The total marked as sent to `player` by now.
fn got(game: &CashGame, player: Id) -> Cents {
    let seat = game.seats.iter().find(|seat| seat.player == player);
    seat.and_then(|seat| seat.sent.last().copied()).unwrap_or(0)
}

fn bought_in(game: &CashGame) -> Cents {
    let buy_ins = game.seats.iter().flat_map(|seat| &seat.buy_ins);
    buy_ins.map(|buy_in| buy_in.amount).sum()
}

fn random_action(random: &mut Random, t: &mut Table) -> Action {
    let player = t.data.players[random.below(5)].id;
    let id = t.new_id();
    let game = t.game();
    let chips = &game.chip_set;
    let counted: Cents = game
        .seats
        .iter()
        .filter_map(|seat| Some(chips_value(chips, seat.count.as_ref()?)))
        .sum();
    let rest = on_table(game) - counted;
    let seats = || game.seats.iter();
    match random.below(if game.closed { 24 } else { 100 }) {
        // The first ones also work in a closed game.
        0..12 => Action::MarkPayoutPaid {
            game: game.id,
            player,
        },
        12..18 => {
            let marks = seats().find(|seat| seat.player == player);
            Action::UnmarkPayout {
                game: game.id,
                player,
                marks: marks.map_or(0, |seat| seat.sent.len()),
            }
        }
        18..24 => Action::ReopenCashGame { game: game.id },
        24..36 => Action::AddBuyIn {
            game: game.id,
            player,
            buy_in: id,
            amount: (1 + random.below(20) as Cents) * 50_000,
        },
        36..44 => {
            let ids: Vec<Id> = seats()
                .flat_map(|seat| seat.buy_ins.iter().map(|buy_in| buy_in.id))
                .collect();
            Action::DeleteBuyIn {
                game: game.id,
                buy_in: random.pick(&ids).unwrap_or(id),
            }
        }
        44..52 => Action::CashOut {
            game: game.id,
            player,
            cash_out: id,
            counts: some_chips(random, chips, rest),
        },
        52..56 => {
            let ids: Vec<Id> = seats()
                .flat_map(|seat| seat.cash_outs.iter().map(|cash_out| cash_out.id))
                .collect();
            Action::UndoCashOut {
                game: game.id,
                cash_out: random.pick(&ids).unwrap_or(id),
            }
        }
        56..64 => Action::HandOverBank {
            game: game.id,
            handover: id,
            from: game.bank,
            to: player,
            counts: None,
            amount: 0,
        },
        64..72 => Action::UndoHandover {
            game: game.id,
            handover: game.handovers.last().map_or(id, |last| last.id),
            returns: undo_handover_returns(game).unwrap_or(0),
        },
        72..74 => Action::SetCashBank {
            game: game.id,
            bank: player,
        },
        74..76 => Action::RemoveSeat {
            game: game.id,
            player,
        },
        76..80 => Action::AddSeat {
            game: game.id,
            player,
        },
        80..84 => Action::SetCount {
            game: game.id,
            player,
            counts: None,
        },
        // Count everyone, so that the game often closes.
        84..92 => {
            let uncounted = cash_summary(game).uncounted;
            let player = uncounted.first().copied().unwrap_or(player);
            let counts = if uncounted.len() == 1 {
                chips_worth(chips, rest)
            } else {
                some_chips(random, chips, rest)
            };
            Action::SetCount {
                game: game.id,
                player,
                counts: Some(counts),
            }
        }
        _ => Action::CloseCashGame { game: game.id },
    }
}

/// Gives a handover the bank's chips and the amount that the preview shows.
fn with_preview(random: &mut Random, t: &Table, action: Action) -> Action {
    let Action::HandOverBank {
        game,
        handover,
        from,
        to,
        ..
    } = action
    else {
        return action;
    };
    let mut seats = t.game().seats.iter();
    let in_play = seats.any(|seat| seat.player == t.game().bank && seat.in_play());
    let most = on_table(t.game());
    let counts = in_play.then(|| some_chips(random, &t.game().chip_set, most));
    let shown = preview_handover(t.game(), counts.as_deref());
    Action::HandOverBank {
        game,
        handover,
        from,
        to,
        counts,
        amount: shown.map_or(0, |shown| shown.amount),
    }
}

/// Moves the money of `action` between the hands of the players, as they would. The
/// bank's has all it holds, and anyone else's what they got from the game.
fn move_money(
    hands: &mut HashMap<Id, Cents>,
    before: &CashGame,
    after: &CashGame,
    action: &Action,
) {
    let mut add = |player: Id, amount: Cents| *hands.entry(player).or_default() += amount;
    let mut send = |from: Id, to: Id, amount: Cents| {
        add(from, -amount);
        add(to, amount);
    };
    match action {
        Action::MarkPayoutPaid { player, .. } | Action::UnmarkPayout { player, .. }
            if *player != after.bank =>
        {
            send(
                after.bank,
                *player,
                got(after, *player) - got(before, *player),
            );
        }
        // Nothing moves, but the new bank had the money all the time.
        Action::SetCashBank { bank, .. } if *bank != before.bank => {
            let held = bought_in(after) - total_sent_to_others(after);
            hands.insert(before.bank, got(after, before.bank));
            hands.insert(*bank, held);
        }
        Action::HandOverBank {
            from, to, amount, ..
        } => send(*from, *to, *amount),
        Action::UndoHandover { .. } => {
            let undone = before.handovers.last().unwrap();
            let back = undo_handover_returns(before).unwrap();
            send(undone.to, undone.from, back);
        }
        _ => add(after.bank, bought_in(after) - bought_in(before)),
    }
}

fn total_sent_to_others(game: &CashGame) -> Cents {
    let others = game.seats.iter().filter(|seat| seat.player != game.bank);
    others.map(|seat| got(game, seat.player)).sum()
}

fn check_money(game: &CashGame, hands: &HashMap<Id, Cents>, context: &str) {
    let held = hands.get(&game.bank).copied().unwrap_or(0);
    for (&player, &has) in hands.iter().filter(|(player, _)| **player != game.bank) {
        assert_eq!(has, got(game, player), "{context}");
    }
    assert!(on_table(game) >= 0, "{context}");
    assert_eq!(bank_holds(game), held, "{context}");
    assert_eq!(
        held,
        bought_in(game) - total_sent_to_others(game),
        "{context}"
    );

    // Each transfer is still what the entries it counted make it.
    let mut banks = Vec::new();
    for handover in &game.handovers {
        let mut left = 0;
        for mark in &handover.before {
            let mut seats = game.seats.iter();
            let seat = seats.find(|seat| seat.player == mark.player).unwrap();
            let buy_ins = seat.buy_ins[..mark.buy_ins].iter();
            left += buy_ins.map(|buy_in| buy_in.amount).sum::<Cents>();
            left -= seat.sent[..mark.sent].last().unwrap_or(&0);
            assert!(mark.cash_outs <= seat.cash_outs.len(), "{context}");
        }
        assert_eq!(handover.amount, left, "{context}");
        assert!(handover.amount >= 0 && handover.kept >= 0, "{context}");
        banks.push((handover.from, handover.to));
    }
    assert!(banks.windows(2).all(|two| two[0].1 == two[1].0));
    assert!(banks.last().is_none_or(|last| last.1 == game.bank));

    if game.closed {
        let rows = cash_summary(game).rows;
        let nets = rows.iter().filter_map(|row| row.net);
        assert_eq!(nets.sum::<Cents>(), 0, "{context}");
        // The list leaves the bank with its own payout and nothing else.
        let list = cash_payouts(game);
        let others = list.rows.iter().filter(|row| row.player != game.bank);
        let owed: Cents = others.map(|row| row.amount - row.sent).sum();
        assert_eq!(held - owed, list.bank_keeps.unwrap_or(0), "{context}");
        if !game.handovers.is_empty() {
            let owed_in_all = list.still_to_send - list.to_get_back;
            assert_eq!(owed_in_all, owed, "{context}");
        }
    }
}

#[test]
fn random_nights_always_balance() {
    let (mut handovers, mut undone, mut closed, mut locked) = (0, 0, 0, 0);
    let (mut longest, mut changed, mut negative) = (0, 0, 0);
    let mut from_v1 = 0;
    for seed in 1..=14 {
        let mut random = Random(0x9e37_79b9_7f4a_7c15_u64.wrapping_mul(seed));
        // The last ones go on with a game of version 1, in which money was sent.
        let mut t = if seed <= 10 {
            friday()
        } else {
            Table::of(v1::data())
        };
        let game = t.game();
        let seats = game.seats.iter();
        let mut hands: HashMap<Id, Cents> = seats
            .map(|seat| (seat.player, got(game, seat.player)))
            .collect();
        let held = bought_in(game) - total_sent_to_others(game);
        hands.insert(game.bank, held);
        for step in 0..2_000 {
            // The clock often goes back.
            t.now_ms = random.below(1_000_000) as i64;
            let action = random_action(&mut random, &mut t);
            let action = with_preview(&mut random, &t, action);
            let context = format!("seed {seed}, step {step}: {action:?}");
            let before = t.clone();
            if let Err(error) = t.apply(action.clone()) {
                locked += u32::from(matches!(error, RuleError::BeforeHandover { .. }));
                continue;
            }
            move_money(&mut hands, before.game(), t.game(), &action);
            check_money(t.game(), &hands, &context);
            assert_eq!(validate(&t.data), Ok(()), "{context}");
            if step % 20 == 0 {
                let read = from_export(&to_export(&t.data, 0));
                assert_eq!(read.as_ref(), Ok(&t.data), "{context}");
            }
            longest = longest.max(t.game().handovers.len());
            match action {
                Action::HandOverBank {
                    handover, amount, ..
                } => {
                    assert_eq!(undo_handover_returns(t.game()), Some(amount), "{context}");
                    handovers += 1;
                    from_v1 += u32::from(seed > 10);
                    let mut again = t.clone();
                    again.apply(action).unwrap();
                    assert_eq!(again.data, t.data, "{context}");

                    let mut back = t.clone();
                    back.undo_handover(handover).unwrap();
                    let mut expected = before.data;
                    // Only the bank's count, which the cash-out replaced, is lost.
                    let game = &mut expected.cash_games[0];
                    let bank = game.bank;
                    let mut seats = game.seats.iter_mut();
                    if let Some(seat) = seats.find(|seat| seat.player == bank) {
                        seat.count = None;
                    }
                    assert_eq!(back.data, expected, "{context}");
                }
                Action::UndoHandover { .. } => {
                    undone += 1;
                    let mut again = t.clone();
                    assert_eq!(again.apply(action), Err(RuleError::NotFound));
                    let amount = before.game().handovers.last().unwrap().amount;
                    let back = undo_handover_returns(before.game()).unwrap();
                    changed += u32::from(back != amount);
                    negative += u32::from(back < 0);
                }
                Action::CloseCashGame { .. } => {
                    closed += u32::from(!t.game().handovers.is_empty());
                }
                _ => {}
            }
        }
    }
    println!("{changed} undone with another amount, {negative} of them negative");
    println!("{handovers} handovers, {undone} undone, {closed} closed, {locked} locked");
    assert!(handovers >= 200 && undone >= 50 && closed >= 50 && locked >= 200);
    assert!(from_v1 >= 50, "{from_v1}");
    assert!(longest >= 3 && changed >= 50 && negative >= 1);
}
