//! The running totals of a cash tourney as lines.

use leptos::prelude::*;
use poker_core::Cents;
use poker_tv::{Race, RaceLine};

// Sizes in the units of the drawing, which has the shape of its box.
const WIDTH: f64 = 1130.0;
const HEIGHT: f64 = 854.0;
const TOP: f64 = 50.0;
const BOTTOM: f64 = HEIGHT - 80.0;
const RIGHT: f64 = WIDTH - 45.0;
/// About the width of a character of an amount, on the wide side.
const CHAR: f64 = 23.0;
/// Most nights whose numbers fit below the chart.
const MAX_NUMBERS: usize = 12;
/// With more nights than this, dots would hide the lines.
const MAX_DOTS: usize = 20;

#[component]
pub fn RaceChart(race: Race) -> impl IntoView {
    let Race {
        first,
        ticks,
        mut lines,
    } = race;
    let nights = lines.iter().map(|line| line.amounts.len()).max();
    let nights = nights.unwrap_or(0);
    let longest = ticks.iter().map(|(_, label)| label.chars().count()).max();
    let left = longest.unwrap_or(0) as f64 * CHAR + 30.0;

    let low = ticks.first().map_or(0, |tick| tick.0) as f64;
    let high = ticks.last().map_or(0, |tick| tick.0) as f64;
    let y = move |cents: Cents| {
        if low == high {
            return (TOP + BOTTOM) / 2.0;
        }
        TOP + (high - cents as f64) / (high - low) * (BOTTOM - TOP)
    };
    let x = move |at: usize| match nights {
        0 | 1 => (left + RIGHT) / 2.0,
        // Not from the very edge, so that the first dots are clear of the amounts.
        _ => left + 15.0 + at as f64 * (RIGHT - left - 15.0) / (nights - 1) as f64,
    };

    let grid = ticks.into_iter().map(|(tick, label)| {
        view! {
            <line class="grid" class:zero=tick == 0 x1=left x2=RIGHT y1=y(tick) y2=y(tick) />
            <text x=left - 17.0 y=y(tick) + 13.0 text-anchor="end">
                {label}
            </text>
        }
    });
    let numbers = numbered(nights).into_iter().map(|at| {
        view! {
            <text class="game" x=x(at) y=HEIGHT - 24.0 text-anchor="middle">
                {first + at}
            </text>
        }
    });
    // The leader's line is drawn last, over the others.
    lines.sort_by_key(|line| line.amounts.last().copied().flatten());
    let lines = lines.into_iter().map(|line| {
        let RaceLine {
            color,
            amounts,
            played,
        } = line;
        let color = line_color(color);
        let points: Vec<(usize, f64, f64)> = amounts
            .iter()
            .enumerate()
            .filter_map(|(at, &amount)| Some((at, x(at), y(amount?))))
            .collect();
        let played = |at: usize| played.get(at) == Some(&true);
        // Each step leads to its night. Those to a night that the player missed are
        // away, and those of a kind in a row are drawn as one.
        let steps = points.get(1..).unwrap_or_default();
        let mut start = 0;
        let mut path = Vec::new();
        for stretch in steps.chunk_by(|a, b| played(a.0) == played(b.0)) {
            let end = start + stretch.len();
            let places: Vec<String> = points[start..=end]
                .iter()
                .map(|(_, x, y)| format!("{x:.1},{y:.1}"))
                .collect();
            let is_away = !played(points[end].0);
            path.push(view! {
                <polyline
                    class:away=is_away
                    style:stroke=color.clone()
                    points=places.join(" ")
                />
            });
            start = end;
        }
        let dot = |&(at, x, y): &(usize, f64, f64)| {
            let is_last = at + 1 == nights;
            let is_shown = nights <= MAX_DOTS && (is_last || played(at));
            let r = if is_last { 15 } else { 10 };
            is_shown.then(|| view! { <circle style:fill=color.clone() cx=x cy=y r=r /> })
        };
        let dots = points.iter().map(dot).collect_view();
        view! {
            {path}
            {dots}
        }
    });
    view! {
        <svg class="race" viewBox=format!("0 0 {WIDTH} {HEIGHT}")>
            {grid.collect_view()}
            {numbers.collect_view()}
            {lines.collect_view()}
        </svg>
    }
}

pub fn line_color(color: usize) -> String {
    format!("var(--line-{color})")
}

/// Which of the nights have their number below them: all, or some that are evenly
/// apart. The first and the last always do.
fn numbered(nights: usize) -> Vec<usize> {
    let Some(last) = nights.checked_sub(1) else {
        return Vec::new();
    };
    let step = last.div_ceil(MAX_NUMBERS - 1).max(1);
    // Room for the last one's.
    let mut numbered: Vec<usize> = (0..last)
        .step_by(step)
        .filter(|at| (last - at) * 4 >= step * 3)
        .collect();
    numbered.push(last);
    numbered
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn some_nights_have_their_number() {
        assert!(numbered(0).is_empty());
        assert_eq!(numbered(1), [0]);
        assert_eq!(numbered(8), [0, 1, 2, 3, 4, 5, 6, 7]);
        assert_eq!(numbered(13), [0, 2, 4, 6, 8, 10, 12]);
        assert_eq!(numbered(14), [0, 2, 4, 6, 8, 10, 13]);
        for nights in 2..2_000 {
            let numbered = numbered(nights);
            assert!((2..=MAX_NUMBERS).contains(&numbered.len()), "{nights}");
            assert_eq!((numbered[0], numbered.last()), (0, Some(&(nights - 1))));
        }
    }
}
