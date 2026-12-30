use leptos::prelude::*;
use poker_core::{
    Action, CashGame, Cents, CommandError, HandoverPreview, Id, RuleError, Seat, preview_handover,
    undo_handover_returns,
};
use uuid::Uuid;

use super::{
    cash_out::{CannotLeave, Figure, NoChips, Sends},
    count::{ChipCounts, TypedChips},
    players::AddPlayerSheet,
    shared::{go_back, with_game},
};
use crate::{
    components::{
        Actions, Button, ButtonKind, CONFIRM_DELAY, Card, Confirm, Row, Screen, ScreenHandle,
        Section, Select, SheetHandle, view_changed,
    },
    state::{AppState, SaveError},
    text,
};

/// The bank leaves an open game, and sends the money to a new one. Nothing is
/// recorded until the host says that it was sent.
#[component]
pub fn HandOver() -> impl IntoView {
    with_game(|game| view! { <Transfer game /> })
}

#[derive(Clone, Copy, PartialEq)]
enum Open {
    NewPlayer,
    NoChips,
}

#[component]
fn Transfer(game: Memo<CashGame>) -> impl IntoView {
    let state = expect_context::<AppState>();
    let screen = ScreenHandle::new();
    // Made now, so that no second try can record it twice.
    let handover = Uuid::new_v4();
    let current = game.get_untracked();
    let (id, from) = (current.id, current.bank);
    let mut seats = current.seats.iter();
    let seat = seats.find(|seat| seat.player == from);
    let in_play = seat.is_some_and(Seat::in_play);
    let chips = in_play.then(|| {
        let saved = seat.and_then(|seat| seat.count.as_deref());
        TypedChips::new(&current.chip_set, saved)
    });
    let typed = chips.clone();
    // `None` if there are none to count.
    let counts = Memo::new(move |_| typed.as_ref().map(TypedChips::read).transpose());
    let preview = Memo::new(move |last: Option<&Result<HandoverPreview, RuleError>>| {
        let game = game.read();
        if let Some(last) = last
            && game.handovers.iter().any(|other| other.id == handover)
        {
            // Saved, and this screen is about to go.
            return last.clone();
        }
        preview_handover(&game, counts.get()?.as_deref())
    });
    let new_bank = RwSignal::new(None::<Id>);
    let open = RwSignal::new(None::<Open>);
    // The amount that the host said was sent, the last time.
    let tried = RwSignal::new(None::<Cents>);

    // What `NoChips` asks about: with the amount that was in view before it opened.
    let asked = StoredValue::new(None::<Action>);

    let name = Signal::derive(move || state.player_name(from));
    let new_name = Signal::derive(move || match new_bank.get() {
        Some(id) => state.player_name(id),
        None => text::THE_NEW_BANK.into(),
    });
    let players = Signal::derive(move || {
        let mut players = state.players_to_pick(&[]);
        players.retain(|(id, _)| *id != from);
        players
    });

    // The amount may have changed with it, and must be read before it is confirmed.
    Effect::new(move |before: Option<()>| {
        game.track();
        state.error.track();
        if before.is_some() {
            view_changed();
        }
    });
    let changed = move || {
        let error = SaveError::Command(CommandError::Rule(RuleError::AmountChanged));
        let tried = tried.get()?;
        let is_new = preview.get().is_ok_and(|preview| preview.amount != tried);
        (is_new && *state.error.read() == Some(error))
            .then(|| view! { <p>{text::was_before(&state.money(tried))}</p> })
    };

    let action = move |to, counts, amount| Action::HandOverBank {
        game: id,
        handover,
        from,
        to,
        counts,
        amount,
    };
    // What to save, with the amount on the screen.
    let read = move || {
        let to = new_bank.get_untracked()?;
        let counts = match counts.get_untracked() {
            Ok(counts) => counts,
            Err(error) => return Some(Err(error)),
        };
        Some(preview.get_untracked().map(|preview| {
            tried.set(Some(preview.amount));
            let is_empty = counts
                .as_ref()
                .is_some_and(|counts| counts.iter().all(|count| *count == 0));
            (action(to, counts, preview.amount), is_empty)
        }))
    };
    let send = move |_| match read() {
        // Maybe nobody counted yet.
        Some(Ok((action, true))) => {
            asked.set_value(Some(action));
            open.set(Some(Open::NoChips));
        }
        Some(Ok((action, false))) => screen.save_then(action, || go_back(1)),
        Some(Err(error)) => state.refuse(error),
        // The button is off.
        None => {}
    };
    let close = move |()| open.set(None);
    // If the amount changed under the sheet, the screen shows it.
    let send_empty = move |_: SheetHandle| {
        close(());
        if let Some(action) = asked.get_value() {
            screen.save_then(action, || go_back(1));
        }
    };
    let sheet = move || {
        Some(match open.get()? {
            Open::NewPlayer => {
                let pick = move |(id, _)| new_bank.set(Some(id));
                view! { <AddPlayerSheet on_close=close on_added=pick /> }.into_any()
            }
            Open::NoChips => view! {
                <NoChips name action=text::MONEY_SENT on_confirm=send_empty on_close=close />
            }
            .into_any(),
        })
    };
    let holds = move || match preview.get() {
        Ok(HandoverPreview { held, kept, .. }) => view! {
            <div class="card figures">
                <Figure label=text::BANK_HOLDS amount=held />
                <Figure
                    label=Signal::derive(move || text::keeps(&name.read()))
                    amount=kept
                />
            </div>
        }
        .into_any(),
        Err(error) => view! { <CannotLeave error /> }.into_any(),
    };
    // Always in view, since the button says that this much was sent.
    let sends = move || {
        let amount = move || Some(preview.get().ok()?.amount);
        let card = move || {
            amount().map(|amount| {
                view! {
                    <div class="card figures">
                        <Sends from=name to=new_name amount />
                    </div>
                }
            })
        };
        view! {
            <div aria-live="polite">{card}</div>
            {changed}
        }
    };
    let no_chips =
        move || (!in_play).then(|| view! { <p class="help">{text::not_playing(&name.read())}</p> });
    let status = Signal::derive(move || {
        let status = match *new_bank.read() {
            Some(_) => text::MONEY_SENT_HELP,
            None => text::CHOOSE_NEW_BANK,
        };
        Some(status.to_string())
    });

    view! {
        <Screen
            section=Section::Cash
            title=text::HAND_OVER_BANK
            subtitle=Signal::derive(move || text::is_the_bank(&name.read()))
        >
            {chips
                .map(|chips| {
                    view! {
                        <h2>{move || text::chips_of(&name.read())}</h2>
                        <ChipCounts chips />
                    }
                })}
            {no_chips}
            <div aria-live="polite">{holds}</div>
            <Card pad=true>
                <div class="fields">
                    <Select
                        label=text::NEW_BANK
                        value=new_bank
                        options=players
                        none=text::CHOOSE_PLAYER
                    />
                    <Button
                        kind=ButtonKind::Plain
                        on_click=move |_| open.set(Some(Open::NewPlayer))
                    >
                        {text::NEW_PLAYER}
                    </Button>
                </div>
            </Card>
            <Actions status above=sends>
                <Button
                    disabled=Signal::derive(move || new_bank.read().is_none())
                    wait=CONFIRM_DELAY
                    on_click=send
                >
                    {text::MONEY_SENT}
                </Button>
            </Actions>
            {sheet}
        </Screen>
    }
}

