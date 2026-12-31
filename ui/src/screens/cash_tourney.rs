use leptos::prelude::*;
use leptos_router::hooks::use_navigate;
use poker_core::{
    Action, CashGame, CashTourney as Tourney, Id, LeaderRow, Scope, leaderboard, tourney_nights,
};

use super::{
    board::{LeaderCard, PlayerLine},
    cash_setup::setup_in,
    shared::{GameLine, GameRow, ItemPage, day_below, game_title, newest_first, with_tourney},
    tourney_stats::TourneyStats,
};
use crate::{
    clock,
    components::{
        Actions, Amount, Button, ButtonKind, Card, CastBar, CastButton, Confirm, Empty, LinkRow,
        Row, Screen, Section, Sheet, SheetHandle, TextInput, view_changed,
    },
    state::AppState,
    text,
    tv_screen::Shown,
};

/// The leaderboard and the games of one cash tourney, or its stats.
#[component]
pub fn CashTourney() -> impl IntoView {
    with_tourney(|tourney| view! { <Page tourney /> })
}

#[derive(Clone, PartialEq)]
enum Open {
    Edit,
    Delete,
    Add,
    ChooseGame,
    /// A game that is in another tourney.
    Move(CashGame),
}

#[component]
fn Page(tourney: Memo<Tourney>) -> impl IntoView {
    let state = expect_context::<AppState>();
    let open = RwSignal::new(None::<Open>);
    let id = tourney.read_untracked().id;
    let games = Memo::new(move |_| {
        let mut games = newest_first(&state.data.read().cash_games);
        games.retain(|game| game.tourney == Some(id));
        games
    });

    let nights = Memo::new(move |_| tourney_nights(&state.data.read(), id));
    let wants_stats = RwSignal::new(false);
    // Nothing to show before a game counts.
    let has_nights = Memo::new(move |_| !nights.read().is_empty());
    let shows_stats = Memo::new(move |_| wants_stats.get() && has_nights.get());

    let shows = Signal::derive(move || has_nights.get().then_some(Shown::Ranking(id)));

    let close = move |()| open.set(None);
    let sheet = move || {
        Some(match open.get()? {
            Open::Edit => view! {
                <EditSheet
                    tourney
                    on_close=close
                    on_delete=move |()| open.set(Some(Open::Delete))
                />
            }
            .into_any(),
            Open::Delete => view! { <DeleteSheet tourney on_close=close /> }.into_any(),
            Open::Add => view! {
                <AddSheet
                    tourney=id
                    on_close=close
                    on_existing=move |()| open.set(Some(Open::ChooseGame))
                />
            }
            .into_any(),
            Open::ChooseGame => view! {
                <ChooseGameSheet
                    tourney=id
                    on_close=close
                    on_move=move |game| open.set(Some(Open::Move(game)))
                />
            }
            .into_any(),
            Open::Move(game) => view! { <MoveSheet tourney game on_close=close /> }.into_any(),
        })
    };
    let edit = move || {
        view! {
            <CastButton shows />
            <Button
                kind=ButtonKind::Plain
                small=true
                on_click=move |_| open.set(Some(Open::Edit))
            >
                {text::EDIT}
            </Button>
        }
    };
    view! {
        <Screen
            section=Section::Board
            title=Signal::derive(move || tourney.read().name.clone())
            subtitle=Signal::derive(move || text::cash_tourney_with(games.read().len()))
            corner=edit
            nav=true
        >
            <CastBar of=id shows />
            {move || has_nights.get().then(|| view! { <Tabs wants_stats /> })}
            {move || {
                if shows_stats.get() {
                    return view! { <TourneyStats tourney=id nights /> }.into_any();
                }
                view! {
                    <Board tourney=id />
                    {move || view! { <Games games=games.get() /> }}
                    <Actions>
                        <Button on_click=move |_| {
                            open.set(Some(Open::Add))
                        }>{text::ADD_A_GAME}</Button>
                    </Actions>
                }
                    .into_any()
            }}
            {sheet}
        </Screen>
    }
}

/// Switches between the leaderboard with the games, and the stats.
#[component]
fn Tabs(wants_stats: RwSignal<bool>) -> impl IntoView {
    let tab = move |stats, name| {
        let is_chosen = move || wants_stats.get() == stats;
        let choose = move |_| {
            wants_stats.set(stats);
            view_changed();
        };
        view! {
            <label class:chosen=is_chosen>
                <input type="radio" name="tab" prop:checked=is_chosen on:change=choose />
                {name}
            </label>
        }
    };
    view! {
        <div class="choices tabs" role="radiogroup" aria-label=text::BOARD_OR_STATS>
            {tab(false, text::BOARD)}
            {tab(true, text::STATS)}
        </div>
    }
}

/// The leader and the leaderboard, once a game counts.
#[component]
fn Board(tourney: Id) -> impl IntoView {
    let state = expect_context::<AppState>();
    let board = Memo::new(move |_| leaderboard(&state.data.read(), Scope::CashTourney(tourney)));
    let row = move |(at, row): (usize, LeaderRow)| {
        let data = state.data.read();
        let player = data.players.iter().find(|player| player.id == row.player)?;
        let (name, hidden) = (player.name.clone(), player.hidden);
        Some(view! {
            <LinkRow
                href=format!("/players/{}", row.player)
                placed=true
                end=move || view! { <Amount cents=row.net /> }
            >
                <PlayerLine name hidden place=Some(at + 1) games=Some(row.games as usize) />
            </LinkRow>
        })
    };
    move || {
        let board = board.get();
        (!board.is_empty()).then(|| {
            view! {
                <LeaderCard board=board.clone() />
                <Card>{board.into_iter().enumerate().map(row).collect_view()}</Card>
            }
        })
    }
}

