//! The race of a cash tourney, and its awards.

use leptos::{either::Either, prelude::*};
use poker_core::{
    Awards, Cents, Comeback, Id, Night, awards, format_signed, leaderboard, running_totals,
};

use super::shared::title_and_day;
use crate::{
    chart::{shorten, spread, stretches, tick_label, ticks},
    clock,
    components::{Amount, Button, ButtonKind, Card, Row},
    state::AppState,
    text,
};

/// Most lines in the race. More can't be told apart, and there is a color for
/// each in `styles.css`.
const MAX_LINES: usize = 6;

/// Who is in the race, each at the number of their color.
type Lines = [Option<Id>; MAX_LINES];

#[derive(Clone, Copy, PartialEq)]
enum Shown {
    Total,
    EachNight,
}

/// `nights` has at least one.
#[component]
pub fn TourneyStats(tourney: Id, #[prop(into)] nights: Signal<Vec<Night>>) -> impl IntoView {
    view! {
        <Race tourney nights />
        {move || view! { <AwardCards nights=nights.get() /> }}
    }
}

#[component]
fn Race(tourney: Id, nights: Signal<Vec<Night>>) -> impl IntoView {
    let state = expect_context::<AppState>();
    let shown = RwSignal::new(Shown::Total);
    let players = Memo::new(move |_| players(state, tourney));
    let lines = RwSignal::new(first_lines(state, &players.read_untracked()));
    let last = move || nights.read().len().saturating_sub(1);
    let chosen = RwSignal::new(usize::MAX);
    let night = Memo::new(move |_| chosen.get().min(last()));

    // Of a player, the amount after or on each night.
    let amounts = move |player: Id| {
        let nights = nights.read();
        match shown.get() {
            Shown::Total => running_totals(&nights, player),
            Shown::EachNight => nights.iter().map(|night| night.net(player)).collect(),
        }
    };
    let choice = move |choice, name| {
        let is_chosen = move || shown.get() == choice;
        view! {
            <label class:chosen=is_chosen>
                <input
                    type="radio"
                    name="race"
                    prop:checked=is_chosen
                    on:change=move |_| shown.set(choice)
                />
                {name}
            </label>
        }
    };
    let chart = move || {
        let nights = nights.read();
        let lines = lines.get().into_iter().enumerate();
        let lines = lines.filter_map(|(color, player)| {
            let player = player?;
            Some(Line {
                color,
                name: state.player_name(player),
                amounts: amounts(player),
                played: nights
                    .iter()
                    .map(|night| night.net(player).is_some())
                    .collect(),
            })
        });
        view! {
            <Chart
                lines=lines.collect()
                nights=nights.len()
                night
                on_choose=move |at| chosen.set(at)
            />
        }
    };
    let legend = move || {
        let toggle = move |player| {
            let color = move || lines.read().iter().position(|&line| line == Some(player));
            let press = move |_| {
                lines.update(|lines| toggle_line(lines, player));
            };
            view! {
                <button
                    type="button"
                    aria-pressed=move || if color().is_some() { "true" } else { "false" }
                    disabled=move || color().is_none() && lines.read().iter().all(Option::is_some)
                    on:click=press
                >
                    <Swatch color=Signal::derive(color) />
                    {state.player_name(player)}
                </button>
            }
        };
        players.get().into_iter().map(toggle).collect_view()
    };
    let heading = move || {
        let nights = nights.read();
        let at = night.get();
        let night = nights.get(at)?;
        let when = title_and_day(night.name.as_deref(), night.date);
        Some(match shown.get() {
            Shown::Total => text::after_game(at + 1, &when),
            Shown::EachNight => text::game_number(at + 1, &when),
        })
    };
    let rows = move || {
        let at = night.get();
        let lines = lines.get().into_iter().enumerate();
        let mut rows: Vec<(usize, Id, Option<Cents>)> = lines
            .filter_map(|(color, player)| {
                let player = player?;
                Some((color, player, amounts(player).get(at).copied()?))
            })
            .collect();
        // Those without an amount last.
        rows.sort_by_key(|&(_, _, amount)| std::cmp::Reverse(amount));
        let none = match shown.get() {
            Shown::Total => text::NOT_YET,
            Shown::EachNight => text::DID_NOT_PLAY,
        };
        let row = move |(color, player, amount): (usize, Id, Option<Cents>)| {
            let end = move || match amount {
                Some(cents) => Either::Left(view! { <Amount cents /> }),
                None => Either::Right(none),
            };
            view! {
                <Row end>
                    <Swatch color=Some(color) />
                    <b>{state.player_name(player)}</b>
                </Row>
            }
        };
        rows.into_iter().map(row).collect_view()
    };
    view! {
        <h2 id="race">{text::WINNINGS_BY_GAME}</h2>
        <Card>
            <div class="choices" role="radiogroup" aria-labelledby="race">
                {choice(Shown::Total, text::RUNNING_TOTAL)}
                {choice(Shown::EachNight, text::EACH_NIGHT)}
            </div>
        </Card>
        <Card>{chart}</Card>
        <div class="legend" role="group" aria-label=text::WHO_IS_SHOWN>
            {legend}
        </div>
        {move || {
            (players.read().len() > MAX_LINES)
                .then(|| view! { <p class="help">{text::up_to_lines(MAX_LINES)}</p> })
        }}
        <div class="steps">
            <Button
                kind=ButtonKind::Plain
                small=true
                label=Signal::derive(|| text::PREVIOUS_GAME.to_string())
                disabled=Signal::derive(move || night.get() == 0)
                on_click=move |_| chosen.set(night.get_untracked().saturating_sub(1))
            >
                "←"
            </Button>
            <h2 aria-live="polite">{heading}</h2>
            <Button
                kind=ButtonKind::Plain
                small=true
                label=Signal::derive(|| text::NEXT_GAME.to_string())
                disabled=Signal::derive(move || night.get() >= last())
                on_click=move |_| chosen.set(night.get_untracked() + 1)
            >
                "→"
            </Button>
        </div>
        <Card>{rows}</Card>
    }
}

