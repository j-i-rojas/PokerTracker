use leptos::prelude::*;
use poker_core::{DataSummary, RestorePreview};

use super::import::Totals;
use crate::{
    components::{Card, Confirm, SheetHandle},
    state::Replacement,
    text,
};

/// Asks before the previous data takes the place of the current one, showing both.
#[component]
pub fn ConfirmRestore(
    preview: RestorePreview,
    /// The form in Settings has changes that would be lost.
    #[prop(optional)]
    drops_edits: bool,
    #[prop(into)] on_close: Callback<()>,
) -> impl IntoView {
    let RestorePreview {
        previous,
        current,
        turn,
    } = preview;
    let what_happens = match &current {
        None => text::RESTORE_SETS_ASIDE,
        Some(current) if current.is_empty() => text::RESTORE_INTO_EMPTY,
        Some(_) => text::RESTORE_SWAPS,
    };
    let sides: Vec<(&str, DataSummary)> = [
        Some((text::PREVIOUS_DATA, previous)),
        current.map(|current| (text::ON_THIS_PHONE, current)),
    ]
    .into_iter()
    .flatten()
    .collect();
    let totals = move || {
        let sides = sides.clone();
        view! {
            <Card>
                <Totals sides />
            </Card>
        }
    };
    view! {
        <Confirm
            title=text::RESTORE_TITLE
            action=text::RESTORE_CONFIRM
            on_confirm=move |sheet: SheetHandle| sheet.save(Replacement::Restore(turn))
            on_close
            details=totals
        >
            {what_happens}
            {drops_edits.then(|| format!(" {}", text::IMPORT_DROPS_EDITS))}
        </Confirm>
    }
}
