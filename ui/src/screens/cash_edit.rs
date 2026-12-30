use leptos::prelude::*;
use poker_core::{
    Action, CashGame, Cents, ChipKind, RuleError, cash_summary, check_buy_in, check_chip_set,
};

use super::shared::{ItemPage, game_title, title_and_day, with_game};
use crate::{
    components::{
        Actions, Button, ButtonKind, Card, ChipDraft, ChipEditor, ChipIcon, Confirm, DateInput,
        MoneyInput, Row, Screen, ScreenHandle, Section, Select, Sheet, SheetHandle, TextInput,
        read_chips,
    },
    state::AppState,
    text,
};

#[derive(Clone, Copy, PartialEq)]
enum Open {
    Details,
    Tourney,
    Bank,
    Delete,
}

/// A closed game only has its name, date and cash tourney.
#[component]
pub fn EditCashGame() -> impl IntoView {
    with_game(|game| view! { <Edit game /> })
}

#[component]
fn Edit(game: Memo<CashGame>) -> impl IntoView {
    let state = expect_context::<AppState>();
    let open = RwSignal::new(None::<Open>);
    let is_open = !game.read_untracked().closed;
    // After a transfer the money is with the bank there is.
    let can_change_bank = is_open && game.read_untracked().handovers.is_empty();

    let line = move |what, above: Signal<String>, below: Signal<String>| {
        view! {
            <Row>
                <button type="button" class="open" on:click=move |_| open.set(Some(what))>
                    <span>
                        <small>{above}</small>
                        <b>{below}</b>
                    </span>
                </button>
            </Row>
        }
    };
    let details = Signal::derive(move || {
        let game = game.read();
        title_and_day(game.name.as_deref(), game.date)
    });
    let tourney = Signal::derive(move || {
        let name = game.read().tourney.and_then(|id| state.tourney_name(id));
        name.unwrap_or_else(|| text::NONE.into())
    });
    let bank = Signal::derive(move || state.player_name(game.read().bank));

    let close = move |()| open.set(None);
    let sheet = move || {
        Some(match open.get()? {
            Open::Details => view! { <DetailsSheet game on_close=close /> }.into_any(),
            Open::Tourney => view! { <TourneySheet game on_close=close /> }.into_any(),
            Open::Bank => view! { <BankSheet game on_close=close /> }.into_any(),
            Open::Delete => view! { <DeleteSheet game on_close=close /> }.into_any(),
        })
    };
    view! {
        <Screen section=Section::Cash title=text::EDIT_GAME>
            <Card>
                {line(Open::Details, text::NAME_AND_DATE.into(), details)}
                {line(Open::Tourney, text::CASH_TOURNEY.into(), tourney)}
                {can_change_bank
                    .then(|| line(Open::Bank, text::BANK.into(), bank))}
            </Card>
            <Button kind=ButtonKind::Danger on_click=move |_| open.set(Some(Open::Delete))>
                {text::DELETE_GAME}
            </Button>
            {is_open.then(|| view! { <ChipsAndBuyIn game /> })}
            {sheet}
        </Screen>
    }
}

/// Saved together, because each must fit the other.
#[component]
fn ChipsAndBuyIn(game: Memo<CashGame>) -> impl IntoView {
    let state = expect_context::<AppState>();
    let screen = ScreenHandle::new();
    let current = game.get_untracked();
    let id = current.id;
    let usual_buy_in = RwSignal::new(Some(current.usual_buy_in));
    let chips = RwSignal::new(
        current
            .chip_set
            .iter()
            .map(ChipDraft::new)
            .collect::<Vec<_>>(),
    );
    let locked = Memo::new(move |_| cash_summary(&game.read()).chips_locked);
    let read = move || -> Result<(Vec<ChipKind>, Cents), RuleError> {
        let usual_buy_in = usual_buy_in.get().ok_or(RuleError::BadAmount)?;
        Ok((read_chips(&chips.read())?, usual_buy_in))
    };
    let just_saved = RwSignal::new(false);
    let status = Signal::derive(move || {
        let game = game.read();
        if read() != Ok((game.chip_set.clone(), game.usual_buy_in)) {
            Some(text::UNSAVED.to_string())
        } else {
            just_saved.get().then(|| text::CHANGES_SAVED.to_string())
        }
    });
    let read_checked = move || {
        let (chip_set, usual_buy_in) = read()?;
        check_chip_set(&chip_set)?;
        check_buy_in(&chip_set, usual_buy_in)?;
        Ok((chip_set, usual_buy_in))
    };
    let save = move |_| match untrack(read_checked) {
        Ok((chip_set, usual_buy_in)) => {
            let action = Action::SetChipsAndBuyIn {
                game: id,
                chip_set,
                usual_buy_in,
            };
            screen.save_then(action, move || just_saved.set(true));
        }
        Err(error) => state.refuse(error),
    };
    view! {
        <Card pad=true>
            <MoneyInput label=text::USUAL_BUY_IN value=usual_buy_in />
        </Card>
        <h2>{text::CHIPS}</h2>
        <Show when=move || locked.get() fallback=move || view! { <ChipEditor chips /> }>
            <LockedChips game />
        </Show>
        <Actions status>
            <Button on_click=save>{text::SAVE_CHANGES}</Button>
        </Actions>
    }
}

