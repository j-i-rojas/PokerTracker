use std::time::Duration;

use leptos::{context::Provider, ev::Event, html, prelude::*, task::spawn_local};
use poker_core::{Action, CommandError, RuleError};
use wasm_bindgen::prelude::*;

use super::{
    Actions, Button, ButtonKind,
    form::{Form, OtherwiseError},
};
use crate::{state::AppState, text};

#[wasm_bindgen]
extern "C" {
    /// Makes Android's Back button close the sheet. In `MainActivity.kt`.
    #[wasm_bindgen(catch, js_namespace = AndroidSheet, js_name = setOpen)]
    fn set_open(open: bool) -> Result<(), JsValue>;
}

/// One opened sheet, which its buttons save through. A save takes a moment, and
/// by its end the sheet may be closed and another one open. The handle only ever
/// touches its own sheet, so nothing else here needs to care.
#[derive(Clone, Copy)]
pub struct SheetHandle {
    state: AppState,
    form: Form,
    on_close: Callback<()>,
    /// Gone once the sheet is.
    alive: StoredValue<()>,
}

impl SheetHandle {
    /// Saves a change and closes the sheet. If it fails, the sheet stays and
    /// shows why, or the screen does if the sheet was closed in the meantime.
    pub fn save(self, action: Action) {
        self.save_then(action, move || self.close());
    }

    /// Like `save`, but does `then` instead of closing. Not called if the sheet
    /// is gone, so it may use the sheet's own signals.
    pub fn save_then(self, action: Action, then: impl FnOnce() + 'static) {
        spawn_local(async move {
            let Some(result) = self.state.save(action).await else {
                return;
            };
            match result {
                Ok(()) if self.is_open() => {
                    self.form.error.set(None);
                    then();
                }
                Ok(()) => {}
                Err(error) if self.is_open() => self.form.error.set(Some(error)),
                Err(error) => self.state.error.set(Some(error)),
            }
        });
    }

    /// Shows why a change was not even sent, such as an amount that cannot be
    /// read.
    #[allow(dead_code, reason = "Task 10 types amounts in sheets")]
    pub fn refuse(self, error: RuleError) {
        self.form.error.set(Some(CommandError::Rule(error)));
    }

    pub fn close(self) {
        if self.is_open() {
            self.on_close.run(());
        }
    }

    fn is_open(self) -> bool {
        !self.alive.is_disposed()
    }
}

/// A panel over the bottom of the screen. It is open for as long as it is
/// rendered, so `on_close` must stop rendering it, and is for nothing else. One
/// at a time. Take its handle with `let:sheet`.
#[component]
pub fn Sheet<V: IntoView + 'static>(
    #[prop(into)] title: Signal<String>,
    #[prop(into)] on_close: Callback<()>,
    /// Enter, or a `Button` without `on_click`.
    #[prop(optional, into)]
    on_submit: Option<Callback<SheetHandle>>,
    children: impl FnOnce(SheetHandle) -> V + Send + 'static,
) -> impl IntoView {
    let state = expect_context::<AppState>();
    state.error.set(None);
    let form = Form::new(RwSignal::new(None));
    let sheet = SheetHandle {
        state,
        form,
        on_close,
        alive: StoredValue::new(()),
    };
    let dialog = NodeRef::<html::Dialog>::new();
    dialog.on_load(|dialog| {
        // Only fails for a dialog that is open or not on the page. This one is
        // neither: `on_load` runs once it is there.
        let _ = dialog.show_modal();
        // Fails outside Android, where there is no Back button to handle.
        let _ = set_open(true);
    });
    on_cleanup(|| {
        let _ = set_open(false);
    });
    let cancel = move |event: Event| {
        event.prevent_default();
        sheet.close();
    };
    let title_id = uuid::Uuid::new_v4().to_string();
    let labelled_by = title_id.clone();

    view! {
        <dialog class="sheet" node_ref=dialog aria-labelledby=labelled_by on:cancel=cancel>
            <form on:submit=move |event| {
                event.prevent_default();
                if let Some(on_submit) = on_submit {
                    on_submit.run(sheet);
                }
            }>
                <header>
                    // Takes the focus unless a field asks for it: a keyboard
                    // that opens by itself would cover the rest.
                    <h2 id=title_id tabindex="-1">
                        {title}
                    </h2>
                    <Button
                        kind=ButtonKind::Plain
                        small=true
                        label=text::CLOSE
                        on_click=move |_| sheet.close()
                    >
                        "×"
                    </Button>
                </header>
                <Provider value=form>{children(sheet)}</Provider>
                <OtherwiseError form />
            </form>
        </dialog>
    }
}

/// How long `Confirm` ignores its button. More than between the taps of a
/// double tap, and less than it takes to read the question.
const CONFIRM_DELAY: Duration = Duration::from_millis(500);

/// Asks before something that cannot be undone. `children` say what will
/// happen, and `on_confirm` does it with `sheet.save(...)`.
///
/// It can appear under a finger that is tapping twice, so its button does
/// nothing at first.
#[component]
pub fn Confirm(
    #[prop(into)] title: Signal<String>,
    /// What the button that does it says, such as `Delete player`.
    action: &'static str,
    #[prop(into)] on_confirm: Callback<SheetHandle>,
    #[prop(into)] on_close: Callback<()>,
    children: Children,
) -> impl IntoView {
    let ready = StoredValue::new(false);
    // Counted from when it is seen, which on a slow phone is later than now.
    request_animation_frame(move || {
        set_timeout(
            move || {
                ready.try_set_value(true);
            },
            CONFIRM_DELAY,
        );
    });
    let confirm = move |sheet| {
        if ready.get_value() {
            on_confirm.run(sheet);
        }
    };
    view! {
        <Sheet title on_close let:sheet>
            <p>{children()}</p>
            <Actions>
                <Button kind=ButtonKind::Plain on_click=move |_| sheet.close()>
                    {text::CANCEL}
                </Button>
                <Button kind=ButtonKind::Danger on_click=move |_| confirm(sheet)>
                    {action}
                </Button>
            </Actions>
        </Sheet>
    }
}
