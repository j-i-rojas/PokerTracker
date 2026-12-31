use std::time::Duration;

use leptos::{ev, html, prelude::*};
use poker_core::{Action, Elimination, Timer, timer_view};
use wasm_bindgen::prelude::*;
use web_sys::{HtmlElement, ResizeObserver};

use super::elimination_list::still_in;
use crate::{
    cast::Cast,
    clock,
    components::{Button, ButtonKind, ScreenHandle, view_changed},
    screen_lock, sound, text,
};

/// How often the time left is worked out again.
const REFRESH: Duration = Duration::from_millis(250);

/// The current level with its clock and blinds, and the next ones. What it shows
/// always comes from the saved times and the phone's clock, so it is right
/// however long the app was away. While it is on screen and running, the phone's
/// screen stays on and each new level makes a sound, unless a TV has the clock.
#[component]
pub fn BlindTimer(event: Memo<Elimination>, screen: ScreenHandle) -> impl IntoView {
    let id = event.read_untracked().id;
    let cast = expect_context::<Cast>();
    let tv_has_it = Memo::new(move |_| cast.has_clock_of(id));
    let now = RwSignal::new(clock::now_ms());
    let is_visible = RwSignal::new(!document().hidden());
    // Away, the levels wait: they are caught up with, all at once, on return.
    let refresh = move || {
        is_visible.set(!document().hidden());
        if is_visible.get_untracked() {
            now.set(clock::now_ms());
        }
    };
    if let Ok(refreshing) = set_interval_with_handle(refresh, REFRESH) {
        on_cleanup(move || refreshing.clear());
    }
    let coming_back = window_event_listener(ev::visibilitychange, move |_| refresh());
    on_cleanup(move || coming_back.remove());

    // Neither changes with the time or with a knockout.
    let levels = Memo::new(move |_| event.read().levels.clone());
    let timer = Memo::new(move |_| event.read().timer.clone());
    let shown = Memo::new(move |_| timer_view(&levels.read(), &timer.read(), now.get()));
    let at = Memo::new(move |_| shown.read().level);
    let is_running = Memo::new(move |_| timer.read().running_since.is_some());

    Effect::new(move || {
        screen_lock::keep_on(is_running.get() && is_visible.get() && !tv_has_it.get());
    });
    on_cleanup(|| screen_lock::keep_on(false));

    Effect::new(move || {
        if is_visible.get() {
            sound::unlock();
        } else {
            sound::rest();
        }
    });
    let touched = window_event_listener(ev::click, |_| sound::unlock());
    on_cleanup(move || {
        touched.remove();
        sound::rest();
    });
    Effect::new(move |before: Option<(Timer, usize)>| {
        now.track();
        let levels = levels.read();
        let timer = timer.get();
        let now = clock::now_ms();
        // Only time raises the level of the timer as it was. Moving a level by
        // hand changes the timer.
        if let Some((timer, level)) = before
            && timer_view(&levels, &timer, now).level > level
            && !tv_has_it.get_untracked()
        {
            sound::level_up();
        }
        let level = timer_view(&levels, &timer, now).level;
        (timer, level)
    });

    // Nothing in this card should move what is below it, whatever the level: see
    // `Reserved`. This is in case something does, since time asks nobody.
    Effect::new(move |before: Option<()>| {
        at.read();
        if before.is_some() {
            view_changed();
        }
    });

    let level = move |at: usize| levels.read().get(at).cloned();
    let blinds = move || level(at.get()).map(|level| text::blinds_now(&level));
    let next = move || match level(at.get() + 1) {
        Some(level) => text::blinds_next(&level),
        None => text::LAST_LEVEL.into(),
    };
    // All that the card will ever say, to keep room for it.
    let level_names = move || (1..=levels.read().len()).map(text::level).collect();
    let all_still_in = move || {
        let players = event.read().entrants.len();
        (0..=players).map(|n| text::still_in(n, players)).collect()
    };
    let all_blinds = move || levels.read().iter().map(text::blinds_now).collect();
    let all_next = move || {
        let next = levels
            .read()
            .iter()
            .skip(1)
            .map(text::blinds_next)
            .collect();
        [next, vec![text::LAST_LEVEL.into()]].concat()
    };
    let announcement =
        move || level(at.get()).map(|level| text::level_starts(at.get_untracked() + 1, &level));
    let go_to = move |level: usize| screen.save_then(Action::SetLevel { event: id, level }, || ());
    let time = Memo::new(move |_| text::time_left(shown.read().remaining_ms));
    // The same for the whole event, so that the clock never changes its size.
    let widest = Memo::new(move |_| {
        let longest = levels.read().iter().map(|level| level.minutes).max();
        text::widest_time(longest.unwrap_or_default())
    });
    view! {
        <div class="card pad timer">
            <div class="ends">
                <span>
                    <b>
                        <Reserved all=level_names>{move || text::level(at.get() + 1)}</Reserved>
                    </b>
                    " "
                    <span class="tag" class:unused=is_running data-text=text::PAUSED>
                        {move || (!is_running.get()).then_some(text::PAUSED)}
                    </span>
                </span>
                <span aria-live="polite">
                    <Reserved all=all_still_in>{move || still_in(&event.read())}</Reserved>
                </span>
            </div>
            <Clock time widest />
            <div class="ends blinds">
                <b>
                    <Reserved all=all_blinds>{blinds}</Reserved>
                </b>
                <span>
                    <Reserved all=all_next>{next}</Reserved>
                </span>
            </div>
            <p class="unseen" role="status">
                {announcement}
            </p>
            <div class="pair">
                <Button
                    kind=ButtonKind::Plain
                    small=true
                    disabled=Signal::derive(move || at.get() == 0)
                    on_click=move |_| go_to(at.get_untracked().saturating_sub(1))
                >
                    {text::LEVEL_BACK}
                </Button>
                <Button
                    kind=ButtonKind::Plain
                    small=true
                    disabled=Signal::derive(move || at.get() + 1 >= levels.read().len())
                    on_click=move |_| go_to(at.get_untracked() + 1)
                >
                    {text::LEVEL_FORWARD}
                </Button>
            </div>
        </div>
    }
}