/// Everyone with a result in the tourney, from the leader.
fn players(state: AppState, tourney: Id) -> Vec<Id> {
    let board = leaderboard(&state.data.read(), poker_core::Scope::CashTourney(tourney));
    board.into_iter().map(|row| row.player).collect()
}

/// The leading `players`, as many as there are lines. Their colors follow the
/// order in which they were added to the app, so a color doesn't change with who
/// is ahead.
fn first_lines(state: AppState, players: &[Id]) -> Lines {
    let leading = &players[..players.len().min(MAX_LINES)];
    let data = state.data.read_untracked();
    let mut added = data.players.iter().map(|player| player.id);
    let mut added = added.by_ref().filter(|id| leading.contains(id));
    std::array::from_fn(|_| added.next())
}

/// Adds or removes `player`. The others keep their colors.
fn toggle_line(lines: &mut Lines, player: Id) {
    if let Some(line) = lines.iter_mut().find(|line| **line == Some(player)) {
        *line = None;
    } else if let Some(line) = lines.iter_mut().find(|line| line.is_none()) {
        *line = Some(player);
    }
}

/// The color of a line. Empty for a player who has none.
#[component]
fn Swatch(#[prop(into)] color: Signal<Option<usize>>) -> impl IntoView {
    let background = move || color.get().map(line_color);
    view! { <i class="swatch" style:background=background></i> }
}

fn line_color(color: usize) -> String {
    format!("var(--line-{color})")
}

#[derive(Clone)]
struct Line {
    color: usize,
    name: String,
    amounts: Vec<Option<Cents>>,
    /// Whether they were there, for each night. Only those get a dot.
    played: Vec<bool>,
}

// Sizes in the units of the drawing, which is as wide as a narrow phone's card.
const WIDTH: f64 = 330.0;
const HEIGHT: f64 = 256.0;
const TOP: f64 = 14.0;
const BOTTOM: f64 = HEIGHT - 26.0;
/// About the width of a character, on the wide side.
const CHAR: f64 = 7.4;
/// Between the names at the ends of the lines.
const NAME_GAP: f64 = 14.0;
const MAX_NAME: usize = 8;
/// Most nights whose numbers fit below the chart.
const MAX_NUMBERS: usize = 10;
/// With more nights than this, dots would hide the lines.
const MAX_DOTS: usize = 20;

