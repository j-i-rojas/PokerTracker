use leptos::{ev, prelude::*, task::spawn_local};
use leptos_router::{
    NavigateOptions,
    components::{FlatRoutes, Redirect, Route, Router},
    hooks::use_location,
    location::Location,
    path,
};
use poker_core::{AppData, CommandError, RestorePreview, Theme};
use wasm_bindgen::JsValue;

use crate::{
    backend,
    cast::Cast,
    components::{
        AppNotice, Button, ButtonKind, ignore_double_taps, show_focused_field, view_changed,
    },
    screen_lock,
    screens::{
        CashGame, CashOut, CashSetup, CashTourney, ConfirmRestore, CountEveryone, CountPlayer,
        EditCashGame, EditElimination, Elimination, EliminationResults, Games, HandOver,
        ImportPreview, LeaveOldData, NewElimination, Player, Players, Settings, SettingsEdits,
        Tourneys,
    },
    state::AppState,
    text,
    updates::Updates,
};

#[component]
pub fn App() -> impl IntoView {
    window_event_listener(ev::resize, |_| show_focused_field());
    ignore_double_taps();
    // The page may be loaded again without its last screen having ended.
    screen_lock::keep_on(false);

    let state = AppState::new(AppData::default(), false);
    provide_context(state);
    let updates = Updates::new();
    provide_context(updates);
    provide_context(Cast::new());
    // Beside the data, which doesn't wait for it.
    spawn_local(async move {
        if let Ok(app) = backend::app_info().await {
            updates.app.set(Some(app));
        }
    });
    let shown = RwSignal::new(None);
    spawn_local(async move {
        shown.set(Some(match backend::load().await {
            Ok(data) => {
                state.data.set(data);
                // Data that can be read must be shown, whatever is wrong with the
                // backup. If there may be one, restoring it is offered.
                let has_backup = backend::has_backup().await.unwrap_or(true);
                state.has_backup.set(has_backup);
                Shown::App
            }
            // Fails if there is no backup that can be read, or the database is
            // from a newer version.
            Err(error) => Shown::CannotOpen(error, backend::preview_restore().await.ok()),
        }));
    });
    Effect::new(move |before: Option<()>| {
        state.replacements.track();
        if before.is_some() && matches!(*shown.read_untracked(), Some(Shown::CannotOpen(..))) {
            // The data itself says that it worked.
            state.just_replaced.set_value(None);
            shown.set(Some(Shown::App));
        }
    });
    move || {
        shown.get().map(|shown| match shown {
            Shown::App => view! { <Ready /> }.into_any(),
            Shown::CannotOpen(error, previous) => {
                view! { <CannotOpen error previous /> }.into_any()
            }
        })
    }
}

#[derive(Clone)]
enum Shown {
    App,
    /// The saved data can't be read. What there is to restore, if anything.
    CannotOpen(CommandError, Option<RestorePreview>),
}

#[component]
fn Ready() -> impl IntoView {
    let state = expect_context::<AppState>();
    provide_context(SettingsEdits::default());
    expect_context::<Cast>().follow(state.data);
    Effect::new(move || show_theme(state.data.read().settings.theme));
    let updates = expect_context::<Updates>();
    Effect::new(move || {
        // Only once, since the app stays the same.
        if let Some(app) = updates.app.get() {
            // By then the data is on the screen.
            request_animation_frame(move || spawn_local(updates.check(app)));
        }
    });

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
                    <Route path=path!("/cash/:id/cash-out/:player") view=CashOut />
                    <Route path=path!("/cash/:id/hand-over") view=HandOver />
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
fn CannotOpen(error: CommandError, previous: Option<RestorePreview>) -> impl IntoView {
    // There is no `Screen` to say so.
    view_changed();
    let asking = RwSignal::new(false);
    let restore = previous.map(|preview| {
        let sheet = move || {
            let preview = preview.clone();
            asking.get().then(|| {
                view! { <ConfirmRestore preview on_close=move |()| asking.set(false) /> }
            })
        };
        view! {
            <p>{text::CAN_RESTORE}</p>
            <Button kind=ButtonKind::Plain on_click=move |_| asking.set(true)>
                {text::RESTORE_DATA}
            </Button>
            {sheet}
        }
    });
    view! {
        <div class="screen elimination">
            <main>
                <h1>{text::CANNOT_OPEN}</h1>
                <p class="card pad" role="alert">
                    {text::error_message(&error, "")}
                </p>
                {restore}
            </main>
        </div>
    }
}
