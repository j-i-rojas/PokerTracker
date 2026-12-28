use leptos::prelude::*;
use poker_core::{Action, AppData, Cents, Id, Scope, format_signed, leaderboard};
use uuid::Uuid;

use crate::{
    components::{
        Actions, Amount, Big, Button, ButtonKind, Card, CardColor, ChipIcon, Confirm, Empty, Row,
        Screen, Section, Sheet, SheetHandle, TextInput,
    },
    state::AppState,
    text,
};

/// The color of the chip beside the leader, from the mockups.
const LEADER_CHIP: &str = "#0a58ff";

#[derive(Clone, Copy, PartialEq)]
enum Open {
    Add,
    Edit(Id),
    Delete(Id),
}

/// A player as listed. Those without a counted game have no `result`.
#[derive(Clone, PartialEq)]
struct Line {
    id: Id,
    name: String,
    hidden: bool,
    result: Option<GameResult>,
}

#[derive(Clone, PartialEq)]
struct GameResult {
    place: usize,
    net: Cents,
    games: u32,
}

/// The players to show, and those only shown on request: the hidden ones
/// without results. Hiding is about picking players for games, so it does not
/// change the leaderboard. Those without results come after it, by name.
fn lines(data: &AppData) -> (Vec<Line>, Vec<Line>) {
    let board = leaderboard(data, Scope::AllTime);
    let mut lines: Vec<Line> = data
        .players
        .iter()
        .map(|player| {
            let at = board.iter().position(|row| row.player == player.id);
            let result = at.map(|at| GameResult {
                place: at + 1,
                net: board[at].net,
                games: board[at].games,
            });
            Line {
                id: player.id,
                name: player.name.clone(),
                hidden: player.hidden,
                result,
            }
        })
        .collect();
    lines.sort_by_key(|line| {
        let place = line.result.as_ref().map(|result| result.place);
        (place.unwrap_or(usize::MAX), line.name.to_lowercase())
    });
    lines
        .into_iter()
        .partition(|line| !line.hidden || line.result.is_some())
}

#[component]
pub fn Players() -> impl IntoView {
    let state = expect_context::<AppState>();
    let open = RwSignal::new(None::<Open>);
    let show_hidden = RwSignal::new(false);
    let lines = Memo::new(move |_| lines(&state.data.read()));

    let rows = move |lines: Vec<Line>| {
        let row = move |line| view! { <PlayerRow line on_edit=move |id| open.set(Some(Open::Edit(id))) /> };
        view! { <Card>{lines.into_iter().map(row).collect_view()}</Card> }
    };
    let list = move || {
        let (shown, hidden) = lines.get();
        if shown.is_empty() && hidden.is_empty() {
            return view! { <Empty title=text::NO_PLAYERS>{text::NO_PLAYERS_HELP}</Empty> }
                .into_any();
        }
        let hidden = (!hidden.is_empty()).then(|| {
            let is_open = show_hidden.get();
            view! {
                <Button
                    kind=ButtonKind::Plain
                    on_click=move |_| show_hidden.update(|show| *show = !*show)
                >
                    {if is_open { text::CONCEAL_HIDDEN } else { text::SHOW_HIDDEN }}
                </Button>
                {is_open.then(|| rows(hidden))}
            }
        });
        view! {
            {leader(&shown)}
            {(!shown.is_empty()).then(|| rows(shown))}
            {hidden}
        }
        .into_any()
    };
    let close = move |()| open.set(None);
    let sheet = move || {
        Some(match open.get()? {
            Open::Add => view! { <AddPlayerSheet on_close=close /> }.into_any(),
            Open::Edit(id) => view! {
                <EditSheet id on_close=close on_delete=move |()| open.set(Some(Open::Delete(id))) />
            }
            .into_any(),
            Open::Delete(id) => view! { <DeleteSheet id on_close=close /> }.into_any(),
        })
    };

    view! {
        <Screen section=Section::Board title=text::PLAYERS subtitle=text::ALL_TIME nav=true>
            {list}
            <Actions>
                <Button on_click=move |_| open.set(Some(Open::Add))>{text::ADD_PLAYER}</Button>
            </Actions>
            {sheet}
        </Screen>
    }
}

