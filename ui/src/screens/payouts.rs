use leptos::prelude::*;
use leptos_router::hooks::use_navigate;
use poker_core::{
    Action, CashGame, EventRef, Id, LeaderRow, PayoutList, Scope, cash_payouts, leaderboard,
};

use super::shared::{title_and_day, tourney_line};
use crate::{
    components::{
        Actions, Amount, Button, ButtonKind, Card, Confirm, Row, RowColor, Screen, Section,
        SheetHandle, TickRow,
    },
    state::{AppState, Tick},
    text,
};

/// A closed cash game: who gets what, and what each one earned.
#[component]
pub fn Payouts(game: Memo<CashGame>) -> impl IntoView {
    let state = expect_context::<AppState>();
    let navigate = use_navigate();
    let reopening = RwSignal::new(false);
    let id = game.read_untracked().id;
    let bank = Signal::derive(move || state.player_name(game.read().bank));
    let payouts = Memo::new(move |_| cash_payouts(&game.read()));
    let pay = move |(player, paid)| {
        let action = Action::SetPayoutPaid {
            game: id,
            player,
            paid,
        };
        let game = game.read_untracked();
        let name = untrack(|| state.player_name(player));
        let tick = Tick {
            of: (id, player),
            failed: text::payment_not_saved(&name, paid),
            event: title_and_day(game.name.as_deref(), game.date),
        };
        state.save_in_turn(action, tick);
    };
    let board =
        Memo::new(move |_| leaderboard(&state.data.read(), Scope::Event(EventRef::Cash(id))));
    let earnings = move || {
        let row = |row: LeaderRow| {
            view! {
                <Row end=move || view! { <Amount cents=row.net /> }>
                    <b>{state.player_name(row.player)}</b>
                </Row>
            }
        };
        board.get().into_iter().map(row).collect_view()
    };
    let edit = move || {
        let navigate = navigate.clone();
        view! {
            <Button
                kind=ButtonKind::Plain
                small=true
                on_click=move |_| navigate(&format!("/cash/{id}/edit"), Default::default())
            >
                {text::EDIT}
            </Button>
        }
    };
    let reopen = move |sheet: SheetHandle| sheet.save(Action::ReopenCashGame { game: id });
    let sheet = move || {
        reopening.get().then(|| {
            view! {
                <Confirm
                    title=text::REOPEN_TITLE
                    action=text::REOPEN_GAME
                    on_confirm=reopen
                    on_close=move |()| reopening.set(false)
                >
                    {text::REOPEN_HELP}
                </Confirm>
            }
        })
    };

    view! {
        <Screen
            section=Section::Cash
            title=Signal::derive(move || text::pays_out(&bank.read()))
            subtitle=Signal::derive(move || {
                let game = game.read();
                title_and_day(game.name.as_deref(), game.date)
            })
            detail=tourney_line(state, game)
            corner=edit
        >
            <PayoutView payouts bank on_paid=pay />
            <h2>{text::EARNINGS_TONIGHT}</h2>
            <Card>{earnings}</Card>
            <Actions>
                <Button
                    kind=ButtonKind::Plain
                    on_click=move |_| reopening.set(true)
                >
                    {text::REOPEN_GAME}
                </Button>
            </Actions>
            {sheet}
        </Screen>
    }
}

/// Who the bank sends money to, with a tick for each one sent, and what it
/// keeps. For any kind of game.
#[component]
pub fn PayoutView(
    #[prop(into)] payouts: Signal<PayoutList>,
    /// The name of the bank.
    #[prop(into)]
    bank: Signal<String>,
    /// Someone was ticked as paid, or no longer.
    #[prop(into)]
    on_paid: Callback<(Id, bool)>,
) -> impl IntoView {
    let state = expect_context::<AppState>();
    let progress = move || {
        let payouts = payouts.read();
        if payouts.rows.is_empty() {
            return text::NOBODY_TO_PAY.into();
        }
        text::sent(&state.money(payouts.sent), &state.money(payouts.to_send))
    };
    let players = move || -> Vec<Id> { payouts.read().rows.iter().map(|row| row.player).collect() };
    let row = move |player: Id| {
        let row = Memo::new(move |_| {
            let payouts = payouts.read();
            payouts
                .rows
                .iter()
                .find(|row| row.player == player)
                .cloned()
        });
        let amount = move || {
            row.get()
                .map(|row| view! { <b>{state.money(row.amount)}</b> })
        };
        view! {
            <TickRow
                checked=Signal::derive(move || row.get().is_some_and(|row| row.paid))
                on_toggle=move |paid| on_paid.run((player, paid))
                end=amount
            >
                {move || state.player_name(player)}
            </TickRow>
        }
    };
    let kept = move || {
        let kept = payouts.read().bank_keeps?;
        Some(view! {
            <Row color=RowColor::Yellow end=move || view! { <b>{state.money(kept)}</b> }>
                <b>{move || text::keeps(&bank.read())}</b>
            </Row>
        })
    };
    view! {
        <p class="progress" aria-live="polite">
            {progress}
        </p>
        <Card>
            <For each=players key=|player| *player children=row />
            {kept}
        </Card>
    }
}
