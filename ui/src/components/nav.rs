use leptos::prelude::*;
use leptos_router::{components::A, hooks::use_location};

use crate::text;

/// The four main places. `Screen` shows it with `main_place=true`, or `nav=true`.
#[component]
pub fn BottomNav() -> impl IntoView {
    let path = use_location().pathname;
    let places = [
        ("/games", text::GAMES),
        ("/tourneys", text::TOURNEYS),
        ("/players", text::PLAYERS),
        ("/settings", text::SETTINGS),
    ];
    // A second tap would add the same place to the history again, and Back
    // would seem to do nothing.
    let stay = move |event: leptos::ev::MouseEvent, href| {
        if path.get_untracked() == href {
            event.prevent_default();
        }
    };
    view! {
        <nav>
            {places
                .map(|(href, name)| {
                    view! {
                        <A href=href on:click=move |event| stay(event, href)>
                            {name}
                        </A>
                    }
                })
                .collect_view()}
        </nav>
    }
}
