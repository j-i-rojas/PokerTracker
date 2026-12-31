use leptos::prelude::*;
use poker_core::{
    Action, Cents, Elimination, Id, Payout, Stage, Standing, elimination_payouts, pot, standings,
    winner,
};

use super::{
    elimination::{GoTo, Phase, phase},
    elimination_sheets::{EventSheet, EventSheets},
    payouts::{Marking, PayoutView},
    shared::{title_and_day, with_elimination},
};
use crate::{
    components::{
        Actions, Amount, Button, ButtonKind, Card, CastBar, CastButton, Confirm, Row, RowColor,
        Screen, ScreenHandle, Section, SheetHandle,
    },
    state::{AppState, Tick},
    text,
    tv_screen::Shown,
};

/// Who won what, once one player is left. It can be put right until it is
/// closed, and then the bank pays the prizes.
#[component]
pub fn EliminationResults() -> impl IntoView {
    with_elimination(|event| {
        let shown = Memo::new(move |_| {
            let event = event.read();
            (phase(&event) == Phase::Over).then_some(event.stage)
        });
        let id = event.read_untracked().id;
        move || match shown.get() {
            Some(Stage::Closed) => view! { <Closed event /> }.into_any(),
            Some(_) => view! { <Finished event /> }.into_any(),
            None => view! { <GoTo path=format!("/elimination/{id}") /> }.into_any(),
        }
    })
}

/// One player is left, but the results can still change.
#[component]
fn Finished(event: Memo<Elimination>) -> impl IntoView {
    let screen = ScreenHandle::new();
    let id = event.read_untracked().id;
    let open = RwSignal::new(None::<EventSheet>);
    view! {
        <Results event open>
            <Prizes event />
            <Button
                kind=ButtonKind::Plain
                on_click=move |_| open.set(Some(EventSheet::Split))
            >
                {text::CHANGE_SPLIT}
            </Button>
            <Earnings event />
            <Actions>
                <Button
                    kind=ButtonKind::Plain
                    on_click=move |_| screen.save_then(Action::UndoKnockOut { event: id }, || ())
                >
                    {text::UNDO_LAST}
                </Button>
                <Button on_click=move |_| {
                    screen.save_then(Action::CloseElimination { event: id }, || ());
                }>{text::CLOSE_TOURNEY}</Button>
            </Actions>
        </Results>
    }
}

/// The results count, and the bank sends the prizes.
#[component]
fn Closed(event: Memo<Elimination>) -> impl IntoView {
    let state = expect_context::<AppState>();
    let id = event.read_untracked().id;
    let open = RwSignal::new(None::<EventSheet>);
    let reopening = RwSignal::new(false);
    let bank = Signal::derive(move || state.player_name(event.read().bank));
    let payouts = Memo::new(move |_| elimination_payouts(&event.read()));
    let undo = move |row: Payout| Action::UnmarkPrize {
        event: id,
        player: row.player,
        marks: row.marks,
    };
    let pay = move |(row, paid): (Payout, bool)| {
        let player = row.player;
        let event = event.read_untracked();
        let tick = Tick {
            of: (id, player),
            failed: text::prize_not_saved(&untrack(|| state.player_name(player)), paid),
            event: title_and_day(Some(&event.name), event.date),
        };
        let action = if paid {
            Action::MarkPrizePaid { event: id, player }
        } else {
            undo(row)
        };
        state.save_in_turn(action, tick);
    };
    let marking = Marking {
        tick: Callback::new(pay),
        undo: Callback::new(undo),
    };
    let reopen = move |sheet: SheetHandle| sheet.save(Action::ReopenElimination { event: id });
    let sheet = move || {
        reopening.get().then(|| {
            view! {
                <Confirm
                    title=text::REOPEN_TOURNEY_TITLE
                    action=text::REOPEN_TOURNEY
                    on_confirm=reopen
                    on_close=move |()| reopening.set(false)
                >
                    {text::REOPEN_TOURNEY_HELP}
                </Confirm>
            }
        })
    };
    view! {
        <Results event open>
            <Prizes event />
            <h2>{move || text::pays_out(&bank.read())}</h2>
            <PayoutView payouts bank marking />
            <Earnings event />
            <Actions>
                <Button kind=ButtonKind::Plain on_click=move |_| reopening.set(true)>
                    {text::REOPEN_TOURNEY}
                </Button>
            </Actions>
            {sheet}
        </Results>
    }
}

