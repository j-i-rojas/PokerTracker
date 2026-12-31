use leptos::prelude::*;
use poker_core::{AppData, Id, Stage, winner};

use super::{Button, ButtonKind, view_changed};
use crate::{
    cast::{Cast, Link},
    state::AppState,
    text,
    tv_screen::Shown,
};

/// Beside Edit: shows `shows` on a TV. There is none without anything to show, nor
/// on a phone that can't cast.
#[component]
pub fn CastButton(#[prop(into)] shows: Signal<Option<Shown>>) -> impl IntoView {
    let cast = expect_context::<Cast>();
    let is_linked = move || {
        !matches!(
            *cast.link.read(),
            Link::Off | Link::Refused | Link::Unreachable { .. }
        )
    };
    let tap = move |_| {
        let Some(shows) = shows.get_untracked() else {
            return;
        };
        match cast.link.get_untracked() {
            Link::On { .. } => {
                if cast.shown.get_untracked().map(Shown::id) != Some(shows.id()) {
                    cast.show(shows);
                }
            }
            Link::Connecting { .. } => {}
            _ => {
                cast.choose(shows);
                // The list of TVs opens over this.
                view_changed();
            }
        }
    };
    move || {
        (cast.is_available && shows.read().is_some()).then(|| {
            view! {
                <button
                    type="button"
                    class="small cast"
                    class:plain=move || !is_linked()
                    aria-label=text::SHOW_ON_TV
                    on:click=tap
                >
                    <svg viewBox="0 0 24 24" aria-hidden="true">
                        <path d="M2 8V4h20v16h-7" />
                        <path d="M2 12a8 8 0 0 1 8 8M2 16a4 4 0 0 1 4 4" />
                    </svg>
                </button>
            }
        })
    }
}

#[derive(Clone, Copy, PartialEq)]
enum BarButton {
    Stop,
    ShowThis(Shown),
}

/// Under the title: what the TV shows, and its controls. Nothing without a TV.
#[component]
pub fn CastBar(
    /// The elimination or cash tourney of this screen.
    of: Id,
    /// What of it the TV can show, if anything.
    #[prop(into)]
    shows: Signal<Option<Shown>>,
) -> impl IntoView {
    let state = expect_context::<AppState>();
    let cast = expect_context::<Cast>();
    let Cast { link, shown, .. } = cast;

    let is_on = Memo::new(move |_| matches!(*link.read(), Link::On { .. }));
    let is_other = Memo::new(move |_| is_on.get() && shown.get().map(Shown::id) != Some(of));
    let message = Memo::new(move |_| {
        let data = state.data.read();
        Some(match &*link.read() {
            Link::Off => return None,
            Link::Connecting { tv } => text::connecting_to(tv),
            Link::On { tv, .. } => {
                let name = shown.get().and_then(|shown| name_of(&data, shown));
                match name.filter(|_| is_other.get()) {
                    Some(name) => text::tv_shows(tv, &name),
                    None => text::on_tv(tv),
                }
            }
            Link::Lost { tv } => text::reconnecting_to(tv, has_running_clock(&data, shown.get())),
            Link::Refused => text::CANT_FIND_TVS.into(),
            Link::Unreachable { tv } => text::tv_not_reached(tv),
        })
    });
    let button = Memo::new(move |_| match &*link.read() {
        Link::Off | Link::Refused | Link::Unreachable { .. } => None,
        _ if is_other.get() => shows.get().map(BarButton::ShowThis),
        _ => Some(BarButton::Stop),
    });
    let league =
        Memo::new(
            move |_| match shown.get().filter(|_| is_on.get() && !is_other.get())? {
                Shown::Ranking(id) | Shown::Awards(id) => Some(id),
                Shown::Elimination(_) => None,
            },
        );

    // It pushes down what is below it, whenever the TV says so.
    let layout = Memo::new(move |_| (message.get(), button.get(), league.get()));
    Effect::new(move |before: Option<()>| {
        layout.read();
        if before.is_some() {
            view_changed();
        }
    });
    // Said once, to whoever tapped.
    on_cleanup(move || {
        let is_over = matches!(
            *link.read_untracked(),
            Link::Refused | Link::Unreachable { .. }
        );
        if is_over {
            link.set(Link::Off);
        }
    });

    let shown_button = move || {
        button.get().map(|button| match button {
            BarButton::Stop => view! {
                <Button kind=ButtonKind::Plain small=true on_click=move |_| cast.stop()>
                    {text::STOP}
                </Button>
            },
            BarButton::ShowThis(shows) => view! {
                <Button kind=ButtonKind::Plain small=true on_click=move |_| cast.show(shows)>
                    {text::SHOW_THIS}
                </Button>
            },
        })
    };
    let choice = move |shows: Shown, name| {
        let is_chosen = move || shown.get() == Some(shows);
        view! {
            <label class:chosen=is_chosen>
                <input
                    type="radio"
                    name="on-tv"
                    prop:checked=is_chosen
                    on:change=move |_| cast.show(shows)
                />
                {name}
            </label>
        }
    };
    view! {
        <div class="cast-bar" class:silent=move || message.read().is_none()>
            <div class="ends">
                <p role="status">{message}</p>
                {shown_button}
            </div>
            {move || {
                league.get().map(|id| {
                    view! {
                        <div class="choices tabs" role="radiogroup" aria-label=text::WHAT_TV_SHOWS>
                            {choice(Shown::Ranking(id), text::RANKING)}
                            {choice(Shown::Awards(id), text::AWARDS)}
                        </div>
                    }
                })
            }}
        </div>
    }
}

/// None if it no longer exists.
fn name_of(data: &AppData, shown: Shown) -> Option<String> {
    let id = shown.id();
    let mut tourneys = data.cash_tourneys.iter();
    let mut events = data.eliminations.iter();
    let tourney = tourneys.find(|tourney| tourney.id == id);
    let event = events.find(|event| event.id == id);
    tourney
        .map(|tourney| tourney.name.clone())
        .or_else(|| event.map(|event| event.name.clone()))
}

fn has_running_clock(data: &AppData, shown: Option<Shown>) -> bool {
    let is_running = |id| {
        let mut events = data.eliminations.iter();
        events.any(|event| {
            event.id == id
                && event.stage == Stage::Running
                && event.timer.running_since.is_some()
                && winner(event).is_none()
        })
    };
    matches!(shown, Some(Shown::Elimination(id)) if is_running(id))
}
