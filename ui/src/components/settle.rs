//! Stops the second tap of a double tap from pressing what the first one has
//! just made appear under the finger. Every `Screen` and `Sheet` says when it
//! opens or closes, and so must a screen whose rows or buttons change places.
//! Presses that began before that, or too soon after, reach nothing on the page.

use std::{cell::Cell, time::Duration};

use leptos::prelude::*;
use wasm_bindgen::prelude::*;
use web_sys::MouseEvent;

/// More than between the taps of a double tap, and little enough not to be
/// noticed by someone who means it.
const DOUBLE_TAP: Duration = Duration::from_millis(300);

thread_local! {
    // Both in milliseconds, on the page's own clock.
    static CHANGED_AT: Cell<f64> = const { Cell::new(f64::INFINITY) };
    static PRESSED_AT: Cell<f64> = const { Cell::new(0.0) };
}

/// Something opened, closed or moved. The time counts from the first frame that
/// shows it, which on a slow phone is later than now.
pub fn view_changed() {
    CHANGED_AT.set(f64::INFINITY);
    request_animation_frame(|| CHANGED_AT.set(now()));
}

/// Whether the press behind `event` began at least `wait` after the last change.
pub fn has_settled(event: &MouseEvent, wait: Duration) -> bool {
    // A click made by a key has no press before it. Nor may one made by a script.
    // A screen reader's click does: Chromium sends a `pointerdown` first.
    let at = if event.detail() == 0 {
        now()
    } else {
        PRESSED_AT.get()
    };
    at - CHANGED_AT.get() >= wait.as_secs_f64() * 1000.0
}

/// Starts ignoring early presses, for as long as the app runs. The events are
/// caught on their way down, before anything on the page gets them.
pub fn ignore_double_taps() {
    catch("pointerdown", |event| PRESSED_AT.set(event.time_stamp()));
    // Pressing a field opens the keyboard before there is a click.
    for name in ["mousedown", "click"] {
        catch(name, |event| {
            if !has_settled(&event, DOUBLE_TAP) {
                event.prevent_default();
                event.stop_immediate_propagation();
            }
        });
    }
}

fn catch(name: &str, run: impl Fn(MouseEvent) + 'static) {
    let run = Closure::<dyn Fn(MouseEvent)>::new(run).into_js_value();
    // Only fails for something that is not a function.
    let _ = window().add_event_listener_with_callback_and_bool(name, run.unchecked_ref(), true);
}

fn now() -> f64 {
    // Every browser has it.
    window().performance().map_or(0.0, |clock| clock.now())
}
