use leptos::prelude::*;
use leptos_router::hooks::use_navigate;
use poker_core::{
    Action, BuyIn, CashGame as Game, CashOut, Id, Payout, RuleError, Seat, bank_holds,
    cash_summary, chips_value, left_payouts,
};
use web_sys::ScrollLogicalPosition;

use super::{
    buy_in::BuyInSheet,
    cash_out::take_just_left,
    handover::{BankTransfers, UndoTransferSheet},
    payouts::{Payment, Payouts, UndoMarkSheet, cash_marking, settle_payments},
    players::AddPlayerSheet,
    shared::{game_title, tourney_line, with_game},
};
use crate::{
    clock,
    components::{
        Actions, Big, Button, ButtonKind, Card, ChipStack, Confirm, Empty, Row, Screen, Section,
        Sheet, SheetHandle, scroll_to,
    },
    state::AppState,
    text,
};

/// The game while it is open, and its payouts once it is closed.
#[component]
pub fn CashGame() -> impl IntoView {
    with_game(|game| {
        let closed = Memo::new(move |_| game.read().closed);
        move || {
            if closed.get() {
                view! { <Payouts game /> }.into_any()
            } else {
                view! { <OpenGame game /> }.into_any()
            }
        }
    })
}

#[derive(Clone, PartialEq)]
enum Open {
    AddPlayer,
    NewPlayer,
    Player(Id),
    BuyIn(Id),
    ClearCount { player: Id, then_buy_in: bool },
    DeleteBuyIn { player: Id, buy_in: BuyIn },
    UndoCashOut { player: Id, cash_out: Id },
    UndoMark(Payout),
    UndoTransfer(Id),
}

