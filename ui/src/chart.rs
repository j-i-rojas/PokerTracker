//! The arithmetic of a line chart of money.

use poker_core::Cents;

const DOLLAR: i64 = 100;

/// The amounts to mark on an axis that shows zero and everything from `low` to
/// `high`: round ones, evenly apart, from the lowest.
pub fn ticks(low: Cents, high: Cents) -> Vec<Cents> {
    // Wide enough for the sums of any amounts.
    let (low, high) = (i128::from(low.min(0)), i128::from(high.max(0)));
    if low == high {
        return vec![0];
    }
    let least = (high - low + 4) / 5;
    let mut unit = 1;
    let step = loop {
        if let Some(step) = [1, 2, 5]
            .map(|n| n * unit)
            .into_iter()
            .find(|&step| step >= least)
        {
            break step;
        }
        unit *= 10;
    };
    let first = low.div_euclid(step);
    let last = -(-high).div_euclid(step);
    (first..=last)
        .map(|n| (n * step).clamp(Cents::MIN.into(), Cents::MAX.into()) as Cents)
        .collect()
}

/// A short form of one of the `ticks`, such as `+$20K`. All of an axis are in
/// the same unit.
pub fn tick_label(tick: Cents, ticks: &[Cents], symbol: &str) -> String {
    let largest = ticks.iter().map(|tick| tick.unsigned_abs()).max();
    let largest = largest.unwrap_or(0) / DOLLAR as u64;
    // From five digits on, the steps are whole thousands, and so forth.
    let (unit, suffix) = match largest {
        0..=9_999 => (1, ""),
        10_000..=9_999_999 => (1_000, "K"),
        10_000_000..=9_999_999_999 => (1_000_000, "M"),
        10_000_000_000..=9_999_999_999_999 => (1_000_000_000, "B"),
        _ => (1_000_000_000_000, "T"),
    };
    let amount = poker_core::format_signed(tick / unit, symbol);
    if tick == 0 { amount } else { amount + suffix }
}

/// Moves labels apart so that each is `gap` or more below the one before,
/// between `top` and `bottom`. `at` goes from the highest on the screen down.
/// Without room for all, they go past the top.
pub fn spread(at: &mut [f64], gap: f64, top: f64, bottom: f64) {
    let mut least = top;
    for y in at.iter_mut() {
        *y = y.max(least);
        least = *y + gap;
    }
    let mut most = bottom;
    for y in at.iter_mut().rev() {
        *y = y.min(most);
        most = *y - gap;
    }
}

/// Part of a line, through these nights.
#[derive(Debug, PartialEq)]
pub struct Stretch {
    /// The player missed games in it.
    pub away: bool,
    pub nights: Vec<usize>,
}

/// Splits a line through `nights`, where it has a point, into stretches. A step
/// is away if it skips a night, or if it ends on one that was not `played`. Each
/// stretch starts where the one before ends.
pub fn stretches(nights: &[usize], played: &[bool]) -> Vec<Stretch> {
    let mut all: Vec<Stretch> = Vec::new();
    for step in nights.windows(2) {
        let away = step[1] - step[0] > 1 || !played[step[1]];
        match all.last_mut() {
            Some(last) if last.away == away => last.nights.push(step[1]),
            _ => all.push(Stretch {
                away,
                nights: step.to_vec(),
            }),
        }
    }
    all
}

/// The start of `name`, if all of it is longer than `most` characters.
pub fn shorten(name: &str, most: usize) -> String {
    if name.chars().count() <= most {
        return name.into();
    }
    let start: String = name.chars().take(most - 1).collect();
    format!("{}…", start.trim_end())
}

#[cfg(test)]
mod tests {
    use poker_core::MAX_POT;

    use super::*;

    fn labels(low: Cents, high: Cents) -> Vec<String> {
        let ticks = ticks(low * DOLLAR, high * DOLLAR);
        let label = |&tick| tick_label(tick, &ticks, "$");
        ticks.iter().map(label).collect()
    }

    #[test]
    fn an_axis_has_a_few_round_amounts_around_zero() {
        assert_eq!(
            labels(-23_500, 18_500),
            ["−$30K", "−$20K", "−$10K", "$0", "+$10K", "+$20K"]
        );
        assert_eq!(labels(3, 9), ["$0", "+$2", "+$4", "+$6", "+$8", "+$10"]);
        assert_eq!(
            labels(-900, -100),
            ["−$1,000", "−$800", "−$600", "−$400", "−$200", "$0"]
        );
        assert_eq!(labels(0, 0), ["$0"]);
        assert_eq!(
            labels(-4_000_000, 9_000_000),
            ["−$5M", "$0", "+$5M", "+$10M"]
        );
        assert_eq!(ticks(0, 3), [0, 1, 2, 3]);
    }

    #[test]
    fn no_axis_is_too_long_or_leaves_anything_out() {
        let amounts = [
            1,
            99,
            12_345,
            999_999,
            1_000_000,
            7_654_321,
            MAX_POT,
            Cents::MAX,
        ];
        for high in amounts {
            for low in amounts {
                let ticks = ticks(-low, high);
                assert!((3..=8).contains(&ticks.len()), "{low} {high}: {ticks:?}");
                assert!(ticks[0] <= -low && *ticks.last().unwrap() >= high);
                for &tick in &ticks {
                    let label = tick_label(tick, &ticks, "$");
                    let short = label.chars().count() <= 8;
                    assert!(high == Cents::MAX || low == Cents::MAX || short, "{label}");
                }
            }
        }
    }

    #[test]
    fn labels_keep_apart_and_inside() {
        let mut at = [10.0, 12.0, 50.0, 98.0, 99.0];
        spread(&mut at, 14.0, 0.0, 100.0);
        assert_eq!(at, [10.0, 24.0, 50.0, 86.0, 100.0]);
    }

    #[test]
    fn a_line_is_away_over_the_games_a_player_missed() {
        let at = |away, nights: &[usize]| Stretch {
            away,
            nights: nights.to_vec(),
        };
        let played = [true, true, false, false, true, true, false];
        // Night by night, there is no point for a missed one.
        assert_eq!(
            stretches(&[0, 1, 4, 5], &played),
            [at(false, &[0, 1]), at(true, &[1, 4]), at(false, &[4, 5])]
        );
        // A running total has one, also after the last game they played.
        assert_eq!(
            stretches(&[0, 1, 2, 3, 4, 5, 6], &played),
            [
                at(false, &[0, 1]),
                at(true, &[1, 2, 3]),
                at(false, &[3, 4, 5]),
                at(true, &[5, 6])
            ]
        );
        assert_eq!(stretches(&[4], &played), []);
        assert_eq!(stretches(&[], &played), []);
    }

    #[test]
    fn only_long_names_are_shortened() {
        assert_eq!(shorten("Camila", 8), "Camila");
        assert_eq!(shorten("José Luis", 8), "José Lu…");
        assert_eq!(shorten("Maximiliano", 8), "Maximil…");
    }
}