/// Every time the bank was handed over, in order. The latest can be undone, if
/// `on_undo` is given.
#[component]
pub fn BankTransfers(
    game: Memo<CashGame>,
    #[prop(optional, into)] on_undo: Option<Callback<Id>>,
) -> impl IntoView {
    let state = expect_context::<AppState>();
    move || {
        let handovers = game.read().handovers.clone();
        let last = handovers.last()?.id;
        let row = move |handover: poker_core::Handover| {
            let id = handover.id;
            let names = move || {
                (
                    state.player_name(handover.from),
                    state.player_name(handover.to),
                )
            };
            let end = move || {
                let undo = on_undo.filter(|_| id == last).map(|on_undo| {
                    let label = move || {
                        let (from, to) = names();
                        text::undo_transfer(&from, &to)
                    };
                    view! {
                        <Button
                            kind=ButtonKind::Plain
                            small=true
                            label=Signal::derive(label)
                            on_click=move |_| on_undo.run(id)
                        >
                            {text::UNDO}
                        </Button>
                    }
                });
                view! {
                    <b>{state.money(handover.amount)}</b>
                    {undo}
                }
            };
            view! {
                <Row end>
                    <b>{move || {
                        let (from, to) = names();
                        text::transfer(&from, &to)
                    }}</b>
                </Row>
            }
        };
        Some(view! {
            <h2>{text::BANK_TRANSFERS}</h2>
            <Card>{handovers.into_iter().map(row).collect_view()}</Card>
        })
    }
}

/// Asks before the latest transfer is undone, with the money that has to go back.
#[component]
pub fn UndoTransferSheet(
    game: Memo<CashGame>,
    handover: Id,
    #[prop(into)] on_close: Callback<()>,
) -> impl IntoView {
    let state = expect_context::<AppState>();
    let current = game.get_untracked();
    let id = current.id;
    let mut handovers = current.handovers.into_iter();
    let undone = handovers.find(|other| other.id == handover)?;
    let from = Signal::derive(move || state.player_name(undone.from));
    let to = Signal::derive(move || state.player_name(undone.to));
    let returns = Memo::new(move |last: Option<&Cents>| {
        let game = game.read();
        match last {
            // Undone, and this sheet is about to close.
            Some(last) if !game.handovers.iter().any(|other| other.id == handover) => *last,
            _ => undo_handover_returns(&game).unwrap_or(0),
        }
    });
    Effect::new(move |before: Option<()>| {
        returns.track();
        if before.is_some() {
            view_changed();
        }
    });
    let undo = move |sheet: SheetHandle| {
        sheet.save(Action::UndoHandover {
            game: id,
            handover,
            returns: returns.get_untracked(),
        });
    };
    let details = move || {
        let amount = returns.get();
        let is_other = (amount != undone.amount)
            .then(|| view! { <p class="help">{text::COUNTS_WHAT_CAME_SINCE}</p> });
        view! {
            <div class="card figures">
                <Sends from=to to=from amount />
            </div>
            {is_other}
        }
    };
    let cashed_out = undone.cash_out.is_some();
    Some(view! {
        <Confirm
            title=Signal::derive(move || {
                format!("{}?", text::undo_transfer(&from.read(), &to.read()))
            })
            action=text::UNDO
            on_confirm=undo
            on_close
            details
        >
            {move || {
                text::undo_transfer_help(returns.get(), &from.read(), &to.read(), cashed_out)
            }}
        </Confirm>
    })
}
