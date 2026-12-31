use std::time::Duration;

use leptos::prelude::*;
use leptos_router::hooks::use_navigate;
use poker_core::{
    Action, Elimination as Event, Id, Stage, Standing, check_start, pot, standings, winner,
};

use super::{
    blind_timer::BlindTimer,
    elimination_list::results_path,
    elimination_sheets::{EventSheet, EventSheets},
    shared::{title_and_day, use_replace, with_elimination},
};
use crate::{
    components::{
        Actions, Big, Button, ButtonKind, Card, CastBar, CastButton, Row, RowColor, Screen,
        ScreenHandle, Section, TickRow, view_changed,
    },
    state::{AppState, Tick},
    text,
    tv_screen::Shown,
};

/// How long the players' buttons do nothing after a knockout or undo: long
/// enough to see that the rows have moved.
const ROWS_MOVED: Duration = Duration::from_millis(500);

#[derive(Clone, Copy, PartialEq)]
pub enum Phase {
    Setup,
    Playing,
    /// One player is left, whether or not it is closed.
    Over,
}

pub fn phase(event: &Event) -> Phase {
    match event.stage {
        Stage::Setup => Phase::Setup,
        _ if winner(event).is_some() => Phase::Over,
        _ => Phase::Playing,
    }
}

/// Goes to the screen for what the event is now, in the place of this one.
#[component]
pub fn GoTo(path: String) -> impl IntoView {
    let replace = use_replace();
    Effect::new(move || replace(&path));
    // The same ground as the next one, so nothing flashes.
    view! { <div class="screen elimination"></div> }
}

/// The event until one player is left. Then there are the results.
#[component]
pub fn Elimination() -> impl IntoView {
    with_elimination(|event| {
        let phase = Memo::new(move |_| phase(&event.read()));
        let id = event.read_untracked().id;
        move || match phase.get() {
            Phase::Setup => view! { <BeforeStart event /> }.into_any(),
            Phase::Playing => view! { <Playing event /> }.into_any(),
            Phase::Over => view! { <GoTo path=results_path(id) /> }.into_any(),
        }
    })
}

/// Who has paid, until everyone has.
#[component]
fn BeforeStart(event: Memo<Event>) -> impl IntoView {
    let state = expect_context::<AppState>();
    let navigate = use_navigate();
    let screen = ScreenHandle::new();
    let id = event.read_untracked().id;
    let open = RwSignal::new(None::<EventSheet>);
    let shows = Signal::stored(Some(Shown::Elimination(id)));

    let has_paid = move |player: Id| {
        let event = event.read();
        let mut entrants = event.entrants.iter();
        entrants.any(|entrant| entrant.player == player && entrant.buy_in_paid)
    };
    let progress = move || {
        let event = event.read();
        let paid = event.entrants.iter().filter(|entrant| entrant.buy_in_paid);
        text::each_paid(
            &state.money(event.buy_in),
            paid.count(),
            event.entrants.len(),
        )
    };
    let players = move || -> Vec<Id> {
        let event = event.read();
        event
            .entrants
            .iter()
            .map(|entrant| entrant.player)
            .collect()
    };
    let row = move |player: Id| {
        let pay = move |paid| {
            let action = Action::SetBuyInPaid {
                event: id,
                player,
                paid,
            };
            let event = event.read_untracked();
            let tick = Tick {
                of: (id, player),
                failed: text::buy_in_not_saved(&untrack(|| state.player_name(player)), paid),
                event: title_and_day(Some(&event.name), event.date),
            };
            state.save_in_turn(action, tick);
        };
        view! {
            <TickRow checked=Signal::derive(move || has_paid(player)) on_toggle=pay>
                {move || state.player_name(player)}
            </TickRow>
        }
    };
    let cannot_start = Memo::new(move |_| {
        let event = event.read();
        let error = check_start(&event).err()?;
        let (places, players) = (event.split.len(), event.entrants.len());
        Some(text::cannot_start(
            &error,
            places,
            players,
            &state.currency(),
        ))
    });
    let start = move |_| screen.save_then(Action::StartElimination { event: id }, || ());
    let edit = move || {
        let navigate = navigate.clone();
        view! {
            <CastButton shows />
            <Button
                kind=ButtonKind::Plain
                small=true
                on_click=move |_| navigate(&format!("/elimination/{id}/edit"), Default::default())
            >
                {text::EDIT}
            </Button>
        }
    };
    view! {
        <Screen
            section=Section::Elimination
            title=Signal::derive(move || event.read().name.clone())
            subtitle=Signal::derive(move || {
                text::is_the_bank(&state.player_name(event.read().bank))
            })
            corner=edit
        >
            <CastBar of=id shows />
            <Card pad=true>
                <p>{text::POT}</p>
                <Big text=Signal::derive(move || state.money(pot(&event.read()))) />
                <p class="sub" aria-live="polite">
                    {progress}
                </p>
                <p class="help">{move || text::start_with_chips(event.read().starting_chips)}</p>
            </Card>
            <Show when=move || !event.read().entrants.is_empty()>
                <h2>{text::WHO_PAID}</h2>
                <Card>
                    <For each=players key=|id| *id children=row />
                </Card>
            </Show>
            <Button
                kind=ButtonKind::Danger
                on_click=move |_| open.set(Some(EventSheet::Delete))
            >
                {text::DELETE_TOURNEY}
            </Button>
            <Actions status=cannot_start>
                <Button
                    disabled=Signal::derive(move || cannot_start.read().is_some())
                    on_click=start
                >
                    {text::START_TOURNEY}
                </Button>
            </Actions>
            <EventSheets event open />
        </Screen>
    }
}

