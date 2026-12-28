use leptos::prelude::*;
use poker_core::{Cents, format_signed};

use crate::{state::AppState, text};

/// A win or a loss, with its sign. For money that is neither, use
/// `format_money` as plain text.
#[component]
pub fn Amount(
    #[prop(into)] cents: Signal<Cents>,
    /// Several people won or lost this much.
    #[prop(optional)]
    each: bool,
) -> impl IntoView {
    let state = expect_context::<AppState>();
    view! {
        <span class="amount" class:up=move || { cents.get() > 0 } class:down=move || { cents.get() < 0 }>
            {move || {
                let amount = format_signed(cents.get(), &state.currency());
                if each { text::each(&amount) } else { amount }
            }}
        </span>
    }
}

/// The figure a card is about, large. Can have words too: `$1,000 missing`.
#[component]
pub fn Big(#[prop(into)] text: Signal<String>) -> impl IntoView {
    view! {
        <p class="big" class:long=move || has_long_word(&text.read())>
            {text}
        </p>
    }
}

/// Whether part of `text` is too wide for a narrow phone at full size. It would
/// be split in two, and half an amount is easy to misread.
fn has_long_word(text: &str) -> bool {
    text.split_whitespace()
        .any(|word| word.chars().count() > "−$1,000,000".chars().count())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_long_figure_is_made_smaller() {
        assert!(!has_long_word("+$999,999"));
        assert!(!has_long_word("$1,000,000 missing from the bank"));
        assert!(has_long_word("$1,000,000,000"));
        assert!(has_long_word("$1,000,000,000 missing"));
    }
}