/// The screen of both, with what is the same in them.
#[component]
fn Results(
    event: Memo<Elimination>,
    open: RwSignal<Option<EventSheet>>,
    children: Children,
) -> impl IntoView {
    let state = expect_context::<AppState>();
    let id = event.read_untracked().id;
    let shows = Signal::stored(Some(Shown::Elimination(id)));
    let title = move || {
        let winner = winner(&event.read()).map(|winner| state.player_name(winner));
        text::wins(&winner.unwrap_or_default())
    };
    let edit = move || {
        view! {
            <CastButton shows />
            <Button
                kind=ButtonKind::Plain
                small=true
                on_click=move |_| open.set(Some(EventSheet::Edit))
            >
                {text::EDIT}
            </Button>
        }
    };
    view! {
        <Screen
            section=Section::Elimination
            title=Signal::derive(title)
            subtitle=Signal::derive(move || {
                let event = event.read();
                text::pot_and_split(&state.money(pot(&event)), &event.split)
            })
            detail=Signal::derive(move || {
                let event = event.read();
                Some(title_and_day(Some(&event.name), event.date))
            })
            corner=edit
        >
            <CastBar of=id shows />
            {children()}
            <EventSheets event open />
        </Screen>
    }
}

/// The paid places, the winner on top.
#[component]
fn Prizes(event: Memo<Elimination>) -> impl IntoView {
    let state = expect_context::<AppState>();
    let rows = move || {
        let event = event.read();
        let row = |(at, standing): (usize, Standing)| {
            let is_winner = at == 0;
            let color = if is_winner {
                RowColor::Yellow
            } else {
                RowColor::Plain
            };
            view! {
                <Row color end=move || view! { <b>{state.money(standing.prize)}</b> }>
                    <span class="place">{at + 1}</span>
                    <b>{state.player_name(standing.player)}</b>
                </Row>
            }
        };
        let paid = standings(&event).into_iter().take(event.split.len());
        paid.enumerate().map(row).collect_view()
    };
    view! {
        <div class="card prizes">{rows}</div>
    }
}

/// Those without a prize lost the same, so they share a line.
fn earnings(standings: Vec<Standing>) -> Vec<(Vec<Id>, Option<Cents>)> {
    let mut lines: Vec<(Vec<Id>, Option<Cents>)> = Vec::new();
    let mut lost = Vec::new();
    let mut loss = None;
    for Standing {
        player, prize, net, ..
    } in standings
    {
        if prize > 0 {
            lines.push((vec![player], net));
        } else {
            lost.push(player);
            loss = net;
        }
    }
    if !lost.is_empty() {
        lines.push((lost, loss));
    }
    lines
}

#[component]
fn Earnings(event: Memo<Elimination>) -> impl IntoView {
    let state = expect_context::<AppState>();
    let rows = move || {
        let row = |(players, net): (Vec<Id>, Option<Cents>)| {
            let names: Vec<String> = players.iter().map(|id| state.player_name(*id)).collect();
            let each = players.len() > 1;
            // Everyone has a place by now, and so a result.
            let end = move || net.map(|net| view! { <Amount cents=net each /> });
            view! {
                <Row end>
                    <b>{names.join(", ")}</b>
                </Row>
            }
        };
        let lines = earnings(standings(&event.read()));
        lines.into_iter().map(row).collect_view()
    };
    view! {
        <h2>{move || text::earnings_after(&state.money(event.read().buy_in))}</h2>
        <Card>{rows}</Card>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn those_without_a_prize_share_a_line() {
        let standing = |n, prize| Standing {
            player: Id::from_u128(n),
            place: Some(n as u32),
            prize,
            net: Some(prize - 100),
        };
        let id = Id::from_u128;
        assert_eq!(
            earnings(vec![
                standing(1, 200),
                standing(2, 100),
                standing(3, 0),
                standing(4, 0)
            ]),
            [
                (vec![id(1)], Some(100)),
                (vec![id(2)], Some(0)),
                (vec![id(3), id(4)], Some(-100)),
            ]
        );
        assert_eq!(earnings(vec![standing(1, 100)]), [(vec![id(1)], Some(0))]);
    }
}
