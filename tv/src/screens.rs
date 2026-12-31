//! What the TV shows. Everything comes from the phone, ready to show.

use leptos::prelude::*;
use poker_core::timer_view;
use poker_tv::{Award, AwardCards, End, EndRow, PlayerRow, Playing, RankRow, Ranking};

use crate::{
    clock::time_left,
    race::{RaceChart, line_color},
};

const NAME: &str = "Poker Tracker";
const CHOOSE: &str = "Choose what to show on the phone";
const TOO_NEW: &str = "This phone's app is newer than this page. Try again in a few minutes.";

/// From this many minutes on, a level's clock has another digit.
const LONG_LEVEL: u32 = 100;

/// Until the phone says what to show.
#[component]
pub fn Empty() -> impl IntoView {
    view! { <Home>{CHOOSE}</Home> }
}

#[component]
pub fn TooNew() -> impl IntoView {
    view! { <Home>{TOO_NEW}</Home> }
}

#[component]
fn Home(children: Children) -> impl IntoView {
    view! {
        <main class="screen home">
            <h1 class="wide">{NAME}</h1>
            <p>{children()}</p>
        </main>
    }
}

/// An elimination until one player is left. `now` is the phone's time.
#[component]
pub fn Elimination(playing: Playing, now: Signal<i64>) -> impl IntoView {
    let Playing {
        levels,
        timer,
        tag,
        still_in,
        players,
        more,
    } = playing;
    let only_levels: Vec<_> = levels.iter().map(|one| one.level.clone()).collect();
    let is_long = only_levels.iter().any(|one| one.minutes >= LONG_LEVEL);
    let shown = Memo::new(move |_| timer_view(&only_levels, &timer, now.get()));
    let time = Memo::new(move |_| time_left(shown.read().remaining_ms));
    let at = Memo::new(move |_| shown.read().level);
    // It has at least one level, as the rules of the app demand.
    let level = Memo::new(move |_| levels.get(at.get()).cloned());
    let title = move || level.get().map(|level| level.title);
    let blinds = move || level.get().map(|level| level.blinds);
    let next = move || level.get().map(|level| level.next);
    let stands_still = tag.is_some();
    let rows = players.iter().map(|PlayerRow { name, place }| {
        let name = name.clone();
        match place.clone() {
            None => view! {
                <div class="row">
                    <span class="line">{name}</span>
                </div>
            }
            .into_any(),
            Some(place) => view! {
                <div class="row out">
                    <span class="line">
                        <s>{name}</s>
                    </span>
                    <span>{place}</span>
                </div>
            }
            .into_any(),
        }
    });
    let count = players.len();
    let rows = rows.collect_view();
    view! {
        <main class="screen elimination playing" class:stands-still=stands_still>
            <section class="box level">
                <div class="top">
                    <span>{title}</span>
                    {tag.map(|tag| view! { <span class="tag">{tag}</span> })}
                </div>
                <p class="clock" class:long=is_long>
                    {time}
                </p>
                <p class="blinds wide fit">{blinds}</p>
                <p class="next fit">{next}</p>
            </section>
            <List head=still_in count more>
                {rows}
            </List>
        </main>
    }
}

/// An elimination that somebody won.
#[component]
pub fn TheEnd(end: End) -> impl IntoView {
    let End {
        name,
        winner,
        prize,
        pot,
        played,
        rows,
        more,
    } = end;
    let count = rows.len();
    let rows = rows.into_iter().enumerate();
    let rows = rows.map(|(at, EndRow { place, name, prize })| {
        let is_winner = at == 0;
        let is_out = prize.is_none();
        view! {
            <div class="row" class:yellow=is_winner class:out=is_out>
                <span class="place">{place}</span>
                <span class="line">{name}</span>
                {prize.map(|prize| view! { <span class="amount">{prize}</span> })}
            </div>
        }
    });
    let rows = rows.collect_view();
    view! {
        <main class="screen elimination end">
            <section class="box won yellow">
                <p class="small line">{name}</p>
                <div class="place-for-winner fit-in">
                    <h1 class="winner wide fit">{winner}</h1>
                </div>
                <p class="prize wide fit">{prize}</p>
                <p class="small pot fit">{pot}</p>
            </section>
            <List head=played count more>
                {rows}
            </List>
        </main>
    }
}

