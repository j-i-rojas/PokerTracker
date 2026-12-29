//! What several screens have in common.

use std::cmp::Reverse;

use chrono::NaiveDate;
use leptos::prelude::*;
use leptos_router::{NavigateOptions, hooks::use_navigate, hooks::use_params_map};
use poker_core::{
    AppData, CashGame, CashTourney, Elimination, EventRef, Id, Player, Scope, format_signed,
    leaderboard,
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

/// The page of a game, a tourney or a player, in the context of what it shows.
#[derive(Clone, Copy)]
pub struct ItemPage {
    leaving: StoredValue<bool>,
}

impl ItemPage {
    /// Goes back `screens` after deleting what the page is about. Until it is
    /// gone, the page keeps what it showed.
    pub fn leave(self, screens: i32) {
        self.leaving.set_value(true);
        go_back(screens);
    }
}

/// Shows what `find` gets for the ID in the address, or `missing` if there is
/// none, also when it is deleted while the page is showing.
fn with_id<T, V, M>(
    find: fn(&AppData, Id) -> Option<T>,
    show: impl Fn(Memo<T>) -> V + Clone + Send + 'static,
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
    let page = ItemPage {
        leaving: StoredValue::new(false),
    };
    provide_context(page);
    move || {
        let id = id.get();
        let find = move |data: &AppData| find(data, id?);
        let Some(first) = find(&state.data.read_untracked()) else {
            return missing().into_any();
        };
        let item = Memo::new(move |last: Option<&T>| {
            find(&state.data.read()).unwrap_or_else(|| last.unwrap_or(&first).clone())
        });
        let is_gone = RwSignal::new(false);
        Effect::new(move || {
            if find(&state.data.read()).is_none() {
                // First whoever deleted it may leave, which needs its sheet.
                // By then the page may be gone.
                request_animation_frame(move || {
                    if page.leaving.try_get_value() == Some(false) {
                        is_gone.try_set(true);
                    }
                });
            }
        });
        let show = show.clone();
        (move || {
            if is_gone.get() {
                missing().into_any()
            } else {
                show(item).into_any()
            }
        })
        .into_any()
    }
}

/// `with_id` for a cash game.
pub fn with_game<V: IntoView + 'static>(
    show: impl Fn(Memo<CashGame>) -> V + Clone + Send + 'static,
) -> impl IntoView {
    let find = |data: &AppData, id| {
        let mut all = data.cash_games.iter();
        all.find(|game| game.id == id).cloned()
    };
    with_id(find, show, || view! { <GameNotHere /> })
}

/// `with_id` for an elimination tourney.
pub fn with_elimination<V: IntoView + 'static>(
    show: impl Fn(Memo<Elimination>) -> V + Clone + Send + 'static,
) -> impl IntoView {
    let find = |data: &AppData, id| {
        let mut all = data.eliminations.iter();
        all.find(|event| event.id == id).cloned()
    };
    let missing = || {
        view! {
            <NotHere
                section=Section::Elimination
                place=text::ELIMINATION_TOURNEY
                title=text::TOURNEY_NOT_HERE
                help=text::NOT_HERE_HELP
                href="/games"
                go=text::GO_TO_GAMES
            />
        }
    };
    with_id(find, show, missing)
}

/// `with_id` for a player.
pub fn with_player<V: IntoView + 'static>(
    show: impl Fn(Memo<Player>) -> V + Clone + Send + 'static,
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
    show: impl Fn(Memo<CashTourney>) -> V + Clone + Send + 'static,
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
    /// The title: the screen it leads back to, or what was looked for.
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
