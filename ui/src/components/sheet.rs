use std::time::Duration;

use leptos::{context::Provider, ev::Event, html, prelude::*, task::spawn_local};
use poker_core::{CommandError, Id, RuleError};
use wasm_bindgen::prelude::*;

use super::{
    Actions, Button, ButtonKind, Notice,
    form::{Form, OtherwiseError},
    screen::is_long_title,
    settle::view_changed,
};
use crate::{
    state::{AppState, Change, SaveError},
    text,
};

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
    /// Says which changes are from this sheet.
    id: Id,
    /// Gone once the sheet is.
    alive: StoredValue<()>,
}

impl SheetHandle {
    /// Saves a change and closes the sheet. If it fails, the sheet stays and
    /// shows why, or the screen does if the sheet was closed in the meantime.
    pub fn save(self, change: impl Into<Change> + 'static) {
        self.save_then(change, move || self.close());
    }

    /// Like `save`, but does `then` instead of closing. Not called if the sheet
    /// is gone, so it may use the sheet's own signals.
    pub fn save_then(self, change: impl Into<Change> + 'static, then: impl FnOnce() + 'static) {
        spawn_local(async move {
            let Some(result) = self.state.save(change, self.id).await else {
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
    pub fn refuse(self, error: RuleError) {
        self.form
            .error
            .set(Some(SaveError::Command(CommandError::Rule(error))));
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
    /// Closing it also takes back what it asked to save, if that still waits
    /// for its turn. Otherwise it is saved all the same.
    #[prop(optional)]
    cancels: bool,
    children: impl FnOnce(SheetHandle) -> V + Send + 'static,
) -> impl IntoView {
    view_changed();
    on_cleanup(view_changed);
    let state = expect_context::<AppState>();
    state.error.set(None);
    state.sheet_open.set(true);
    on_cleanup(move || state.sheet_open.set(false));
    let form = Form::new(RwSignal::new(None));
    let sheet = SheetHandle {
        state,
        form,
        on_close,
        id: Id::new_v4(),
        alive: StoredValue::new(()),
    };
    if cancels {
        on_cleanup(move || state.drop_waiting(sheet.id));
    }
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
                    <h2 id=title_id tabindex="-1" class:long=move || is_long_title(&title.read())>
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
            // Shown first. Here it doesn't get the focus when the sheet opens.
            <Notice />
        </dialog>
    }
}

/// How long `Confirm` ignores its button: less than it takes to read the
/// question.
pub const CONFIRM_DELAY: Duration = Duration::from_millis(500);

/// Asks before something that cannot be undone. `children` say what will
/// happen, and `on_confirm` does it with `sheet.save(...)`.
///
/// It can appear under a finger that is tapping twice, so its button does
/// nothing at first. Closing it cancels, unless the change is already being
/// saved.
#[component]
pub fn Confirm(
    #[prop(into)] title: Signal<String>,
    /// What the button that does it says, such as `Delete player`.
    action: &'static str,
    #[prop(into)] on_confirm: Callback<SheetHandle>,
    #[prop(into)] on_close: Callback<()>,
    /// Goes below `children`, such as a table.
    #[prop(optional, into)]
    details: ViewFn,
    children: Children,
) -> impl IntoView {
    view! {
        <Sheet title on_close cancels=true let:sheet>
            <p>{children()}</p>
            {details.run()}
            <Actions>
                <Button kind=ButtonKind::Plain on_click=move |_| sheet.close()>
                    {text::CANCEL}
                </Button>
                <Button
                    kind=ButtonKind::Danger
                    wait=CONFIRM_DELAY
                    on_click=move |_| on_confirm.run(sheet)
                >
                    {action}
                </Button>
            </Actions>
        </Sheet>
    }
}
