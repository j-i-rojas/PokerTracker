//! What several screens have in common.

use std::cmp::Reverse;

use chrono::NaiveDate;
use leptos::prelude::*;
use leptos_router::{NavigateOptions, hooks::use_navigate, hooks::use_params_map};
use poker_core::{
    AppData, CashGame, CashTourney, EventRef, Id, Player, Scope, format_signed, leaderboard,
};

use crate::{
    clock,
    components::{Actions, Button, Empty, LinkRow, Screen, Section},
    state::AppState,
    text,
};

/// Its name, or its date.
pub fn game_title(game: &CashGame) -> String {
    title(game.name.as_deref(), game.date)
}

/// The name of an event, or its date.
pub fn title(name: Option<&str>, date: NaiveDate) -> String {
    name.map_or_else(|| clock::day(date), str::to_string)
}

/// The name and date of an event, or just its date.
pub fn title_and_day(name: Option<&str>, date: NaiveDate) -> String {
    let day = clock::day(date);
    match name {
        Some(name) => format!("{name}, {day}"),
        None => day,
    }
}

/// The date of an event, unless that is its title already.
pub fn day_below(name: Option<&str>, date: NaiveDate) -> Option<String> {
    name.map(|_| clock::day(date))
}

/// The line that says which cash tourney a game is in, if any.
pub fn tourney_line(state: AppState, game: Memo<CashGame>) -> Signal<Option<String>> {
    Signal::derive(move || {
        let name = state.tourney_name(game.read().tourney?)?;
        Some(text::in_cash_tourney(&name))
    })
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

/// Shows what `find` gets for the ID in the address, or `missing` if there is
/// none. If it is deleted, the screen keeps what it last showed until it is left.
fn with_id<T, V, M>(
    find: fn(&AppData, Id) -> Option<T>,
    show: impl Fn(Memo<T>) -> V + Send + 'static,
    missing: fn() -> M,
) -> impl IntoView
where
    T: Clone + PartialEq + Send + Sync + 'static,
    V: IntoView + 'static,
    M: IntoView + 'static,
{
    let state = expect_context::<AppState>();
    let params = use_params_map();
    let id = Memo::new(move |_| params.read().get("id")?.parse::<Id>().ok());
    move || {
        let id = id.get();
        let find = move |data: &AppData| find(data, id?);
        let Some(first) = find(&state.data.read_untracked()) else {
            return missing().into_any();
        };
        let item = Memo::new(move |last: Option<&T>| {
            find(&state.data.read()).unwrap_or_else(|| last.unwrap_or(&first).clone())
        });
        show(item).into_any()
    }
}

/// `with_id` for a cash game.
pub fn with_game<V: IntoView + 'static>(
    show: impl Fn(Memo<CashGame>) -> V + Send + 'static,
) -> impl IntoView {
    let find = |data: &AppData, id| {
        let mut all = data.cash_games.iter();
        all.find(|game| game.id == id).cloned()
    };
    with_id(find, show, || view! { <GameNotHere /> })
}

/// `with_id` for a player.
pub fn with_player<V: IntoView + 'static>(
    show: impl Fn(Memo<Player>) -> V + Send + 'static,
) -> impl IntoView {
    let find = |data: &AppData, id| {
        let mut all = data.players.iter();
        all.find(|player| player.id == id).cloned()
    };
    let missing = || {
        view! {
            <NotHere
                section=Section::Board
                place=text::PLAYERS
                title=text::PLAYER_NOT_HERE
                help=text::PLAYER_NOT_HERE_HELP
                href="/players"
                go=text::GO_TO_PLAYERS
            />
        }
    };
    with_id(find, show, missing)
}

/// `with_id` for a cash tourney.
pub fn with_tourney<V: IntoView + 'static>(
    show: impl Fn(Memo<CashTourney>) -> V + Send + 'static,
) -> impl IntoView {
    let find = |data: &AppData, id| {
        let mut all = data.cash_tourneys.iter();
        all.find(|tourney| tourney.id == id).cloned()
    };
    let missing = || {
        view! {
            <NotHere
                section=Section::Board
                place=text::TOURNEYS
                title=text::TOURNEY_NOT_HERE
                help=text::NOT_HERE_HELP
                href="/tourneys"
                go=text::GO_TO_TOURNEYS
            />
        }
    };
    with_id(find, show, missing)
}

#[component]
pub fn GameNotHere() -> impl IntoView {
    view! {
        <NotHere
            section=Section::Cash
            place=text::GAMES
            title=text::GAME_NOT_HERE
            help=text::NOT_HERE_HELP
            href="/games"
            go=text::GO_TO_GAMES
        />
    }
}

/// What an address shows when there is nothing there, with a way back.
#[component]
fn NotHere(
    section: Section,
    /// The title of the screen it leads back to.
    place: &'static str,
    title: &'static str,
    help: &'static str,
    href: &'static str,
    go: &'static str,
) -> impl IntoView {
    let replace = use_replace();
    view! {
        <Screen section title=place>
            <Empty title>{help}</Empty>
            <Actions>
                <Button on_click=move |_| replace(href)>{go}</Button>
            </Actions>
        </Screen>
    }
}

/// A closed or open cash game in a list, leading to it. The closed ones say who
/// won most.
#[component]
pub fn GameRow(game: CashGame, #[prop(into)] about: String) -> impl IntoView {
    let state = expect_context::<AppState>();
    let top = move || {
        let board = leaderboard(&state.data.read(), Scope::Event(EventRef::Cash(game.id)));
        let first = board.first()?;
        let net = format_signed(first.net, &state.currency());
        Some(format!("{} {net}", state.player_name(first.player)))
    };
    view! {
        <LinkRow href=format!("/cash/{}", game.id) end=top>
            <GameLine title=game_title(&game) about open=!game.closed />
        </LinkRow>
    }
}

/// The name of a game in a row, with a line about it and whether it is open.
#[component]
pub fn GameLine(title: String, about: String, open: bool) -> impl IntoView {
    view! {
        <span>
            <b>{title}</b>
            <small>{about} {open.then(|| view! { " " <span class="tag">{text::OPEN}</span> })}</small>
        </span>
    }
}

/// The games from the newest date. On the same date, the one created later
/// comes first.
pub fn newest_first(games: &[CashGame]) -> Vec<CashGame> {
    let mut games: Vec<CashGame> = games.iter().rev().cloned().collect();
    games.sort_by_key(|game| Reverse(game.date));
    games
}
