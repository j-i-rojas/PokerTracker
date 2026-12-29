use leptos::prelude::*;
use poker_core::{
    Action, DEFAULT_STARTING_CHIPS, Elimination, EliminationSetup, Id, MAX_STARTING_CHIPS,
    RuleError, check_setup, default_levels, default_split, parse_whole,
};
use uuid::Uuid;

use super::{
    elimination::{GoTo, Phase, phase},
    player_picker::{PlayerPicker, in_list_order},
    shared::{go_back, use_replace, with_elimination},
};
use crate::{
    clock,
    components::{
        Actions, Button, ButtonKind, Card, DateInput, LevelDraft, LevelEditor, MoneyInput,
        NumberInput, Screen, ScreenHandle, Section, Select, SplitEditor, TextInput, read_levels,
        read_split, type_split, view_changed,
    },
    state::AppState,
    text,
};

#[component]
pub fn NewElimination() -> impl IntoView {
    view! { <Form event=None /> }
}

/// The same form, until the event starts.
#[component]
pub fn EditElimination() -> impl IntoView {
    with_elimination(|event| {
        let phase = Memo::new(move |_| phase(&event.read()));
        move || match phase.get() {
            Phase::Setup => view! { <Form event=Some(event.get_untracked()) /> }.into_any(),
            _ => {
                let id = event.read_untracked().id;
                view! { <GoTo path=format!("/elimination/{id}") /> }.into_any()
            }
        }
    })
}

