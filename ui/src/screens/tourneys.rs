use leptos::prelude::*;
use leptos_router::hooks::use_navigate;
use poker_core::{Action, CashTourney, Scope, leaderboard};
use uuid::Uuid;

use super::board::leader;
use crate::{
    components::{Actions, Amount, Button, Empty, Screen, Section, Sheet, SheetHandle, TextInput},
    state::AppState,
    text,
};

/// Every cash tourney, the one created last first.
#[component]
pub fn Tourneys() -> impl IntoView {
    let state = expect_context::<AppState>();
    let creating = RwSignal::new(false);
    let list = move || {
        let tourneys = state.data.read().cash_tourneys.clone();
        if tourneys.is_empty() {
            return view! { <Empty title=text::NO_TOURNEYS>{text::NO_TOURNEYS_HELP}</Empty> }
                .into_any();
        }
        let card = |tourney| view! { <TourneyCard tourney /> };
        tourneys
            .into_iter()
            .rev()
            .map(card)
            .collect_view()
            .into_any()
    };
    let sheet = move || {
        creating
            .get()
            .then(|| view! { <NewTourney on_close=move |()| creating.set(false) /> })
    };
    view! {
        <Screen section=Section::Board title=text::TOURNEYS nav=true>
            {list}
            <Actions>
                <Button on_click=move |_| creating.set(true)>{text::NEW_TOURNEY}</Button>
            </Actions>
            {sheet}
        </Screen>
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

/// Asks for a name, and goes to the new tourney.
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
        <Sheet title=text::NEW_TOURNEY on_close on_submit=create let:_sheet>
            <TextInput label=text::NAME value=name focus=true />
            <Actions>
                <Button>{text::CREATE_TOURNEY}</Button>
            </Actions>
        </Sheet>
    }
}
