//! The pieces of a leaderboard.

use leptos::prelude::*;
use poker_core::{LeaderRow, format_signed};

use crate::{
    components::{Big, Card, CardColor, ChipIcon},
    state::AppState,
    text,
};

/// The color of the chip beside the leader, from the mockups.
const LEADER_CHIP: &str = "#0a58ff";

/// Whoever is first and ahead.
pub fn leader(board: &[LeaderRow]) -> Option<&LeaderRow> {
    board.first().filter(|row| row.net > 0)
}

/// The card for the leader of `board`, if there is one.
#[component]
pub fn LeaderCard(board: Vec<LeaderRow>) -> impl IntoView {
    let state = expect_context::<AppState>();
    let LeaderRow { player, net, .. } = *leader(&board)?;
    Some(view! {
        <Card color=CardColor::Yellow pad=true>
            <div class="figure">
                <div>
                    <p>{move || text::leads_with(&state.player_name(player))}</p>
                    <Big text=Signal::derive(move || format_signed(net, &state.currency())) />
                </div>
                <ChipIcon color=LEADER_CHIP label=text::FIRST />
            </div>
        </Card>
    })
}

/// A player on a leaderboard. Those without results have no `place` or `games`.
#[component]
pub fn PlayerLine(
    name: String,
    hidden: bool,
    place: Option<usize>,
    games: Option<usize>,
) -> impl IntoView {
    view! {
        {place.map(|place| view! { <span class="place">{place}</span> })}
        <span>
            <b>{name}</b>
            <small>
                {games.map_or(text::NO_RESULTS.into(), text::games)}
                {hidden.then(|| view! { " " <span class="tag">{text::HIDDEN}</span> })}
            </small>
        </span>
    }
}