#[component]
fn Chart(
    lines: Vec<Line>,
    nights: usize,
    /// The one that is marked.
    night: Memo<usize>,
    #[prop(into)] on_choose: Callback<usize>,
) -> impl IntoView {
    let state = expect_context::<AppState>();
    let symbol = state.currency();
    let all = || {
        lines
            .iter()
            .flat_map(|line| &line.amounts)
            .copied()
            .flatten()
    };
    let ticks = ticks(all().min().unwrap_or(0), all().max().unwrap_or(0));
    let marks: Vec<String> = ticks
        .iter()
        .map(|&tick| tick_label(tick, &ticks, &symbol))
        .collect();
    let widest = |texts: &mut dyn Iterator<Item = &String>| {
        texts.map(|text| text.chars().count()).max().unwrap_or(0) as f64 * CHAR
    };
    let left = widest(&mut marks.iter()) + 10.0;
    let names: Vec<String> = lines
        .iter()
        .map(|line| shorten(&line.name, MAX_NAME))
        .collect();
    let right = WIDTH - widest(&mut names.iter()) - 20.0;

    let (low, high) = (ticks[0] as f64, ticks[ticks.len() - 1] as f64);
    let y = move |cents: Cents| {
        if low == high {
            return (TOP + BOTTOM) / 2.0;
        }
        TOP + (high - cents as f64) / (high - low) * (BOTTOM - TOP)
    };
    let gap = (right - left - 12.0) / nights.saturating_sub(1).max(1) as f64;
    let x = move |at: usize| match nights {
        1 => (left + right) / 2.0,
        _ => left + 6.0 + at as f64 * gap,
    };

    let grid = ticks.iter().zip(marks).map(|(&tick, mark)| {
        view! {
            <line class="grid" class:zero=tick == 0 x1=left x2=right y1=y(tick) y2=y(tick) />
            <text class="axis" x=left - 6.0 y=y(tick) + 4.0 text-anchor="end">
                {mark}
            </text>
        }
    });
    let every = nights.div_ceil(MAX_NUMBERS).max(1);
    let numbers = (0..nights).step_by(every).map(|at| {
        view! {
            <text
                class="axis"
                class:chosen=move || night.get() == at
                x=x(at)
                y=HEIGHT - 7.0
                text-anchor="middle"
            >
                {at + 1}
            </text>
        }
    });

    // The names, from the highest line's.
    let mut ends: Vec<(f64, usize, String)> = lines
        .iter()
        .zip(names)
        .filter_map(|(line, name)| {
            let end = line.amounts.iter().copied().rev().flatten().next()?;
            Some((y(end), line.color, name))
        })
        .collect();
    ends.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut places: Vec<f64> = ends.iter().map(|end| end.0).collect();
    spread(&mut places, NAME_GAP, TOP, BOTTOM);
    let last_of = |color: usize| {
        let line = lines.iter().find(|line| line.color == color);
        line.and_then(|line| line.amounts.iter().rposition(Option::is_some))
    };
    let ends = ends
        .into_iter()
        .zip(places)
        .map(|((end, color, name), place)| {
            let last = x(last_of(color).unwrap_or(0)) + 6.0;
            // Far from the last dot, a line up to the name would look like results.
            let from = if last < right - 12.0 {
                right - 2.0
            } else {
                last
            };
            view! {
                <line
                    class="lead"
                    style:stroke=line_color(color)
                    x1=from
                    y1=end
                    x2=right + 10.0
                    y2=place
                />
                <text x=right + 13.0 y=place + 4.0>
                    {name}
                </text>
            }
        });
    let ends = ends.collect_view();

    let label = text::race_chart(lines.iter().map(|line| line.name.as_str()));
    let lines = lines.into_iter().map(|line| {
        let points: Vec<(usize, f64)> = line
            .amounts
            .iter()
            .enumerate()
            .filter_map(|(at, &amount)| Some((at, y(amount?))))
            .collect();
        let nights_of: Vec<usize> = points.iter().map(|point| point.0).collect();
        let place = |night: usize| {
            let (_, y) = points.iter().find(|point| point.0 == night)?;
            Some(format!("{:.1},{y:.1}", x(night)))
        };
        let path = stretches(&nights_of, &line.played)
            .into_iter()
            .map(|stretch| {
                let places: Vec<String> = stretch.nights.into_iter().filter_map(place).collect();
                view! {
                    <polyline
                        class:away=stretch.away
                        style:stroke=line_color(line.color)
                        points=places.join(" ")
                    />
                }
            })
            .collect_view();
        let dots = points
            .into_iter()
            .filter(|&(at, _)| line.played[at] && (nights <= MAX_DOTS))
            .map(|(at, y)| {
                view! { <circle style:fill=line_color(line.color) cx=x(at) cy=y r="4.5" /> }
            });
        view! {
            {path}
            {dots.collect_view()}
        }
    });
    // Everything near a night chooses it.
    let targets = (0..nights).map(|at| {
        let width = if nights == 1 { right - left } else { gap };
        view! {
            <rect
                class="target"
                data-night=at + 1
                x=x(at) - width / 2.0
                y="0"
                width=width
                height=HEIGHT
                on:click=move |_| on_choose.run(at)
            />
        }
    });
    view! {
        <svg class="chart" viewBox=format!("0 0 {WIDTH} {HEIGHT}") role="img" aria-label=label>
            {grid.collect_view()}
            {numbers.collect_view()}
            <line
                class="marker"
                x1=move || x(night.get())
                x2=move || x(night.get())
                y1=TOP
                y2=BOTTOM
            />
            {ends}
            {lines.collect_view()}
            {targets.collect_view()}
        </svg>
    }
}

