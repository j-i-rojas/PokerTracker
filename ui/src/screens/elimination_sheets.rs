//! What can change about an elimination tourney at any time, each in a sheet.

use leptos::prelude::*;
use poker_core::{Action, Elimination, Stage};

use super::shared::ItemPage;
use crate::{
    components::{
        Actions, Button, ButtonKind, Confirm, DateInput, Sheet, SheetHandle, SplitEditor,
        TextInput, read_split, type_split,
    },
    text,
};

#[derive(Clone, Copy, PartialEq)]
pub enum EventSheet {
    /// Leads to the others.
    Edit,
    Details,
    Split,
    Delete,
}

/// The one that is `open`, if any.
#[component]
pub fn EventSheets(event: Memo<Elimination>, open: RwSignal<Option<EventSheet>>) -> impl IntoView {
    let on_close = move |()| open.set(None);
    move || {
        Some(match open.get()? {
            EventSheet::Edit => view! { <EditSheet event open /> }.into_any(),
            EventSheet::Details => view! { <DetailsSheet event on_close /> }.into_any(),
            EventSheet::Split => view! { <SplitSheet event on_close /> }.into_any(),
            EventSheet::Delete => view! { <DeleteSheet event on_close /> }.into_any(),
        })
    }
}

#[component]
fn EditSheet(event: Memo<Elimination>, open: RwSignal<Option<EventSheet>>) -> impl IntoView {
    let is_running = event.read_untracked().stage == Stage::Running;
    let button = move |sheet, kind, text| {
        view! {
            <Button kind on_click=move |_| open.set(Some(sheet))>
                {text}
            </Button>
        }
    };
    view! {
        <Sheet title=text::EDIT_TOURNEY on_close=move |()| open.set(None) let:_sheet>
            {button(EventSheet::Details, ButtonKind::Plain, text::NAME_AND_DATE)}
            {is_running.then(|| button(EventSheet::Split, ButtonKind::Plain, text::PRIZE_SPLIT))}
            <hr />
            {button(EventSheet::Delete, ButtonKind::Danger, text::DELETE_TOURNEY)}
        </Sheet>
    }
}

#[component]
fn DetailsSheet(event: Memo<Elimination>, #[prop(into)] on_close: Callback<()>) -> impl IntoView {
    let Elimination { id, date, name, .. } = event.get_untracked();
    let date = RwSignal::new(date);
    let name = RwSignal::new(name);
    let save = move |sheet: SheetHandle| {
        sheet.save(Action::EditEliminationDetails {
            id,
            date: date.get_untracked(),
            name: name.get_untracked(),
        });
    };
    view! {
        <Sheet title=text::NAME_AND_DATE on_close on_submit=save let:_sheet>
            <TextInput label=text::NAME value=name />
            <DateInput label=text::DATE value=date />
            <Actions>
                <Button>{text::SAVE}</Button>
            </Actions>
        </Sheet>
    }
}

#[component]
fn SplitSheet(event: Memo<Elimination>, #[prop(into)] on_close: Callback<()>) -> impl IntoView {
    let id = event.read_untracked().id;
    let typed = RwSignal::new(type_split(&event.read_untracked().split));
    let save = move |sheet: SheetHandle| match read_split(&typed.read_untracked()) {
        Ok(split) => sheet.save(Action::SetSplit { event: id, split }),
        Err(error) => sheet.refuse(error),
    };
    view! {
        <Sheet title=text::PRIZE_SPLIT on_close on_submit=save let:_sheet>
            <SplitEditor
                typed
                on_change=move |split| typed.set(split)
                players=Signal::derive(move || event.read().entrants.len())
                players_are_fixed=true
            />
            <Actions>
                <Button>{text::SAVE}</Button>
            </Actions>
        </Sheet>
    }
}

#[component]
fn DeleteSheet(event: Memo<Elimination>, #[prop(into)] on_close: Callback<()>) -> impl IntoView {
    let Elimination { id, name, .. } = event.get_untracked();
    let page = expect_context::<ItemPage>();
    let delete = move |sheet: SheetHandle| {
        sheet.save_then(Action::DeleteElimination { event: id }, move || {
            page.leave(1);
        });
    };
    view! {
        <Confirm
            title=text::delete_tourney(&name)
            action=text::DELETE_TOURNEY
            on_confirm=delete
            on_close
        >
            {text::DELETE_ELIMINATION_HELP}
        </Confirm>
    }
}
