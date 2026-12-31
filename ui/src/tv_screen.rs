//! What the TV shows, from the saved data.
#![allow(dead_code, reason = "nothing casts yet")]

use poker_core::{AppData, Elimination, Id, Stage, format_money, pot, standings, winner};
use poker_tv::{End, EndRow, LevelText, PlayerRow, Playing, Screen};
use serde::{Deserialize, Serialize};

use crate::{screens::still_in, text};

/// Most rows in a list. The TV can't show more that can be read.
pub const MAX_ROWS: usize = 20;

/// What the phone chose for the TV.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Shown {
    Elimination(Id),
    Ranking(Id),
    Awards(Id),
}

/// `Screen::Empty` if it no longer exists or has nothing to show.
pub fn tv_screen(data: &AppData, shown: Shown, _this_year: i32) -> Screen {
    let screen = match shown {
        Shown::Elimination(id) => elimination(data, id),
        Shown::Ranking(_) | Shown::Awards(_) => None,
    };
    screen.unwrap_or(Screen::Empty)
}

fn elimination(data: &AppData, id: Id) -> Option<Screen> {
    let event = data.eliminations.iter().find(|event| event.id == id)?;
    Some(match winner(event) {
        Some(winner) => Screen::End(end(data, event, winner)),
        None => Screen::Elimination(playing(data, event)),
    })
}

fn playing(data: &AppData, event: &Elimination) -> Playing {
    let levels = event.levels.iter().enumerate().map(|(at, level)| {
        let next = event.levels.get(at + 1).map(text::blinds_next);
        LevelText {
            level: level.clone(),
            title: text::level(at + 1),
            blinds: text::blinds_now(level),
            next: next.unwrap_or_else(|| text::LAST_LEVEL.into()),
        }
    });
    let tag = match event.stage {
        Stage::Setup => Some(text::TV_NOT_STARTED),
        _ if event.timer.running_since.is_none() => Some(text::PAUSED),
        _ => None,
    };
    let players = standings(event).into_iter().map(|standing| PlayerRow {
        name: name(data, standing.player),
        place: standing.place.map(|place| text::place(place as usize)),
    });
    let (players, more) = first_rows(players.collect());
    Playing {
        levels: levels.collect(),
        timer: event.timer.clone(),
        tag: tag.map(Into::into),
        still_in: still_in(event),
        players,
        more,
    }
}

fn end(data: &AppData, event: &Elimination, winner: Id) -> End {
    let money = |cents| format_money(cents, &data.settings.currency);
    let standings = standings(event);
    let rows = standings.iter().enumerate().map(|(at, standing)| EndRow {
        place: (at + 1).to_string(),
        name: name(data, standing.player),
        prize: (at < event.split.len()).then(|| money(standing.prize)),
    });
    let (rows, more) = first_rows(rows.collect());
    End {
        name: event.name.clone(),
        winner: text::wins(&name(data, winner)),
        prize: money(standings[0].prize),
        pot: text::pot_and_split(&money(pot(event)), &event.split),
        played: text::played(standings.len()),
        rows,
        more,
    }
}

fn name(data: &AppData, player: Id) -> String {
    let player = data.players.iter().find(|other| other.id == player);
    player.map(|player| player.name.clone()).unwrap_or_default()
}

/// The ones that fit, and what to say of the others.
fn first_rows<T>(mut rows: Vec<T>) -> (Vec<T>, Option<String>) {
    let more = rows.len().saturating_sub(MAX_ROWS);
    rows.truncate(MAX_ROWS);
    (rows, (more > 0).then(|| text::and_more(more)))
}

#[cfg(test)]
mod tests {
    use poker_core::{Action, EliminationSetup, Level};
    use poker_tv::{EndRow, PlayerRow};

    use super::*;

    const YEAR: i32 = 2026;
    const NAMES: [&str; 6] = ["Sofia", "Mateo", "Lucia", "Diego", "Camila", "Tomas"];

    fn id(n: usize) -> Id {
        Id::from_u128(n as u128 + 1)
    }

    fn event() -> Id {
        Id::from_u128(1_000)
    }

    fn apply(data: &mut AppData, action: Action) {
        data.apply(action, 1_000).unwrap();
    }

    fn level(small: u32, big: u32) -> Level {
        Level {
            small,
            big,
            minutes: 15,
        }
    }

    /// An event before its start, with as many players as `names`.
    fn set_up(names: &[&str]) -> AppData {
        let mut data = AppData::default();
        for (n, name) in names.iter().enumerate() {
            let name = name.to_string();
            apply(&mut data, Action::AddPlayer { id: id(n), name });
        }
        let setup = EliminationSetup {
            date: "2026-12-25".parse().unwrap(),
            name: "Holiday knockout".into(),
            bank: id(0),
            players: (0..names.len()).map(id).collect(),
            buy_in: 1_000_000,
            starting_chips: 5_000,
            levels: vec![
                level(100, 200),
                level(200, 400),
                level(300, 600),
                level(500, 1_000),
            ],
            split: vec![50, 30, 20],
        };
        apply(&mut data, Action::CreateElimination { id: event(), setup });
        data
    }

    fn started(names: &[&str]) -> AppData {
        let mut data = set_up(names);
        for n in 0..names.len() {
            let paid = Action::SetBuyInPaid {
                event: event(),
                player: id(n),
                paid: true,
            };
            apply(&mut data, paid);
        }
        apply(&mut data, Action::StartElimination { event: event() });
        data
    }