/// The awards that somebody has earned. If there are none, not even the title.
#[component]
fn AwardCards(nights: Vec<Night>) -> impl IntoView {
    let state = expect_context::<AppState>();
    let currency = state.currency();
    let signed = |cents| format_signed(cents, &currency);
    let day = |night: usize| nights.get(night).map(|night| clock::day(night.date));
    let Awards {
        best,
        worst,
        rebuys,
        streak,
        won,
        comeback,
    } = awards(&nights);
    let who = |players: Vec<Id>| holders(state, players);
    // The day only if it is the same for all.
    let one_night = |all: &[poker_core::OneNight]| {
        let first = all.first()?;
        let names = who(all.iter().map(|one| one.player).collect());
        let same = all.iter().all(|one| one.night == first.night);
        let day = day(first.night).filter(|_| same);
        Some((names, signed(first.net), day))
    };
    let best = one_night(&best).map(|(names, net, day)| {
        view! {
            <div class="card award wide yellow">
                <small>{text::BEST_NIGHT}</small>
                <b>{names} " " <span class="whole">{net}</span></b>
                <small>{day}</small>
            </div>
        }
    });
    let mut cards: Vec<(&str, String, String)> = Vec::new();
    if let Some((names, net, day)) = one_night(&worst) {
        let about = day.map_or(net.clone(), |day| format!("{net}, {day}"));
        cards.push((text::WORST_NIGHT, names, about));
    }
    if let Some(first) = rebuys.first() {
        let names = who(rebuys.iter().map(|one| one.player).collect());
        cards.push((text::MOST_REBUYS, names, text::rebuys(first.count)));
    }
    if let Some(first) = streak.first() {
        let names = who(streak.iter().map(|one| one.player).collect());
        cards.push((text::WINNING_STREAK, names, text::in_a_row(first.nights)));
    }
    if let Some(first) = won.first() {
        let names = who(won.iter().map(|one| one.player).collect());
        let about = match &won[..] {
            [one] => text::ahead_on(one.won, one.played),
            _ => text::nights_each(first.won),
        };
        cards.push((text::MOST_NIGHTS_WON, names, about));
    }
    let comeback = comeback.first().map(|first| {
        let names = who(comeback.iter().map(|one| one.player).collect());
        let about = match &comeback[..] {
            [
                Comeback {
                    from,
                    from_night,
                    to,
                    to_night,
                    ..
                },
            ] => text::climbed(&signed(*from), from_night + 1, &signed(*to), to_night + 1),
            _ => text::each(&signed(first.to.saturating_sub(first.from))),
        };
        view! {
            <div class="card award wide">
                <small>{text::BIGGEST_COMEBACK}</small>
                <b>{names}</b>
                <small>{about}</small>
            </div>
        }
    });
    if best.is_none() && cards.is_empty() && comeback.is_none() {
        return None;
    }
    let cards = cards.into_iter().map(|(title, names, about)| {
        view! {
            <div class="card award">
                <small>{title}</small>
                <b>{names}</b>
                <small>{about}</small>
            </div>
        }
    });
    Some(view! {
        <h2>{text::AWARDS}</h2>
        <div class="awards">{best} {cards.collect_view()} {comeback}</div>
    })
}

/// The names of who holds an award, each once, or how many if they are many.
fn holders(state: AppState, mut players: Vec<Id>) -> String {
    // Those of one player are together.
    players.dedup();
    if players.len() > 3 {
        return text::many_players(players.len());
    }
    let names: Vec<String> = players.iter().map(|&id| state.player_name(id)).collect();
    names.join(", ")
}