/// `children`, in room enough for the largest of `all` that can take their place,
/// at any width and text size. So a change moves nothing around it. The others
/// are laid out in the same place, unseen, also by screen readers.
#[component]
fn Reserved(#[prop(into)] all: Signal<Vec<String>>, children: Children) -> impl IntoView {
    let unseen = move || {
        let one = |text| view! { <span class="unused" data-text=text></span> };
        all.get().into_iter().map(one).collect_view()
    };
    view! {
        <span class="reserved">
            <span>{children()}</span>
            {unseen}
        </span>
    }
}

/// The time left, as large as its place allows. The phone's own text size also
/// scales sizes set in the styles, by an amount the page isn't told. So the size
/// is measured: `widest`, unseen, is what must fit.
#[component]
fn Clock(time: Memo<String>, widest: Memo<&'static str>) -> impl IntoView {
    let place = NodeRef::<html::P>::new();
    let sample = NodeRef::<html::Span>::new();
    let fit = move || {
        if let (Some(Some(place)), Some(Some(sample))) =
            (place.try_get_untracked(), sample.try_get_untracked())
        {
            fit_text(&place, &sample);
        }
    };
    // The page's height counts too, and can change alone.
    let resized = window_event_listener(ev::resize, move |_| fit());
    on_cleanup(move || resized.remove());
    // A change of size, of the place or of the text, such as when the phone is
    // turned. In the next frame: a change of size from in here is an error.
    let on_resize = Closure::<dyn Fn()>::new(move || request_animation_frame(fit)).into_js_value();
    let observer = ResizeObserver::new(on_resize.unchecked_ref()).ok();
    let observer = StoredValue::new_local(observer);
    Effect::new(move || {
        if let (Some(place), Some(sample)) = (place.get(), sample.get()) {
            fit_text(&place, &sample);
            observer.with_value(|observer| {
                if let Some(observer) = observer {
                    observer.observe(&place);
                    observer.observe(&sample);
                }
            });
        }
    });
    on_cleanup(move || {
        observer.with_value(|observer| {
            if let Some(observer) = observer {
                observer.disconnect();
            }
        });
    });
    view! {
        <p class="clock" role="timer" node_ref=place>
            <span>{time}</span>
            <span class="sample" aria-hidden="true" node_ref=sample>
                {widest}
            </span>
        </p>
    }
}

/// How much of the page's height the clock may take.
const HEIGHT_SHARE: f64 = 0.3;

/// The size of text that is measured first, whatever the clock's is.
const FIRST_SIZE: f64 = 100.0;

/// Finds the size for `place` with `sample`. It comes from the room and the text
/// alone, never from the size the clock has now or where it is. So it settles at
/// once, however the browser rounds.
fn fit_text(place: &HtmlElement, sample: &HtmlElement) {
    let page_height = window().inner_height().ok().and_then(|h| h.as_f64());
    let most_height = page_height.unwrap_or(f64::INFINITY) * HEIGHT_SHARE;
    let Some((most_width, _)) = laid_out_size(place) else {
        return;
    };
    // How much of the room text of this size takes: all of it is 1.
    let share_of_room = |size: f64| {
        set_font_size(sample, size);
        let (width, height) = laid_out_size(sample)?;
        Some((width / most_width).max(height / most_height))
    };
    let Some(first) = share_of_room(FIRST_SIZE).filter(|share| *share > 0.0) else {
        return;
    };
    // Text doesn't grow exactly as its size does, so this can be a bit too much.
    let mut size = (FIRST_SIZE / first).floor();
    while size > 1.0 && share_of_room(size).is_some_and(|share| share > 1.0) {
        size -= 1.0;
    }
    if set_font_size(place, size) {
        // It moves what is below it, such as when the phone is turned.
        view_changed();
    }
}

/// The width and height the browser gave it, before rounding. Other ways to ask
/// round it, or depend on where it is on the page.
fn laid_out_size(element: &HtmlElement) -> Option<(f64, f64)> {
    let style = window().get_computed_style(element).ok()??;
    let read = |name| {
        let value = style.get_property_value(name).ok()?;
        value.strip_suffix("px")?.parse::<f64>().ok()
    };
    Some((read("width")?, read("height")?))
}

/// Whether that changed it.
fn set_font_size(element: &HtmlElement, size: f64) -> bool {
    let size = format!("{size}px");
    let style = element.style();
    if style.get_property_value("font-size").ok().as_ref() == Some(&size) {
        return false;
    }
    // Only fails for something that is no size.
    let _ = style.set_property("font-size", &size);
    true
}
