use leptos::prelude::*;
use poker_core::ChipKind;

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

/// The first few chips of a set, one over the other. Decoration.
#[component]
pub fn ChipStack(chips: Vec<ChipKind>) -> impl IntoView {
    let chips = chips
        .into_iter()
        .take(4)
        .map(|chip| view! { <ChipIcon color=chip.color /> })
        .collect_view();
    view! { <span class="stack">{chips}</span> }
}
