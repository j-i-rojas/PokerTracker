use serde::{Deserialize, Serialize};

use crate::{AppData, Id, MAX_BUY_IN, MAX_CURRENCY_CHARS, RuleError, Settings, check_chip_set};

/// A change to the data.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Action {
    AddPlayer { id: Id, name: String },
    RenamePlayer { id: Id, name: String },
    SetPlayerHidden { id: Id, hidden: bool },
    DeletePlayer { id: Id },
    UpdateSettings { settings: Settings },
}

impl AppData {
    /// Applies `action`. On error the data is left unchanged.
    pub fn apply(&mut self, action: Action, _now_ms: i64) -> Result<(), RuleError> {
        let mut next = self.clone();
        match action {
            Action::AddPlayer { id, name } => next.add_player(id, &name)?,
            Action::RenamePlayer { id, name } => next.rename_player(id, &name)?,
            Action::SetPlayerHidden { id, hidden } => next.player_mut(id)?.hidden = hidden,
            Action::DeletePlayer { id } => next.delete_player(id)?,
            Action::UpdateSettings { settings } => next.update_settings(settings)?,
        }
        *self = next;
        Ok(())
    }

    fn update_settings(&mut self, mut settings: Settings) -> Result<(), RuleError> {
        check_chip_set(&settings.chip_set)?;
        for chip in &mut settings.chip_set {
            chip.name = chip.name.trim().to_string();
        }

        settings.currency = settings.currency.trim().to_string();
        if !(1..=MAX_CURRENCY_CHARS).contains(&settings.currency.chars().count()) {
            return Err(RuleError::BadCurrency);
        }

        if !(1..=MAX_BUY_IN).contains(&settings.usual_buy_in) {
            return Err(RuleError::BadAmount);
        }
        let smallest = settings.chip_set.iter().map(|chip| chip.value).min();
        if smallest.is_none_or(|value| settings.usual_buy_in % value != 0) {
            return Err(RuleError::NotAChipMultiple);
        }

        self.settings = settings;
        Ok(())
    }
}
