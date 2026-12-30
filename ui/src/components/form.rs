use leptos::{html, prelude::*};
use poker_core::{CommandError, RuleError};
use wasm_bindgen::JsCast;
use web_sys::{HtmlElement, ScrollIntoViewOptions, ScrollLogicalPosition};

use crate::state::{AppState, SaveError};

/// What a `Screen` or `Sheet` shares with what is inside it.
#[derive(Clone, Copy)]
pub(super) struct Form {
    /// Why its last save failed.
    pub error: RwSignal<Option<SaveError>>,
    has_actions: RwSignal<bool>,
    /// The actions have more than their buttons in view.
    pub tall_actions: RwSignal<bool>,
}

impl Form {
    pub fn new(error: RwSignal<Option<SaveError>>) -> Self {
        Self {
            error,
            has_actions: RwSignal::new(false),
            tall_actions: RwSignal::new(false),
        }
    }

    /// Whether the save was refused because an amount cannot be read.
    pub fn has_bad_amount(&self) -> bool {
        self.is_refused_for(RuleError::BadAmount)
    }

    /// Whether the save was refused because of the blind levels or the split,
    /// both made of numbers.
    pub fn has_bad_number(&self) -> bool {
        self.is_refused_for(RuleError::BadLevels) || self.has_bad_split()
    }

    pub fn has_bad_split(&self) -> bool {
        self.is_refused_for(RuleError::BadSplit)
    }

    /// Whether the save was refused because of what a marked field holds.
    fn has_bad_field(&self) -> bool {
        self.has_bad_amount()
            || self.has_bad_number()
            || self.is_refused_for(RuleError::BadCount)
            || self.is_refused_for(RuleError::BadChipSet)
            || self.is_refused_for(RuleError::NotAChipMultiple)
            || self.is_refused_for(RuleError::TooMuchMoney)
    }

    fn is_refused_for(&self, rule: RuleError) -> bool {
        *self.error.read() == Some(SaveError::Command(CommandError::Rule(rule)))
    }
}

/// The buttons that save, side by side, under the reason the last try failed.
/// On a `Screen` they stay in view at the bottom.
#[component]
pub fn Actions(
    /// A line above the buttons, such as `Settings saved.`
    #[prop(optional, into)]
    status: Signal<Option<String>>,
    /// What must be in view with the buttons, such as the sum they confirm.
    #[prop(optional, into)]
    above: Option<ViewFn>,
    children: Children,
) -> impl IntoView {
    let form = expect_context::<Form>();
    form.has_actions.set(true);
    form.tall_actions.set(above.is_some());
    on_cleanup(move || {
        form.has_actions.set(false);
        form.tall_actions.set(false);
    });
    view! {
        <div class="actions">
            {above.map(|above| above.run())}
            <ErrorNote form />
            <p class="status" role="status">{status}</p>
            <div class="buttons">{children()}</div>
        </div>
    }
}

/// The error of a form without `Actions`, so that none is lost.
#[component]
pub(super) fn OtherwiseError(form: Form) -> impl IntoView {
    move || (!form.has_actions.get()).then(|| view! { <ErrorNote form /> })
}

#[component]
fn ErrorNote(form: Form) -> impl IntoView {
    let state = expect_context::<AppState>();
    let note = NodeRef::<html::P>::new();
    Effect::new(move || {
        if form.has_bad_field() {
            // Once the fields are marked. By then the screen may be gone.
            request_animation_frame(move || {
                if let Some(note) = note.try_get_untracked().flatten() {
                    focus_first_bad_field(&note);
                }
            });
        }
    });
    move || {
        let message = state.save_error(&form.error.get()?);
        Some(view! {
            <p class="note pink" role="alert" node_ref=note>
                {message}
            </p>
        })
    }
}

/// Goes to the first marked field of the screen or sheet that `note` is in.
fn focus_first_bad_field(note: &HtmlElement) {
    let Ok(Some(form)) = note.closest("form, main") else {
        return;
    };
    if let Ok(Some(field)) = form.query_selector("input[aria-invalid=true]") {
        // Fails for nothing that is on the page.
        let _ = field.unchecked_ref::<HtmlElement>().focus();
        // In the middle, clear of the buttons at the bottom.
        scroll_to(&field, ScrollLogicalPosition::Center);
    }
}

pub fn scroll_to(field: &web_sys::Element, position: ScrollLogicalPosition) {
    let options = ScrollIntoViewOptions::new();
    options.set_block(position);
    field.scroll_into_view_with_scroll_into_view_options(&options);
}