#[component]
fn OpenGame(game: Memo<Game>) -> impl IntoView {
    let state = expect_context::<AppState>();
    let navigate = use_navigate();
    let open = RwSignal::new(None::<Open>);
    let id = game.read_untracked().id;
    let summary = Memo::new(move |_| cash_summary(&game.read()));
    let payouts = Memo::new(move |_| left_payouts(&game.read()));
    settle_payments(payouts);
    let marking = cash_marking(state, game);
    let bank = Signal::derive(move || state.player_name(game.read().bank));
    // A bank in play leaves from its own sheet, where its chips are counted.
    let can_hand_over = Memo::new(move |_| {
        let game = game.read();
        let in_play = seat(&game, game.bank).is_some_and(Seat::in_play);
        !in_play && summary.read().in_bank > 0
    });

    let hand_over = navigate.clone();
    let edit = {
        let navigate = navigate.clone();
        move || {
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
        }
    };
    let player_ids = move || -> Vec<Id> {
        let game = game.read();
        game.seats.iter().map(|seat| seat.player).collect()
    };
    let row = move |player: Id| {
        let put_in = move || {
            let summary = summary.read();
            let row = summary.rows.iter().find(|row| row.player == player)?;
            let game = game.read();
            let seat = seat(&game, player)?;
            let out = (!seat.cash_outs.is_empty()).then(|| state.money(row.cashed_out));
            let count = seat.count.as_ref();
            let counted = count.map(|count| state.money(chips_value(&game.chip_set, count)));
            Some(text::put_in(
                seat.buy_ins.len(),
                &state.money(row.total_in),
                out.as_deref(),
                counted.as_deref(),
            ))
        };
        let left = Memo::new(move |_| {
            let summary = summary.read();
            let mut rows = summary.rows.iter();
            rows.any(|row| row.player == player && row.left)
        });
        let add_money = move |_| {
            let counted = seat(&game.read_untracked(), player).is_some_and(|s| s.count.is_some());
            open.set(Some(if counted {
                Open::ClearCount {
                    player,
                    then_buy_in: true,
                }
            } else {
                Open::BuyIn(player)
            }));
        };
        // Those who left buy in again from their sheet.
        let end = move || {
            (!left.get()).then(|| {
                let label = move || text::add_money_for(&state.player_name(player));
                view! {
                    <Button small=true label=Signal::derive(label) on_click=add_money>
                        {text::ADD_MONEY}
                    </Button>
                }
            })
        };
        let keeps = move || {
            let keeps = payouts
                .read()
                .bank_keeps
                .filter(|_| game.read().bank == player)?;
            Some(view! {
                <Row end=move || view! { <b>{state.money(keeps)}</b> }>
                    <b>{move || text::keeps(&bank.read())}</b>
                </Row>
            })
        };
        view! {
            <div class="entry" id=player.to_string()>
                <Row end>
                    <button
                        type="button"
                        class="open"
                        on:click=move |_| open.set(Some(Open::Player(player)))
                    >
                        <span>
                            <b>{move || state.player_name(player)}</b>
                            {move || {
                                left.get()
                                    .then(|| view! { " " <span class="tag">{text::LEFT}</span> })
                            }}
                            <small>{put_in}</small>
                        </span>
                    </button>
                </Row>
                <Payment
                    payouts
                    player
                    marking
                    bank
                    on_undo=move |row| open.set(Some(Open::UndoMark(row)))
                />
                {keeps}
            </div>
        }
    };

    if let Some(player) = take_just_left() {
        // What to send them comes next. Once it is on the page, and `Screen` has
        // scrolled to the top.
        request_animation_frame(move || {
            if let Some(element) = document().get_element_by_id(&player.to_string()) {
                scroll_to(&element, ScrollLogicalPosition::Center);
            }
        });
    }

    let close = move |()| open.set(None);
    let sheet = move || {
        Some(match open.get()? {
            Open::AddPlayer => view! {
                <SeatSheet
                    game
                    on_close=close
                    on_new=move |()| open.set(Some(Open::NewPlayer))
                />
            }
            .into_any(),
            Open::NewPlayer => {
                let seat = move |(player, sheet): (Id, SheetHandle)| {
                    sheet.save_then(Action::AddSeat { game: id, player }, || ());
                };
                view! { <AddPlayerSheet on_close=close on_added=seat /> }.into_any()
            }
            Open::Player(player) => view! { <PlayerSheet game player open /> }.into_any(),
            Open::BuyIn(player) => view! { <BuyInSheet game player on_close=close /> }.into_any(),
            Open::ClearCount {
                player,
                then_buy_in,
            } => view! { <ClearCountSheet game=id player then_buy_in open /> }.into_any(),
            Open::DeleteBuyIn { player, buy_in } => {
                view! { <DeleteBuyInSheet game=id player buy_in on_close=close /> }.into_any()
            }
            Open::UndoCashOut { player, cash_out } => {
                view! { <UndoCashOutSheet game player cash_out on_close=close /> }.into_any()
            }
            Open::UndoMark(row) => {
                view! { <UndoMarkSheet row marking on_close=close /> }.into_any()
            }
            Open::UndoTransfer(handover) => {
                view! { <UndoTransferSheet game handover on_close=close /> }.into_any()
            }
        })
    };

    view! {
        <Screen
            section=Section::Cash
            title=Signal::derive(move || game_title(&game.read()))
            subtitle=Signal::derive(move || {
                text::is_the_bank(&bank.read())
            })
            detail=tourney_line(state, game)
            corner=edit
        >
            <Card pad=true>
                <div class="figure">
                    <div>
                        <p>{text::IN_THE_BANK}</p>
                        <Big text=Signal::derive(move || state.money(bank_holds(&game.read()))) />
                    </div>
                    {move || view! { <ChipStack chips=game.read().chip_set.clone() /> }}
                </div>
                <Show when=move || can_hand_over.get()>
                    <div class="fields below">
                        <Button
                            kind=ButtonKind::Plain
                            on_click={
                                let navigate = hand_over.clone();
                                move |_| {
                                    navigate(&format!("/cash/{id}/hand-over"), Default::default());
                                }
                            }
                        >
                            {text::HAND_OVER_BANK}
                        </Button>
                    </div>
                </Show>
            </Card>
            <Show
                when=move || !game.read().seats.is_empty()
                fallback=|| {
                    view! { <Empty title=text::NOBODY_SEATED>{text::NOBODY_SEATED_HELP}</Empty> }
                }
            >
                <Card>
                    <For each=player_ids key=|id| *id children=row />
                </Card>
            </Show>
            <BankTransfers game on_undo=move |id| open.set(Some(Open::UndoTransfer(id))) />
            <Actions>
                <Button
                    kind=ButtonKind::Plain
                    on_click=move |_| open.set(Some(Open::AddPlayer))
                >
                    {text::ADD_PLAYER}
                </Button>
                <Button
                    on_click=move |_| navigate(&format!("/cash/{id}/count"), Default::default())
                >
                    {text::COUNT_CHIPS}
                </Button>
            </Actions>
            {sheet}
        </Screen>
    }
}

