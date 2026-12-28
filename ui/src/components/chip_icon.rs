use leptos::prelude::*;

/// A poker chip. With a `label`, such as `1st`, it is larger and shows it.
#[component]
pub fn ChipIcon(
    /// `#rrggbb`
    #[prop(into)]
    color: Signal<String>,
    #[prop(optional)] label: Option<&'static str>,
) -> impl IntoView {
    view! {
        <span class="chip" class:labeled=label.is_some() style:--chip=color>
            {label.map(|label| view! { <span>{label}</span> })}
        </span>
    }
}