/// Everything about `event`, or about a new one.
#[component]
fn Form(event: Option<Elimination>) -> impl IntoView {
    let state = expect_context::<AppState>();
    let screen = ScreenHandle::new();
    let replace = use_replace();
    let is_new = event.is_none();
    // Made now, so that no second try can make a second event.
    let id = event.as_ref().map_or_else(Uuid::new_v4, |event| event.id);
    // A new buy-in clears the ticks of those who paid this one.
    let already_paid = event.as_ref().and_then(|event| {
        let mut entrants = event.entrants.iter();
        let any_paid = entrants.any(|entrant| entrant.buy_in_paid);
        any_paid.then_some(event.buy_in)
    });
    let chosen_bank = event.as_ref().map(|event| event.bank);
    let setup = match event {
        Some(event) => EliminationSetup {
            date: event.date,
            name: event.name,
            bank: event.bank,
            players: event
                .entrants
                .iter()
                .map(|entrant| entrant.player)
                .collect(),
            buy_in: event.buy_in,
            starting_chips: event.starting_chips,
            levels: event.levels,
            split: event.split,
        },
        None => EliminationSetup {
            date: clock::today(),
            name: String::new(),
            // Still to be chosen.
            bank: Id::nil(),
            players: Vec::new(),
            buy_in: state.data.read_untracked().settings.usual_buy_in,
            starting_chips: DEFAULT_STARTING_CHIPS,
            levels: default_levels(),
            split: default_split(0),
        },
    };

    let date = RwSignal::new(setup.date);
    let name = RwSignal::new(setup.name);
    let bank = RwSignal::new(chosen_bank);
    let bank_refused = RwSignal::new(false);
    let buy_in = RwSignal::new(Some(setup.buy_in));
    let chips = RwSignal::new(setup.starting_chips.to_string());
    let levels = RwSignal::new(setup.levels.iter().map(LevelDraft::new).collect::<Vec<_>>());
    let levels_open = RwSignal::new(false);
    // In a new event the split depends on how many play, until someone edits it.
    // A saved one only changes by hand.
    let own_split = RwSignal::new((!is_new).then(|| type_split(&setup.split)));
    let saved = (!is_new).then(|| (setup.players.len(), type_split(&setup.split)));
    let entrants = setup.players.clone();
    let playing = RwSignal::new(setup.players);

    let banks = Memo::new(move |_| state.players_to_pick(chosen_bank.as_slice()));
    let players = Memo::new(move |_| state.players_to_pick(&entrants));
    let player_count = Memo::new(move |_| playing.read().len());
    let split = Memo::new(move |_| {
        let own = own_split.get();
        own.unwrap_or_else(|| type_split(&default_split(player_count.get())))
    });
    // For a saved event, the usual split for those who play now. Not over the one
    // that was saved for as many.
    let usual_split = Memo::new(move |_| {
        let (saved_players, saved_split) = saved.as_ref()?;
        let players = player_count.get();
        let split = split.read();
        let as_saved = players == *saved_players && *split == *saved_split;
        let usual = default_split(players);
        (players > 0 && !as_saved && *split != type_split(&usual)).then_some(usual)
    });
    let use_usual_split = move || {
        usual_split.get().map(|usual| {
            let label = text::use_split(&usual);
            let take = move |_| {
                own_split.set(Some(type_split(&usual)));
                // This button goes away, and what is around it moves.
                view_changed();
            };
            view! {
                <Button kind=ButtonKind::Plain on_click=take>
                    {label}
                </Button>
            }
        })
    };
    let bank_problem = Signal::derive(move || {
        (bank_refused.get() && bank.read().is_none()).then(|| text::BANK_MISSING.to_string())
    });
    let clears_ticks = move || {
        let changed = already_paid.is_some_and(|old| buy_in.get().is_some_and(|new| new != old));
        changed.then(|| view! { <p class="help">{text::BUY_IN_CLEARS_TICKS}</p> })
    };

    let save = move |_| {
        let Some(bank) = bank.get_untracked() else {
            bank_refused.set(true);
            return;
        };
        let Some(buy_in) = buy_in.get_untracked() else {
            return state.refuse(RuleError::BadAmount);
        };
        let Some(starting_chips) = parse_whole(&chips.read_untracked())
            .filter(|chips| (1..=MAX_STARTING_CHIPS).contains(chips))
        else {
            return state.refuse(RuleError::BadLevels);
        };
        let levels = match read_levels(&levels.read_untracked()) {
            Ok(levels) => levels,
            Err(error) => {
                // What needs fixing may be out of sight.
                levels_open.set(true);
                return state.refuse(error);
            }
        };
        let split = match read_split(&split.read_untracked()) {
            Ok(split) => split,
            Err(error) => return state.refuse(error),
        };
        let setup = EliminationSetup {
            date: date.get_untracked(),
            name: name.get_untracked(),
            bank,
            players: in_list_order(&players.read_untracked(), &playing.read_untracked()),
            buy_in,
            starting_chips,
            levels,
            split,
        };
        if let Err(error) = check_setup(&setup) {
            return state.refuse(error);
        }
        if is_new {
            let replace = replace.clone();
            screen.save_then(Action::CreateElimination { id, setup }, move || {
                replace(&format!("/elimination/{id}"));
            });
        } else {
            screen.save_then(Action::EditElimination { id, setup }, || go_back(1));
        }
    };

    let (title, save_text) = if is_new {
        (text::NEW_ELIMINATION, text::CREATE_TOURNEY)
    } else {
        (text::EDIT_TOURNEY, text::SAVE_CHANGES)
    };
    view! {
        <Screen section=Section::Elimination title>
            <Card pad=true>
                <div class="fields">
                    <DateInput label=text::DATE value=date />
                    <TextInput label=text::NAME value=name />
                    <Select
                        label=text::BANK
                        value=bank
                        options=banks
                        none=text::CHOOSE_PLAYER
                        problem=bank_problem
                    />
                    <p class="help">{text::BANK_HELP}</p>
                </div>
            </Card>
            <PlayerPicker players playing />
            <Card pad=true>
                <div class="fields">
                    <MoneyInput label=text::BUY_IN value=buy_in />
                    {clears_ticks}
                    <p class="help">{text::BUY_IN_HELP}</p>
                    <NumberInput
                        label=text::STARTING_CHIPS
                        value=chips
                        on_input=move |typed| chips.set(typed)
                        max=MAX_STARTING_CHIPS
                    />
                </div>
            </Card>
            <LevelEditor levels open=levels_open />
            <h2>{text::PRIZE_SPLIT}</h2>
            <SplitEditor
                typed=split
                on_change=move |split| own_split.set(Some(split))
                players=player_count
            />
            {use_usual_split}
            <Actions>
                <Button on_click=save>{save_text}</Button>
            </Actions>
        </Screen>
    }
}