fn seat(game: &Game, player: Id) -> Option<&Seat> {
    game.seats.iter().find(|seat| seat.player == player)
}

/// Picks someone from the list who is not in the game yet.
#[component]
fn SeatSheet(
    game: Memo<Game>,
    #[prop(into)] on_close: Callback<()>,
    #[prop(into)] on_new: Callback<()>,
) -> impl IntoView {
    let state = expect_context::<AppState>();
    let id = game.read_untracked().id;
    let free: Vec<(Id, String)> = untrack(|| state.players_to_pick(&[]))
        .into_iter()
        .filter(|(player, _)| seat(&game.read_untracked(), *player).is_none())
        .collect();
    let list = move |sheet: SheetHandle| {
        if free.is_empty() {
            return view! { <p>{text::EVERYONE_SEATED}</p> }.into_any();
        }
        let row = move |(player, name)| {
            let add = move |_| sheet.save(Action::AddSeat { game: id, player });
            view! {
                <Row>
                    <button type="button" class="open" on:click=add>
                        <b>{name}</b>
                    </button>
                </Row>
            }
        };
        view! { <Card>{free.into_iter().map(row).collect_view()}</Card> }.into_any()
    };
    view! {
        <Sheet title=text::ADD_A_PLAYER on_close let:sheet>
            {list(sheet)}
            <Actions>
                <Button kind=ButtonKind::Plain on_click=move |_| on_new.run(())>
                    {text::NEW_PLAYER}
                </Button>
            </Actions>
        </Sheet>
    }
}

