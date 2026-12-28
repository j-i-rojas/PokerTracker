use leptos::prelude::*;
use poker_core::{RuleError, check_places, parse_whole, split_total};

use super::{Button, ButtonKind, Card, NumberInput, Row, form::Form};
use crate::text;

/// A split as it would be typed, for `SplitEditor`.
pub fn type_split(split: &[u8]) -> Vec<String> {
    split.iter().map(u8::to_string).collect()
}

fn read_share(typed: &str) -> Option<u8> {
    u8::try_from(parse_whole(typed)?).ok()
}

/// What was typed, for an action, which checks that it adds up.
pub fn read_split(typed: &[String]) -> Result<Vec<u8>, RuleError> {
    let split: Option<Vec<u8>> = typed.iter().map(|share| read_share(share)).collect();
    split.ok_or(RuleError::BadSplit)
}

/// Edits the percentage of the pot for each paid place, and says what they add
/// up to. It shows `typed` and nothing else, so `on_change` must change that.
#[component]
pub fn SplitEditor(
    #[prop(into)] typed: Signal<Vec<String>>,
    #[prop(into)] on_change: Callback<Vec<String>>,
    #[prop(into)] players: Signal<usize>,
    /// Nobody can join any more, so there can't be more places than players.
    #[prop(optional)]
    players_are_fixed: bool,
) -> impl IntoView {
    let form = expect_context::<Form>();
    let places = Memo::new(move |_| typed.read().len());
    let total = Memo::new(move |_| {
        let readable: Vec<u8> = typed.read().iter().filter_map(|t| read_share(t)).collect();
        split_total(&readable)
    });
    // Marked without words of their own: the line below the fields has them.
    let problem =
        Signal::derive(move || (form.has_bad_split() && total.get() != 100).then_some(""));
    let too_many = move || {
        let (places, players) = (places.get(), players.get());
        // Nobody yet is no mistake, just not finished.
        let is_wrong = players > 0 && check_places(places, players).is_err();
        is_wrong.then(|| text::too_many_places(places, players))
    };
    let change = move |change: &dyn Fn(&mut Vec<String>)| {
        let mut split = typed.get_untracked();
        change(&mut split);
        on_change.run(split);
    };
    let row = move |at: usize| {
        let share = Signal::derive(move || typed.read().get(at).cloned().unwrap_or_default());
        let set = move |typed: String| {
            change(&|split| {
                if let Some(share) = split.get_mut(at) {
                    share.clone_from(&typed);
                }
            });
        };
        let end = move || {
            view! {
                <NumberInput
                    label=text::share_of(at + 1)
                    hide_label=true
                    value=share
                    on_input=set
                    max=100
                    problem
                />
                <b>"%"</b>
            }
        };
        view! {
            <Row end>
                <b>{text::place(at + 1)}</b>
            </Row>
        }
    };
    view! {
        <Card>
            <For each=move || 0..places.get() key=|at| *at children=row />
        </Card>
        <div class="split-notes" aria-live="polite">
            <p class="total" class:bad=move || total.get() != 100>
                {move || text::split_total(total.get())}
            </p>
            {move || too_many().map(|text| view! { <p class="total bad">{text}</p> })}
        </div>
        <div class="pair">
            <Button
                kind=ButtonKind::Plain
                disabled=Signal::derive(move || places.get() <= 1)
                on_click=move |_| change(&|split| drop(split.pop()))
            >
                {move || text::remove_place(places.get())}
            </Button>
            <Button
                kind=ButtonKind::Plain
                disabled=Signal::derive(move || {
                    players_are_fixed && check_places(places.get() + 1, players.get()).is_err()
                })
                on_click=move |_| change(&|split| split.push(String::new()))
            >
                {move || text::add_place(places.get() + 1)}
            </Button>
        </div>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_split_reads_back_the_same() {
        assert_eq!(read_split(&type_split(&[50, 30, 20])), Ok(vec![50, 30, 20]));
        for typed in ["", "256", "-1", "12.5", "ten"] {
            let typed = ["50".to_string(), typed.to_string()];
            assert_eq!(read_split(&typed), Err(RuleError::BadSplit), "{typed:?}");
        }
    }
}
