use leptos::{context::Provider, html, prelude::*, task::spawn_local};
use poker_core::Action;

use super::{
    form::{Form, OtherwiseError},
    nav::BottomNav,
    settle::view_changed,
};
use crate::state::AppState;

/// Whether a title, with a player's name in it, is made smaller so that it leaves
/// room for the rest and its words stay whole.
pub(super) fn is_long_title(title: &str) -> bool {
    title.chars().count() > "Beto is already counted".chars().count()
}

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

/// A screen that saves and then goes on to something else. By the end of a save
/// the user may have left, and then nothing more must happen. Sheets have their
/// own `SheetHandle`.
#[derive(Clone, Copy)]
pub struct ScreenHandle {
    state: AppState,
    /// Gone once the screen is.
    alive: StoredValue<()>,
}

impl ScreenHandle {
    /// Call it in the body of the screen's component.
    pub fn new() -> Self {
        Self {
            state: expect_context(),
            alive: StoredValue::new(()),
        }
    }

    /// Saves a change and then does `then`, unless the screen is gone. So it
    /// may use the screen's own signals, and navigate. If it fails, the screen
    /// shows why.
    pub fn save_then(self, action: Action, then: impl FnOnce() + 'static) {
        spawn_local(async move {
            if self.state.run(action).await && !self.alive.is_disposed() {
                then();
            }
        });
    }
}

/// A whole page. Put its main buttons in `Actions`, as the last child.
#[component]
pub fn Screen(
    section: Section,
    #[prop(into)] title: Signal<String>,
    /// A line under the title.
    #[prop(optional, into)]
    subtitle: Option<Signal<String>>,
    /// Another line under that one, if there is anything to say.
    #[prop(optional, into)]
    detail: Signal<Option<String>>,
    /// Shows the bottom navigation, for the places it leads to.
    #[prop(optional)]
    nav: bool,
    /// A small button beside the title.
    #[prop(optional, into)]
    corner: ViewFn,
    children: Children,
) -> impl IntoView {
    view_changed();
    // An error belongs to the screen it happened on.
    let state = expect_context::<AppState>();
    state.forget_errors();
    let form = Form::new(state.error);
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
                <div class="top">
                    <div>
                        <h1 class:long=move || is_long_title(&title.read())>{title}</h1>
                        {subtitle.map(|subtitle| view! { <p class="sub">{subtitle}</p> })}
                        {move || detail.get().map(|detail| view! { <p class="sub">{detail}</p> })}
                    </div>
                    {corner.run()}
                </div>
                <Provider value=form>{children()}</Provider>
                <OtherwiseError form />
            </main>
            {nav.then(|| view! { <BottomNav /> })}
        </div>
    }
}
