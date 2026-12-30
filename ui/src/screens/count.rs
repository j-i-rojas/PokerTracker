use std::cell::Cell;

use leptos::prelude::*;
use leptos_router::hooks::{use_params_map, use_query_map};
use poker_core::{
    Action, CashGame, CashRow, CashSummary, Cents, ChipKind, Id, RuleError, Seat, bank_holds,
    cash_summary, check_closable, chips_value, parse_count,
};
use web_sys::ScrollLogicalPosition;

use super::shared::{GameNotHere, go_back, use_replace, with_game};
use crate::{
    components::{
        Actions, Big, Button, Card, CardColor, ChipIcon, CountInput, LinkRow, Row, Screen,
        ScreenHandle, Section, scroll_to,
    },
    state::AppState,
    text::{self, Suspects},
};

/// The card with the difference, in the page.
const RESULT: &str = "result";

/// In the address of `CountPlayer` when it was not opened from the overview.
pub const FROM_GAME: &str = "from=game";

thread_local! {
    /// The player whose count was just saved, for the overview that opens next.
    static JUST_COUNTED: Cell<Option<Id>> = const { Cell::new(None) };
}

/// Who is counted, and whether it all matches.
#[component]
pub fn CountEveryone() -> impl IntoView {
    with_game(|game| view! { <Overview game /> })
}

#[component]
fn Overview(game: Memo<CashGame>) -> impl IntoView {
    let state = expect_context::<AppState>();
    let screen = ScreenHandle::new();
    let id = game.read_untracked().id;
    let summary = Memo::new(move |_| cash_summary(&game.read()));
    let money = move |cents| state.money(cents);

    let rows = move || {
        let summary = summary.read();
        let game = game.read();
        let row = |row: &CashRow| {
            let name = state.player_name(row.player);
            if row.left {
                let out = row.cashed_out;
                return view! {
                    <Row end=move || view! { <b>{money(out)}</b> }>
                        <div>
                            <b>{name}</b>
                            <small>{text::LEFT}</small>
                        </div>
                    </Row>
                }
                .into_any();
            }
            let count = game.seats.iter().find(|seat| seat.player == row.player);
            let count = count.and_then(|seat| seat.count.as_deref());
            let count = count.map(|counts| chips_value(&game.chip_set, counts));
            let about = if count.is_some() {
                text::COUNTED
            } else if summary.uncounted.contains(&row.player) {
                text::NOT_COUNTED
            } else {
                // Nothing to count.
                return view! {
                    <Row>
                        <div>
                            <b>{name}</b>
                            <small>{text::NO_MONEY_IN}</small>
                        </div>
                    </Row>
                }
                .into_any();
            };
            let value = move || count.map(|count| view! { <b>{money(count)}</b> });
            let about = if row.cashed_out > 0 {
                text::and_left_before(about, &money(row.cashed_out))
            } else {
                about.into()
            };
            view! {
                <LinkRow
                    attr:id=row.player.to_string()
                    href=format!("/cash/{id}/count/{}", row.player)
                    end=value
                >
                    <span>
                        <b>{name}</b>
                        <small>{about}</small>
                    </span>
                </LinkRow>
            }
            .into_any()
        };
        // A card without rows would be a stray line.
        let rows = summary.rows.iter().map(row).collect_view();
        (!summary.rows.is_empty()).then(|| view! { <Card>{rows}</Card> })
    };

    let result = move || {
        let summary = summary.read();
        let counted = money(summary.counted);
        let (color, figure, about) = match check_closable(&game.read()) {
            Ok(()) => (
                CardColor::Green,
                text::all_match(&money(summary.in_bank)),
                text::CAN_CLOSE.into(),
            ),
            Err(RuleError::ChipsDoNotMatch { difference }) => (
                CardColor::Pink,
                text::difference(difference, &state.currency()),
                text::counted(&counted),
            ),
            // `why_not` says it all.
            Err(RuleError::NoBuyIns) => return None,
            Err(_) => (
                CardColor::Plain,
                text::NOT_FINISHED.into(),
                text::still_to_count(summary.uncounted.len(), &counted),
            ),
        };
        Some(view! {
            <Card color pad=true>
                <Big text=figure />
                <p class="sub">{about}</p>
            </Card>
        })
    };

    if let Some(counted) = JUST_COUNTED.take() {
        let next = next_to_count(&summary.read_untracked(), counted);
        let id = next.map_or(RESULT.into(), |player| player.to_string());
        // Once it is on the page, and `Screen` has scrolled to the top.
        request_animation_frame(move || {
            if let Some(element) = document().get_element_by_id(&id) {
                scroll_to(&element, ScrollLogicalPosition::Center);
            }
        });
    }

    let why_not = Signal::derive(move || {
        let error = check_closable(&game.read()).err()?;
        let suspects = suspects(&summary.read());
        Some(text::cannot_close(&error, suspects, &state.currency()))
    });
    // The game's own screen shows the payouts from then on.
    let close = move |_| screen.save_then(Action::CloseCashGame { game: id }, || go_back(1));

    view! {
        <Screen
            section=Section::Cash
            title=text::COUNT_THE_CHIPS
            subtitle=Signal::derive(move || {
                let bought_in = summary.read().in_bank;
                let amount = money(bought_in);
                if bank_holds(&game.read()) == bought_in {
                    text::is_in_the_bank(&amount)
                } else {
                    text::was_bought_in(&amount)
                }
            })
        >
            {rows}
            <div id=RESULT aria-live="polite">
                {result}
            </div>
            <Actions status=why_not>
                <Button
                    disabled=Signal::derive(move || !summary.read().can_close)
                    on_click=close
                >
                    {text::CLOSE_GAME}
                </Button>
            </Actions>
        </Screen>
    }
}

