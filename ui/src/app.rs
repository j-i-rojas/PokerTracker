use leptos::{ev, prelude::*, task::spawn_local};
use leptos_router::{
    NavigateOptions,
    components::{FlatRoutes, Redirect, Route, Router},
    hooks::use_location,
    location::Location,
    path,
};
use poker_core::{AppData, CommandError, Theme};
use wasm_bindgen::JsValue;

use crate::{
    backend,
    components::{AppNotice, ignore_double_taps, show_focused_field},
    screen_lock,
    screens::{
        CashGame, CashSetup, CashTourney, CountEveryone, CountPlayer, EditCashGame,
        EditElimination, Elimination, EliminationResults, Games, ImportPreview, LeaveOldData,
        NewElimination, Player, Players, Settings, SettingsEdits, Tourneys,
    },
    state::AppState,
    text,
};

#[component]
pub fn App() -> impl IntoView {
    window_event_listener(ev::resize, |_| show_focused_field());
    ignore_double_taps();
    // The page may be loaded again without its last screen having ended.
    screen_lock::keep_on(false);

    let loaded = RwSignal::new(None);
    spawn_local(async move {
        let result = async {
            let data = backend::load().await?;
            // Data that can be read must be shown, whatever is wrong with the
            // backup. Until the next start there is just no undo.
            Ok((data, backend::has_backup().await.unwrap_or(false)))
        };
        loaded.set(Some(result.await));
    });
    move || {
        loaded.get().map(|result| match result {
            Ok((data, has_backup)) => view! { <Ready data has_backup /> }.into_any(),
            Err(error) => view! { <CannotOpen error /> }.into_any(),
        })
    }
}

#[component]
fn Ready(data: AppData, has_backup: bool) -> impl IntoView {
    let state = AppState::new(data, has_backup);
    provide_context(state);
    provide_context(SettingsEdits::default());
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
            <CompleteHistory />
            <LeaveOldData />
            <div class="app">
                <AppNotice />
                <FlatRoutes fallback=first_screen>
                    <Route path=path!("/games") view=Games />
                    <Route path=path!("/games/new") view=CashSetup />
                    <Route path=path!("/cash/:id") view=CashGame />
                    <Route path=path!("/cash/:id/edit") view=EditCashGame />
                    <Route path=path!("/cash/:id/count") view=CountEveryone />
                    <Route path=path!("/cash/:id/count/:player") view=CountPlayer />
                    // The same screen: what it shows depends on whether it is closed.
                    <Route path=path!("/cash/:id/payouts") view=CashGame />
                    <Route path=path!("/elimination/new") view=NewElimination />
                    <Route path=path!("/elimination/:id") view=Elimination />
                    <Route path=path!("/elimination/:id/edit") view=EditElimination />
                    <Route path=path!("/elimination/:id/results") view=EliminationResults />
                    <Route path=path!("/tourneys") view=Tourneys />
                    <Route path=path!("/tourneys/cash/:id") view=CashTourney />
                    <Route path=path!("/players") view=Players />
                    <Route path=path!("/players/:id") view=Player />
                    <Route path=path!("/settings") view=Settings />
                    <Route path=path!("/settings/import") view=ImportPreview />
                </FlatRoutes>
            </div>
        </Router>
    }
}

/// Adds the screens to the history that the router leaves out, so that Back
/// doesn't skip them. The router (0.8.17) doesn't add an address if it is the
/// last one it remembers, and what it remembers is wrong once a screen was
/// replaced, or left by more than one step. So opening a new game, going back
/// and opening it again would leave no trace.
#[component]
fn CompleteHistory() -> impl IntoView {
    let Location {
        pathname, search, ..
    } = use_location();
    let address = Memo::new(move |_| match search.read().as_str() {
        "" => pathname.get(),
        search => format!("{}?{search}", pathname.get()),
    });
    Effect::new(move || {
        address.track();
        // By then the router is done.
        request_animation_frame(move || {
            let address = address.get_untracked();
            let location = window().location();
            let shown =
                location.pathname().unwrap_or_default() + &location.search().unwrap_or_default();
            if shown != address
                && let Ok(history) = window().history()
            {
                // Fails for no address of this app.
                let _ = history.push_state_with_url(&JsValue::NULL, "", Some(&address));
            }
        });
    });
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
