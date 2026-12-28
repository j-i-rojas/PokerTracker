use leptos::prelude::*;
use poker_core::{Action, CashGame, ChipKind, Id, RuleError};

use super::shared::{game_title, go_back, title_and_day, with_game};
use crate::{
    components::{
        Actions, Button, ButtonKind, Card, ChipDraft, ChipEditor, ChipIcon, Confirm, DOUBLE_TAP,
        DateInput, MoneyInput, PlayerSelect, Row, Screen, ScreenHandle, Section, Sheet,
        SheetHandle, TextInput, read_chips,
    },
    state::AppState,
    text,
};

#[derive(Clone, Copy, PartialEq)]
enum Open {
    Details,
    Bank,
    UsualBuyIn,
    Delete,
}

/// Each thing is saved on its own. A closed game only has its name and date.
#[component]
pub fn EditCashGame() -> impl IntoView {
    with_game(|game| view! { <Edit game /> })
}

#[component]
fn Edit(game: Memo<CashGame>) -> impl IntoView {
    let state = expect_context::<AppState>();
    let open = RwSignal::new(None::<Open>);
    let is_open = !game.read_untracked().closed;
    let has_buy_ins = Memo::new(move |_| {
        game.read()
            .seats
            .iter()
            .any(|seat| !seat.buy_ins.is_empty())
    });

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
    let details = Signal::derive(move || title_and_day(&game.read()));
    let bank = Signal::derive(move || state.player_name(game.read().bank));
    let usual = Signal::derive(move || state.money(game.read().usual_buy_in));

    let close = move |()| open.set(None);
    let sheet = move || {
        Some(match open.get()? {
            Open::Details => view! { <DetailsSheet game on_close=close /> }.into_any(),
            Open::Bank => view! { <BankSheet game on_close=close /> }.into_any(),
            Open::UsualBuyIn => view! { <UsualBuyInSheet game on_close=close /> }.into_any(),
            Open::Delete => view! { <DeleteSheet game on_close=close /> }.into_any(),
        })
    };
    view! {
        <Screen section=Section::Cash title=text::EDIT_GAME>
            <Card>
                {line(Open::Details, text::NAME_AND_DATE.into(), details)}
                {is_open
                    .then(|| {
                        view! {
                            {line(Open::Bank, text::BANK.into(), bank)}
                            {line(Open::UsualBuyIn, text::USUAL_BUY_IN.into(), usual)}
                        }
                    })}
            </Card>
            <Button kind=ButtonKind::Danger on_click=move |_| open.set(Some(Open::Delete))>
                {text::DELETE_GAME}
            </Button>
            {is_open
                .then(|| {
                    view! {
                        <h2>{text::CHIPS}</h2>
                        <Show
                            when=move || has_buy_ins.get()
                            fallback=move || view! { <EditChips game /> }
                        >
                            <LockedChips game />
                        </Show>
                    }
                })}
            {sheet}
        </Screen>
    }
}

#[component]
fn EditChips(game: Memo<CashGame>) -> impl IntoView {
    let state = expect_context::<AppState>();
    let screen = ScreenHandle::new();
    let id = game.read_untracked().id;
    let chips = game
        .read_untracked()
        .chip_set
        .iter()
        .map(ChipDraft::new)
        .collect::<Vec<_>>();
    let chips = RwSignal::new(chips);
    let just_saved = RwSignal::new(false);
    let status = Signal::derive(move || {
        if read_chips(&chips.read()).as_ref() != Ok(&game.read().chip_set) {
            Some(text::UNSAVED.to_string())
        } else {
            just_saved.get().then(|| text::CHIPS_SAVED.to_string())
        }
    });
    let save = move |_| match untrack(|| read_chips(&chips.read())) {
        Ok(chip_set) => {
            let action = Action::SetChipSet { game: id, chip_set };
            screen.save_then(action, move || just_saved.set(true));
        }
        Err(error) => state.refuse(error),
    };
    view! {
        <ChipEditor chips />
        <Actions status>
            <Button wait=DOUBLE_TAP on_click=save>
                {text::SAVE_CHIPS}
            </Button>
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
    let CashGame {
        id,
        date,
        name,
        tourney,
        ..
    } = game.get_untracked();
    let date = RwSignal::new(date);
    let name = RwSignal::new(name.unwrap_or_default());
    let save = move |sheet: SheetHandle| {
        sheet.save(Action::EditCashGame {
            id,
            date: date.get_untracked(),
            name: name.get_untracked(),
            tourney,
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

#[component]
fn BankSheet(game: Memo<CashGame>, #[prop(into)] on_close: Callback<()>) -> impl IntoView {
    let state = expect_context::<AppState>();
    let CashGame { id, bank, .. } = game.get_untracked();
    let chosen = RwSignal::new(Some(bank));
    let players = Signal::derive(move || state.players_to_pick(Some(bank)));
    let save = move |sheet: SheetHandle| {
        // There is always one: it started with one, and "none" can't be chosen.
        if let Some(bank) = chosen.get_untracked() {
            sheet.save(Action::SetCashBank { game: id, bank });
        }
    };
    view! {
        <Sheet title=text::BANK on_close on_submit=save let:_sheet>
            <PlayerSelect label=text::BANK value=chosen players />
            <p class="help">{text::BANK_HELP}</p>
            <Actions>
                <Button>{text::SAVE}</Button>
            </Actions>
        </Sheet>
    }
}

#[component]
fn UsualBuyInSheet(game: Memo<CashGame>, #[prop(into)] on_close: Callback<()>) -> impl IntoView {
    let id: Id = game.read_untracked().id;
    let amount = RwSignal::new(Some(game.read_untracked().usual_buy_in));
    let save = move |sheet: SheetHandle| match amount.get_untracked() {
        Some(amount) => sheet.save(Action::SetUsualBuyIn { game: id, amount }),
        None => sheet.refuse(RuleError::BadAmount),
    };
    view! {
        <Sheet title=text::USUAL_BUY_IN on_close on_submit=save let:_sheet>
            <MoneyInput label=text::USUAL_BUY_IN value=amount />
            <Actions>
                <Button>{text::SAVE}</Button>
            </Actions>
        </Sheet>
    }
}

#[component]
fn DeleteSheet(game: Memo<CashGame>, #[prop(into)] on_close: Callback<()>) -> impl IntoView {
    let id = game.read_untracked().id;
    let delete = move |sheet: SheetHandle| {
        // Past the game's own screen, which has nothing to show any more.
        sheet.save_then(Action::DeleteCashGame { game: id }, || go_back(2));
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
