use leptos::{html, prelude::*, task::spawn_local};
use poker_update::Channel;
use web_sys::ScrollLogicalPosition;

use crate::{
    backend,
    components::{Actions, Button, ButtonKind, Card, Sheet, scroll_to, view_changed},
    text,
    updates::{self, Updates},
};

/// In Settings: the version, and the way to the other app.
#[component]
pub fn ThisApp() -> impl IntoView {
    let app = expect_context::<Updates>().app;
    move || {
        let app = app.get()?;
        let other = match app.channel() {
            Channel::Stable => view! { <TryPre /> }.into_any(),
            Channel::Pre => view! { <GoBack /> }.into_any(),
        };
        Some(view! {
            <div>
                <h2>{text::THIS_APP}</h2>
                <small>{text::version(&app.version)}</small>
            </div>
            {other}
        })
    }
}

#[component]
fn TryPre() -> impl IntoView {
    let asking = RwSignal::new(false);
    view! {
        <div class="pair">
            <Button kind=ButtonKind::Plain on_click=move |_| asking.set(true)>
                {text::TRY_PRE}
            </Button>
        </div>
        {move || asking.get().then(|| view! { <TryPreSheet on_close=move |()| asking.set(false) /> })}
    }
}

#[component]
fn TryPreSheet(#[prop(into)] on_close: Callback<()>) -> impl IntoView {
    let download = Download::new(Channel::Pre);
    view! {
        <Sheet title=text::TRY_PRE on_close let:sheet>
            <p>
                <b>{text::PRE_MAY_BREAK}</b>
                " "
                {text::PRE_MAY_BREAK_HELP}
            </p>
            <Problem download />
            <Actions status=download.status()>
                <Button kind=ButtonKind::Plain on_click=move |_| sheet.close()>
                    {text::CANCEL}
                </Button>
                <Button
                    disabled=download.looking
                    on_click=move |_| download.start(move || sheet.close())
                >
                    {text::DOWNLOAD_PRE}
                </Button>
            </Actions>
        </Sheet>
    }
}

#[component]
fn GoBack() -> impl IntoView {
    let download = Download::new(Channel::Stable);
    // What it says can come up behind the buttons at the bottom.
    let answer = NodeRef::<html::Div>::new();
    Effect::new(move |before: Option<()>| {
        download.looking.track();
        download.problem.track();
        if before.is_some() {
            request_animation_frame(move || {
                if let Some(answer) = answer.try_get_untracked().flatten() {
                    scroll_to(&answer, ScrollLogicalPosition::Nearest);
                }
            });
        }
    });
    view! {
        <Card pad=true>
            <div class="fields">
                <p>
                    <b>{text::THIS_IS_PRE}</b>
                    " "
                    {text::THIS_IS_PRE_HELP}
                </p>
                <Button
                    kind=ButtonKind::Plain
                    disabled=download.looking
                    on_click=move |_| download.start(|| ())
                >
                    {text::DOWNLOAD_STABLE}
                </Button>
                <div class="answer" node_ref=answer>
                    <p class="progress" role="status">
                        {download.status()}
                    </p>
                    <Problem download />
                </div>
            </div>
        </Card>
    }
}

/// Finds the newest release of the other app and has the browser download it. Once
/// its sheet or screen is gone, it does nothing more.
#[derive(Clone, Copy)]
struct Download {
    channel: Channel,
    looking: RwSignal<bool>,
    problem: RwSignal<Option<&'static str>>,
}

impl Download {
    fn new(channel: Channel) -> Self {
        Self {
            channel,
            looking: RwSignal::new(false),
            problem: RwSignal::new(None),
        }
    }

    fn status(self) -> Signal<Option<String>> {
        Signal::derive(move || self.looking.get().then(|| text::LOOKING.to_string()))
    }

    /// Does `then` once the browser has it.
    fn start(self, then: impl FnOnce() + 'static) {
        if self.looking.get_untracked() {
            return;
        }
        self.looking.set(true);
        self.problem.set(None);
        spawn_local(async move {
            let release = updates::find(self.channel).await;
            if self.looking.is_disposed() {
                return;
            }
            let problem = match release {
                None => Some(match self.channel {
                    Channel::Pre => text::NO_PRE,
                    Channel::Stable => text::NO_STABLE,
                }),
                Some(release) => {
                    let opened = backend::open_link(release.apk).await;
                    opened.is_err().then_some(text::NO_BROWSER)
                }
            };
            if self.looking.is_disposed() {
                return;
            }
            view_changed();
            self.looking.set(false);
            self.problem.set(problem);
            if problem.is_none() {
                then();
            }
        });
    }
}

#[component]
fn Problem(download: Download) -> impl IntoView {
    move || {
        download.problem.get().map(|problem| {
            view! {
                <p class="note pink" role="alert">
                    {problem}
                </p>
            }
        })
    }
}