/// The card for whoever is first and ahead.
fn leader(shown: &[Line]) -> Option<impl IntoView + use<>> {
    let state = expect_context::<AppState>();
    let line = shown.first()?;
    let result = line.result.as_ref()?;
    let net = result.net;
    if net <= 0 {
        return None;
    }
    let leads = text::leads_with(&line.name);
    Some(view! {
        <Card color=CardColor::Yellow pad=true>
            <div class="figure">
                <div>
                    <p>{leads}</p>
                    <Big text=Signal::derive(move || format_signed(net, &state.currency())) />
                </div>
                <ChipIcon color=LEADER_CHIP label=text::FIRST />
            </div>
        </Card>
    })
}

#[component]
fn PlayerRow(line: Line, #[prop(into)] on_edit: Callback<Id>) -> impl IntoView {
    let Line {
        id,
        name,
        hidden,
        result,
    } = line;
    let label = text::edit_player(&name);
    let place = result.as_ref().map(|result| result.place);
    let games = result.as_ref().map(|result| result.games);
    let net = result.map(|result| result.net);
    let end = move || {
        view! {
            {net.map(|net| view! { <Amount cents=net /> })}
            <Button
                kind=ButtonKind::Plain
                small=true
                label=label.clone()
                on_click=move |_| on_edit.run(id)
            >
                {text::EDIT}
            </Button>
        }
    };
    view! {
        <Row end>
            {place.map(|place| view! { <span class="place">{place}</span> })} <div>
                <b>{name}</b>
                <small>
                    {games.map_or(text::NO_RESULTS.into(), text::games)}
                    {hidden.then(|| view! { " " <span class="tag">{text::HIDDEN}</span> })}
                </small>
            </div>
        </Row>
    }
}

/// Adds players one after another.
#[component]
pub fn AddPlayerSheet(
    #[prop(into)] on_close: Callback<()>,
    /// Gets each one once saved. If it saves something too, that must go
    /// through the handle.
    #[prop(optional, into)]
    on_added: Option<Callback<(Id, SheetHandle)>>,
) -> impl IntoView {
    let name = RwSignal::new(String::new());
    let added = RwSignal::new(None::<String>);
    let status = Signal::derive(move || added.read().as_deref().map(text::player_added));
    // The sheet stays open, because the first time there are many to add.
    let add = move |sheet: SheetHandle| {
        let typed = name.get_untracked();
        if typed.trim().is_empty() && added.read_untracked().is_some() {
            // The second tap of a double tap.
            return;
        }
        added.set(None);
        let id = Uuid::new_v4();
        let action = Action::AddPlayer {
            id,
            name: typed.clone(),
        };
        sheet.save_then(action, move || {
            added.set(Some(typed.trim().to_string()));
            // The next name may have been started already.
            if *name.read_untracked() == typed {
                name.set(String::new());
            }
            if let Some(on_added) = on_added {
                on_added.run((id, sheet));
            }
        });
    };
    view! {
        <Sheet title=text::ADD_A_PLAYER on_close on_submit=add let:_sheet>
            <TextInput label=text::NAME value=name focus=true />
            <Actions status>
                <Button>{text::ADD}</Button>
            </Actions>
        </Sheet>
    }
}

