//! Elimination tourneys in lists, and what leads to them.

use leptos::prelude::*;
use leptos_router::hooks::use_navigate;
use poker_core::{Elimination, Id, Stage, pot, standings, winner};

use crate::{
    components::{Big, Button, LinkRow, Sheet},
    state::AppState,
    text,
};

pub fn results_path(id: Id) -> String {
    format!("/elimination/{id}/results")
}

/// The address of the screen that shows how the event is now.
fn path(event: &Elimination) -> String {
    match winner(event) {
        Some(_) => results_path(event.id),
        None => format!("/elimination/{}", event.id),
    }
}

/// How many are still playing, and how many started.
pub fn still_in(event: &Elimination) -> String {
    let standings = standings(event);
    let still_in = standings.iter().filter(|row| row.place.is_none());
    text::still_in(still_in.count(), standings.len())
}

/// How far an open event is.
pub fn progress(state: AppState, event: &Elimination) -> String {
    match winner(event) {
        Some(winner) => text::won_but_open(&state.player_name(winner)),
        None if event.stage == Stage::Setup => text::NOT_STARTED.into(),
        None => still_in(event),
    }
}

/// An open event, as a card of its own. `about` is a line about it.
#[component]
pub fn OpenElimination(event: Elimination, about: String) -> impl IntoView {
    let state = expect_context::<AppState>();
    let pot = pot(&event);
    let path = path(&event);
    view! {
        <a class="card pad elimination hot" href=path>
            <b>{event.name}</b>
            <span class="sub">{about}</span>
            <Big text=Signal::derive(move || state.money(pot)) />
        </a>
    }
}

/// A closed event in a list, with who won.
#[component]
pub fn ClosedElimination(event: Elimination, about: String) -> impl IntoView {
    let state = expect_context::<AppState>();
    let path = path(&event);
    let name = event.name.clone();
    let won = move || winner(&event).map(|winner| text::won(&state.player_name(winner)));
    view! {
        <LinkRow href=path end=won>
            <span>
                <b>{name}</b>
                <small>{about}</small>
            </span>
        </LinkRow>
    }
}

/// Asks whether the new one is for cash or an elimination tourney.
#[component]
pub fn KindSheet(
    title: &'static str,
    /// What the other kind is called here.
    cash: &'static str,
    #[prop(into)] on_cash: Callback<()>,
    #[prop(into)] on_close: Callback<()>,
) -> impl IntoView {
    let navigate = use_navigate();
    view! {
        <Sheet title on_close let:_sheet>
            <Button on_click=move |_| on_cash.run(())>{cash}</Button>
            <Button on_click=move |_| navigate("/elimination/new", Default::default())>
                {text::ELIMINATION_TOURNEY}
            </Button>
        </Sheet>
    }
}
