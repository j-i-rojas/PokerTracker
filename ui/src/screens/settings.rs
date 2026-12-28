use leptos::{prelude::*, task::spawn_local};
use poker_core::{Action, Cents, RuleError, Settings as Saved, Theme};

use crate::{
    components::{
        Actions, Button, Card, ChipDraft, ChipEditor, MoneyInput, Screen, Section, TextInput,
        read_chips,
    },
    state::AppState,
    text,
};

/// The settings on screen, which may not be valid yet.
#[derive(Clone, Copy)]
struct Draft {
    theme: RwSignal<Theme>,
    currency: RwSignal<String>,
    chips: RwSignal<Vec<ChipDraft>>,
    usual_buy_in: RwSignal<Option<Cents>>,
}

impl Draft {
    fn new(saved: &Saved) -> Self {
        Self {
            theme: RwSignal::new(saved.theme),
            currency: RwSignal::new(saved.currency.clone()),
            chips: RwSignal::new(saved.chip_set.iter().map(ChipDraft::new).collect()),
            usual_buy_in: RwSignal::new(Some(saved.usual_buy_in)),
        }
    }

    /// Fails while an amount cannot be read; the action checks the rest.
    fn read(&self) -> Result<Saved, RuleError> {
        Ok(Saved {
            theme: self.theme.get(),
            currency: self.currency.read().trim().to_string(),
            chip_set: read_chips(&self.chips.read())?,
            usual_buy_in: self.usual_buy_in.get().ok_or(RuleError::BadAmount)?,
        })
    }
}

#[component]
pub fn Settings() -> impl IntoView {
    let state = expect_context::<AppState>();
    let draft = Draft::new(&state.data.read_untracked().settings);
    let just_saved = RwSignal::new(false);
    let status = Signal::derive(move || {
        if draft.read().as_ref() != Ok(&state.data.read().settings) {
            Some(text::UNSAVED.to_string())
        } else {
            just_saved.get().then(|| text::SETTINGS_SAVED.to_string())
        }
    });
    let save = move |_| match untrack(|| draft.read()) {
        Ok(settings) => spawn_local(async move {
            if state.run(Action::UpdateSettings { settings }).await {
                just_saved.set(true);
            }
        }),
        Err(error) => state.refuse(error),
    };

    view! {
        <Screen section=Section::Cash title=text::SETTINGS nav=true>
            <ThemeChoice theme=draft.theme />
            <Card pad=true>
                <TextInput label=text::CURRENCY value=draft.currency />
            </Card>
            <div>
                <h2>{text::USUAL_CHIPS}</h2>
                <small>{text::USUAL_CHIPS_HELP}</small>
            </div>
            <ChipEditor chips=draft.chips />
            <Card pad=true>
                <MoneyInput label=text::USUAL_BUY_IN value=draft.usual_buy_in />
            </Card>
            <Actions status>
                <Button on_click=save>{text::SAVE_SETTINGS}</Button>
            </Actions>
        </Screen>
    }
}

#[component]
fn ThemeChoice(theme: RwSignal<Theme>) -> impl IntoView {
    let choices = [
        (Theme::System, text::THEME_SYSTEM),
        (Theme::Light, text::THEME_LIGHT),
        (Theme::Dark, text::THEME_DARK),
    ];
    let choices = choices.map(|(choice, name)| {
        let chosen = move || theme.get() == choice;
        view! {
            <label class:chosen=chosen>
                <input
                    type="radio"
                    name="theme"
                    prop:checked=chosen
                    on:change=move |_| theme.set(choice)
                />
                {name}
            </label>
        }
    });
    view! {
        <h2 id="theme">{text::THEME}</h2>
        <Card>
            <div class="choices" role="radiogroup" aria-labelledby="theme">
                {choices.into_iter().collect_view()}
            </div>
        </Card>
    }
}
