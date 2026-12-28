use leptos::prelude::*;
use poker_core::Id;

use super::players::AddPlayerSheet;
use crate::{
    components::{Button, ButtonKind, Card, TickRow},
    text,
};

/// Ticks who plays, out of `players`, and adds new people on the spot.
#[component]
pub fn PlayerPicker(
    players: Memo<Vec<(Id, String)>>,
    /// Those ticked. Read them with `in_list_order`.
    playing: RwSignal<Vec<Id>>,
) -> impl IntoView {
    let adding = RwSignal::new(false);
    let row = move |(id, name): (Id, String)| {
        let toggle = move |on| {
            playing.update(|playing| {
                playing.retain(|other| *other != id);
                if on {
                    playing.push(id);
                }
            });
        };
        view! {
            <TickRow
                checked=Signal::derive(move || playing.read().contains(&id))
                on_toggle=toggle
            >
                {name}
            </TickRow>
        }
    };
    let add_sheet = move || {
        let seat = move |(id, _)| playing.update(|playing| playing.push(id));
        adding.get().then(
            || view! { <AddPlayerSheet on_close=move |()| adding.set(false) on_added=seat /> },
        )
    };
    view! {
        <h2>{text::WHO_PLAYS}</h2>
        <Show
            when=move || !players.read().is_empty()
            fallback=|| view! { <p class="help">{text::NOBODY_TO_PICK}</p> }
        >
            <Card>
                <For each=move || players.get() key=|player| player.clone() children=row />
            </Card>
        </Show>
        <Button kind=ButtonKind::Plain on_click=move |_| adding.set(true)>
            {text::NEW_PLAYER}
        </Button>
        {add_sheet}
    }
}

/// Those `playing`, in the order they are listed in.
pub fn in_list_order(players: &[(Id, String)], playing: &[Id]) -> Vec<Id> {
    let listed = players.iter().map(|(id, _)| *id);
    listed.filter(|id| playing.contains(id)).collect()
}
