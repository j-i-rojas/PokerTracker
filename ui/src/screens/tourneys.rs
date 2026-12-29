use std::cmp::Reverse;

use leptos::prelude::*;
use leptos_router::hooks::use_navigate;
use poker_core::{Action, CashTourney, Elimination, Scope, Stage, leaderboard};
use uuid::Uuid;

use super::{
    board::leader,
    elimination_list::{ClosedElimination, KindSheet, OpenElimination, progress},
};
use crate::{
    clock,
    components::{
        Actions, Amount, Button, Card, Empty, Screen, Section, Sheet, SheetHandle, TextInput,
    },
    state::AppState,
    text,
};

#[derive(Clone, Copy, PartialEq)]
enum Creating {
    /// Still to choose which kind.
    Any,
    Cash,
}

/// Every tourney: those of cash games, the one created last first, and then the
/// elimination ones.
#[component]
pub fn Tourneys() -> impl IntoView {
    let state = expect_context::<AppState>();
    let creating = RwSignal::new(None::<Creating>);
    let list = move || {
        let data = state.data.read();
        if data.cash_tourneys.is_empty() && data.eliminations.is_empty() {
            return view! { <Empty title=text::NO_TOURNEYS>{text::NO_TOURNEYS_HELP}</Empty> }
                .into_any();
        }
        let cash = (!data.cash_tourneys.is_empty()).then(|| {
            let card = |tourney| view! { <TourneyCard tourney /> };
            let tourneys = data.cash_tourneys.iter().rev().cloned();
            view! {
                <h2>{text::CASH_TOURNEYS}</h2>
                {tourneys.map(card).collect_view()}
            }
        });
        let eliminations = data.eliminations.clone();
        let eliminations =
            (!eliminations.is_empty()).then(|| view! { <Eliminations events=eliminations /> });
        view! {
            {cash}
            {eliminations}
        }
        .into_any()
    };
    let close = move |()| creating.set(None);
    let sheet = move || {
        Some(match creating.get()? {
            Creating::Any => view! {
                <KindSheet
                    title=text::NEW_TOURNEY
                    cash=text::CASH_TOURNEY
                    on_cash=move |()| creating.set(Some(Creating::Cash))
                    on_close=close
                />
            }
            .into_any(),
            Creating::Cash => view! { <NewTourney on_close=close /> }.into_any(),
        })
    };
    view! {
        <Screen section=Section::Board title=text::TOURNEYS main_place=true>
            {list}
            <Actions>
                <Button on_click=move |_| creating.set(Some(Creating::Any))>
                    {text::NEW_TOURNEY}
                </Button>
            </Actions>
            {sheet}
        </Screen>
    }
}

/// The open ones and then the closed ones, each from the newest date.
#[component]
fn Eliminations(events: Vec<Elimination>) -> impl IntoView {
    let state = expect_context::<AppState>();
    let mut events: Vec<Elimination> = events.into_iter().rev().collect();
    events.sort_by_key(|event| Reverse(event.date));
    let (closed, open_events): (Vec<_>, Vec<_>) = events
        .into_iter()
        .partition(|event| event.stage == Stage::Closed);
    let open_card = move |event: Elimination| {
        let day = clock::day(event.date);
        let about = text::day_and_progress(&day, &untrack(|| progress(state, &event)));
        view! { <OpenElimination event about /> }
    };
    let closed_row = |event: Elimination| {
        let about = clock::day(event.date);
        view! { <ClosedElimination event about /> }
    };
    view! {
        <h2>{text::ELIMINATION_TOURNEYS}</h2>
        {open_events.into_iter().map(open_card).collect_view()}
        {(!closed.is_empty())
            .then(|| view! { <Card>{closed.into_iter().map(closed_row).collect_view()}</Card> })}
    }
}

#[component]
fn TourneyCard(tourney: CashTourney) -> impl IntoView {
    let state = expect_context::<AppState>();
    let CashTourney { id, name } = tourney;
    let games = move || {
        let data = state.data.read();
        let games = data
            .cash_games
            .iter()
            .filter(|game| game.tourney == Some(id));
        text::games(games.count())
    };
    let first = move || {
        let board = leaderboard(&state.data.read(), Scope::CashTourney(id));
        let Some(row) = leader(&board) else {
            let nobody = if board.is_empty() {
                text::NO_RESULTS
            } else {
                text::NOBODY_AHEAD
            };
            return nobody.into_any();
        };
        view! {
            <span>{text::leads_with(&state.player_name(row.player))}</span>
            <Amount cents=row.net />
        }
        .into_any()
    };
    view! {
        <a class="card pad" href=format!("/tourneys/cash/{id}")>
            <b>{name}</b>
            <small>{games}</small>
            <span class="leader">{first}</span>
        </a>
    }
}

/// Asks for the name of a cash tourney, and goes to it.
#[component]
fn NewTourney(#[prop(into)] on_close: Callback<()>) -> impl IntoView {
    let navigate = use_navigate();
    // Made now, so that no second try can make a second tourney.
    let id = Uuid::new_v4();
    let name = RwSignal::new(String::new());
    let create = move |sheet: SheetHandle| {
        let navigate = navigate.clone();
        let action = Action::CreateCashTourney {
            id,
            name: name.get_untracked(),
        };
        sheet.save_then(action, move || {
            navigate(&format!("/tourneys/cash/{id}"), Default::default());
        });
    };
    view! {
        <Sheet title=text::NEW_CASH_TOURNEY on_close on_submit=create let:_sheet>
            <TextInput label=text::NAME value=name focus=true />
            <Actions>
                <Button>{text::CREATE_TOURNEY}</Button>
            </Actions>
        </Sheet>
    }
}
