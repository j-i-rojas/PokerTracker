use leptos::prelude::*;
use leptos_router::hooks::use_navigate;
use poker_core::{
    Action, CashGame, Correction, EventRef, Id, LeaderRow, Payout, PayoutList, Scope, cash_payouts,
    leaderboard,
};

use super::{
    handover::BankTransfers,
    shared::{title_and_day, tourney_line},
};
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
    let marking = cash_marking(state, game);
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
            <PayoutView payouts bank marking />
            <BankTransfers game />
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

/// How payments are marked as sent, in any kind of game.
#[derive(Clone, Copy)]
pub struct Marking {
    /// Someone was ticked as paid, or no longer.
    pub tick: Callback<(Payout, bool)>,
    /// The action that takes back the latest mark.
    pub undo: Callback<Payout, Action>,
}

/// The one of a cash game, open or closed.
pub fn cash_marking(state: AppState, game: Memo<CashGame>) -> Marking {
    let id = game.read_untracked().id;
    let undo = move |row: Payout| Action::UnmarkPayout {
        game: id,
        player: row.player,
        marks: row.marks,
    };
    let tick = move |(row, paid): (Payout, bool)| {
        let player = row.player;
        let game = game.read_untracked();
        let name = untrack(|| state.player_name(player));
        let tick = Tick {
            of: (id, player),
            failed: text::payment_not_saved(&name, paid),
            event: title_and_day(game.name.as_deref(), game.date),
        };
        let action = if paid {
            Action::MarkPayoutPaid { game: id, player }
        } else {
            undo(row)
        };
        state.save_in_turn(action, tick);
    };
    Marking {
        tick: Callback::new(tick),
        undo: Callback::new(undo),
    }
}

/// Ignores presses for a moment when the payments change their number or height.
/// Plain ticks don't.
pub fn settle_payments(payouts: Memo<PayoutList>) {
    let state = expect_context::<AppState>();
    let shape = Memo::new(move |_| -> Vec<(Id, bool, Option<String>)> {
        let payouts = payouts.read();
        let rows = payouts.rows.iter();
        rows.map(|row| {
            let note = text::payment_note(row, &state.currency());
            (row.player, offers_undo(row), note)
        })
        .collect()
    });
    Effect::new(move |before: Option<()>| {
        shape.track();
        if before.is_some() {
            view_changed();
        }
    });
}

/// A ticked row is unticked instead.
fn offers_undo(row: &Payout) -> bool {
    !row.paid && row.can_undo
}

#[derive(Clone, Copy, PartialEq)]
enum Line {
    /// The player kept it as the bank, so there is nothing to tick.
    Kept,
    /// Nor before the player is counted.
    Waiting,
    Tick,
}

