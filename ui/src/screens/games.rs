use std::cmp::Reverse;

use leptos::prelude::*;
use leptos_router::hooks::use_navigate;
use poker_core::{AppData, CashGame, EventRef, Scope, cash_summary, format_signed, leaderboard};

use super::shared::game_title;
use crate::{
    clock,
    components::{
        Actions, Big, Button, Card, ChipStack, DOUBLE_TAP, Empty, LinkRow, Screen, Section,
    },
    state::AppState,
    text,
};

/// The open games and the closed ones, each from the newest date. On the same
/// date, the one created later comes first.
fn in_order(data: &AppData) -> (Vec<CashGame>, Vec<CashGame>) {
    let mut games: Vec<CashGame> = data.cash_games.iter().rev().cloned().collect();
    games.sort_by_key(|game| Reverse(game.date));
    games.into_iter().partition(|game| !game.closed)
}

#[component]
pub fn Games() -> impl IntoView {
    let state = expect_context::<AppState>();
    let navigate = use_navigate();
    let list = move || {
        let (open, closed) = in_order(&state.data.read());
        if open.is_empty() && closed.is_empty() {
            return view! { <Empty title=text::NO_GAMES>{text::NO_GAMES_HELP}</Empty> }.into_any();
        }
        let closed = (!closed.is_empty()).then(|| {
            let rows = closed.into_iter().map(|game| view! { <ClosedGame game /> });
            view! { <Card>{rows.collect_view()}</Card> }
        });
        let open = open.into_iter().map(|game| view! { <OpenGame game /> });
        view! {
            {open.collect_view()}
            {closed}
        }
        .into_any()
    };
    view! {
        <Screen section=Section::Cash title=text::GAMES nav=true>
            {list}
            <Actions>
                <Button
                    wait=DOUBLE_TAP
                    on_click=move |_| navigate("/games/new", Default::default())
                >
                    {text::NEW_GAME}
                </Button>
            </Actions>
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

#[component]
fn ClosedGame(game: CashGame) -> impl IntoView {
    let state = expect_context::<AppState>();
    let about = match game.name {
        Some(_) => text::cash_game_on(&clock::day(game.date)),
        None => text::CASH_GAME.into(),
    };
    let top = move || {
        let board = leaderboard(&state.data.read(), Scope::Event(EventRef::Cash(game.id)));
        let first = board.first()?;
        let net = format_signed(first.net, &state.currency());
        Some(format!("{} {net}", state.player_name(first.player)))
    };
    view! {
        <LinkRow href=format!("/cash/{}", game.id) end=top>
            <span>
                <b>{game_title(&game)}</b>
                <small>{about}</small>
            </span>
        </LinkRow>
    }
}

#[cfg(test)]
mod tests {
    use poker_core::Id;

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
            closed,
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
            ..AppData::default()
        };
        let ids = |games: Vec<CashGame>| -> Vec<u128> {
            games.iter().map(|game| game.id.as_u128()).collect()
        };
        let (open, closed) = in_order(&data);
        assert_eq!(ids(open), [6, 2]);
        assert_eq!(ids(closed), [5, 3, 1, 4]);
    }
}