    fn knock_out(data: &mut AppData, players: impl IntoIterator<Item = usize>) {
        for n in players {
            let out = Action::KnockOut {
                event: event(),
                player: id(n),
            };
            apply(data, out);
        }
    }

    fn screen(data: &AppData) -> Screen {
        tv_screen(data, Shown::Elimination(event()), YEAR)
    }

    fn playing(data: &AppData) -> Playing {
        match screen(data) {
            Screen::Elimination(playing) => playing,
            other => panic!("{other:?}"),
        }
    }

    fn end(data: &AppData) -> End {
        match screen(data) {
            Screen::End(end) => end,
            other => panic!("{other:?}"),
        }
    }

    fn row(name: &str, place: Option<&str>) -> PlayerRow {
        PlayerRow {
            name: name.into(),
            place: place.map(Into::into),
        }
    }

    #[test]
    fn a_running_event() {
        let mut data = started(&NAMES);
        knock_out(&mut data, [5, 4]);
        let shown = playing(&data);
        assert_eq!(shown.still_in, "4 of 6 still in");
        assert_eq!(shown.tag, None);
        assert_eq!(shown.timer, data.eliminations[0].timer);
        assert_eq!(
            shown.players,
            [
                row("Sofia", None),
                row("Mateo", None),
                row("Lucia", None),
                row("Diego", None),
                row("Camila", Some("5th")),
                row("Tomas", Some("6th")),
            ]
        );
        assert_eq!(shown.more, None);
        assert_eq!(shown.levels.len(), 4);
        let third = &shown.levels[2];
        assert_eq!(third.level, level(300, 600));
        assert_eq!(third.title, "Level 3");
        assert_eq!(third.blinds, "Blinds 300 / 600");
        assert_eq!(third.next, "Next 500 / 1,000");
        assert_eq!(shown.levels[3].next, "Last level");
    }

    #[test]
    fn tags() {
        assert_eq!(playing(&set_up(&NAMES)).tag.unwrap(), "Not started");
        let mut data = started(&NAMES);
        apply(&mut data, Action::PauseTimer { event: event() });
        assert_eq!(playing(&data).tag.unwrap(), "Paused");
        apply(&mut data, Action::ResumeTimer { event: event() });
        assert_eq!(playing(&data).tag, None);
    }

    #[test]
    fn no_money_while_playing() {
        let mut data = started(&NAMES);
        knock_out(&mut data, [5, 4, 3, 2]);
        let message = poker_tv::Message {
            v: poker_tv::VERSION,
            cast: "1234".into(),
            now_ms: 0,
            screen: screen(&data),
        };
        assert!(!poker_tv::encode(message).contains('$'));
    }

    #[test]
    fn the_end() {
        let mut data = started(&NAMES);
        knock_out(&mut data, [5, 4, 3, 1, 0]);
        let shown = end(&data);
        assert_eq!(shown.name, "Holiday knockout");
        assert_eq!(shown.winner, "Lucia wins");
        assert_eq!(shown.prize, "$30,000");
        assert_eq!(shown.pot, "$60,000 pot, split 50 / 30 / 20");
        assert_eq!(shown.played, "6 played");
        assert_eq!(shown.more, None);
        let row = |place: &str, name: &str, prize: Option<&str>| EndRow {
            place: place.into(),
            name: name.into(),
            prize: prize.map(Into::into),
        };
        assert_eq!(
            shown.rows,
            [
                row("1", "Lucia", Some("$30,000")),
                row("2", "Sofia", Some("$18,000")),
                row("3", "Mateo", Some("$12,000")),
                row("4", "Diego", None),
                row("5", "Camila", None),
                row("6", "Tomas", None),
            ]
        );
        apply(&mut data, Action::CloseElimination { event: event() });
        assert_eq!(end(&data), shown);
    }

    #[test]
    fn an_undone_knockout_brings_the_clock_back() {
        let mut data = started(&NAMES);
        knock_out(&mut data, [5, 4, 3, 1, 0]);
        apply(&mut data, Action::UndoKnockOut { event: event() });
        assert_eq!(playing(&data).still_in, "2 of 6 still in");
    }

    #[test]
    fn long_lists_end_in_more() {
        let names: Vec<String> = (0..24).map(|n| format!("Player {n}")).collect();
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
        let first_20 = |players: &[PlayerRow]| {
            let shown: Vec<PlayerRow> = names[..20].iter().map(|name| row(name, None)).collect();
            players == shown
        };
        let mut data = started(&names);
        let shown = playing(&data);
        assert!(first_20(&shown.players), "{:?}", shown.players);
        assert_eq!(shown.more.unwrap(), "and 4 more");

        knock_out(&mut data, 20..24);
        let shown = playing(&data);
        assert!(first_20(&shown.players), "{:?}", shown.players);
        assert_eq!(shown.more.unwrap(), "and 4 more");

        knock_out(&mut data, 1..20);
        let shown = end(&data);
        assert_eq!(shown.rows.len(), MAX_ROWS);
        assert_eq!(shown.rows[19].place, "20");
        assert_eq!(shown.more.unwrap(), "and 4 more");
        assert_eq!(shown.played, "24 played");
    }

    #[test]
    fn a_renamed_player_and_a_deleted_event() {
        let mut data = started(&NAMES);
        let name = "Sofía".into();
        apply(&mut data, Action::RenamePlayer { id: id(0), name });
        assert_eq!(playing(&data).players[0], row("Sofía", None));
        apply(&mut data, Action::DeleteElimination { event: event() });
        assert_eq!(screen(&data), Screen::Empty);
    }
}
