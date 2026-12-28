use leptos::prelude::*;
use web_sys::ScrollLogicalPosition;

use super::{Button, ButtonKind, form::scroll_to, settle::view_changed};
use crate::{
    state::{AppState, FailedTick},
    text,
};

/// The `Notice` of the app, above every screen. An open sheet has its own,
/// because nothing outside it can be read or pressed. This one then keeps its
/// room, so that the screen doesn't move.
#[component]
pub fn AppNotice() -> impl IntoView {
    let state = expect_context::<AppState>();
    let nudge = RwSignal::new(false);
    // Once the page has its new height. Until their own style changes, the
    // WebView leaves the sticky actions where they were, which can be out of
    // sight. A change in the same frame as the height isn't enough.
    let settle_page = move || {
        nudge.update(|nudge| *nudge = !*nudge);
        show_focused_field();
    };
    Effect::new(move |before: Option<()>| {
        state.failed_ticks.track();
        if before.is_some() {
            // It moves what is below it, maybe from under a finger.
            view_changed();
            request_animation_frame(move || request_animation_frame(settle_page));
        }
    });
    view! {
        <div class="app-notice" class:covered=state.sheet_open class:nudge=nudge>
            <Notice />
        </div>
    }
}

/// Says which ticks were not saved, if any, and why. It takes its own room, so
/// it covers nothing.
#[component]
pub fn Notice() -> impl IntoView {
    let state = expect_context::<AppState>();
    move || {
        let ticks = state.failed_ticks.get();
        if ticks.is_empty() {
            return None;
        }
        let line = |(at, failed): (usize, &FailedTick)| {
            let next = ticks.get(at + 1);
            let is_last_with_reason = next.is_none_or(|next| next.error != failed.error);
            let is_last_of_event = next.is_none_or(|next| next.tick.event != failed.tick.event);
            let reason =
                is_last_with_reason.then(|| text::error_message(&failed.error, &state.currency()));
            view! {
                <p>
                    <b>{failed.tick.failed.clone()}</b>
                    {is_last_of_event
                        .then(|| view! { <small>{failed.tick.event.clone()}</small> })}
                </p>
                {reason.map(|reason| view! { <p>{reason}</p> })}
            }
        };
        let lines = ticks.iter().enumerate().map(line).collect_view();
        Some(view! {
            <div class="notice pink" role="alert">
                <div class="lines">{lines}</div>
                <Button
                    kind=ButtonKind::Plain
                    small=true
                    label=text::DISMISS
                    on_click=move |_| state.failed_ticks.set(Vec::new())
                >
                    "×"
                </Button>
            </div>
        })
    }
}

/// Brings all of the field in use into view. The browser does so when the
/// keyboard opens, but on a phone on its side only for its cursor.
pub fn show_focused_field() {
    if let Ok(Some(field)) = document().query_selector("input:focus") {
        scroll_to(&field, ScrollLogicalPosition::Nearest);
    }
}