#[component]
fn LockedChips(game: Memo<CashGame>) -> impl IntoView {
    let state = expect_context::<AppState>();
    let rows = move || {
        let row = |chip: ChipKind| {
            view! {
                <Row end=move || view! { <b>{state.money(chip.value)}</b> }>
                    <ChipIcon color=chip.color />
                    <b>{chip.name}</b>
                </Row>
            }
        };
        game.read()
            .chip_set
            .clone()
            .into_iter()
            .map(row)
            .collect_view()
    };
    view! {
        <p class="help">{text::rule_message(&RuleError::ChipSetLocked, "")}</p>
        <Card>{rows}</Card>
    }
}

#[component]
fn DetailsSheet(game: Memo<CashGame>, #[prop(into)] on_close: Callback<()>) -> impl IntoView {
    let CashGame { id, date, name, .. } = game.get_untracked();
    let date = RwSignal::new(date);
    let name = RwSignal::new(name.unwrap_or_default());
    let save = move |sheet: SheetHandle| {
        sheet.save(Action::EditCashGame {
            id,
            date: date.get_untracked(),
            name: name.get_untracked(),
        });
    };
    view! {
        <Sheet title=text::NAME_AND_DATE on_close on_submit=save let:_sheet>
            <TextInput label=text::OPTIONAL_NAME value=name />
            <DateInput label=text::DATE value=date />
            <Actions>
                <Button>{text::SAVE}</Button>
            </Actions>
        </Sheet>
    }
}

/// Puts the game in a cash tourney, or takes it out of the one it is in.
#[component]
fn TourneySheet(game: Memo<CashGame>, #[prop(into)] on_close: Callback<()>) -> impl IntoView {
    let state = expect_context::<AppState>();
    let CashGame { id, tourney, .. } = game.get_untracked();
    let chosen = RwSignal::new(tourney);
    let tourneys = Signal::derive(move || state.tourneys_to_pick());
    let save = move |sheet: SheetHandle| {
        sheet.save(Action::SetCashGameTourney {
            game: id,
            tourney: chosen.get_untracked(),
        });
    };
    view! {
        <Sheet title=text::CASH_TOURNEY on_close on_submit=save let:_sheet>
            <Select
                label=text::OPTIONAL_CASH_TOURNEY
                value=chosen
                options=tourneys
                none=text::NONE
                optional=true
            />
            <Actions>
                <Button>{text::SAVE}</Button>
            </Actions>
        </Sheet>
    }
}

#[component]
fn BankSheet(game: Memo<CashGame>, #[prop(into)] on_close: Callback<()>) -> impl IntoView {
    let state = expect_context::<AppState>();
    let CashGame { id, bank, .. } = game.get_untracked();
    let chosen = RwSignal::new(Some(bank));
    let players = Signal::derive(move || state.players_to_pick(&[bank]));
    let save = move |sheet: SheetHandle| {
        // There is always one: it started with one, and "none" can't be chosen.
        if let Some(bank) = chosen.get_untracked() {
            sheet.save(Action::SetCashBank { game: id, bank });
        }
    };
    view! {
        <Sheet title=text::CHANGE_BANK on_close on_submit=save let:_sheet>
            <Select label=text::BANK value=chosen options=players none=text::CHOOSE_PLAYER />
            <p class="help">{text::CHANGE_BANK_HELP}</p>
            <Actions>
                <Button>{text::SAVE}</Button>
            </Actions>
        </Sheet>
    }
}

#[component]
fn DeleteSheet(game: Memo<CashGame>, #[prop(into)] on_close: Callback<()>) -> impl IntoView {
    let id = game.read_untracked().id;
    let page = expect_context::<ItemPage>();
    let delete = move |sheet: SheetHandle| {
        // Past the game's own screen, which has nothing to show any more.
        sheet.save_then(Action::DeleteCashGame { game: id }, move || page.leave(2));
    };
    view! {
        <Confirm
            title=text::delete_game(&game_title(&game.read_untracked()))
            action=text::DELETE_GAME
            on_confirm=delete
            on_close
        >
            {text::DELETE_GAME_HELP}
        </Confirm>
    }
}
