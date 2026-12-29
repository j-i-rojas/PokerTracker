use chrono::NaiveDate;
use leptos::html;
use leptos::prelude::*;
use poker_core::{Cents, Id, MAX_BUY_IN, format_money, parse_count, parse_money, parse_whole};
use uuid::Uuid;
use wasm_bindgen::JsCast;
use web_sys::{HtmlInputElement, ScrollLogicalPosition};

use super::form::{Form, scroll_to};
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

/// A day, picked in the phone's calendar. There always is one: clearing it
/// brings back the one before.
#[component]
pub fn DateInput(#[prop(into)] label: Signal<String>, value: RwSignal<NaiveDate>) -> impl IntoView {
    let id = Uuid::new_v4().to_string();
    view! {
        <div class="field">
            <label for=id.clone()>{label}</label>
            <input
                id=id
                type="date"
                prop:value=move || value.get().to_string()
                on:change:target=move |event| {
                    match event.target().value().parse() {
                        Ok(date) => value.set(date),
                        Err(_) => event.target().set_value(&value.get_untracked().to_string()),
                    }
                }
            />
        </div>
    }
}

/// One of `options`, such as a player: an ID and its name each. `problem` says
/// what is wrong with the choice, and each time it is set the field is brought
/// into view.
#[component]
pub fn Select(
    #[prop(into)] label: Signal<String>,
    value: RwSignal<Option<Id>>,
    #[prop(into)] options: Signal<Vec<(Id, String)>>,
    /// What it says while nothing is chosen.
    none: &'static str,
    /// Lets the user choose `none`.
    #[prop(optional)]
    optional: bool,
    #[prop(optional, into)] problem: Signal<Option<String>>,
) -> impl IntoView {
    let id = Uuid::new_v4().to_string();
    let hint_id = format!("{id}-hint");
    let select = NodeRef::<html::Select>::new();
    Effect::new(move || {
        if problem.read().is_some()
            && let Some(select) = select.get()
        {
            // Fails for nothing that is on the page.
            let _ = select.focus();
            scroll_to(&select, ScrollLogicalPosition::Center);
        }
    });
    let list = move || {
        let option = |(id, name): (Id, String)| {
            view! {
                <option value=id.to_string() prop:selected=move || value.get() == Some(id)>
                    {name}
                </option>
            }
        };
        options.get().into_iter().map(option).collect_view()
    };
    view! {
        <div class="field">
            <label for=id.clone()>{label}</label>
            <select
                id=id
                node_ref=select
                aria-describedby=hint_id.clone()
                aria-invalid=move || problem.read().is_some().to_string()
                on:change:target=move |event| value.set(event.target().value().parse().ok())
            >
                <option value="" disabled=!optional prop:selected=move || value.read().is_none()>
                    {none}
                </option>
                {list}
            </select>
            <p id=hint_id class="hint bad" aria-live="polite">
                {problem}
            </p>
        </div>
    }
}

/// How many chips of a color, for a `Row`. Holds what was typed: read it with
/// `parse_count`. Enter goes to the next one.
#[component]
pub fn CountInput(#[prop(into)] label: String, value: RwSignal<String>) -> impl IntoView {
    let hint_id = Uuid::new_v4().to_string();
    let bad = move || parse_count(&value.read()).is_err();
    let select = SelectOnTap::new();
    view! {
        <div class="field count">
            <input
                type="text"
                inputmode="numeric"
                enterkeyhint="next"
                autocomplete="off"
                placeholder="0"
                aria-label=label
                aria-describedby=hint_id.clone()
                aria-invalid=move || bad().to_string()
                bind:value=value
                on:focus=move |_| select.focused()
                on:click:target=move |event| select.tapped(&event.target())
                on:keydown:target=move |event| {
                    if event.key() == "Enter" {
                        go_to_next_field(&event.target());
                    }
                }
            />
            <p id=hint_id class="hint bad" aria-live="polite">
                {move || bad().then_some(text::COUNT_UNREADABLE)}
            </p>
        </div>
    }
}