/// What a player has put in, and everything to do about them but adding money.
#[component]
fn PlayerSheet(game: Memo<Game>, player: Id, open: RwSignal<Option<Open>>) -> impl IntoView {
    let state = expect_context::<AppState>();
    let navigate = use_navigate();
    // As they were when the sheet opened: every change here closes it.
    let current = game.get_untracked();
    let seat = seat(&current, player)?.clone();
    let id = current.id;
    let counted = seat.count.is_some();
    let has_buy_ins = !seat.buy_ins.is_empty();
    let sent = seat.sent.last().copied().filter(|&sent| sent > 0);
    let is_bank = current.bank == player;
    let last = seat.cash_outs.last().cloned();
    let since = seat.buy_ins.len() - last.as_ref().map_or(0, |last| last.buy_ins);
    let left = last.filter(|_| !seat.in_play());
    let returned = left.is_none() && !seat.cash_outs.is_empty();
    // In the order they were made, the latest last.
    let cash_outs = seat.cash_outs.iter().map(|cash_out| {
        let value = chips_value(&current.chip_set, &cash_out.counts);
        let time = clock::time_of_day(cash_out.at_ms);
        view! { <p>{move || text::left_at(&time, &state.money(value))}</p> }
    });
    let has_earlier = seat.cash_outs.len() > 1;
    let cash_outs = cash_outs.collect_view();
    // For someone who left, the game's list says it all.
    let sent = sent.filter(|_| left.is_none());
    let row = move |buy_in: BuyIn| {
        let amount = move || state.money(buy_in.amount);
        let time = clock::time_of_day(buy_in.at_ms);
        let label = {
            let time = time.clone();
            Signal::derive(move || text::delete_amount_from(&amount(), &time))
        };
        let delete = move |_| {
            open.set(Some(Open::DeleteBuyIn {
                player,
                buy_in: buy_in.clone(),
            }));
        };
        let end = move || {
            (!counted).then(|| {
                view! {
                    <Button kind=ButtonKind::Plain small=true label on_click=delete.clone()>
                        {text::DELETE}
                    </Button>
                }
            })
        };
        view! {
            <Row end>
                <span>
                    <b>{amount}</b>
                    <small>{time}</small>
                </span>
            </Row>
        }
    };
    let list = has_buy_ins.then(|| {
        view! { <Card>{seat.buy_ins.into_iter().map(row).collect_view()}</Card> }
    });
    let leave = {
        let navigate = navigate.clone();
        move |_| {
            let path = if is_bank {
                format!("/cash/{id}/hand-over")
            } else {
                format!("/cash/{id}/cash-out/{player}")
            };
            navigate(&path, Default::default());
        }
    };
    let leave_help = if is_bank {
        text::BANK_CASH_OUT_HELP
    } else {
        text::CASH_OUT_HELP
    };
    let count = move |_| {
        // Back from there returns to the game, not to the overview.
        navigate(
            &format!("/cash/{id}/count/{player}?{}", super::count::FROM_GAME),
            Default::default(),
        );
    };
    let buttons = move |sheet: SheetHandle| {
        if !has_buy_ins && sent.is_some() {
            return view! {
                <p>{text::NO_MONEY_IN}</p>
                <p class="help">{text::rule_message(&RuleError::HasSentMoney, "")}</p>
            }
            .into_any();
        }
        if !has_buy_ins {
            return view! {
                <p>{text::NO_MONEY_IN}</p>
                <Actions>
                    <Button
                        kind=ButtonKind::Plain
                        on_click=move |_| sheet.save(Action::RemoveSeat { game: id, player })
                    >
                        {text::REMOVE_FROM_GAME}
                    </Button>
                </Actions>
            }
            .into_any();
        }
        if let Some(CashOut { id: cash_out, .. }) = left {
            // One made by a transfer goes with it.
            let mut handovers = current.handovers.iter().rev();
            let transfer = handovers.position(|other| other.id == cash_out);
            let own = transfer.is_none();
            let help = match transfer {
                Some(0) => Some(text::LEFT_WITH_TRANSFER),
                Some(_) => Some(text::LEFT_WITH_OLDER_TRANSFER),
                None => has_earlier.then_some(text::UNDO_EARLIER_CASH_OUT),
            };
            let undo = move |_| open.set(Some(Open::UndoCashOut { player, cash_out }));
            return view! {
                {help.map(|help| view! { <p class="help">{help}</p> })}
                <Actions>
                    {own
                        .then(|| {
                            view! {
                                <Button kind=ButtonKind::Plain on_click=undo>
                                    {text::UNDO_CASH_OUT}
                                </Button>
                            }
                        })}
                    <Button on_click=move |_| open.set(Some(Open::BuyIn(player)))>
                        {text::BUY_IN_AGAIN}
                    </Button>
                </Actions>
            }
            .into_any();
        }
        if !counted {
            return view! {
                <p class="help">{leave_help}</p>
                <Actions>
                    <Button on_click=leave>
                        {text::CASH_OUT}
                    </Button>
                </Actions>
            }
            .into_any();
        }
        let clear = move |_| {
            open.set(Some(Open::ClearCount {
                player,
                then_buy_in: false,
            }));
        };
        view! {
            <p class="help">{leave_help}</p>
            <Button on_click=leave>{text::CASH_OUT}</Button>
            <p class="help">{text::COUNTED_HELP}</p>
            <Actions>
                <Button kind=ButtonKind::Plain on_click=clear>
                    {text::CLEAR_COUNT}
                </Button>
                <Button kind=ButtonKind::Plain on_click=count>
                    {text::CHANGE_COUNT}
                </Button>
            </Actions>
        }
        .into_any()
    };
    Some(view! {
        <Sheet
            title=Signal::derive(move || state.player_name(player))
            on_close=move |()| open.set(None)
            let:sheet
        >
            {sent.map(|sent| view! { <p>{move || text::already_sent(&state.money(sent))}</p> })}
            {list}
            {cash_outs}
            {returned
                .then(|| {
                    let help = text::undo_after_return(since, counted, has_earlier);
                    view! { <p class="help">{help}</p> }
                })}
            {buttons(sheet)}
        </Sheet>
    })
}

