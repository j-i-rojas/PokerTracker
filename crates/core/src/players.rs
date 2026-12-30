use crate::{AppData, Id, MAX_NAME_CHARS, Player, RuleError};

/// What two player names share when they count as the same.
pub(crate) fn name_key(name: &str) -> String {
    name.to_lowercase()
}

/// The trimmed `name`, which must not be empty or too long.
pub(crate) fn required_name(name: &str) -> Result<String, RuleError> {
    let name = name.trim();
    if !(1..=MAX_NAME_CHARS).contains(&name.chars().count()) {
        return Err(RuleError::BadName);
    }
    Ok(name.to_string())
}

impl AppData {
    pub(crate) fn add_player(&mut self, id: Id, name: &str) -> Result<(), RuleError> {
        if self.players.iter().any(|player| player.id == id) {
            return Err(RuleError::DuplicateId);
        }
        let name = self.free_name(id, name)?;
        self.players.push(Player {
            id,
            name,
            hidden: false,
        });
        Ok(())
    }

    pub(crate) fn rename_player(&mut self, id: Id, name: &str) -> Result<(), RuleError> {
        self.player_mut(id)?;
        let name = self.free_name(id, name)?;
        self.player_mut(id)?.name = name;
        Ok(())
    }

    pub(crate) fn delete_player(&mut self, id: Id) -> Result<(), RuleError> {
        self.player_mut(id)?;
        if self.has_history(id) {
            return Err(RuleError::PlayerHasHistory);
        }
        self.players.retain(|player| player.id != id);
        Ok(())
    }

    pub(crate) fn player_mut(&mut self, id: Id) -> Result<&mut Player, RuleError> {
        self.players
            .iter_mut()
            .find(|player| player.id == id)
            .ok_or(RuleError::NotFound)
    }

    /// The trimmed `name`, if it is valid and no player other than `id` has it,
    /// ignoring case.
    fn free_name(&self, id: Id, name: &str) -> Result<String, RuleError> {
        let name = required_name(name)?;
        let key = name_key(&name);
        if self
            .players
            .iter()
            .any(|player| player.id != id && name_key(&player.name) == key)
        {
            return Err(RuleError::NameTaken);
        }
        Ok(name)
    }

    fn has_history(&self, id: Id) -> bool {
        let in_cash_game = self.cash_games.iter().any(|game| {
            let mut handovers = game.handovers.iter();
            game.bank == id
                || game.seats.iter().any(|seat| seat.player == id)
                || handovers.any(|handover| handover.from == id || handover.to == id)
        });
        let in_elimination = self.eliminations.iter().any(|event| {
            event.bank == id
                || event.entrants.iter().any(|entrant| entrant.player == id)
                || event.knocked_out.contains(&id)
        });
        in_cash_game || in_elimination
    }
}
