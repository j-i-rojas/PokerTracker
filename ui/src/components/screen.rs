use leptos::{context::Provider, html, prelude::*};

use super::{
    form::{Form, OtherwiseError},
    nav::BottomNav,
};
use crate::state::AppState;

/// Sets the color of the ground and of the shadows.
#[derive(Clone, Copy, PartialEq)]
pub enum Section {
    /// Green: cash games, and anything that is neither of the others.
    Cash,
    /// Orange-red.
    #[allow(dead_code, reason = "Task 12 builds the elimination screens")]
    Elimination,
    /// Blue: leaderboards and people.
    Board,
}

/// A whole page. Put its main buttons in `Actions`, as the last child.
#[component]
pub fn Screen(
    section: Section,
    #[prop(into)] title: Signal<String>,
    /// A line under the title.
    #[prop(optional, into)]
    subtitle: Option<Signal<String>>,
    /// Shows the bottom navigation, for the places it leads to.
    #[prop(optional)]
    nav: bool,
    children: Children,
) -> impl IntoView {
    // An error belongs to the screen it happened on.
    let error = expect_context::<AppState>().error;
    error.set(None);
    let form = Form::new(error);
    // The page element may be the one of the last screen, still scrolled.
    let main = NodeRef::<html::Main>::new();
    main.on_load(|main| main.set_scroll_top(0));
    let section = match section {
        Section::Cash => "cash",
        Section::Elimination => "elimination",
        Section::Board => "board",
    };
    view! {
        <div class=format!("screen {section}")>
            <main node_ref=main>
                <div>
                    <h1>{title}</h1>
                    {subtitle.map(|subtitle| view! { <p class="sub">{subtitle}</p> })}
                </div>
                <Provider value=form>{children()}</Provider>
                <OtherwiseError form />
            </main>
            {nav.then(|| view! { <BottomNav /> })}
        </div>
    }
}
