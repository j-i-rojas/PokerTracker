use leptos::prelude::*;
use poker_core::{Cents, format_money, parse_money};
use uuid::Uuid;

use super::form::Form;
use crate::{state::AppState, text};

/// Text with its label above.
#[component]
pub fn TextInput(
    #[prop(into)] label: Signal<String>,
    value: RwSignal<String>,
    /// Puts the cursor here when the sheet it is in opens.
    #[prop(optional)]
    focus: bool,
) -> impl IntoView {
    let id = Uuid::new_v4().to_string();
    view! {
        <div class="field">
            <label for=id.clone()>{label}</label>
            <input
                id=id
                type="text"
                autocomplete="off"
                autocapitalize="words"
                autofocus=focus
                bind:value=value
            />
        </div>
    }
}

/// An amount of money, typed as `10000`, `10.000` or `10,000.50`. Underneath it
/// says how the amount was understood. `value` is `None` while it cannot be
/// read. Setting `value` from outside, as a shortcut button does, changes the
/// text too.
///
/// A blank one is only marked as wrong once a save was refused for it, with
/// `RuleError::BadAmount`. The screen or sheet then goes to the first one marked.
#[component]
pub fn MoneyInput(
    #[prop(into)] label: Signal<String>,
    value: RwSignal<Option<Cents>>,
    /// Leaves the label to screen readers, for a field in a `Row` that already
    /// says what it is.
    #[prop(optional)]
    hide_label: bool,
) -> impl IntoView {
    let state = expect_context::<AppState>();
    let id = Uuid::new_v4().to_string();
    let hint_id = format!("{id}-hint");
    let typed = RwSignal::new(value.get_untracked().map(plain).unwrap_or_default());
    Effect::new(move || {
        let value = value.get();
        if value != parse_money(&typed.read_untracked()).ok() {
            typed.set(value.map(plain).unwrap_or_default());
        }
    });
    let hint = move || hint(&typed.read(), &state.currency());
    let form = expect_context::<Form>();
    let bad =
        move || is_unreadable(&typed.read()) || (form.has_bad_amount() && value.read().is_none());

    view! {
        <div class="field money">
            <label for=id.clone() class:unseen=hide_label>
                {label}
            </label>
            <input
                id=id
                type="text"
                inputmode="decimal"
                autocomplete="off"
                aria-describedby=hint_id.clone()
                aria-invalid=move || bad().to_string()
                prop:value=typed
                on:input:target=move |event| {
                    let text = event.target().value();
                    value.set(parse_money(&text).ok());
                    typed.set(text);
                }
            />
            <p id=hint_id class="hint" class:bad=bad aria-live="polite">
                {hint}
            </p>
        </div>
    }
}

/// The amount as it would be typed: no currency symbol.
fn plain(cents: Cents) -> String {
    format_money(cents, "")
}

fn is_unreadable(typed: &str) -> bool {
    !typed.trim().is_empty() && parse_money(typed).is_err()
}

fn hint(typed: &str, currency: &str) -> String {
    match parse_money(typed) {
        Ok(cents) => format_money(cents, currency),
        Err(_) if typed.trim().is_empty() => text::AMOUNT_BLANK.into(),
        Err(_) => text::AMOUNT_UNREADABLE.into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_hint_says_how_an_amount_was_understood() {
        for typed in ["10000", "10.000", "10,000", " 10,000.00 "] {
            assert_eq!(hint(typed, "$"), "$10,000");
        }
        assert_eq!(hint("10,5", "€"), "€10.50");
        assert_eq!(hint(" ", "$"), text::AMOUNT_BLANK);
        assert_eq!(hint("0.500", "$"), text::AMOUNT_UNREADABLE);
        assert!(!is_unreadable(" "));
        assert!(is_unreadable("ten"));
    }

    #[test]
    fn a_saved_amount_reads_back_the_same() {
        for cents in [1, 50, 1_050, 1_000_000, 1_000_000_000_000] {
            assert_eq!(parse_money(&plain(cents)), Ok(cents));
        }
    }
}
