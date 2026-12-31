//! What the TV shows, and the way there. `Cast.kt` does the connecting, and only
//! hears from here what to send. A failure of casting never disturbs the rest.

use leptos::prelude::*;
use poker_core::{AppData, Id};
use poker_tv::{Message, Screen, VERSION, encode};
use serde::Deserialize;
use wasm_bindgen::prelude::*;
use web_sys::{Storage, js_sys::Reflect};

use crate::{
    clock,
    tv_screen::{Shown, tv_screen},
};

#[wasm_bindgen]
extern "C" {
    // In `Cast.kt`. All fail outside Android, where there is no TV.
    #[wasm_bindgen(catch, js_namespace = AndroidCast, js_name = available)]
    fn is_available() -> Result<bool, JsValue>;
    #[wasm_bindgen(catch, js_namespace = AndroidCast)]
    fn state() -> Result<String, JsValue>;
    #[wasm_bindgen(catch, js_namespace = AndroidCast)]
    fn choose() -> Result<(), JsValue>;
    #[wasm_bindgen(catch, js_namespace = AndroidCast)]
    fn send(text: &str) -> Result<(), JsValue>;
    #[wasm_bindgen(catch, js_namespace = AndroidCast)]
    fn stop() -> Result<(), JsValue>;
}

/// Where `shown` is kept, for a page that is loaded again while the TV goes on.
const KEPT_AS: &str = "tv-shows";

/// How things are with the TV, as `Cast.kt` tells it.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum Link {
    Off,
    Connecting {
        tv: String,
    },
    /// `cast` is the ID of this cast, by which the TV's page knows it.
    On {
        tv: String,
        cast: String,
    },
    /// The TV goes on by itself, and is looked for.
    Lost {
        tv: String,
    },
    /// Android was not allowed to look for TVs.
    Refused,
    /// The TV was let go of, but may still show the page.
    Unreachable {
        tv: String,
    },
}

/// Get it with `expect_context::<Cast>()`.
#[derive(Clone, Copy)]
pub struct Cast {
    pub is_available: bool,
    pub link: RwSignal<Link>,
    /// What the TV shows, or would if it could be reached.
    pub shown: RwSignal<Option<Shown>>,
    /// What to show on the TV that is being chosen. If none is, nothing changes.
    first: StoredValue<Option<Shown>>,
}

impl Cast {
    /// Call it once: it is what `Cast.kt` talks to.
    pub fn new() -> Self {
        let link = state().ok().and_then(|state| read_link(&state));
        let cast = Self {
            is_available: is_available().unwrap_or(false),
            link: RwSignal::new(link.unwrap_or(Link::Off)),
            shown: RwSignal::new(kept()),
            first: StoredValue::new(None),
        };
        let changed = Closure::<dyn Fn(String)>::new(move |event: String| {
            if let Some(link) = read_link(&event) {
                cast.changed(link);
            }
        });
        // Only fails for something that is no object.
        let _ = Reflect::set(&window(), &"castChanged".into(), &changed.into_js_value());
        cast
    }

    fn changed(self, link: Link) {
        // Only said of a TV that was just chosen.
        if matches!(link, Link::Connecting { .. })
            && let Some(first) = self.first.try_update_value(Option::take).flatten()
        {
            self.show(first);
        }
        self.link.set(link);
    }

    /// Lists the TVs. The one that is chosen shows `first`.
    pub fn choose(self, first: Shown) {
        self.first.set_value(Some(first));
        let _ = choose();
    }

    pub fn show(self, shown: Shown) {
        keep(shown);
        self.shown.set(Some(shown));
    }

    pub fn stop(self) {
        let _ = stop();
    }

    /// Whether the TV is showing this elimination right now.
    pub fn has_clock_of(self, event: Id) -> bool {
        matches!(*self.link.read(), Link::On { .. })
            && *self.shown.read() == Some(Shown::Elimination(event))
    }

    /// From now on, sends the TV what it is to show, on connecting and whenever
    /// that changes. Call it once there is data, or the TV would show none.
    pub fn follow(self, data: RwSignal<AppData>) {
        let cast = Memo::new(move |_| match &*self.link.read() {
            Link::On { cast, .. } => Some(cast.clone()),
            _ => None,
        });
        // The time isn't in it, since the TV counts by itself.
        let to_send = Memo::new(move |_| {
            let cast = cast.get()?;
            let screen = self.shown.get().map_or(Screen::Empty, |shown| {
                tv_screen(&data.read(), shown, clock::this_year())
            });
            Some((cast, screen))
        });
        Effect::new(move || {
            if let Some((cast, screen)) = to_send.get() {
                let message = Message {
                    v: VERSION,
                    cast,
                    now_ms: clock::now_ms(),
                    screen,
                };
                let _ = send(&encode(message));
            }
        });
    }
}

fn read_link(event: &str) -> Option<Link> {
    serde_json::from_str(event).ok()
}

fn storage() -> Option<Storage> {
    window().local_storage().ok()?
}

fn kept() -> Option<Shown> {
    serde_json::from_str(&storage()?.get_item(KEPT_AS).ok()??).ok()
}

fn keep(shown: Shown) {
    if let (Some(storage), Ok(shown)) = (storage(), serde_json::to_string(&shown)) {
        // If it can't be kept, a page that is loaded again shows nothing on the TV
        // until the next tap.
        let _ = storage.set_item(KEPT_AS, &shown);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_what_the_phone_says() {
        let tv = || "Den \"TV\"".to_owned();
        for (event, link) in [
            (r#"{"state":"off"}"#, Link::Off),
            (
                r#"{"state":"connecting","tv":"Den \"TV\""}"#,
                Link::Connecting { tv: tv() },
            ),
            (
                r#"{"state":"on","tv":"Den \"TV\"","cast":"1234"}"#,
                Link::On {
                    tv: tv(),
                    cast: "1234".into(),
                },
            ),
            (
                r#"{"state":"lost","tv":"Den \"TV\""}"#,
                Link::Lost { tv: tv() },
            ),
            (r#"{"state":"refused"}"#, Link::Refused),
            (
                r#"{"state":"unreachable","tv":"Den \"TV\""}"#,
                Link::Unreachable { tv: tv() },
            ),
        ] {
            assert_eq!(read_link(event), Some(link), "{event}");
        }
        assert_eq!(read_link("{}"), None);
    }
}