/// The player is in the game again, as before they left.
#[component]
fn UndoCashOutSheet(
    game: Memo<Game>,
    player: Id,
    cash_out: Id,
    #[prop(into)] on_close: Callback<()>,
) -> impl IntoView {
    let state = expect_context::<AppState>();
    let id = game.read_untracked().id;
    let name = move || state.player_name(player);
    let help = move || {
        let game = game.read();
        let sent = seat(&game, player).and_then(|seat| seat.sent.last().copied());
        let sent = sent.filter(|&sent| sent > 0).map(|sent| state.money(sent));
        text::undo_cash_out_help(&name(), sent.as_deref())
    };
    let undo = move |sheet: SheetHandle| sheet.save(Action::UndoCashOut { game: id, cash_out });
    view! {
        <Confirm
            title=Signal::derive(move || text::undo_cash_out(&name()))
            action=text::UNDO_CASH_OUT
            on_confirm=undo
            on_close
        >
            {help}
        </Confirm>
    }
}

#[component]
fn ClearCountSheet(
    game: Id,
    player: Id,
    /// The reason to clear it is to add money.
    then_buy_in: bool,
    open: RwSignal<Option<Open>>,
) -> impl IntoView {
    let state = expect_context::<AppState>();
    let clear = move |sheet: SheetHandle| {
        let action = Action::SetCount {
            game,
            player,
            counts: None,
        };
        sheet.save_then(action, move || {
            open.set(then_buy_in.then_some(Open::BuyIn(player)));
        });
    };
    let title = move || {
        let name = state.player_name(player);
        if then_buy_in {
            text::already_counted(&name)
        } else {
            text::clear_count(&name)
        }
    };
    view! {
        <Confirm
            title=Signal::derive(title)
            action=text::CLEAR_COUNT
            on_confirm=clear
            on_close=move |()| open.set(None)
        >
            {if then_buy_in { text::CLEAR_COUNT_HELP } else { text::CLEAR_ONLY_HELP }}
        </Confirm>
    }
}

#[component]
fn DeleteBuyInSheet(
    game: Id,
    player: Id,
    buy_in: BuyIn,
    #[prop(into)] on_close: Callback<()>,
) -> impl IntoView {
    let state = expect_context::<AppState>();
    let amount = move || state.money(buy_in.amount);
    let time = clock::time_of_day(buy_in.at_ms);
    let delete = move |sheet: SheetHandle| {
        sheet.save(Action::DeleteBuyIn {
            game,
            buy_in: buy_in.id,
        });
    };
    view! {
        <Confirm
            title=Signal::derive(move || text::delete_buy_in(&amount(), &state.player_name(player)))
            action=text::DELETE_BUY_IN
            on_confirm=delete
            on_close
        >
            {move || text::delete_buy_in_help(&amount(), &time)}
        </Confirm>
    }
}
