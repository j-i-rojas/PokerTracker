//! The phone's clock, on the TV.

use poker_core::Timer;

/// The longest the page may have stood still for a new level to be news, in
/// milliseconds.
const LATEST: i64 = 1_000;

/// What to add to the TV's clock to get the phone's. Each has its own time,
/// which can be hours apart.
pub fn offset(phone_ms: i64, tv_ms: i64) -> i64 {
    phone_ms.saturating_sub(tv_ms)
}

/// Minutes and seconds, such as `08:42`, as the phone shows them. It counts the
/// second that has begun, so `00:00` means that the time is up.
pub fn time_left(remaining_ms: i64) -> String {
    let seconds = remaining_ms.max(0).saturating_add(999) / 1_000;
    format!("{:02}:{:02}", seconds / 60, seconds % 60)
}

/// What the page showed at a moment.
pub struct Seen {
    pub timer: Timer,
    /// Index of the level.
    pub level: usize,
    /// By the TV's clock.
    pub at_ms: i64,
}

/// Whether a level has just started by itself. One that was chosen by hand
/// changes the timer.
pub fn chimes(before: &Seen, now: &Seen) -> bool {
    now.timer == before.timer
        && now.level == before.level + 1
        && (0..=LATEST).contains(&(now.at_ms - before.at_ms))
}

#[cfg(test)]
mod tests {
    use poker_core::{Level, timer_view};

    use super::*;

    const MINUTE: i64 = 60_000;
    /// On the phone.
    const NOW: i64 = 1_798_750_000_000;

    fn levels() -> Vec<Level> {
        let level = |small| Level {
            small,
            big: small * 2,
            minutes: 15,
        };
        vec![level(100), level(200)]
    }

    fn timer() -> Timer {
        Timer {
            level: 0,
            elapsed_ms: 0,
            running_since: Some(NOW),
        }
    }

    /// The page as it is this long after the timer started.
    fn seen(after_ms: i64) -> Seen {
        let timer = timer();
        Seen {
            level: timer_view(&levels(), &timer, NOW + after_ms).level,
            timer,
            at_ms: NOW + after_ms,
        }
    }

    #[test]
    fn it_is_the_phone_that_says_the_time() {
        for tv_is_ahead in [0, 180 * MINUTE, -90_000] {
            let tv = NOW + tv_is_ahead;
            let offset = offset(NOW, tv);
            // 2:57 later, by the TV's own clock.
            let now = tv + 177_000 + offset;
            let left = timer_view(&levels(), &timer(), now).remaining_ms;
            assert_eq!(time_left(left), "12:03", "{tv_is_ahead}");
        }
    }

    #[test]
    fn a_new_level_chimes() {
        let end = 15 * MINUTE;
        assert!(chimes(&seen(end - 200), &seen(end + 50)));
        assert!(!chimes(&seen(end - 500), &seen(end - 250)));
        assert!(!chimes(&seen(end + 50), &seen(end + 300)));
    }

    #[test]
    fn a_level_that_passed_unseen_does_not_chime() {
        let end = 15 * MINUTE;
        assert!(chimes(&seen(end - 900), &seen(end + 100)));
        assert!(!chimes(&seen(end - 900), &seen(end + 101)));
    }

    #[test]
    fn a_level_chosen_by_hand_does_not_chime() {
        let before = seen(MINUTE);
        let mut now = seen(MINUTE + 250);
        now.timer.level = 1;
        now.level = 1;
        assert!(!chimes(&before, &now));
    }

    #[test]
    fn the_end_of_the_last_level_does_not_chime() {
        let end = 30 * MINUTE;
        assert!(!chimes(&seen(end - 200), &seen(end + 50)));
    }

    #[test]
    fn long_levels_and_the_end() {
        assert_eq!(time_left(6_000_000), "100:00");
        assert_eq!(time_left(522_000), "08:42");
        assert_eq!(time_left(1), "00:01");
        assert_eq!(time_left(0), "00:00");
        assert_eq!(time_left(-5), "00:00");
    }
}