/// The race of a cash tourney, beside who is ahead.
#[component]
pub fn League(ranking: Ranking) -> impl IntoView {
    let Ranking {
        name,
        after,
        race,
        rows,
        more,
    } = ranking;
    let count = rows.len();
    // Without a line in the chart there is no color, but the names stay in line.
    let swatch = |color: Option<usize>| match color {
        Some(color) => {
            view! { <i class="swatch" style:background=line_color(color)></i> }.into_any()
        }
        None => view! { <i class="no-swatch"></i> }.into_any(),
    };
    let rows = rows.into_iter().map(|row| {
        let RankRow {
            place,
            color,
            name,
            amount,
            net,
        } = row;
        view! {
            <div class="row">
                <span class="place">{place}</span>
                {swatch(color)}
                <span class="line">{name}</span>
                <span class="amount" class:green=(net > 0) class:red=(net < 0)>
                    {amount}
                </span>
            </div>
        }
    });
    let rows = rows.collect_view();
    view! {
        <main class="screen league ranking">
            <Title name after />
            <section class="box">
                <RaceChart race />
            </section>
            <List count more>
                {rows}
            </List>
        </main>
    }
}

/// The awards of a cash tourney. However many there are, they fill the screen.
#[component]
pub fn Awards(awards: AwardCards) -> impl IntoView {
    let AwardCards {
        name,
        after,
        best,
        mut cards,
    } = awards;
    let in_first_line = match cards.len() {
        5 => 3,
        4 => 2,
        all => all,
    };
    let second = cards.split_off(in_first_line);
    let best = best.map(|Award { title, who, about }| {
        view! {
            <section class="box award best yellow">
                <div class="fit-in">
                    <span>{title}</span>
                    <b class="wide fit prefers-one-line">{who}</b>
                    {about.map(|about| view! { <span>{about}</span> })}
                </div>
            </section>
        }
    });
    let line = |cards: Vec<Award>| {
        let card = |Award { title, who, about }| {
            view! {
                <section class="box award">
                    <div class="fit-in">
                        <span>{title}</span>
                        <b class="wide fit prefers-one-line">{who}</b>
                        <span class="fit prefers-one-line">{about}</span>
                    </div>
                </section>
            }
        };
        let cards = cards.into_iter().map(card).collect_view();
        view! { <div class="cards">{cards}</div> }
    };
    let lines = [cards, second].into_iter().filter(|line| !line.is_empty());
    let lines = lines.map(line).collect_view();
    view! {
        <main class="screen league awards">
            <Title name after />
            {best}
            {lines}
        </main>
    }
}

#[component]
fn Title(name: String, after: String) -> impl IntoView {
    view! {
        <header class="title">
            <h1 class="wide line">{name}</h1>
            <span>{after}</span>
        </header>
    }
}

/// `count` rows, below a line about them, if any. `more` ends a list that is cut.
#[component]
fn List(
    #[prop(optional, into)] head: Option<String>,
    count: usize,
    more: Option<String>,
    children: Children,
) -> impl IntoView {
    let rows = count + usize::from(head.is_some()) + usize::from(more.is_some());
    // With places of two digits.
    let is_long = count >= 10;
    view! {
        <section class="box list" class:long=is_long style=format!("--rows: {rows}")>
            {head
                .map(|head| {
                    view! {
                        <div class="row head">
                            <span class="line">{head}</span>
                        </div>
                    }
                })}
            {children()}
            {more
                .map(|more| {
                    view! {
                        <div class="row more">
                            <span class="line">{more}</span>
                        </div>
                    }
                })}
        </section>
    }
}
