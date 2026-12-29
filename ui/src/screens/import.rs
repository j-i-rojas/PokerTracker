use leptos::{prelude::*, task::spawn_local};
use leptos_router::hooks::use_location;
use poker_core::{DataSummary, Id, ImportPreview as Preview};

use super::{
    settings::SettingsEdits,
    shared::{go_back, use_replace},
};
use crate::{
    backend, clock,
    components::{
        Actions, Button, ButtonKind, Card, CardColor, Confirm, Screen, Section, SheetHandle,
    },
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
    let is_empty = preview.current.is_empty();
    let explanation = if is_empty {
        text::IMPORT_INTO_EMPTY
    } else {
        text::IMPORT_REPLACES
    };
    // The one backup there is makes room for a new one, but not for empty data.
    let warning = match preview.has_backup {
        _ if is_empty => None,
        Some(false) => None,
        Some(true) => Some(text::IMPORT_ERASES_BACKUP),
        None => Some(text::IMPORT_MAY_ERASE_BACKUP),
    };
    let keeps_backup = is_empty && preview.has_backup == Some(true);
    let asking = RwSignal::new(false);

    // Leaving takes it back, unless it is already being done.
    let asker = Id::new_v4();
    on_cleanup(move || state.drop_waiting(asker));
    let import = move |_| {
        if !is_empty {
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
            <p>{explanation}</p>
            {warning
                .map(|warning| {
                    view! {
                        <Card color=CardColor::Pink pad=true>
                            <p>{warning}</p>
                        </Card>
                    }
                })}
            {keeps_backup.then(|| view! { <p>{text::IMPORT_KEEPS_BACKUP}</p> })}
            <Card>
                <Totals sides=vec![
                    (text::IN_THE_FILE, preview.incoming),
                    (text::ON_THIS_PHONE, preview.current),
                ] />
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
                    {warning
                        .map_or(
                            text::REPLACE_HELP.to_string(),
                            |warning| format!("{} {warning}", text::REPLACE_HELP),
                        )}
                </Confirm>
            </Show>
        </Screen>
    }
}

/// What each of `sides` holds, next to each other under their names.
#[component]
pub fn Totals(sides: Vec<(&'static str, DataSummary)>) -> impl IntoView {
    let names: Vec<_> = sides
        .iter()
        .map(|(name, _)| view! { <th scope="col">{*name}</th> })
        .collect();
    let count = |of: fn(&DataSummary) -> usize| move |side: &DataSummary| of(side).to_string();
    let latest = |side: &DataSummary| side.latest.map_or(text::NONE.into(), clock::day);
    let row = |name: &'static str, of: &dyn Fn(&DataSummary) -> String| {
        let cells = sides.iter().map(|(_, side)| view! { <td>{of(side)}</td> });
        let cells = cells.collect_view();
        view! {
            <tr>
                <th scope="row">{name}</th>
                {cells}
            </tr>
        }
    };
    let rows = [
        row(text::PLAYERS, &count(|side| side.players)),
        row(text::CASH_GAMES, &count(|side| side.cash_games)),
        row(text::CASH_TOURNEYS, &count(|side| side.cash_tourneys)),
        row(text::ELIMINATION_TOURNEYS, &count(|side| side.eliminations)),
        row(text::LATEST_GAME, &latest),
    ];
    view! {
        <table class="compare">
            <thead>
                <tr>
                    <th></th>
                    {names}
                </tr>
            </thead>
            <tbody>{rows.collect_view()}</tbody>
        </table>
    }
}

/// Once everything was replaced, goes to Settings, where the user is told and
/// may take it back. Any other screen would show, or edit, what is no longer there.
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
