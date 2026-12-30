use std::cmp::Reverse;

use chrono::NaiveDate;
use leptos::prelude::*;
use leptos_router::hooks::use_navigate;
use poker_core::{AppData, CashGame, Elimination, Stage, cash_summary};

use super::{
    elimination_list::{ClosedElimination, KindSheet, OpenElimination, progress},
    shared::{GameRow, game_title},
};
use crate::{
    clock,
    components::{Actions, Big, Button, Card, ChipStack, Empty, Screen, Section},
    state::AppState,
    text,
};

#[derive(Clone)]
enum Game {
    Cash(CashGame),
    Elimination(Elimination),
}

impl Game {
    fn date(&self) -> NaiveDate {
        match self {
            Self::Cash(game) => game.date,
            Self::Elimination(event) => event.date,
        }
    }

    fn is_open(&self) -> bool {
        match self {
            Self::Cash(game) => !game.closed,
            Self::Elimination(event) => event.stage != Stage::Closed,
        }
    }
}

/// The open games and the closed ones, each from the newest date. On the same
/// date cash games come before eliminations, and in each the one created later
/// comes first, as in the history of a player.
fn in_order(data: &AppData) -> (Vec<Game>, Vec<Game>) {
    let cash = data.cash_games.iter().rev().cloned().map(Game::Cash);
    let eliminations = data.eliminations.iter().rev().cloned();
    let mut games: Vec<Game> = cash.chain(eliminations.map(Game::Elimination)).collect();
    games.sort_by_key(|game| Reverse(game.date()));
    games.into_iter().partition(Game::is_open)
}

#[component]
pub fn Games() -> impl IntoView {
    let state = expect_context::<AppState>();
    let navigate = use_navigate();
    let choosing = RwSignal::new(false);
    let list = move || {
        let (open, closed) = in_order(&state.data.read());
        if open.is_empty() && closed.is_empty() {
            return view! { <Empty title=text::NO_GAMES>{text::NO_GAMES_HELP}</Empty> }.into_any();
        }
        let open = open.into_iter().map(|game| match game {
            Game::Cash(game) => view! { <OpenGame game /> }.into_any(),
            Game::Elimination(event) => {
                let about = text::elimination_that_is(&progress(state, &event));
                view! { <OpenElimination event about /> }.into_any()
            }
        });
        let closed = (!closed.is_empty()).then(|| {
            let row = |game| match game {
                Game::Cash(game) => {
                    let about = match game.name {
                        Some(_) => text::cash_game_on(&clock::day(game.date)),
                        None => text::CASH_GAME.into(),
                    };
                    view! { <GameRow game about /> }.into_any()
                }
                Game::Elimination(event) => {
                    let about = text::elimination_on(&clock::day(event.date));
                    view! { <ClosedElimination event about /> }.into_any()
                }
            };
            let rows = closed.into_iter().map(row);
            view! { <Card>{rows.collect_view()}</Card> }
        });
        view! {
            {open.collect_view()}
            {closed}
        }
        .into_any()
    };
    let sheet = move || {
        let navigate = navigate.clone();
        choosing.get().then(|| {
            view! {
                <KindSheet
                    title=text::NEW_GAME
                    cash=text::CASH_GAME
                    on_cash=move |()| navigate("/games/new", Default::default())
                    on_close=move |()| choosing.set(false)
                />
            }
        })
    };
    view! {
        <Screen section=Section::Cash title=text::GAMES main_place=true>
            {list}
            <Actions>
                <Button on_click=move |_| choosing.set(true)>{text::NEW_GAME}</Button>
            </Actions>
            {sheet}
        </Screen>
    }
}

#[component]
fn OpenGame(game: CashGame) -> impl IntoView {
    let state = expect_context::<AppState>();
    let in_bank = cash_summary(&game).in_bank;
    view! {
        <a class="card pad yellow" href=format!("/cash/{}", game.id)>
            <span class="figure">
                <span>
                    <b>{game_title(&game)}</b>
                    <span class="sub">{text::players_open(game.seats.len())}</span>
                    <Big text=Signal::derive(move || state.money(in_bank)) />
                </span>
                <ChipStack chips=game.chip_set />
            </span>
        </a>
    }
}

#[cfg(test)]
mod tests {
    use poker_core::{Id, Timer};

    use super::*;

    #[test]
    fn games_are_listed_from_the_newest_open_ones_apart() {
        let game = |n, date: &str, closed| CashGame {
            id: Id::from_u128(n),
            date: date.parse().unwrap(),
            name: None,
            bank: Id::nil(),
            tourney: None,
            chip_set: vec![],
            usual_buy_in: 100,
            seats: vec![],
            handovers: vec![],
            closed,
        };
        let event = |n, date: &str, stage| Elimination {
            id: Id::from_u128(n),
            date: date.parse().unwrap(),
            name: String::new(),
            bank: Id::nil(),
            entrants: vec![],
            buy_in: 100,
            starting_chips: 1,
            levels: vec![],
            split: vec![],
            stage,
            timer: Timer {
                level: 0,
                elapsed_ms: 0,
                running_since: None,
            },
            knocked_out: vec![],
        };
        let data = AppData {
            cash_games: vec![
                game(1, "2026-12-25", true),
                game(2, "2026-12-26", false),
                game(3, "2026-12-26", true),
                game(4, "2025-01-01", true),
                game(5, "2026-12-26", true),
                game(6, "2026-12-27", false),
            ],
            eliminations: vec![
                event(7, "2026-12-26", Stage::Closed),
                event(8, "2026-12-26", Stage::Setup),
                event(9, "2026-12-28", Stage::Running),
            ],
            ..AppData::default()
        };
        let id = |game: &Game| match game {
            Game::Cash(game) => game.id.as_u128(),
            Game::Elimination(event) => event.id.as_u128(),
        };
        let ids = |games: Vec<Game>| -> Vec<u128> { games.iter().map(id).collect() };
        let (open, closed) = in_order(&data);
        assert_eq!(ids(open), [9, 6, 2, 8]);
        assert_eq!(ids(closed), [5, 3, 7, 1, 4]);
    }
}
