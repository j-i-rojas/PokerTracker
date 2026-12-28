use std::time::Duration;

use leptos::{ev::MouseEvent, prelude::*};

use super::settle::has_settled;

#[derive(Clone, Copy, Default, PartialEq)]
pub enum ButtonKind {
    /// Yellow: the main thing to do here.
    #[default]
    Main,
    /// The color of the card: everything else.
    Plain,
    /// Pink: deletes something.
    Danger,
}

/// Without `on_click` it submits the sheet it is in, like the keyboard's Enter.
#[component]
pub fn Button(
    #[prop(optional)] kind: ButtonKind,
    /// For use inside a `Row`.
    #[prop(optional)]
    small: bool,
    #[prop(optional, into)] disabled: Signal<bool>,
    /// What a screen reader says, when the text alone is not clear.
    #[prop(optional, into)]
    label: Option<Signal<String>>,
    /// Ignores taps for this long after a screen or sheet opens or closes. With
    /// `DOUBLE_TAP`, for a button that records, closes or leaves something and
    /// can appear where the last tap was.
    #[prop(optional)]
    wait: Option<Duration>,
    #[prop(optional, into)] on_click: Option<Callback<MouseEvent>>,
    children: Children,
) -> impl IntoView {
    view! {
        <button
            type=if on_click.is_some() { "button" } else { "submit" }
            class:plain=kind == ButtonKind::Plain
            class:danger=kind == ButtonKind::Danger
            class:small=small
            disabled=disabled
            aria-label=label
            on:click=move |event| {
                if wait.is_some_and(|wait| !has_settled(wait)) {
                    // Or it would submit the sheet.
                    event.prevent_default();
                } else if let Some(on_click) = on_click {
                    on_click.run(event);
                }
            }
        >
            {children()}
        </button>
    }
}
