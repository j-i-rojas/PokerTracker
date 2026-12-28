use leptos::prelude::*;
use poker_core::{
    Level, MAX_LEVEL_MINUTES, MAX_LEVELS, RuleError, check_levels, next_level, parse_whole,
};
use uuid::Uuid;

use super::{Button, ButtonKind, Card, NumberInput, Row};
use crate::text;

/// A blind level being edited: what is typed in its fields.
#[derive(Clone)]
pub struct LevelDraft {
    id: Uuid,
    small: String,
    big: String,
    minutes: String,
}

impl LevelDraft {
    pub fn new(level: &Level) -> Self {
        Self {
            id: Uuid::new_v4(),
            small: level.small.to_string(),
            big: level.big.to_string(),
            minutes: level.minutes.to_string(),
        }
    }

    fn read(&self) -> Option<Level> {
        Some(Level {
            small: parse_whole(&self.small)?,
            big: parse_whole(&self.big)?,
            minutes: parse_whole(&self.minutes)?,
        })
    }
}

/// The edited levels, for an action.
pub fn read_levels(drafts: &[LevelDraft]) -> Result<Vec<Level>, RuleError> {
    let levels: Option<Vec<Level>> = drafts.iter().map(LevelDraft::read).collect();
    let levels = levels.ok_or(RuleError::BadLevels)?;
    check_levels(&levels)?;
    Ok(levels)
}

/// What is typed as the minutes of all of them, if it is the same.
fn shared_minutes(drafts: &[LevelDraft]) -> Option<String> {
    let first = &drafts.first()?.minutes;
    let same = drafts.iter().all(|draft| draft.minutes == *first);
    same.then(|| first.clone())
}

/// Edits the blind levels, behind a line that sums them up. Nothing is saved
/// until the screen sends what `read_levels` returns. If that fails, open it:
/// what needs fixing is inside.
#[component]
pub fn LevelEditor(levels: RwSignal<Vec<LevelDraft>>, open: RwSignal<bool>) -> impl IntoView {
    let summary = move || match read_levels(&levels.read()) {
        Ok(levels) => text::levels_summary(&levels),
        Err(_) => text::LEVELS_UNREADABLE.into(),
    };
    view! {
        <Card>
            <Row>
                <button
                    type="button"
                    class="open"
                    aria-expanded=move || open.get().to_string()
                    on:click=move |_| open.update(|open| *open = !*open)
                >
                    <span>
                        <b>{text::BLIND_LEVELS}</b>
                        " "
                        <small>{summary}</small>
                    </span>
                </button>
            </Row>
        </Card>
        <Show when=move || open.get()>
            <Levels levels />
        </Show>
    }
}

#[component]
fn Levels(levels: RwSignal<Vec<LevelDraft>>) -> impl IntoView {
    let set_all_minutes = move |typed: String| {
        levels.update(|levels| {
            for level in levels {
                level.minutes.clone_from(&typed);
            }
        });
    };
    let add = move |_| {
        levels.update(|drafts| {
            // One that can't be read says nothing about the next.
            let readable: Vec<Level> = drafts.iter().filter_map(LevelDraft::read).collect();
            drafts.push(LevelDraft::new(&next_level(&readable)));
        });
    };
    let ids = move || -> Vec<Uuid> { levels.read().iter().map(|level| level.id).collect() };
    view! {
        <Card pad=true>
            <NumberInput
                label=text::MINUTES_FOR_ALL
                value=Signal::derive(move || shared_minutes(&levels.read()).unwrap_or_default())
                on_input=set_all_minutes
                max=MAX_LEVEL_MINUTES
                blank=text::DIFFERENT
            />
        </Card>
        <Card>
            <For each=ids key=|id| *id children=move |id| view! { <LevelRow levels id /> } />
        </Card>
        <Button
            kind=ButtonKind::Plain
            disabled=Signal::derive(move || levels.read().len() >= MAX_LEVELS)
            on_click=add
        >
            {text::ADD_LEVEL}
        </Button>
    }
}

#[component]
fn LevelRow(levels: RwSignal<Vec<LevelDraft>>, id: Uuid) -> impl IntoView {
    let number = Memo::new(move |last: Option<&usize>| {
        let at = levels.read().iter().position(|level| level.id == id);
        // It is only gone for the moment it takes to take the row away.
        at.map_or_else(|| last.copied().unwrap_or_default(), |at| at + 1)
    });
    let get = move |field: fn(&LevelDraft) -> &String| {
        Signal::derive(move || {
            let levels = levels.read();
            let level = levels.iter().find(|level| level.id == id);
            level.map(|level| field(level).clone()).unwrap_or_default()
        })
    };
    let set = move |field: fn(&mut LevelDraft) -> &mut String| {
        move |typed: String| {
            levels.update(|levels| {
                if let Some(level) = levels.iter_mut().find(|level| level.id == id) {
                    *field(level) = typed;
                }
            });
        }
    };
    let blinds_swapped = Signal::derive(move || {
        let levels = levels.read();
        let level = levels.iter().find(|level| level.id == id)?.read()?;
        (level.big < level.small).then_some(text::BIG_BLIND_TOO_LOW)
    });
    let fields = move || {
        let number = number.get();
        view! {
            <NumberInput
                label=text::small_blind_of(number)
                short_label=text::SMALL_BLIND
                value=get(|level| &level.small)
                on_input=set(|level| &mut level.small)
                max=u32::MAX
            />
            <NumberInput
                label=text::big_blind_of(number)
                short_label=text::BIG_BLIND
                value=get(|level| &level.big)
                on_input=set(|level| &mut level.big)
                max=u32::MAX
                problem=blinds_swapped
            />
            <NumberInput
                label=text::minutes_of(number)
                short_label=text::MINUTES
                value=get(|level| &level.minutes)
                on_input=set(|level| &mut level.minutes)
                max=MAX_LEVEL_MINUTES
            />
        }
    };
    view! {
        <div class="level">
            <div class="figure">
                <b>{move || text::level(number.get())}</b>
                <Button
                    kind=ButtonKind::Plain
                    small=true
                    label=Signal::derive(move || text::remove_level(number.get()))
                    disabled=Signal::derive(move || levels.read().len() == 1)
                    on_click=move |_| levels.update(|levels| levels.retain(|level| level.id != id))
                >
                    "×"
                </Button>
            </div>
            <div class="numbers">{fields}</div>
        </div>
    }
}

#[cfg(test)]
mod tests {
    use poker_core::default_levels;

    use super::*;

    fn drafts() -> Vec<LevelDraft> {
        default_levels().iter().map(LevelDraft::new).collect()
    }

    #[test]
    fn untouched_levels_read_back_the_same() {
        assert_eq!(read_levels(&drafts()), Ok(default_levels()));
    }

    #[test]
    fn levels_with_a_problem_cannot_be_read() {
        for typed in ["", "0", "ten", "1,000", "24"] {
            let mut drafts = drafts();
            drafts[0].big = typed.into();
            assert_eq!(read_levels(&drafts), Err(RuleError::BadLevels), "{typed}");
        }
    }

    #[test]
    fn minutes_are_shared_only_if_all_are_the_same() {
        let mut drafts = drafts();
        assert_eq!(shared_minutes(&drafts), Some("15".into()));
        drafts[3].minutes = "20".into();
        assert_eq!(shared_minutes(&drafts), None);
    }
}
