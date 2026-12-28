//! The pieces every screen is built from. Their styles are in `styles.css`.

mod amount;
mod button;
mod card;
mod chip_editor;
mod chip_icon;
mod fields;
mod form;
mod nav;
mod screen;
mod sheet;

pub use amount::{Amount, Big};
pub use button::{Button, ButtonKind};
#[allow(unused_imports, reason = "Task 10 uses the first row colors")]
pub use card::RowColor;
pub use card::{Card, CardColor, Empty, Row};
pub use chip_editor::{ChipDraft, ChipEditor, read_chips};
pub use chip_icon::ChipIcon;
pub use fields::{MoneyInput, TextInput};
pub use form::{Actions, scroll_to};
pub use screen::{Screen, Section};
pub use sheet::{Confirm, Sheet, SheetHandle};