/// What the bank sends `player`, with a tick, if there is anything. For a payout
/// that changed after money was sent it says what to do, and ticking says that this
/// was done.
#[component]
pub fn Payment(
    payouts: Memo<PayoutList>,
    player: Id,
    marking: Marking,
    /// Asks before undoing the latest mark of this payout.
    #[prop(into)]
    on_undo: Callback<Payout>,
    /// The name of the bank, in an open game. The line then says who sends money to
    /// whom. There, unticking can leave an older amount ticked, or nothing to tick,
    /// so it is asked first.
    #[prop(optional, into)]
    bank: Option<Signal<String>>,
) -> impl IntoView {
    let state = expect_context::<AppState>();
    let name = move || state.player_name(player);
    let row = Memo::new(move |_| {
        let payouts = payouts.read();
        let mut rows = payouts.rows.iter();
        rows.find(|row| row.player == player).cloned()
    });
    let line = Memo::new(move |_| {
        let row = row.read();
        let row = row.as_ref()?;
        let kept = row.paid && row.kept > 0 && row.sent == row.kept;
        Some(match row.correction {
            Some(Correction::WhenCounted) => Line::Waiting,
            _ if kept => Line::Kept,
            _ => Line::Tick,
        })
    });
    // Who, and how much.
    let says = move || {
        let row = row.get()?;
        Some(match bank {
            Some(bank) => text::payment(&row, &name(), &bank.read()),
            None => (name(), row.amount),
        })
    };
    let amount = move || says().map(|(_, amount)| view! { <b>{state.money(amount)}</b> });
    let note = move || {
        let note = text::payment_note(row.read().as_ref()?, &state.currency());
        note.map(|note| view! { <small>{note}</small> })
    };
    let toggle = move |paid: bool| match row.get_untracked() {
        Some(row) if !paid && bank.is_some() => on_undo.run(row),
        Some(row) => marking.tick.run((row, paid)),
        None => (),
    };
    let undo = move || {
        let row = row.get().filter(offers_undo)?;
        let label = text::undo_sent(&row, &state.currency());
        Some(view! {
            // Under the text of the row, which has no tick while it waits.
            <div class="undo" class:no-tick=move || line.get() == Some(Line::Waiting)>
                <Button
                    kind=ButtonKind::Plain
                    small=true
                    on_click=move |_| on_undo.run(row.clone())
                >
                    {label}
                </Button>
            </div>
        })
    };
    move || {
        Some(match line.get()? {
            Line::Kept if bank.is_some() => view! {
                <Row end=amount>
                    <b>{text::KEPT}</b>
                </Row>
            }
            .into_any(),
            Line::Kept => view! {
                <Row end=amount>
                    <span>
                        <b>{name}</b>
                        <small>{text::KEPT}</small>
                    </span>
                </Row>
            }
            .into_any(),
            Line::Waiting => view! {
                <Row end=amount>
                    <span>
                        <b>{move || says().map(|(who, _)| who)}</b>
                        {note}
                    </span>
                </Row>
                {undo}
            }
            .into_any(),
            Line::Tick => view! {
                <TickRow
                    checked=Signal::derive(move || row.read().as_ref().is_some_and(|row| row.paid))
                    on_toggle=toggle
                    end=amount
                    note
                >
                    {move || says().map(|(who, _)| who)}
                </TickRow>
                {undo}
            }
            .into_any(),
        })
    }
}

/// Asks before the latest mark of money sent is taken back.
#[component]
pub fn UndoMarkSheet(
    row: Payout,
    marking: Marking,
    #[prop(into)] on_close: Callback<()>,
) -> impl IntoView {
    let state = expect_context::<AppState>();
    let player = row.player;
    let name = move || state.player_name(player);
    let help = {
        let row = row.clone();
        move || text::undo_sent_help(&row, &name(), &state.currency())
    };
    let title = {
        let row = row.clone();
        Signal::derive(move || text::undo_sent_title(&row, &name(), &state.currency()))
    };
    let undo = move |sheet: SheetHandle| sheet.save(marking.undo.run(row.clone()));
    view! {
        <Confirm
            title
            action=text::UNDO
            on_confirm=undo
            on_close
        >
            {help}
        </Confirm>
    }
}

/// Who the bank sends money to, with a tick for each one sent, and what it
/// keeps. For any kind of closed game.
#[component]
pub fn PayoutView(
    payouts: Memo<PayoutList>,
    /// The name of the bank.
    #[prop(into)]
    bank: Signal<String>,
    marking: Marking,
) -> impl IntoView {
    let state = expect_context::<AppState>();
    let undoing = RwSignal::new(None::<Payout>);
    settle_payments(payouts);
    let progress = move || {
        let payouts = payouts.read();
        // Those who gave everything back are still listed, and so are earlier banks.
        if payouts
            .rows
            .iter()
            .all(|row| row.amount == row.kept && row.sent == row.kept)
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
        view! {
            <div class="entry">
                <Payment payouts player marking on_undo=move |row| undoing.set(Some(row)) />
            </div>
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
        let row = undoing.get()?;
        Some(view! { <UndoMarkSheet row marking on_close=move |()| undoing.set(None) /> })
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