#[component]
fn Games(games: Vec<CashGame>) -> impl IntoView {
    if games.is_empty() {
        return view! { <Empty title=text::EMPTY_TOURNEY>{text::EMPTY_TOURNEY_HELP}</Empty> }
            .into_any();
    }
    let any_open = games.iter().any(|game| !game.closed);
    let row = |game: CashGame| {
        let about = day_below(game.name.as_deref(), game.date).unwrap_or_default();
        view! { <GameRow game about /> }
    };
    view! {
        <h2>{text::GAMES}</h2>
        {any_open.then(|| view! { <p class="help">{text::OPEN_GAMES_HELP}</p> })}
        <Card>{games.into_iter().map(row).collect_view()}</Card>
    }
    .into_any()
}

/// Asks for a new game or one that exists.
#[component]
fn AddSheet(
    tourney: Id,
    #[prop(into)] on_close: Callback<()>,
    #[prop(into)] on_existing: Callback<()>,
) -> impl IntoView {
    let navigate = use_navigate();
    view! {
        <Sheet title=text::ADD_A_GAME on_close let:_sheet>
            <Actions>
                <Button kind=ButtonKind::Plain on_click=move |_| on_existing.run(())>
                    {text::EXISTING_GAME}
                </Button>
                <Button on_click=move |_| navigate(&setup_in(tourney), Default::default())>
                    {text::NEW_GAME}
                </Button>
            </Actions>
        </Sheet>
    }
}

/// The cash games that are not in this tourney.
#[component]
fn ChooseGameSheet(
    tourney: Id,
    #[prop(into)] on_close: Callback<()>,
    /// Gets a game that is in another tourney.
    #[prop(into)]
    on_move: Callback<CashGame>,
) -> impl IntoView {
    let state = expect_context::<AppState>();
    let navigate = use_navigate();
    // As they were when the sheet opened: choosing one closes it.
    let mut games = newest_first(&state.data.read_untracked().cash_games);
    games.retain(|game| game.tourney != Some(tourney));
    let list = move |sheet: SheetHandle| {
        if games.is_empty() {
            return view! {
                <p>{text::NO_OTHER_GAMES}</p>
                <Actions>
                    <Button on_click=move |_| navigate(&setup_in(tourney), Default::default())>
                        {text::NEW_GAME}
                    </Button>
                </Actions>
            }
            .into_any();
        }
        let row = move |game: CashGame| {
            let title = game_title(&game);
            let is_open = !game.closed;
            let other = game
                .tourney
                .and_then(|id| untrack(|| state.tourney_name(id)));
            let about = match &other {
                Some(other) => text::day_in(&clock::day(game.date), other),
                None => day_below(game.name.as_deref(), game.date)
                    .unwrap_or_else(|| text::CASH_GAME.into()),
            };
            let choose = move |_| {
                if other.is_some() {
                    on_move.run(game.clone());
                } else {
                    sheet.save(Action::SetCashGameTourney {
                        game: game.id,
                        tourney: Some(tourney),
                    });
                }
            };
            view! {
                <Row>
                    <button type="button" class="open" on:click=choose>
                        <GameLine title about open=is_open />
                    </button>
                </Row>
            }
        };
        view! { <Card>{games.into_iter().map(row).collect_view()}</Card> }.into_any()
    };
    view! {
        <Sheet title=text::CHOOSE_GAME on_close let:sheet>
            {list(sheet)}
        </Sheet>
    }
}

/// Asks before taking a game from another tourney.
#[component]
fn MoveSheet(
    tourney: Memo<Tourney>,
    game: CashGame,
    #[prop(into)] on_close: Callback<()>,
) -> impl IntoView {
    let state = expect_context::<AppState>();
    let title = text::move_game(&game_title(&game));
    let from = game
        .tourney
        .and_then(|id| untrack(|| state.tourney_name(id)));
    let to = tourney.get_untracked();
    let move_it = move |sheet: SheetHandle| {
        sheet.save(Action::SetCashGameTourney {
            game: game.id,
            tourney: Some(to.id),
        });
    };
    view! {
        <Confirm title action=text::MOVE_GAME on_confirm=move_it on_close>
            {text::move_game_help(&from.unwrap_or_default(), &to.name)}
        </Confirm>
    }
}

#[component]
fn EditSheet(
    tourney: Memo<Tourney>,
    #[prop(into)] on_close: Callback<()>,
    #[prop(into)] on_delete: Callback<()>,
) -> impl IntoView {
    let Tourney { id, name } = tourney.get_untracked();
    let name = RwSignal::new(name);
    let rename = move |sheet: SheetHandle| {
        sheet.save(Action::RenameCashTourney {
            id,
            name: name.get_untracked(),
        });
    };
    view! {
        <Sheet title=text::EDIT_TOURNEY on_close on_submit=rename let:_sheet>
            <TextInput label=text::NAME value=name />
            <Actions>
                <Button>{text::SAVE_NAME}</Button>
            </Actions>
            <hr />
            <Button kind=ButtonKind::Danger on_click=move |_| on_delete.run(())>
                {text::DELETE_TOURNEY}
            </Button>
        </Sheet>
    }
}

#[component]
fn DeleteSheet(tourney: Memo<Tourney>, #[prop(into)] on_close: Callback<()>) -> impl IntoView {
    let Tourney { id, name } = tourney.get_untracked();
    let page = expect_context::<ItemPage>();
    let delete = move |sheet: SheetHandle| {
        sheet.save_then(Action::DeleteCashTourney { id }, move || page.leave(1));
    };
    view! {
        <Confirm
            title=text::delete_tourney(&name)
            action=text::DELETE_TOURNEY
            on_confirm=delete
            on_close
        >
            {text::DELETE_TOURNEY_HELP}
        </Confirm>
    }
}
