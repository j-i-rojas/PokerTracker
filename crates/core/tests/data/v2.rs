//! What the frozen files of version 2 hold: `export-v2.json` here and `v2.db` in the
//! store's tests. Like `v1.rs`: never change the values or the files. It builds on the
//! data of version 1, which is frozen too.

use poker_core::*;

use super::v1;

fn id(n: u128) -> Id {
    Id::from_u128(0x5f0c_2b7e_9d41_4a63_8e15_0000_0000_0000 + n)
}

const ANA: u128 = 1;
const INIGO: u128 = 2;
const CARO: u128 = 3;
const DANI: u128 = 4;

fn time(n: u128) -> i64 {
    1_798_250_000_000 + n as i64
}

fn seat(player: u128, buy_ins: &[(u128, Cents)], cash_outs: Vec<CashOut>, sent: &[Cents]) -> Seat {
    let buy_in = |&(n, amount): &(u128, Cents)| BuyIn {
        id: id(n),
        amount,
        at_ms: time(n),
    };
    Seat {
        player: id(player),
        buy_ins: buy_ins.iter().map(buy_in).collect(),
        count: None,
        cash_outs,
        sent: sent.to_vec(),
    }
}

fn cash_out(n: u128, counts: [u32; 2], buy_ins: usize) -> CashOut {
    CashOut {
        id: id(n),
        counts: counts.to_vec(),
        at_ms: time(n),
        buy_ins,
    }
}

fn mark(player: u128, buy_ins: usize, cash_outs: usize, sent: usize) -> SeatMark {
    SeatMark {
        player: id(player),
        buy_ins,
        cash_outs,
        sent,
    }
}

/// Every field that version 2 added, filled and empty.
pub fn data() -> AppData {
    let mut data = v1::data();
    data.cash_games.push(CashGame {
        id: id(22),
        name: Some("Two banks".into()),
        // First Dani, who wasn't playing yet, and then Ana.
        bank: id(INIGO),
        tourney: None,
        seats: vec![
            // Left when handing over the bank, and has what they keep.
            seat(
                ANA,
                &[(201, 1_000_000)],
                vec![cash_out(207, [0, 120], 1)],
                &[1_200_000],
            ),
            Seat {
                count: Some(vec![1, 70]),
                ..seat(INIGO, &[(202, 1_000_000)], vec![], &[])
            },
            // Left and was paid, twice.
            seat(
                CARO,
                &[(203, 1_000_000), (206, 500_000)],
                vec![cash_out(204, [1, 50], 1), cash_out(208, [0, 10], 2)],
                &[500_050, 600_050],
            ),
            // Paid for a cash-out that was undone, and gave it back.
            seat(DANI, &[(209, 500_000)], vec![], &[200_000, 0]),
        ],
        handovers: vec![
            Handover {
                id: id(205),
                from: id(DANI),
                to: id(ANA),
                kept: 0,
                amount: 2_499_950,
                at_ms: time(205),
                cash_out: None,
                from_sent: 0,
                before: vec![
                    mark(ANA, 1, 0, 0),
                    mark(INIGO, 1, 0, 0),
                    mark(CARO, 1, 1, 1),
                ],
            },
            Handover {
                id: id(207),
                from: id(ANA),
                to: id(INIGO),
                kept: 1_200_000,
                amount: 1_799_950,
                at_ms: time(207),
                cash_out: Some(id(207)),
                from_sent: 0,
                before: vec![
                    mark(ANA, 1, 1, 1),
                    mark(INIGO, 1, 0, 0),
                    mark(CARO, 2, 1, 1),
                ],
            },
        ],
        closed: false,
        ..data.cash_games[0].clone()
    });
    // The rest of the second prize was sent back, and marked.
    data.eliminations[2].entrants[1].prize_sent.push(600_000);
    data
}
