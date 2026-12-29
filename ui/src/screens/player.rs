use leptos::prelude::*;
use poker_core::{
    EventRef, HistoryRow, Player as Person, PlayerHistory, format_signed, player_history,
};

use super::{
    elimination_list::results_path,
    shared::{day_below, title, title_and_day, with_player},
};
use crate::{
    components::{Amount, Big, Card, Empty, LinkRow, Row, Screen, Section},
    state::AppState,
    text,
};

/// What one player earned, in all and on each night.
#[component]
pub fn Player() -> impl IntoView {
    with_player(|player| view! { <Page player /> })
}

#[component]
fn Page(player: Memo<Person>) -> impl IntoView {
    let state = expect_context::<AppState>();
    let id = player.read_untracked().id;
    let history = Memo::new(move |_| player_history(&state.data.read(), id));
    let results = move || {
        let PlayerHistory {
            total_in,
            total_out,
            net,
            best,
            worst,
            games,
        } = history.get();
        // There are both once there is a game.
        let (Some(best), Some(worst)) = (best, worst) else {
            return view! { <Empty title=text::NO_RESULTS>{text::NO_NIGHTS_HELP}</Empty> }
                .into_any();
        };
        let total = move |label, amount| {
            view! { <Row end=move || view! { <b>{state.money(amount)}</b> }>{label}</Row> }
        };
        let played = games.len();
        view! {
            <Card pad=true>
                <p>{text::TOTAL_EARNINGS}</p>
                <Big text=Signal::derive(move || format_signed(net, &state.currency())) />
            </Card>
            <Card>
                <Row end=move || view! { <b>{played}</b> }>{text::GAMES_PLAYED}</Row>
                {total(text::TOTAL_IN, total_in)}
                {total(text::TOTAL_OUT, total_out)}
                <Night label=text::BEST_NIGHT night=best />
                <Night label=text::WORST_NIGHT night=worst />
            </Card>
            <h2>{text::GAMES}</h2>
            <Card>{games.into_iter().map(|game| view! { <Game game /> }).collect_view()}</Card>
        }
        .into_any()
    };
    view! {
        <Screen
            section=Section::Board
            title=Signal::derive(move || player.read().name.clone())
            subtitle=text::ALL_TIME
            nav=true
        >
            {results}
        </Screen>
    }
}

/// The best or the worst one.
#[component]
fn Night(label: &'static str, night: HistoryRow) -> impl IntoView {
    view! {
        <Row end=move || view! { <Amount cents=night.net /> }>
            <span>
                {label} <small>{title_and_day(night.name.as_deref(), night.date)}</small>
            </span>
        </Row>
    }
}

#[component]
fn Game(game: HistoryRow) -> impl IntoView {
    let HistoryRow {
        event,
        date,
        name,
        net,
    } = game;
    let line = view! {
        <span>
            <b>{title(name.as_deref(), date)}</b>
            {day_below(name.as_deref(), date).map(|day| view! { <small>{day}</small> })}
        </span>
    };
    let end = move || view! { <Amount cents=net /> };
    match event {
        EventRef::Cash(id) => {
            view! { <LinkRow href=format!("/cash/{id}") end>{line}</LinkRow> }.into_any()
        }
        EventRef::Elimination(id) => {
            view! { <LinkRow href=results_path(id) end>{line}</LinkRow> }.into_any()
        }
    }
}
