use leptos::prelude::*;
use leptos_router::hooks::use_navigate;
use poker_core::{
    Action, CashGame, EventRef, Id, LeaderRow, Payout, PayoutList, Scope, cash_payouts, leaderboard,
};

use super::shared::{title_and_day, tourney_line};
use crate::{
    components::{
        Actions, Amount, Button, ButtonKind, Card, Confirm, Row, RowColor, Screen, Section,
        SheetHandle, TickRow, view_changed,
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
    let mark = move |(row, paid): (Payout, bool)| {
        let player = row.player;
        if paid {
            return Action::MarkPayoutPaid { game: id, player };
        }
        Action::UnmarkPayout {
            game: id,
            player,
            marks: row.marks,
        }
    };
    let pay = move |(row, paid): (Payout, bool)| {
        let player = row.player;
        let game = game.read_untracked();
        let name = untrack(|| state.player_name(player));
        let tick = Tick {
            of: (id, player),
            failed: text::payment_not_saved(&name, paid),
            event: title_and_day(game.name.as_deref(), game.date),
        };
        state.save_in_turn(mark((row, paid)), tick);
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
            <PayoutView payouts bank on_paid=pay mark />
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
///
/// A payout that changed after money was sent says what to do about it. Ticking
/// it says that this was done, so that is asked first.
#[component]
pub fn PayoutView(
    #[prop(into)] payouts: Signal<PayoutList>,
    /// The name of the bank.
    #[prop(into)]
    bank: Signal<String>,
    /// Someone was ticked as paid, or no longer.
    #[prop(into)]
    on_paid: Callback<(Payout, bool)>,
    /// The action that marks someone as paid, or no longer.
    #[prop(into)]
    mark: Callback<(Payout, bool), Action>,
) -> impl IntoView {
    let state = expect_context::<AppState>();
    let settling = RwSignal::new(None::<Payout>);
    // Which lines there are and how high. Plain ticks don't change it.
    let shape = Memo::new(move |_| -> Vec<(Id, bool)> {
        let payouts = payouts.read();
        let rows = payouts.rows.iter();
        rows.map(|row| (row.player, row.correction.is_some()))
            .collect()
    });
    Effect::new(move |before: Option<()>| {
        let _ = shape.read();
        if before.is_some() {
            view_changed();
        }
    });
    let progress = move || {
        let payouts = payouts.read();
        // Those who gave everything back are still listed.
        if payouts
            .rows
            .iter()
            .all(|row| row.amount == 0 && row.sent == 0)
        {
            return text::NOBODY_TO_PAY.into();
        }
        let (sent, to_send) = (state.money(payouts.sent), state.money(payouts.to_send));
        if payouts.rows.iter().all(|row| row.correction.is_none()) {
            return text::sent(&sent, &to_send);
        }
        let still_to_send = state.money(payouts.still_to_send);
        let to_get_back = state.money(payouts.to_get_back);
        text::sent_with_corrections(&sent, &to_send, &still_to_send, &to_get_back)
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
        let note = move || {
            let row = row.get()?;
            let correction = row.correction?;
            let note = text::correction(correction, row.sent, &state.currency());
            Some(view! { <small>{note}</small> })
        };
        let toggle = move |paid| match row.get_untracked() {
            Some(row) if row.correction.is_some() => settling.set(Some(row)),
            Some(row) => on_paid.run((row, paid)),
            None => (),
        };
        view! {
            <TickRow
                checked=Signal::derive(move || row.get().is_some_and(|row| row.paid))
                on_toggle=toggle
                end=amount
                note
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
    let sheet = move || {
        let row = settling.get()?;
        let player = row.player;
        let correction = row.correction?;
        let settled = row.clone();
        let settle = move |sheet: SheetHandle| sheet.save(mark.run((settled.clone(), true)));
        Some(view! {
            <Confirm
                title=Signal::derive(move || text::settle_title(&state.player_name(player)))
                action=text::SETTLE
                on_confirm=settle
                on_close=move |()| settling.set(None)
            >
                {move || {
                    text::settle_help(correction, row.amount, &state.currency())
                }}
            </Confirm>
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
        {sheet}
    }
}