/// A whole number from 1 to `max`, such as a blind. It shows `value`, which holds
/// what was typed, and nothing else: read that with `parse_whole`. A blank one is
/// only marked as wrong once a save was refused for the levels or the split.
#[component]
pub fn NumberInput(
    #[prop(into)] label: String,
    /// What it says above the field, if `label` has more than fits there.
    #[prop(optional)]
    short_label: Option<&'static str>,
    /// Leaves the label to screen readers, for a field in a `Row` that already
    /// says what it is.
    #[prop(optional)]
    hide_label: bool,
    #[prop(into)] value: Signal<String>,
    #[prop(into)] on_input: Callback<String>,
    max: u32,
    /// What is wrong with a number that is fine by itself. If blank, the field is
    /// only marked.
    #[prop(optional, into)]
    problem: Signal<Option<&'static str>>,
    /// What a blank field means, if that is fine.
    #[prop(optional)]
    blank: Option<&'static str>,
) -> impl IntoView {
    let id = Uuid::new_v4().to_string();
    let hint_id = format!("{id}-hint");
    let form = expect_context::<Form>();
    let hint = Memo::new(move |_| {
        let typed = value.read();
        let is_wrong = if typed.trim().is_empty() {
            blank.is_none() && form.has_bad_number()
        } else {
            !parse_whole(&typed).is_some_and(|number| (1..=max).contains(&number))
        };
        if is_wrong {
            Some(text::whole_number(max))
        } else {
            problem.get().map(str::to_string)
        }
    });
    let select = SelectOnTap::new();
    view! {
        <div class="field number">
            <label for=id.clone() class:unseen=hide_label>
                {short_label.map_or_else(|| label.clone(), str::to_string)}
            </label>
            <input
                id=id
                type="text"
                inputmode="numeric"
                autocomplete="off"
                placeholder=blank
                aria-label=short_label.map(|_| label)
                aria-describedby=hint_id.clone()
                aria-invalid=move || hint.read().is_some().to_string()
                prop:value=value
                on:focus=move |_| select.focused()
                on:click:target=move |event| select.tapped(&event.target())
                on:input:target=move |event| on_input.run(event.target().value())
            />
            <p id=hint_id class="hint bad" aria-live="polite">
                {hint}
            </p>
        </div>
    }
}

/// Puts the cursor in the next `CountInput`, or closes the keyboard after the
/// last.
fn go_to_next_field(from: &HtmlInputElement) {
    let Ok(fields) = document().query_selector_all(".count > input") else {
        return;
    };
    let fields: Vec<HtmlInputElement> = (0..fields.length())
        .filter_map(|i| fields.get(i)?.dyn_into().ok())
        .collect();
    let at = fields.iter().position(|field| field == from);
    // Neither fails for something that is on the page.
    let _ = match at.and_then(|at| fields.get(at + 1)) {
        Some(next) => {
            next.select();
            next.focus()
        }
        None => from.blur(),
    };
}

/// The tap that enters a field selects what it holds, so that typing replaces
/// it. Later taps move the cursor as usual. Selecting on `focus` alone does not
/// last: the tap then puts the cursor somewhere.
#[derive(Clone, Copy)]
struct SelectOnTap(StoredValue<bool>);

impl SelectOnTap {
    fn new() -> Self {
        Self(StoredValue::new(false))
    }

    fn focused(self) {
        self.0.set_value(true);
    }

    fn tapped(self, field: &HtmlInputElement) {
        if self.0.get_value() {
            self.0.set_value(false);
            field.select();
        }
    }
}

/// An amount of money, typed as `10000`, `10.000` or `10,000.50`. Underneath it
/// says how the amount was understood. `value` is `None` while it cannot be
/// read. Setting `value` from outside, as a shortcut button does, changes the
/// text too.
///
/// One that is out of range is marked as wrong. A blank one is only marked as wrong once a save was refused for it, with
/// `RuleError::BadAmount`. The screen or sheet then goes to the first one marked.
#[component]
pub fn MoneyInput(
    #[prop(into)] label: Signal<String>,
    value: RwSignal<Option<Cents>>,
    /// The most it can be, unless `check` says so.
    #[prop(default = MAX_BUY_IN)]
    max: Cents,
    /// Leaves the label to screen readers, for a field in a `Row` that already
    /// says what it is.
    #[prop(optional)]
    hide_label: bool,
    /// Says what is wrong with an amount that can be read, if anything. The
    /// field then only shows problems: saying how the amount was understood is
    /// left to whoever uses it.
    #[prop(optional, into)]
    check: Option<Callback<Cents, Option<String>>>,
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
    let problem = Memo::new(move |_| {
        let value = value.get()?;
        match check {
            Some(check) => check.run(value),
            None => (!(1..=max).contains(&value))
                .then(|| text::amount_up_to(&format_money(max, &state.currency()))),
        }
    });
    let hint = move || {
        if let Some(problem) = problem.get() {
            return problem;
        }
        if check.is_some() && value.read().is_some() {
            return String::new();
        }
        hint(&typed.read(), &state.currency())
    };
    let form = expect_context::<Form>();
    let bad = move || {
        is_unreadable(&typed.read())
            || problem.read().is_some()
            || (form.has_bad_amount() && value.read().is_none())
    };
    let select = SelectOnTap::new();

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
                class:long=move || { typed.read().chars().count() > "1,000,000".len() }
                prop:value=typed
                on:focus=move |_| select.focused()
                on:click:target=move |event| select.tapped(&event.target())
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
