use leptos::prelude::*;
use poker_core::{Cents, ChipKind, MAX_CHIP_KINDS, MAX_CHIP_VALUE, RuleError};
use uuid::Uuid;

use super::{
    Actions, Button, ButtonKind, Card, ChipIcon, MoneyInput, Row, Sheet, SheetHandle, TextInput,
};
use crate::text;

/// The colors to choose from, with the name a new chip of each gets. The first
/// four are the ones in the default chip set.
const SWATCHES: [(&str, &str); 10] = [
    (text::WHITE, "#d9d9d9"),
    (text::RED, "#ff2d4d"),
    (text::BLUE, "#1560ff"),
    (text::BLACK, "#222222"),
    (text::GREEN, "#0c9a4e"),
    (text::YELLOW, "#ffc400"),
    (text::ORANGE, "#ff7a00"),
    (text::PURPLE, "#8b3dff"),
    (text::PINK, "#ff5cc0"),
    (text::BROWN, "#8a5a33"),
];

/// A chip being edited.
#[derive(Clone, Copy)]
pub struct ChipDraft {
    id: Uuid,
    name: RwSignal<String>,
    color: RwSignal<String>,
    /// `None` while the typed amount cannot be read.
    value: RwSignal<Option<Cents>>,
}

/// The name, the color and the value of a `ChipDraft`.
pub type ChipContents = (String, String, Option<Cents>);

impl ChipDraft {
    pub fn new(chip: &ChipKind) -> Self {
        Self::with(&chip.name, &chip.color, Some(chip.value))
    }

    /// What it holds, for `from_contents`. Unlike the draft, it outlives the
    /// screen.
    pub fn contents(&self) -> ChipContents {
        (
            self.name.get_untracked(),
            self.color.get_untracked(),
            self.value.get_untracked(),
        )
    }

    pub fn from_contents((name, color, value): &ChipContents) -> Self {
        Self::with(name, color, *value)
    }

    fn with(name: &str, color: &str, value: Option<Cents>) -> Self {
        Self {
            id: Uuid::new_v4(),
            name: RwSignal::new(name.into()),
            color: RwSignal::new(color.into()),
            value: RwSignal::new(value),
        }
    }

    /// Takes a color, and its name too unless the chip was given another.
    fn paint(&self, (name, color): (&str, &str)) {
        let old = self.color.get_untracked();
        if SWATCHES.contains(&(self.name.get_untracked().trim(), &old)) {
            self.name.set(name.into());
        }
        self.color.set(color.into());
    }
}

/// The edited chip set, for an action. Fails while an amount cannot be read;
/// the action checks the rest.
pub fn read_chips(chips: &[ChipDraft]) -> Result<Vec<ChipKind>, RuleError> {
    let read = |chip: &ChipDraft| {
        Ok(ChipKind {
            name: chip.name.read().trim().to_string(),
            color: chip.color.get(),
            value: chip.value.get().ok_or(RuleError::BadAmount)?,
        })
    };
    chips.iter().map(read).collect()
}

/// The first color not in use, or the first of all.
fn next_swatch(used: &[String]) -> (&'static str, &'static str) {
    let free = |(_, color): &&(&str, &str)| !used.iter().any(|used| used == color);
    *SWATCHES.iter().find(free).unwrap_or(&SWATCHES[0])
}

/// Edits a chip set: values in place, and names and colors in a sheet. Nothing
/// is saved until the screen sends what `read_chips` returns.
#[component]
pub fn ChipEditor(chips: RwSignal<Vec<ChipDraft>>) -> impl IntoView {
    let editing = RwSignal::new(None::<ChipDraft>);
    let add = move |_| {
        chips.update(|chips| {
            let used: Vec<String> = chips.iter().map(|c| c.color.get_untracked()).collect();
            let (name, color) = next_swatch(&used);
            chips.push(ChipDraft::with(name, color, None));
        });
    };
    let row = move |chip: ChipDraft| {
        let money = move || {
            view! {
                <MoneyInput
                    label=Signal::derive(move || text::chip_value(&chip.name.read()))
                    value=chip.value
                    max=MAX_CHIP_VALUE
                    hide_label=true
                />
            }
        };
        view! {
            <Row end=money>
                <button type="button" class="open" on:click=move |_| editing.set(Some(chip))>
                    <ChipIcon color=chip.color />
                    <span>
                        <b>{chip.name}</b>
                        <small>{text::CHANGE}</small>
                    </span>
                </button>
            </Row>
        }
    };
    let sheet = move || {
        let chip = editing.get()?;
        Some(view! { <ChipSheet chip chips on_close=move |_| editing.set(None) /> })
    };

    view! {
        <Card>
            <For each=move || chips.get() key=|chip| chip.id children=row />
        </Card>
        <Show when=move || chips.read().len() < MAX_CHIP_KINDS>
            <Button kind=ButtonKind::Plain on_click=add>
                {text::ADD_COLOR}
            </Button>
        </Show>
        {sheet}
    }
}

#[component]
fn ChipSheet(
    chip: ChipDraft,
    chips: RwSignal<Vec<ChipDraft>>,
    #[prop(into)] on_close: Callback<()>,
) -> impl IntoView {
    let remove = move |sheet: SheetHandle| {
        chips.update(|chips| chips.retain(|other| other.id != chip.id));
        sheet.close();
    };
    // A chip set needs one chip.
    let is_only = chips.read_untracked().len() == 1;
    let swatches = SWATCHES.map(|(name, color)| {
        let chosen = move || *chip.color.read() == *color;
        view! {
            <label class:chosen=chosen>
                <input
                    type="radio"
                    name="color"
                    aria-label=name
                    prop:checked=chosen
                    on:change=move |_| chip.paint((name, color))
                />
                <ChipIcon color=color />
            </label>
        }
    });

    view! {
        <Sheet title=text::CHANGE_CHIP on_close on_submit=SheetHandle::close let:sheet>
            <TextInput label=text::NAME value=chip.name />
            <div class="field">
                <b id="chip-color">{text::COLOR}</b>
                <div class="choices colors" role="radiogroup" aria-labelledby="chip-color">
                    {swatches.into_iter().collect_view()}
                </div>
            </div>
            <Actions>
                {(!is_only)
                    .then(|| {
                        view! {
                            <Button kind=ButtonKind::Danger on_click=move |_| remove(sheet)>
                                {text::REMOVE_CHIP}
                            </Button>
                        }
                    })} <Button>{text::DONE}</Button>
            </Actions>
        </Sheet>
    }
}

#[cfg(test)]
mod tests {
    use poker_core::{Settings, check_chip_set};

    use super::*;

    #[test]
    fn the_default_chips_are_among_the_swatches() {
        for chip in Settings::default().chip_set {
            assert!(SWATCHES.contains(&(&*chip.name, &*chip.color)), "{chip:?}");
        }
    }

    #[test]
    fn every_swatch_makes_a_valid_chip() {
        let chips = SWATCHES.map(|(name, color)| ChipKind {
            name: name.into(),
            color: color.into(),
            value: 100,
        });
        assert_eq!(check_chip_set(&chips), Ok(()));
    }

    #[test]
    fn a_new_chip_gets_a_color_not_in_use() {
        let mut used = Vec::new();
        for (name, color) in SWATCHES {
            assert_eq!(next_swatch(&used), (name, color));
            used.push(color.to_string());
        }
        assert_eq!(next_swatch(&used), SWATCHES[0]);
    }
}
