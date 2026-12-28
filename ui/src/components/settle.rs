//! Stops the second tap of a double tap from pressing what has just appeared
//! under the finger. Every `Screen` and `Sheet` says when it opens or closes,
//! and a `Button` with `wait` ignores taps until that much time has passed.

use std::{cell::Cell, time::Duration};

use leptos::prelude::*;

/// More than between the taps of a double tap, and little enough not to be
/// noticed by someone who means it.
pub const DOUBLE_TAP: Duration = Duration::from_millis(300);

thread_local! {
    /// In milliseconds, on the page's own clock.
    static CHANGED_AT: Cell<f64> = const { Cell::new(f64::INFINITY) };
}

/// Something opened or closed. The time counts from the first frame that shows
/// it, which on a slow phone is later than now.
pub fn view_changed() {
    CHANGED_AT.set(f64::INFINITY);
    request_animation_frame(|| CHANGED_AT.set(now()));
}

pub fn has_settled(wait: Duration) -> bool {
    now() - CHANGED_AT.get() >= wait.as_secs_f64() * 1000.0
}

fn now() -> f64 {
    // Every browser has it.
    window().performance().map_or(0.0, |clock| clock.now())
}
