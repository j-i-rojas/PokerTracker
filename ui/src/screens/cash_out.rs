use std::cell::Cell;

use leptos::prelude::*;
use leptos_router::hooks::use_params_map;
use poker_core::{Action, CashGame, CashOutPreview, Cents, Id, RuleError, preview_cash_out};
use uuid::Uuid;

use super::{
    count::{ChipCounts, TypedChips},
    shared::{GameNotHere, go_back, with_game},
};
use crate::{
    components::{
        Actions, Button, Card, CardColor, Confirm, Row, RowColor, Screen, ScreenHandle, Section,
        SheetHandle,
    },
    state::AppState,
    text,
};

thread_local! {
    /// The player who just left, for the game that opens next.
    static JUST_LEFT: Cell<Option<Id>> = const { Cell::new(None) };
}

/// The player who left on the screen before this one, once.
pub fn take_just_left() -> Option<Id> {
    JUST_LEFT.take()
}

/// A player leaves an open game: their chips, and what the bank sends them.
#[component]
pub fn CashOut() -> impl IntoView {
    let params = use_params_map();
    let player = Memo::new(move |_| params.read().get("player")?.parse::<Id>().ok());
    with_game(move |game| {
        let player = player.get()?;
        let mut seats = game.read_untracked().seats.clone().into_iter();
        Some(if seats.any(|seat| seat.player == player) {
            view! { <Leaving game player /> }.into_any()
        } else {
            view! { <GameNotHere /> }.into_any()
        })
    })
}

#[component]
fn Leaving(game: Memo<CashGame>, player: Id) -> impl IntoView {
    let state = expect_context::<AppState>();
    let screen = ScreenHandle::new();
    // Made now, so that no second try can record it twice.
    let cash_out = Uuid::new_v4();
    let current = game.get_untracked();
    let id = current.id;
    let mut seats = current.seats.iter();
    let saved = seats.find(|seat| seat.player == player);
    let saved = saved.and_then(|seat| seat.count.as_deref());
    let chips = TypedChips::new(&current.chip_set, saved);
    let typed = chips.clone();
    let counts = Memo::new(move |_| typed.read());
    let preview = Memo::new(move |last: Option<&Result<CashOutPreview, RuleError>>| {
        let game = game.read();
        let mut all = game.seats.iter().flat_map(|seat| &seat.cash_outs);
        if let Some(last) = last
            && all.any(|other| other.id == cash_out)
        {
            // Saved, and this screen is about to go.
            return last.clone();
        }
        preview_cash_out(&game, player, &counts.get()?)
    });
    let name = Signal::derive(move || state.player_name(player));
    let bank = Signal::derive(move || state.player_name(game.read().bank));

    let action = move |counts| Action::CashOut {
        game: id,
        player,
        cash_out,
        counts,
    };
    let leave = move || {
        JUST_LEFT.set(Some(player));
        go_back(1);
    };
    let asking = RwSignal::new(false);
    let save = move |_| match (counts.get_untracked(), preview.get_untracked()) {
        // Maybe nobody counted yet.
        (Ok(_), Ok(preview)) if preview.value == 0 => asking.set(true),
        (Ok(counts), Ok(_)) => screen.save_then(action(counts), leave),
        (Err(error), _) | (_, Err(error)) => state.refuse(error),
    };
    let save_empty = move |sheet: SheetHandle| {
        if let Ok(counts) = counts.get_untracked() {
            sheet.save_then(action(counts), leave);
        }
    };
    let sheet = move || {
        asking.get().then(|| {
            view! {
                <NoChips
                    name
                    action=text::CASH_OUT
                    on_confirm=save_empty
                    on_close=move |()| asking.set(false)
                />
            }
        })
    };

    let figures = move || match preview.get() {
        Ok(preview) => view! { <Figures preview name bank /> }.into_any(),
        Err(error) => view! { <CannotLeave error /> }.into_any(),
    };
    view! {
        <Screen
            section=Section::Cash
            title=Signal::derive(move || text::cashes_out(&name.read()))
        >
            <ChipCounts chips />
            <div aria-live="polite">{figures}</div>
            <Actions>
                <Button on_click=save>{text::CASH_OUT}</Button>
            </Actions>
            {sheet}
        </Screen>
    }
}

/// How what the bank sends comes about.
#[component]
fn Figures(preview: CashOutPreview, name: Signal<String>, bank: Signal<String>) -> impl IntoView {
    let CashOutPreview {
        value,
        before,
        sent,
        to_send,
    } = preview;
    view! {
        <div class="card figures">
            <Figure label=text::CHIPS_COUNTED amount=value />
            {(before > 0)
                .then(|| view! { <Figure label=text::LEFT_WITH_BEFORE amount=before /> })}
            {(sent > 0).then(|| view! { <Figure label=text::SENT_BEFORE amount=sent /> })}
            <Sends from=bank to=name amount=to_send />
        </div>
    }
}

/// A line of a sum.
#[component]
pub fn Figure(#[prop(into)] label: Signal<String>, amount: Cents) -> impl IntoView {
    let state = expect_context::<AppState>();
    view! {
        <Row end=move || view! { <b>{state.money(amount)}</b> }>
            <span>{label}</span>
        </Row>
    }
}

/// The money that has to move. Below zero, it goes the other way.
#[component]
pub fn Sends(from: Signal<String>, to: Signal<String>, amount: Cents) -> impl IntoView {
    let state = expect_context::<AppState>();
    let line = move || match amount {
        0 => text::nothing_to_send(&to.read()),
        1.. => text::sends(&from.read(), &to.read()),
        _ => text::sends(&to.read(), &from.read()),
    };
    let end =
        move || (amount != 0).then(|| view! { <b>{state.money(amount.saturating_abs())}</b> });
    view! {
        <Row color=RowColor::Yellow end>
            <b>{line}</b>
        </Row>
    }
}

/// Says in the place of the figures why there are none.
#[component]
pub fn CannotLeave(error: RuleError) -> impl IntoView {
    let state = expect_context::<AppState>();
    let message = move || match &error {
        RuleError::BadCount => text::COUNT_UNREADABLE.into(),
        error => text::rule_message(error, &state.currency()),
    };
    view! {
        <Card color=CardColor::Pink pad=true>
            <b>{message}</b>
        </Card>
    }
}

/// Asks before someone leaves with nothing, since a forgotten count looks the same.
#[component]
pub fn NoChips(
    name: Signal<String>,
    action: &'static str,
    #[prop(into)] on_confirm: Callback<SheetHandle>,
    #[prop(into)] on_close: Callback<()>,
) -> impl IntoView {
    view! {
        <Confirm
            title=Signal::derive(move || text::leaves_with_nothing(&name.read()))
            action
            on_confirm
            on_close
        >
            {text::NO_CHIPS_HELP}
        </Confirm>
    }
}
