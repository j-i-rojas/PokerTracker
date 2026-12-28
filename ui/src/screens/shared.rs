//! What the cash game screens have in common.

use leptos::prelude::*;
use leptos_router::{NavigateOptions, hooks::use_navigate, hooks::use_params_map};
use poker_core::{AppData, CashGame, Id};

use crate::{
    clock,
    components::{Actions, Button, DOUBLE_TAP, Empty, Screen, Section},
    state::AppState,
    text,
};

/// Its name, or its date.
pub fn game_title(game: &CashGame) -> String {
    game.name.clone().unwrap_or_else(|| clock::day(game.date))
}

/// Its name and date, or just its date.
pub fn title_and_day(game: &CashGame) -> String {
    let day = clock::day(game.date);
    match &game.name {
        Some(name) => format!("{name}, {day}"),
        None => day,
    }
}

/// Goes back `screens`, as Android's Back would.
pub fn go_back(screens: i32) {
    if let Ok(history) = window().history() {
        // Only fails for a page that is not in use.
        let _ = history.go_with_delta(-screens);
    }
}

/// Goes to `path` in the place of this screen, so Back skips this one.
pub fn use_replace() -> impl Fn(&str) + Clone {
    let navigate = use_navigate();
    move |path: &str| {
        let options = NavigateOptions {
            replace: true,
            ..Default::default()
        };
        navigate(path, options);
    }
}

/// Shows the game in the address, or that there is none. If it is deleted, the
/// screen keeps what it last showed until it is left.
pub fn with_game<V: IntoView + 'static>(
    show: impl Fn(Memo<CashGame>) -> V + Send + 'static,
) -> impl IntoView {
    let state = expect_context::<AppState>();
    let params = use_params_map();
    let id = Memo::new(move |_| params.read().get("id")?.parse::<Id>().ok());
    move || {
        let id = id.get();
        let find = move |data: &AppData| {
            let game = data.cash_games.iter().find(|game| Some(game.id) == id);
            game.cloned()
        };
        let Some(first) = find(&state.data.read_untracked()) else {
            return view! { <NotHere /> }.into_any();
        };
        let game = Memo::new(move |last: Option<&CashGame>| {
            find(&state.data.read()).unwrap_or_else(|| last.unwrap_or(&first).clone())
        });
        show(game).into_any()
    }
}

#[component]
pub fn NotHere() -> impl IntoView {
    let replace = use_replace();
    view! {
        <Screen section=Section::Cash title=text::GAMES>
            <Empty title=text::NOT_HERE>{text::NOT_HERE_HELP}</Empty>
            <Actions>
                <Button wait=DOUBLE_TAP on_click=move |_| replace("/games")>
                    {text::GO_TO_GAMES}
                </Button>
            </Actions>
        </Screen>
    }
}
