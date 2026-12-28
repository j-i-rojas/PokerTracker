use leptos::{ev, prelude::*, task::spawn_local};
use leptos_router::{
    NavigateOptions,
    components::{FlatRoutes, Redirect, Route, Router},
    path,
};
use poker_core::{AppData, CommandError, Theme};
use web_sys::{ScrollIntoViewOptions, ScrollLogicalPosition};

use crate::{
    backend,
    components::{Empty, Screen, Section},
    screens::{Players, Settings},
    state::AppState,
    text,
};

#[component]
pub fn App() -> impl IntoView {
    window_event_listener(ev::resize, |_| show_focused_field());

    let loaded = RwSignal::new(None);
    spawn_local(async move { loaded.set(Some(backend::load().await)) });
    move || {
        loaded.get().map(|result| match result {
            Ok(data) => view! { <Ready data /> }.into_any(),
            Err(error) => view! { <CannotOpen error /> }.into_any(),
        })
    }
}

#[component]
fn Ready(data: AppData) -> impl IntoView {
    let state = AppState::new(data);
    provide_context(state);
    Effect::new(move || show_theme(state.data.read().settings.theme));

    let first_screen = || {
        let options = NavigateOptions {
            replace: true,
            ..Default::default()
        };
        view! { <Redirect path="/games" options /> }
    };
    view! {
        <Router>
            <FlatRoutes fallback=first_screen>
                <Route path=path!("/games") view=Games />
                <Route path=path!("/tourneys") view=Tourneys />
                <Route path=path!("/players") view=Players />
                <Route path=path!("/settings") view=Settings />
            </FlatRoutes>
        </Router>
    }
}

/// The page gets smaller when the keyboard opens. The browser then brings the
/// cursor into view, but on a phone on its side not all of the field.
fn show_focused_field() {
    let options = ScrollIntoViewOptions::new();
    options.set_block(ScrollLogicalPosition::Nearest);
    if let Ok(Some(field)) = document().query_selector("input:focus") {
        field.scroll_into_view_with_scroll_into_view_options(&options);
    }
}

/// The styles follow the phone unless the page names a theme.
fn show_theme(theme: Theme) {
    let Some(page) = document().document_element() else {
        return;
    };
    // Neither call fails for a fixed, valid attribute name.
    let _ = match theme {
        Theme::System => page.remove_attribute("data-theme"),
        Theme::Light => page.set_attribute("data-theme", "light"),
        Theme::Dark => page.set_attribute("data-theme", "dark"),
    };
}

/// The whole app when the saved data cannot be read.
#[component]
fn CannotOpen(error: CommandError) -> impl IntoView {
    view! {
        <div class="screen elimination">
            <main>
                <h1>{text::CANNOT_OPEN}</h1>
                <p class="card pad" role="alert">
                    {text::error_message(&error, "")}
                </p>
            </main>
        </div>
    }
}

// Tasks 10 and 11 of the plan replace these two with the real screens.

#[component]
fn Games() -> impl IntoView {
    view! {
        <Screen section=Section::Cash title=text::GAMES nav=true>
            <Empty title=text::NO_GAMES>{text::NO_GAMES_HELP}</Empty>
        </Screen>
    }
}

#[component]
fn Tourneys() -> impl IntoView {
    view! {
        <Screen section=Section::Board title=text::TOURNEYS nav=true>
            <Empty title=text::NO_TOURNEYS>{text::NO_TOURNEYS_HELP}</Empty>
        </Screen>
    }
}