/// The blind timer and the players, to knock out one by one.
#[component]
fn Playing(event: Memo<Event>) -> impl IntoView {
    let state = expect_context::<AppState>();
    let screen = ScreenHandle::new();
    let id = event.read_untracked().id;
    let open = RwSignal::new(None::<EventSheet>);
    let shows = Signal::stored(Some(Shown::Elimination(id)));

    // Knocking out and undoing move the rows, and the timer's own buttons take
    // each other's place. On a page scrolled to its end, a shorter reason for a
    // failed save also moves them. A tap meant for what was there before must
    // not press what is there by then.
    let moved = Memo::new(move |_| {
        let event = event.read();
        (
            event.knocked_out.clone(),
            event.timer.clone(),
            state.error.get(),
        )
    });
    Effect::new(move |before: Option<()>| {
        // Read, because only tracking a memo doesn't make it follow anything.
        moved.read();
        if before.is_some() {
            view_changed();
        }
    });

    let standings = Memo::new(move |_| standings(&event.read()));
    let players = move || -> Vec<Id> {
        standings
            .read()
            .iter()
            .map(|standing| standing.player)
            .collect()
    };
    let row = move |player: Id| view! { <PlayerRow event standings player screen /> };
    let is_running = Memo::new(move |_| event.read().timer.running_since.is_some());
    let pause_or_resume = move |_| {
        let action = if is_running.get_untracked() {
            Action::PauseTimer { event: id }
        } else {
            Action::ResumeTimer { event: id }
        };
        screen.save_then(action, || ());
    };
    let edit = move || {
        view! {
            <CastButton shows />
            <Button
                kind=ButtonKind::Plain
                small=true
                on_click=move |_| open.set(Some(EventSheet::Edit))
            >
                {text::EDIT}
            </Button>
        }
    };
    view! {
        <Screen
            section=Section::Elimination
            title=Signal::derive(move || event.read().name.clone())
            subtitle=Signal::derive(move || {
                let event = event.read();
                text::bank_and_pot(&state.player_name(event.bank), &state.money(pot(&event)))
            })
            corner=edit
        >
            <CastBar of=id shows />
            <div class="table">
                <BlindTimer event screen />
                <Card>
                    <For each=players key=|id| *id children=row />
                </Card>
            </div>
            <Actions>
                <Button on_click=pause_or_resume>
                    {move || if is_running.get() { text::PAUSE_TIMER } else { text::RESUME_TIMER }}
                </Button>
            </Actions>
            <EventSheets event open />
        </Screen>
    }
}

/// What the button of a player does.
#[derive(Clone, Copy, PartialEq)]
enum RowButton {
    KnockOut,
    Undo,
    None,
}

#[component]
fn PlayerRow(
    event: Memo<Event>,
    standings: Memo<Vec<Standing>>,
    player: Id,
    screen: ScreenHandle,
) -> impl IntoView {
    let state = expect_context::<AppState>();
    let id = event.read_untracked().id;
    let place = Memo::new(move |_| {
        let standings = standings.read();
        let standing = standings.iter().find(|row| row.player == player)?;
        standing.place
    });
    let button = Memo::new(move |_| match place.get() {
        None => RowButton::KnockOut,
        Some(_) if event.read().knocked_out.last() == Some(&player) => RowButton::Undo,
        Some(_) => RowButton::None,
    });
    let knock_out = move |_| screen.save_then(Action::KnockOut { event: id, player }, || ());
    let undo = move |_| screen.save_then(Action::UndoKnockOut { event: id }, || ());
    let label = Signal::derive(move || text::knock_out(&state.player_name(player)));
    let shown_button = move || match button.get() {
        RowButton::KnockOut => view! {
            <Button
                kind=ButtonKind::Plain
                small=true
                label
                wait=ROWS_MOVED
                on_click=knock_out
            >
                {text::KNOCK_OUT}
            </Button>
        }
        .into_any(),
        RowButton::Undo => view! {
            <Button kind=ButtonKind::Plain small=true wait=ROWS_MOVED on_click=undo>
                {text::UNDO}
            </Button>
        }
        .into_any(),
        RowButton::None => ().into_any(),
    };
    let color = Signal::derive(move || match place.get() {
        Some(_) => RowColor::Dimmed,
        None => RowColor::Plain,
    });
    view! {
        <Row color end=move || shown_button>
            <span>
                <b>{move || state.player_name(player)}</b>
                {move || place.get().map(|place| format!(" {}", text::place(place as usize)))}
            </span>
        </Row>
    }
}
