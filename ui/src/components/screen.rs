use leptos::{context::Provider, html, prelude::*, task::spawn_local};
use poker_core::Action;
use poker_update::Channel;

use super::{
    form::{Form, OtherwiseError},
    nav::BottomNav,
    settle::view_changed,
    update_notice::UpdateNotice,
};
use crate::{state::AppState, text, updates::Updates};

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
    /// One of the four main places: has the bottom navigation, the notice of an
    /// update, and in the PRE app its label.
    #[prop(optional)]
    main_place: bool,
    /// Shows the bottom navigation, for what is one step from a main place.
    #[prop(optional)]
    nav: bool,
    /// A small button beside the title.
    #[prop(optional, into)]
    corner: ViewFn,
    children: Children,
) -> impl IntoView {
    view_changed();
    // An error belongs to the screen it happened on.
    let error = expect_context::<AppState>().error;
    error.set(None);
    let form = Form::new(error);
    // The page element may be the one of the last screen, still scrolled.
    let main = NodeRef::<html::Main>::new();
    main.on_load(|main| main.set_scroll_top(0));
    let app = expect_context::<Updates>().app;
    let pre_label = move || {
        let is_pre = app.read().as_ref()?.channel() == Channel::Pre;
        (main_place && is_pre).then(|| view! { <span class="pre">{text::PRE}</span> })
    };
    let section = match section {
        Section::Cash => "cash",
        Section::Elimination => "elimination",
        Section::Board => "board",
    };
    view! {
        <div class=format!("screen {section}")>
            <main node_ref=main class:tall-actions=form.tall_actions>
                <div class="top">
                    <div>
                        <div class="title">
                            <h1 class:long=move || is_long_title(&title.read())>{title}</h1>
                            {pre_label}
                        </div>
                        {subtitle.map(|subtitle| view! { <p class="sub">{subtitle}</p> })}
                        {move || detail.get().map(|detail| view! { <p class="sub">{detail}</p> })}
                    </div>
                    <div class="corner">{corner.run()}</div>
                </div>
                {main_place.then(|| view! { <UpdateNotice /> })}
                <Provider value=form>{children()}</Provider>
                <OtherwiseError form />
            </main>
            {(nav || main_place).then(|| view! { <BottomNav /> })}
        </div>
    }
}
