use leptos::{prelude::*, task::spawn_local};
use leptos_router::hooks::use_location;
use poker_core::{DataSummary, Id, ImportPreview as Preview};

use super::{
    settings::SettingsEdits,
    shared::{go_back, use_replace},
};
use crate::{
    backend, clock,
    components::{Actions, Button, ButtonKind, Card, Confirm, Screen, Section, SheetHandle},
    state::{AppState, Replacement},
    text,
};

const SETTINGS: &str = "/settings";
/// The address of `ImportPreview`. Only Settings leads there.
pub const IMPORT: &str = "/settings/import";

/// Shows what is in the picked file, before it replaces everything. Leaving
/// drops the file.
#[component]
pub fn ImportPreview() -> impl IntoView {
    let state = expect_context::<AppState>();
    on_cleanup(move || {
        state.preview.set(None);
        spawn_local(async {
            // If it fails, the file only waits for nothing: no screen can
            // confirm it any more, and the next pick replaces it.
            let _ = backend::cancel_import().await;
        });
    });
    match state.preview.get_untracked() {
        Some(preview) => view! { <Picked preview /> }.into_any(),
        None => {
            use_replace()(SETTINGS);
            ().into_any()
        }
    }
}

#[component]
fn Picked(preview: Preview) -> impl IntoView {
    let state = expect_context::<AppState>();
    let drops_edits = expect_context::<SettingsEdits>().exist();
    let nothing_to_lose = preview.current.is_empty();
    let asking = RwSignal::new(false);

    // Leaving takes it back, unless it is already being done.
    let asker = Id::new_v4();
    on_cleanup(move || state.drop_waiting(asker));
    let import = move |_| {
        if !nothing_to_lose {
            asking.set(true);
            return;
        }
        spawn_local(async move {
            if let Some(result) = state.save(Replacement::Import, asker).await {
                state.error.set(result.err());
            }
        });
    };
    // A second tap, before the screen is gone, would go back twice.
    let left = StoredValue::new(false);
    let cancel = move |_| {
        if !left.get_value() {
            left.set_value(true);
            go_back(1);
        }
    };

    view! {
        <Screen section=Section::Cash title=text::IMPORT_DATA>
            <p>
                {if nothing_to_lose { text::IMPORT_INTO_EMPTY } else { text::IMPORT_REPLACES }}
            </p>
            <Card>
                <Totals preview />
            </Card>
            {drops_edits.then(|| view! { <p>{text::IMPORT_DROPS_EDITS}</p> })}
            <Actions>
                <Button kind=ButtonKind::Plain on_click=cancel>
                    {text::CANCEL}
                </Button>
                <Button on_click=import>{text::IMPORT_THIS_FILE}</Button>
            </Actions>
            <Show when=move || asking.get()>
                <Confirm
                    title=text::REPLACE_TITLE
                    action=text::REPLACE_DATA
                    on_confirm=|sheet: SheetHandle| sheet.save(Replacement::Import)
                    on_close=move |()| asking.set(false)
                >
                    {text::REPLACE_HELP}
                </Confirm>
            </Show>
        </Screen>
    }
}

/// What the file and the phone hold, side by side.
#[component]
fn Totals(preview: Preview) -> impl IntoView {
    let latest = |of: &DataSummary| of.latest.map_or(text::NONE.into(), clock::day);
    let Preview { incoming, current } = preview;
    let count = |name, of: fn(&DataSummary) -> usize| {
        let numbers = [&incoming, &current].map(|side| of(side).to_string());
        (name, numbers)
    };
    let rows = [
        count(text::PLAYERS, |side| side.players),
        count(text::CASH_GAMES, |side| side.cash_games),
        count(text::CASH_TOURNEYS, |side| side.cash_tourneys),
        count(text::ELIMINATION_TOURNEYS, |side| side.eliminations),
        (text::LATEST_GAME, [&incoming, &current].map(latest)),
    ];
    let row = |(name, [file, phone]): (&'static str, [String; 2])| {
        view! {
            <tr>
                <th scope="row">{name}</th>
                <td>{file}</td>
                <td>{phone}</td>
            </tr>
        }
    };
    view! {
        <table class="compare">
            <thead>
                <tr>
                    <th></th>
                    <th scope="col">{text::IN_THE_FILE}</th>
                    <th scope="col">{text::ON_THIS_PHONE}</th>
                </tr>
            </thead>
            <tbody>{rows.map(row).collect_view()}</tbody>
        </table>
    }
}

/// Once everything was replaced, goes to Settings, where the user is told and
/// can undo it. Any other screen would show, or edit, what is no longer there.
#[component]
pub fn LeaveOldData() -> impl IntoView {
    let state = expect_context::<AppState>();
    let path = use_location().pathname;
    let replace = use_replace();
    Effect::new(move |before: Option<()>| {
        state.replacements.track();
        if before.is_none() {
            return;
        }
        match path.get_untracked().as_str() {
            SETTINGS => {}
            // Settings is the screen before it.
            IMPORT => go_back(1),
            _ => replace(SETTINGS),
        }
    });
}
