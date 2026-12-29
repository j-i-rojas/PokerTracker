use leptos::prelude::*;
use leptos_router::hooks::use_query_map;
use poker_core::{Action, Id, RuleError, check_buy_in, check_chip_set, smallest_chip};
use uuid::Uuid;

use super::{
    player_picker::{PlayerPicker, in_list_order},
    shared::use_replace,
};
use crate::{
    clock,
    components::{
        Actions, Button, Card, ChipDraft, ChipEditor, ChipStack, DateInput, MoneyInput, Row,
        Screen, ScreenHandle, Section, Select, TextInput, read_chips,
    },
    state::AppState,
    text,
};

/// The address of `CashSetup` with a cash tourney already chosen.
pub fn setup_in(tourney: Id) -> String {
    format!("/games/new?tourney={tourney}")
}

#[component]
pub fn CashSetup() -> impl IntoView {
    let state = expect_context::<AppState>();
    let screen = ScreenHandle::new();
    let replace = use_replace();
    let settings = state.data.read_untracked().settings.clone();
    // Made now, so that no second try can start a second game.
    let id = Uuid::new_v4();
    let date = RwSignal::new(clock::today());
    let name = RwSignal::new(String::new());
    let bank = RwSignal::new(None::<Id>);
    let bank_refused = RwSignal::new(false);
    let asked = use_query_map().with_untracked(|query| query.get("tourney")?.parse::<Id>().ok());
    let tourney = RwSignal::new(asked.filter(|id| untrack(|| state.tourney_name(*id)).is_some()));
    let playing = RwSignal::new(Vec::<Id>::new());
    let usual_buy_in = RwSignal::new(Some(settings.usual_buy_in));
    let chips = RwSignal::new(
        settings
            .chip_set
            .iter()
            .map(ChipDraft::new)
            .collect::<Vec<_>>(),
    );
    let editing_chips = RwSignal::new(false);

    let players = Memo::new(move |_| state.players_to_pick(&[]));
    let bank_problem = Signal::derive(move || {
        (bank_refused.get() && bank.read().is_none()).then(|| text::BANK_MISSING.to_string())
    });

    let read_chips = move || {
        let chips = read_chips(&chips.read())?;
        check_chip_set(&chips)?;
        Ok(chips)
    };
    let start = move |_| {
        let Some(bank) = bank.get_untracked() else {
            bank_refused.set(true);
            return;
        };
        let Some(usual_buy_in) = usual_buy_in.get_untracked() else {
            return state.refuse(RuleError::BadAmount);
        };
        let chip_set = match untrack(read_chips) {
            Ok(chip_set) => chip_set,
            Err(error) => {
                // What needs fixing may be out of sight.
                editing_chips.set(true);
                return state.refuse(error);
            }
        };
        if let Err(error) = check_buy_in(&chip_set, usual_buy_in) {
            return state.refuse(error);
        }
        let action = Action::CreateCashGame {
            id,
            date: date.get_untracked(),
            name: name.get_untracked(),
            bank,
            tourney: tourney.get_untracked(),
            chip_set,
            usual_buy_in,
            players: in_list_order(&players.read_untracked(), &playing.read_untracked()),
        };
        let replace = replace.clone();
        screen.save_then(action, move || replace(&format!("/cash/{id}")));
    };

    let chip_summary = move || match read_chips() {
        Ok(chips) => text::chips_summary(
            chips.len(),
            &state.money(smallest_chip(&chips).unwrap_or_default()),
        ),
        Err(_) => text::CHIPS_UNREADABLE.into(),
    };
    let chip_stack = move || read_chips().ok().map(|chips| view! { <ChipStack chips /> });
    view! {
        <Screen section=Section::Cash title=text::NEW_CASH_GAME>
            <Card pad=true>
                <div class="fields">
                    <DateInput label=text::DATE value=date />
                    <TextInput label=text::OPTIONAL_NAME value=name />
                    <Select
                        label=text::BANK
                        value=bank
                        options=players
                        none=text::CHOOSE_PLAYER
                        problem=bank_problem
                    />
                    <p class="help">{text::BANK_HELP}</p>
                    <Select
                        label=text::OPTIONAL_CASH_TOURNEY
                        value=tourney
                        options=Signal::derive(move || state.tourneys_to_pick())
                        none=text::NONE
                        optional=true
                    />
                </div>
            </Card>
            <PlayerPicker players playing />
            <Card pad=true>
                <MoneyInput label=text::USUAL_BUY_IN value=usual_buy_in />
            </Card>
            <Card>
                <Row end=chip_stack>
                    <button
                        type="button"
                        class="open"
                        aria-expanded=move || editing_chips.get().to_string()
                        on:click=move |_| editing_chips.update(|editing| *editing = !*editing)
                    >
                        <span>
                            <b>{text::CHIPS}</b>
                            <small>{chip_summary}</small>
                        </span>
                    </button>
                </Row>
            </Card>
            <Show when=move || editing_chips.get()>
                <ChipEditor chips />
            </Show>
            <Actions>
                <Button on_click=start>
                    {text::START_GAME}
                </Button>
            </Actions>
        </Screen>
    }
}
