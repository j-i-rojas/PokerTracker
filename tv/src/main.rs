//! The page that the TV shows. The phone says what, through `cast.js`, and the
//! page counts the time by itself until the next message.

use std::time::Duration;

use leptos::{ev, prelude::*};
use poker_core::timer_view;
use poker_tv::{Message, Read, Screen};
use web_sys::js_sys::{Date, Reflect};

mod chime;
mod clock;
mod fit;
mod race;
mod screens;

use clock::Seen;
use screens::{Awards, Elimination, Empty, League, TheEnd, TooNew};

/// How often the time left is worked out again.
const REFRESH: Duration = Duration::from_millis(250);

#[derive(Clone, PartialEq)]
enum Shown {
    Nothing,
    TooNew,
    Screen(Screen),
}

fn main() {
    leptos::mount::mount_to_body(App);
    // What `index.html` says when the page doesn't get this far.
    if let Some(message) = document().get_element_by_id("not-started") {
        message.remove();
    }
}

#[component]
fn App() -> impl IntoView {
    let shown = RwSignal::new(Shown::Nothing);
    let offset = RwSignal::new(0);
    let tv_now = RwSignal::new(now_ms());
    let now = Signal::derive(move || tv_now.get().saturating_add(offset.get()));

    let listen = move || {
        let Some((text, at_ms)) = last_said() else {
            return;
        };
        match poker_tv::read(&text) {
            Read::Message(Message { now_ms, screen, .. }) => {
                offset.set(clock::offset(now_ms, at_ms));
                tv_now.set(self::now_ms());
                shown.set(Shown::Screen(screen));
            }
            Read::TooNew => shown.set(Shown::TooNew),
            // What it shows is better than nothing.
            Read::Unreadable => leptos::logging::error!("can't read: {text}"),
        }
    };
    // As long as the page is open.
    let _ = window_event_listener(ev::Custom::<ev::Event>::new("phone"), move |_| listen());
    listen();
    set_interval(move || tv_now.set(now_ms()), REFRESH);

    let seen = Memo::new(move |_| {
        let Shown::Screen(Screen::Elimination(playing)) = shown.get() else {
            return None;
        };
        let levels: Vec<_> = playing.levels.iter().map(|one| one.level.clone()).collect();
        let level = timer_view(&levels, &playing.timer, now.get()).level;
        Some((playing.timer, level))
    });
    // On every refresh, to know when the page last ran.
    Effect::new(move |before: Option<Option<Seen>>| {
        let at_ms = tv_now.get();
        let (timer, level) = seen.get()?;
        let now = Seen {
            timer,
            level,
            at_ms,
        };
        if let Some(Some(before)) = &before
            && clock::chimes(before, &now)
        {
            chime::play();
        }
        Some(now)
    });
    Effect::new(move || {
        shown.track();
        // A new level has other blinds.
        seen.track();
        fit::fit_all();
    });

    move || match shown.get() {
        Shown::Nothing | Shown::Screen(Screen::Empty) => view! { <Empty /> }.into_any(),
        Shown::TooNew => view! { <TooNew /> }.into_any(),
        Shown::Screen(Screen::Elimination(playing)) => {
            view! { <Elimination playing now /> }.into_any()
        }
        Shown::Screen(Screen::End(end)) => view! { <TheEnd end /> }.into_any(),
        Shown::Screen(Screen::Ranking(ranking)) => view! { <League ranking /> }.into_any(),
        Shown::Screen(Screen::Awards(awards)) => view! { <Awards awards /> }.into_any(),
    }
}

/// The TV's own time.
fn now_ms() -> i64 {
    Date::now() as i64
}

/// The last thing the phone said, and when it came. `cast.js` keeps it.
fn last_said() -> Option<(String, i64)> {
    let said = Reflect::get(&window(), &"phoneSaid".into()).ok()?;
    let text = Reflect::get(&said, &"text".into()).ok()?.as_string()?;
    let at_ms = Reflect::get(&said, &"at".into()).ok()?.as_f64()?;
    Some((text, at_ms as i64))
}