#[component]
fn EditSheet(
    id: Id,
    #[prop(into)] on_close: Callback<()>,
    #[prop(into)] on_delete: Callback<()>,
) -> impl IntoView {
    let state = expect_context::<AppState>();
    // As they were when the sheet opened.
    let data = state.data.get_untracked();
    let player = data.players.iter().find(|player| player.id == id)?;
    let hidden = player.hidden;
    // The rule itself says whether it would allow it.
    let can_delete = data.clone().apply(Action::DeletePlayer { id }, 0).is_ok();
    let name = RwSignal::new(player.name.clone());

    let rename = move |sheet: SheetHandle| {
        sheet.save(Action::RenamePlayer {
            id,
            name: name.get_untracked(),
        });
    };
    let toggle_hidden = Action::SetPlayerHidden {
        id,
        hidden: !hidden,
    };
    Some(view! {
        <Sheet title=text::edit_player(&player.name) on_close on_submit=rename let:sheet>
            <TextInput label=text::NAME value=name />
            <Actions>
                <Button>{text::SAVE_NAME}</Button>
            </Actions>
            <hr />
            <Button kind=ButtonKind::Plain on_click=move |_| sheet.save(toggle_hidden.clone())>
                {if hidden { text::UNHIDE_PLAYER } else { text::HIDE_PLAYER }}
            </Button>
            <p class="help">{if hidden { text::UNHIDE_HELP } else { text::HIDE_HELP }}</p>
            {can_delete
                .then(|| {
                    view! {
                        <Button kind=ButtonKind::Danger on_click=move |_| on_delete.run(())>
                            {text::DELETE_PLAYER}
                        </Button>
                    }
                })}
        </Sheet>
    })
}

#[component]
fn DeleteSheet(id: Id, #[prop(into)] on_close: Callback<()>) -> impl IntoView {
    let state = expect_context::<AppState>();
    let data = state.data.read_untracked();
    let name = &data.players.iter().find(|player| player.id == id)?.name;
    let delete = move |sheet: SheetHandle| sheet.save(Action::DeletePlayer { id });
    Some(view! {
        <Confirm
            title=text::delete_player(name)
            action=text::DELETE_PLAYER
            on_confirm=delete
            on_close
        >
            {text::DELETE_PLAYER_HELP}
        </Confirm>
    })
}

#[cfg(test)]
mod tests {
    use poker_core::ChipKind;

    use super::*;

    fn apply(data: &mut AppData, action: Action) {
        data.apply(action, 0).unwrap();
    }

    #[test]
    fn hiding_keeps_the_leaderboard_as_it_is() {
        let mut data = AppData::default();
        let [zoe, ana, beto, caro] = [1, 2, 3, 4].map(Uuid::from_u128);
        for (id, name) in [(zoe, "Zoe"), (ana, "ana"), (beto, "Beto"), (caro, "Caro")] {
            let name = name.into();
            apply(&mut data, Action::AddPlayer { id, name });
        }
        // Beto takes 100 from Caro.
        let game = Uuid::from_u128(5);
        let chip = ChipKind {
            name: "White".into(),
            color: "#d9d9d9".into(),
            value: 100,
        };
        apply(
            &mut data,
            Action::CreateCashGame {
                id: game,
                date: Default::default(),
                name: String::new(),
                bank: beto,
                tourney: None,
                chip_set: vec![chip],
                usual_buy_in: 100,
                players: vec![beto, caro],
            },
        );
        for (player, chips) in [(beto, 2), (caro, 0)] {
            let buy_in = Uuid::from_u128(player.as_u128() + 10);
            let amount = 100;
            let counts = Some(vec![chips]);
            apply(
                &mut data,
                Action::AddBuyIn {
                    game,
                    player,
                    buy_in,
                    amount,
                },
            );
            apply(
                &mut data,
                Action::SetCount {
                    game,
                    player,
                    counts,
                },
            );
        }
        apply(&mut data, Action::CloseCashGame { game });
        for id in [beto, ana] {
            apply(&mut data, Action::SetPlayerHidden { id, hidden: true });
        }

        let (shown, hidden) = lines(&data);
        let seen = |lines: &[Line]| -> Vec<(Id, Option<usize>)> {
            lines
                .iter()
                .map(|line| (line.id, line.result.as_ref().map(|result| result.place)))
                .collect()
        };
        assert_eq!(
            seen(&shown),
            [(beto, Some(1)), (caro, Some(2)), (zoe, None)]
        );
        assert_eq!(seen(&hidden), [(ana, None)]);
        assert!(shown[0].hidden && !shown[1].hidden);
    }
}
