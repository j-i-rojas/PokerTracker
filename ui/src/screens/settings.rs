use std::pin::Pin;

use leptos::{html, prelude::*, task::spawn_local};
use leptos_router::hooks::use_navigate;
use poker_core::{
    Action, Cents, RestorePreview, RuleError, Settings as Saved, Theme, check_settings,
};
use web_sys::ScrollLogicalPosition;

use super::{channel::ThisApp, import::IMPORT, restore::ConfirmRestore};
use crate::{
    backend, clock,
    components::{
        Actions, Button, ButtonKind, Card, CardColor, ChipContents, ChipDraft, ChipEditor,
        MoneyInput, Screen, Section, Sheet, TextInput, read_chips, scroll_to, view_changed,
    },
    state::{AppState, Replacement, SaveError},
    text,
};

/// Settings that are not saved, kept while the preview of an import covers the
/// screen. Not for an import or restore that was done: then they are about nothing.
#[derive(Clone, Copy, Default)]
pub struct SettingsEdits(StoredValue<Option<Edits>>);

struct Edits {
    theme: Theme,
    currency: String,
    chips: Vec<ChipContents>,
    usual_buy_in: Option<Cents>,
}

impl SettingsEdits {
    /// Whether there are any.
    pub fn exist(self) -> bool {
        self.0.with_value(Option::is_some)
    }

    fn take(self) -> Option<Edits> {
        self.0.try_update_value(Option::take).flatten()
    }
}

