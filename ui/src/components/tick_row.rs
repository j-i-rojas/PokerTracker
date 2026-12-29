use leptos::prelude::*;

/// A line of a `Card` to tick, all of it one target. It shows `checked` and
/// nothing else, so if `on_toggle` saves and fails, the tick stays as it was.
#[component]
pub fn TickRow(
    #[prop(into)] checked: Signal<bool>,
    /// Gets the state asked for.
    #[prop(into)]
    on_toggle: Callback<bool>,
    #[prop(optional, into)] end: ViewFn,
    /// Goes below the text.
    #[prop(optional, into)]
    note: ViewFn,
    children: Children,
) -> impl IntoView {
    view! {
        <label class="row tick">
            <span class="start">
                <input
                    type="checkbox"
                    prop:checked=checked
                    on:change:target=move |event| {
                        let wanted = event.target().checked();
                        event.target().set_checked(checked.get_untracked());
                        on_toggle.run(wanted);
                    }
                />
                <span>
                    <b>{children()}</b>
                    {move || note.run()}
                </span>
            </span>
            <span class="end">{move || end.run()}</span>
        </label>
    }
}
