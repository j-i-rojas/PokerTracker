use leptos::prelude::*;

#[derive(Clone, Copy, Default, PartialEq)]
pub enum CardColor {
    /// White, or near black in the dark theme.
    #[default]
    Plain,
    /// The thing to look at first.
    Yellow,
}

/// A box with a hard shadow. Holds `Row`s, or anything else with `pad`.
#[component]
pub fn Card(
    #[prop(optional)] color: CardColor,
    /// Adds space inside. `Row`s bring their own.
    #[prop(optional)]
    pad: bool,
    children: Children,
) -> impl IntoView {
    view! {
        <div class="card" class:pad=pad class:yellow=color == CardColor::Yellow>
            {children()}
        </div>
    }
}

/// A line of a `Card`: `children` at the start and `end` at the right, or
/// below when there is no room for both.
#[component]
pub fn Row(#[prop(optional, into)] end: ViewFn, children: Children) -> impl IntoView {
    view! {
        <div class="row">
            <div class="start">{children()}</div>
            <div class="end">{end.run()}</div>
        </div>
    }
}

/// What a screen shows instead of an empty list: what is missing and, as
/// `children`, what to do first.
#[component]
pub fn Empty(title: &'static str, children: Children) -> impl IntoView {
    view! {
        <Card pad=true>
            <b>{title}</b>
            <p class="sub">{children()}</p>
        </Card>
    }
}