type LocalWork = Pin<Box<dyn Future<Output = Result<(), SaveError>>>>;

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

    fn from_edits(edits: &Edits) -> Self {
        Self {
            theme: RwSignal::new(edits.theme),
            currency: RwSignal::new(edits.currency.clone()),
            chips: RwSignal::new(edits.chips.iter().map(ChipDraft::from_contents).collect()),
            usual_buy_in: RwSignal::new(edits.usual_buy_in),
        }
    }

    fn edits(&self) -> Edits {
        let chips = self.chips.read_untracked();
        Edits {
            theme: self.theme.get_untracked(),
            currency: self.currency.get_untracked(),
            chips: chips.iter().map(ChipDraft::contents).collect(),
            usual_buy_in: self.usual_buy_in.get_untracked(),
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
    move || {
        // Then the fields must show the new settings.
        state.replacements.track();
        view! { <CurrentSettings /> }
    }
}

#[component]
fn CurrentSettings() -> impl IntoView {
    let state = expect_context::<AppState>();
    let kept = expect_context::<SettingsEdits>();
    let replaced = state.just_replaced.try_update_value(Option::take).flatten();
    let edits = kept.take().filter(|_| replaced.is_none());
    let draft = match &edits {
        Some(edits) => Draft::from_edits(edits),
        None => Draft::new(&state.data.read_untracked().settings),
    };
    let just_saved = RwSignal::new(false);
    let unsaved = Memo::new(move |_| draft.read().as_ref() != Ok(&state.data.read().settings));
    let status = Signal::derive(move || {
        if unsaved.get() {
            Some(text::UNSAVED.to_string())
        } else {
            just_saved.get().then(|| text::SETTINGS_SAVED.to_string())
        }
    });
    let read = move || {
        let settings = draft.read()?;
        check_settings(&settings)?;
        Ok(settings)
    };
    let save = move |_| match untrack(read) {
        Ok(settings) => spawn_local(async move {
            if state.run(Action::UpdateSettings { settings }).await {
                just_saved.set(true);
            }
        }),
        Err(error) => state.refuse(error),
    };

    view! {
        <Screen section=Section::Cash title=text::SETTINGS main_place=true>
            {replaced.map(|by| view! { <Replaced by /> })}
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
            <YourData
                unsaved
                keep_edits=move |()| {
                    kept.0.set_value(unsaved.get_untracked().then(|| draft.edits()));
                }
            />
            <ThisApp />
            <Actions status>
                <Button on_click=save>{text::SAVE_SETTINGS}</Button>
            </Actions>
        </Screen>
    }
}

/// Says that everything was replaced.
#[component]
fn Replaced(by: Replacement) -> impl IntoView {
    let kept = expect_context::<AppState>().has_backup.get_untracked();
    let (title, help) = match by {
        Replacement::Import => (text::IMPORTED, text::IMPORTED_HELP),
        Replacement::Restore(_) if kept => (text::RESTORED, text::RESTORED_HELP),
        Replacement::Restore(_) => (text::RESTORED, text::RESTORED_OVER_NOTHING),
    };
    view! {
        <Card color=CardColor::Green pad=true>
            <b>{title}</b>
            <p class="sub">{help}</p>
        </Card>
    }
}

/// The question that is open.
#[derive(Clone, PartialEq)]
enum Question {
    ExportWithoutEdits,
    Restore(RestorePreview),
}

/// Exporting, importing, and restoring what was here before.
#[component]
fn YourData(
    /// The form has changes that are not saved.
    #[prop(into)]
    unsaved: Signal<bool>,
    /// Keeps them for when the user comes back from the preview.
    #[prop(into)]
    keep_edits: Callback<()>,
) -> impl IntoView {
    let state = expect_context::<AppState>();
    let navigate = use_navigate();
    let question = RwSignal::new(None);
    let close = move |()| question.set(None);
    let exported = NodeRef::<html::Div>::new();

    // An export may end after the user left and came back. Then it is not from
    // this screen, but it moves the buttons here all the same. `start` does this
    // for errors.
    Effect::new(move |before: Option<()>| {
        state.exported.track();
        state.has_backup.track();
        if before.is_some() {
            view_changed();
        }
    });

    // Gone once the screen is.
    let alive = StoredValue::new(());
    // Android's screens take a moment to open, and only one may.
    let busy = RwSignal::new(false);
    let start = move |work: LocalWork| {
        if busy.get_untracked() {
            return;
        }
        busy.set(true);
        spawn_local(async move {
            let error = work.await.err();
            let is_here = !alive.is_disposed();
            if is_here || error.is_some() {
                // The message may show on a screen that doesn't expect it.
                view_changed();
                state.error.set(error);
            }
            if is_here {
                busy.set(false);
            }
        });
    };

    let save_file = move || async move {
        let result = backend::export_data(clock::today()).await;
        // Also after a failure: the file of an earlier export is an old one.
        match &result {
            Ok(false) => {}
            _ => state.exported.set(result.is_ok()),
        }
        if result.map_err(SaveError::Command)? {
            request_animation_frame(move || {
                if let Some(exported) = exported.try_get_untracked().flatten() {
                    scroll_to(&exported, ScrollLogicalPosition::Nearest);
                }
            });
        }
        Ok(())
    };
    let export = move |_| {
        start(Box::pin(async move {
            match state.all_saved().await {
                Some(result) => result?,
                None => return Ok(()),
            }
            if alive.is_disposed() {
                return Ok(());
            }
            if unsaved.get_untracked() {
                question.set(Some(Question::ExportWithoutEdits));
                return Ok(());
            }
            save_file().await
        }));
    };
    let export_anyway = move |_| {
        question.set(None);
        start(Box::pin(save_file()));
    };
    let share = move |_| {
        start(Box::pin(async {
            let shared = backend::share_last_export().await;
            shared.map_err(SaveError::Command)
        }));
    };
    let import = move |_| {
        let navigate = navigate.clone();
        start(Box::pin(async move {
            // So that the preview counts them, and none comes after it.
            match state.all_saved().await {
                Some(result) => result?,
                None => return Ok(()),
            }
            if alive.is_disposed() {
                return Ok(());
            }
            let picked = backend::pick_import().await;
            let Some(preview) = picked.map_err(SaveError::Command)? else {
                return Ok(());
            };
            if alive.is_disposed() {
                // Nobody will see the preview.
                return backend::cancel_import().await.map_err(SaveError::Command);
            }
            keep_edits.run(());
            state.has_backup.set(preview.has_backup.unwrap_or(true));
            state.preview.set(Some(preview));
            navigate(IMPORT, Default::default());
            Ok(())
        }));
    };

    let restore = move |_| {
        start(Box::pin(async move {
            // So that the totals are the ones it replaces.
            match state.all_saved().await {
                Some(result) => result?,
                None => return Ok(()),
            }
            if alive.is_disposed() {
                return Ok(());
            }
            let preview = backend::preview_restore().await;
            let preview = preview.map_err(SaveError::Command)?;
            if !alive.is_disposed() {
                question.set(Some(Question::Restore(preview)));
            }
            Ok(())
        }));
    };

    view! {
        <div>
            <h2>{text::YOUR_DATA}</h2>
            <small>{text::YOUR_DATA_HELP}</small>
        </div>
        <div class="pair">
            <Button kind=ButtonKind::Plain disabled=busy on_click=export>
                {text::EXPORT_DATA}
            </Button>
            <Button kind=ButtonKind::Plain disabled=busy on_click=import>
                {text::IMPORT_DATA}
            </Button>
        </div>
        <Show when=move || state.exported.get()>
            <div node_ref=exported>
                <Card color=CardColor::Green pad=true>
                    <div class="fields" role="status">
                        <div>
                            <b>{text::EXPORTED}</b>
                            <p class="sub">{text::EXPORTED_HELP}</p>
                        </div>
                        <Button kind=ButtonKind::Plain disabled=busy on_click=share>
                            {text::SHARE_FILE}
                        </Button>
                    </div>
                </Card>
            </div>
        </Show>
        <Show when=move || state.has_backup.get()>
            <div class="pair">
                <Button
                    kind=ButtonKind::Plain
                    disabled=busy
                    on_click=restore
                >
                    {text::RESTORE_DATA}
                </Button>
            </div>
        </Show>
        {move || {
            question
                .get()
                .map(|question| match question {
                    Question::ExportWithoutEdits => {
                        view! {
                            <Sheet title=text::EXPORT_UNSAVED on_close=close let:sheet>
                                <p>{text::EXPORT_UNSAVED_HELP}</p>
                                <Actions>
                                    <Button
                                        kind=ButtonKind::Plain
                                        on_click=move |_| sheet.close()
                                    >
                                        {text::CANCEL}
                                    </Button>
                                    <Button on_click=export_anyway>{text::EXPORT_ANYWAY}</Button>
                                </Actions>
                            </Sheet>
                        }
                            .into_any()
                    }
                    Question::Restore(preview) => {
                        let drops_edits = unsaved.get_untracked();
                        view! { <ConfirmRestore preview drops_edits on_close=close /> }
                            .into_any()
                    }
                })
        }}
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
