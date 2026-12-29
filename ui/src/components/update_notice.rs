use leptos::{prelude::*, task::spawn_local};
use poker_update::Release;

use super::{Button, ButtonKind, settle::view_changed};
use crate::{backend, state::AppState, text, updates::Updates};

/// Says that there is a newer version. The answer can come at any time, so it
/// never appears while a sheet is open or a field is in use. When it does push the
/// rest down, a tap already on its way reaches nothing.
#[component]
pub fn UpdateNotice() -> impl IntoView {
    let newer = expect_context::<Updates>().newer;
    let sheet_open = expect_context::<AppState>().sheet_open;
    let shown = RwSignal::new(newer.get_untracked());
    Effect::new(move || {
        let newer = newer.get();
        if sheet_open.get() || *shown.read_untracked() == newer {
            return;
        }
        // Then the next main screen shows it.
        if newer.is_some() && a_field_is_in_use() {
            return;
        }
        view_changed();
        shown.set(newer);
    });
    view! {
        <div class="update-place" role="status">
            {move || shown.get().map(|release| view! { <Newer release /> })}
        </div>
    }
}

#[component]
fn Newer(release: Release) -> impl IntoView {
    let newer = expect_context::<Updates>().newer;
    let opening = RwSignal::new(false);
    let failed = RwSignal::new(false);
    let title = text::version_available(&release.version.to_string());
    let download = move |_| {
        let apk = release.apk.clone();
        opening.set(true);
        spawn_local(async move {
            let result = backend::open_link(apk).await;
            if opening.is_disposed() {
                return;
            }
            opening.set(false);
            if failed.get_untracked() != result.is_err() {
                view_changed();
                failed.set(result.is_err());
            }
        });
    };
    view! {
        <div class="card pad yellow update">
            <p>
                <b>{title}</b>
                " "
                <span>{text::UPDATE_HELP}</span>
            </p>
            <Show when=move || failed.get()>
                <p class="note" role="alert">
                    {text::NO_BROWSER}
                </p>
            </Show>
            <div class="pair">
                <Button disabled=opening on_click=download>
                    {text::DOWNLOAD}
                </Button>
                <Button kind=ButtonKind::Plain on_click=move |_| newer.set(None)>
                    {text::LATER}
                </Button>
            </div>
        </div>
    }
}

fn a_field_is_in_use() -> bool {
    matches!(
        document().query_selector("input:focus, select:focus"),
        Ok(Some(_))
    )
}