/// Whose chips may be wrong, once everyone is counted.
fn suspects(summary: &CashSummary) -> Suspects {
    let rows = &summary.rows;
    if rows.iter().all(|row| row.left || row.total_in == 0) {
        Suspects::CashOuts
    } else if rows.iter().any(|row| row.left || row.cashed_out > 0) {
        Suspects::CountsAndCashOuts
    } else {
        Suspects::Counts
    }
}

/// The next player to count after `counted`, around the table.
fn next_to_count(summary: &CashSummary, counted: Id) -> Option<Id> {
    let at = summary.rows.iter().position(|row| row.player == counted)?;
    let (before, after) = summary.rows.split_at(at);
    let mut players = after.iter().chain(before).map(|row| row.player);
    players.find(|player| summary.uncounted.contains(player))
}

/// How many chips of each color one player has.
#[component]
pub fn CountPlayer() -> impl IntoView {
    let params = use_params_map();
    let player = Memo::new(move |_| params.read().get("player")?.parse::<Id>().ok());
    with_game(move |game| {
        let player = player.get()?;
        let has_seat = |seat: &Seat| seat.player == player;
        Some(if game.read_untracked().seats.iter().any(has_seat) {
            view! { <PlayerChips game player /> }.into_any()
        } else {
            view! { <GameNotHere /> }.into_any()
        })
    })
}

/// What is typed as the number of chips of each color.
#[derive(Clone)]
pub struct TypedChips(Vec<(ChipKind, RwSignal<String>)>);

impl TypedChips {
    /// Starts from the count that is `saved`, if any.
    pub fn new(chip_set: &[ChipKind], saved: Option<&[u32]>) -> Self {
        let typed = |i: usize| {
            let count = saved.and_then(|counts| counts.get(i));
            RwSignal::new(count.map(u32::to_string).unwrap_or_default())
        };
        let chips = chip_set.iter().cloned().enumerate();
        Self(chips.map(|(i, chip)| (chip, typed(i))).collect())
    }

    /// Follows what is typed. Fails if some of it is no number of chips.
    pub fn read(&self) -> Result<Vec<u32>, RuleError> {
        let chips = self.0.iter();
        chips.map(|(_, typed)| parse_count(&typed.read())).collect()
    }
}

/// A field for each color.
#[component]
pub fn ChipCounts(chips: TypedChips) -> impl IntoView {
    let state = expect_context::<AppState>();
    let row = move |(chip, typed): (ChipKind, RwSignal<String>)| {
        let label = text::chips_colored(&chip.name);
        let end = move || view! { <CountInput label=label.clone() value=typed /> };
        view! {
            <Row end>
                <ChipIcon color=chip.color />
                <div>
                    <b>{chip.name}</b>
                    <small>{move || state.money(chip.value)}</small>
                </div>
            </Row>
        }
    };
    view! { <Card>{chips.0.into_iter().map(row).collect_view()}</Card> }
}

#[component]
fn PlayerChips(game: Memo<CashGame>, player: Id) -> impl IntoView {
    let state = expect_context::<AppState>();
    let screen = ScreenHandle::new();
    let replace = use_replace();
    let from_game = use_query_map().with_untracked(|query| query.get("from").is_some());
    let CashGame {
        id,
        chip_set,
        seats,
        ..
    } = game.get_untracked();
    let saved = seats.into_iter().find(|seat| seat.player == player);
    let saved = saved.and_then(|seat| seat.count);
    let chips = TypedChips::new(&chip_set, saved.as_deref());
    let typed = chips.clone();
    let counts = Memo::new(move |_| typed.read());
    let total = move || {
        let counts = counts.get().ok()?;
        Some(chips_value(&chip_set, &counts))
    };
    let total = Memo::new(move |_| -> Option<Cents> { total() });
    let total = Signal::derive(move || {
        total
            .get()
            .map_or(text::WHOLE_NUMBERS.into(), |total| state.money(total))
    });

    let save = move |_| match counts.get_untracked() {
        Ok(counts) => {
            let action = Action::SetCount {
                game: id,
                player,
                counts: Some(counts),
            };
            let replace = replace.clone();
            screen.save_then(action, move || {
                JUST_COUNTED.set(Some(player));
                if from_game {
                    replace(&format!("/cash/{id}/count"));
                } else {
                    go_back(1);
                }
            });
        }
        Err(error) => state.refuse(error),
    };

    view! {
        <Screen
            section=Section::Cash
            title=Signal::derive(move || text::chips_of(&state.player_name(player)))
        >
            <ChipCounts chips />
            <div aria-live="polite">
                <Card color=CardColor::Yellow pad=true>
                    <p>{move || text::player_has(&state.player_name(player))}</p>
                    <Big text=total />
                </Card>
            </div>
            <Actions>
                <Button on_click=save>
                    {text::SAVE_COUNT}
                </Button>
            </Actions>
        </Screen>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_next_to_count_goes_around_the_table() {
        let [ana, beto, caro, dani] = [1, 2, 3, 4].map(Id::from_u128);
        let row = |player| CashRow {
            player,
            total_in: 100,
            payout: None,
            net: None,
            cashed_out: 0,
            left: false,
        };
        let next = |counted, uncounted: &[Id]| {
            let summary = CashSummary {
                in_bank: 400,
                counted: 0,
                difference: 400,
                uncounted: uncounted.to_vec(),
                chips_locked: true,
                can_close: false,
                rows: [ana, beto, caro, dani].map(row).to_vec(),
            };
            next_to_count(&summary, counted)
        };
        assert_eq!(next(beto, &[ana, dani]), Some(dani));
        assert_eq!(next(dani, &[beto, caro]), Some(beto));
        assert_eq!(next(ana, &[]), None);
    }
}
