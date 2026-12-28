use leptos::{ev::Event, html, prelude::*};
use wasm_bindgen::prelude::*;

use super::{Actions, Button, ButtonKind};
use crate::{state::AppState, text};

#[wasm_bindgen]
extern "C" {
    /// Makes Android's Back button close the sheet. In `MainActivity.kt`.
    #[wasm_bindgen(catch, js_namespace = AndroidSheet, js_name = setOpen)]
    fn set_open(open: bool) -> Result<(), JsValue>;
}

/// A panel over the bottom of the screen. It is open for as long as it is
/// rendered, so `on_close` must stop rendering it. One at a time.
#[component]
pub fn Sheet(
    #[prop(into)] title: Signal<String>,
    /// The close button or Android's Back.
    #[prop(into)]
    on_close: Callback<()>,
    /// Enter, or a `Button` without `on_click`.
    #[prop(optional, into)]
    on_submit: Option<Callback<()>>,
    children: Children,
) -> impl IntoView {
    let error = expect_context::<AppState>().error;
    error.set(None);
    let dialog = NodeRef::<html::Dialog>::new();
    dialog.on_load(|dialog| {
        // Only fails for a dialog that is open or not on the page. This one is
        // neither: `on_load` runs once it is there.
        let _ = dialog.show_modal();
        // Fails outside Android, where there is no Back button to handle.
        let _ = set_open(true);
    });
    on_cleanup(move || {
        error.set(None);
        let _ = set_open(false);
    });
    let close = move |event: Event| {
        event.prevent_default();
        on_close.run(());
    };
    let title_id = uuid::Uuid::new_v4().to_string();
    let labelled_by = title_id.clone();

    view! {
        <dialog class="sheet" node_ref=dialog aria-labelledby=labelled_by on:cancel=close>
            <form on:submit=move |event| {
                event.prevent_default();
                if let Some(on_submit) = on_submit {
                    on_submit.run(());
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
                        on_click=move |_| on_close.run(())
                    >
                        "×"
                    </Button>
                </header>
                {children()}
            </form>
        </dialog>
    }
}

/// Asks before something that cannot be undone. `children` say what will
/// happen. Close it from `on_confirm` once the action worked; if it failed, the
/// reason shows here.
#[component]
pub fn Confirm(
    #[prop(into)] title: Signal<String>,
    /// What the button that does it says, such as `Delete player`.
    action: &'static str,
    #[prop(into)] on_confirm: Callback<()>,
    #[prop(into)] on_close: Callback<()>,
    children: Children,
) -> impl IntoView {
    view! {
        <Sheet title on_close>
            <p>{children()}</p>
            <Actions>
                <Button kind=ButtonKind::Plain on_click=move |_| on_close.run(())>
                    {text::CANCEL}
                </Button>
                <Button kind=ButtonKind::Danger on_click=move |_| on_confirm.run(())>
                    {action}
                </Button>
            </Actions>
        </Sheet>
    }
}
