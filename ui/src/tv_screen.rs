//! What the TV shows, from the saved data.

use poker_core::{
    AppData, Elimination, Id, Night, Scope, Stage, format_money, format_signed, leaderboard, pot,
    running_totals, standings, tourney_nights, winner,
};
use poker_tv::{
    Award, AwardCards, End, EndRow, LevelText, PlayerRow, Playing, Race, RaceLine, RankRow,
    Ranking, Screen,
};
use serde::{Deserialize, Serialize};

use crate::{
    awards::{AwardTexts, BestNight, award_texts},
    chart::{tick_label, ticks},
    screens::{Lines, first_lines, still_in},
    state::name_of,
    text,
};

/// Most rows in a list. The TV can't show more that can be read.
pub const MAX_ROWS: usize = 20;

/// What the phone chose for the TV.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Shown {
    Elimination(Id),
    Ranking(Id),
    Awards(Id),
}

impl Shown {
    /// Of the elimination or the cash tourney.
    pub fn id(self) -> Id {
        match self {
            Self::Elimination(id) | Self::Ranking(id) | Self::Awards(id) => id,
        }
    }
}

/// `Screen::Empty` if it no longer exists or has nothing to show.
pub fn tv_screen(data: &AppData, shown: Shown, this_year: i32) -> Screen {
    let screen = match shown {
        Shown::Elimination(id) => elimination(data, id),
        Shown::Ranking(id) => ranking(data, id),
        Shown::Awards(id) => award_cards(data, id, this_year),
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
        name: name_of(data, standing.player),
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
        name: name_of(data, standing.player),
        prize: (at < event.split.len()).then(|| money(standing.prize)),
    });
    let (rows, more) = first_rows(rows.collect());
    End {
        name: event.name.clone(),
        winner: text::wins(&name_of(data, winner)),
        prize: money(standings[0].prize),
        pot: text::pot_and_split(&money(pot(event)), &event.split),
        played: text::played(standings.len()),
        rows,
        more,
    }
}

fn ranking(data: &AppData, id: Id) -> Option<Screen> {
    let (name, nights) = league(data, id)?;
    let board = leaderboard(data, Scope::CashTourney(id));
    let players: Vec<Id> = board.iter().map(|row| row.player).collect();
    let lines = first_lines(data, &players);
    let race = race(&nights, &lines, &data.settings.currency);
    let rows = board.iter().enumerate().map(|(at, row)| RankRow {
        place: (at + 1).to_string(),
        color: lines.iter().position(|&line| line == Some(row.player)),
        name: name_of(data, row.player),
        amount: format_signed(row.net, &data.settings.currency),
        net: row.net,
    });
    let (rows, more) = first_rows(rows.collect());
    Some(Screen::Ranking(Ranking {
        name,
        after: text::after_games(nights.len()),
        race,
        rows,
        more,
    }))
}

fn race(nights: &[Night], lines: &Lines, currency: &str) -> Race {
    let lines = lines.iter().enumerate().filter_map(|(color, &player)| {
        let player = player?;
        let played = nights.iter().map(|night| night.net(player).is_some());
        Some(RaceLine {
            color,
            amounts: running_totals(nights, player),
            played: played.collect(),
        })
    });
    let lines: Vec<RaceLine> = lines.collect();
    let all = || {
        lines
            .iter()
            .flat_map(|line| &line.amounts)
            .copied()
            .flatten()
    };
    let ticks = ticks(all().min().unwrap_or(0), all().max().unwrap_or(0));
    let label = |&tick| (tick, tick_label(tick, &ticks, currency));
    Race {
        first: 1,
        ticks: ticks.iter().map(label).collect(),
        lines,
    }
}

fn award_cards(data: &AppData, id: Id, this_year: i32) -> Option<Screen> {
    let (name, nights) = league(data, id)?;
    let texts = award_texts(data, &nights, this_year);
    if texts == AwardTexts::default() {
        return None;
    }
    let best = texts.best.map(|BestNight { names, net, day }| Award {
        title: text::best_night(day.as_deref()),
        who: format!("{names} {net}"),
        about: None,
    });
    let cards = [
        texts.worst,
        texts.rebuys,
        texts.won,
        texts.streak,
        texts.comeback,
    ];
    let cards = cards.into_iter().flatten().map(|card| Award {
        title: card.title.into(),
        who: card.names,
        about: Some(card.about),
    });
    Some(Screen::Awards(AwardCards {
        name,
        after: text::awards_after(nights.len()),
        best,
        cards: cards.collect(),
    }))
}

/// The name of a cash tourney and its closed games, if it has any.
fn league(data: &AppData, id: Id) -> Option<(String, Vec<Night>)> {
    let tourney = data.cash_tourneys.iter().find(|tourney| tourney.id == id)?;
    let nights = tourney_nights(data, id);
    (!nights.is_empty()).then(|| (tourney.name.clone(), nights))
}

/// The ones that fit, and what to say of the others.
fn first_rows<T>(mut rows: Vec<T>) -> (Vec<T>, Option<String>) {
    let more = rows.len().saturating_sub(MAX_ROWS);
    rows.truncate(MAX_ROWS);
    (rows, (more > 0).then(|| text::and_more(more)))
}

#[cfg(test)]
mod tests {
    use poker_core::{Action, Cents, ChipKind, EliminationSetup, Level};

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

    /// In the order they were added to the app.
    const LEAGUE: [&str; 6] = ["Sofia", "Mateo", "Lucia", "Diego", "Camila", "Tomas"];
    const TOURNEY: usize = 2_000;
    /// What each won in each game, in dollars.
    const NIGHTS: [(&str, [Option<Cents>; 6]); 8] = {
        const fn all(nets: [Cents; 6]) -> [Option<Cents>; 6] {
            let [a, b, c, d, e, f] = nets;
            [Some(a), Some(b), Some(c), Some(d), Some(e), Some(f)]
        }
        let mut nights = [
            ("2026-10-02", all([8_000, -5_000, 4_000, -10_000, 3_000, 0])),
            (
                "2026-10-16",
                all([-6_000, 12_000, -4_000, 5_000, 0, -7_000]),
            ),
            (
                "2026-10-23",
                all([10_000, -8_000, 6_000, -5_000, -5_000, 2_000]),
            ),
            ("2026-10-30", all([-11_000, 6_000, 8_000, 0, 4_000, -7_000])),
            (
                "2026-11-13",
                all([7_500, -10_000, -3_000, 14_000, -8_500, 0]),
            ),
            (
                "2026-11-27",
                all([5_000, 13_500, -6_000, -9_000, 2_500, -6_000]),
            ),
            (
                "2026-12-11",
                all([-4_000, -3_000, 11_000, -12_000, 0, 8_000]),
            ),
            (
                "2026-12-18",
                all([9_000, 4_000, -7_000, -6_500, 6_000, -5_500]),
            ),
        ];
        // Those who weren't there.
        nights[0].1[5] = None;
        nights[1].1[4] = None;
        nights[3].1[3] = None;
        nights[4].1[5] = None;
        nights[6].1[4] = None;
        nights
    };

    fn league(names: &[&str]) -> AppData {
        let mut data = AppData::default();
        for (n, name) in names.iter().enumerate() {
            let name = name.to_string();
            apply(&mut data, Action::AddPlayer { id: id(n), name });
        }
        let tourney = Action::CreateCashTourney {
            id: id(TOURNEY),
            name: "Winter league".into(),
        };
        apply(&mut data, tourney);
        data
    }

    /// A closed game. Player 3 buys in again when it is the seventh.
    fn play(data: &mut AppData, date: &str, nets: &[Option<Cents>]) {
        const CHIP: Cents = 500;
        const IN: Cents = 20_000;
        let number = data.cash_games.len();
        let game = id(3_000 + number);
        let there = || (0..nets.len()).filter(|&n| nets[n].is_some());
        let create = Action::CreateCashGame {
            id: game,
            date: date.parse().unwrap(),
            name: String::new(),
            bank: id(0),
            tourney: Some(id(TOURNEY)),
            chip_set: vec![ChipKind {
                name: "Red".into(),
                color: "#ff0000".into(),
                value: CHIP * 100,
            }],
            usual_buy_in: IN * 100,
            players: there().map(id).collect(),
        };
        apply(data, create);
        for n in there() {
            let times = if (number, n) == (6, 3) { 8 } else { 1 };
            for time in 0..times {
                let buy_in = Action::AddBuyIn {
                    game,
                    player: id(n),
                    buy_in: id(10_000 + number * 1_000 + n * 10 + time),
                    amount: IN * 100,
                };
                apply(data, buy_in);
            }
            let out = IN * times as Cents + nets[n].unwrap();
            let count = Action::SetCount {
                game,
                player: id(n),
                counts: Some(vec![(out / CHIP) as u32]),
            };
            apply(data, count);
        }
        apply(data, Action::CloseCashGame { game });
    }

    /// The league of the design's pictures.
    fn winter_league() -> AppData {
        let mut data = league(&LEAGUE);
        for (date, nets) in NIGHTS {
            play(&mut data, date, &nets);
        }
        data
    }

    fn ranking(data: &AppData) -> Ranking {
        match tv_screen(data, Shown::Ranking(id(TOURNEY)), YEAR) {
            Screen::Ranking(ranking) => ranking,
            other => panic!("{other:?}"),
        }
    }

    fn awards(data: &AppData) -> AwardCards {
        match tv_screen(data, Shown::Awards(id(TOURNEY)), YEAR) {
            Screen::Awards(awards) => awards,
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn the_ranking() {
        let shown = ranking(&winter_league());
        assert_eq!(shown.name, "Winter league");
        assert_eq!(shown.after, "After 8 games");
        let rows: Vec<_> = shown
            .rows
            .iter()
            .map(|row| {
                let RankRow {
                    place,
                    color,
                    name,
                    amount,
                    net,
                } = row;
                (place.as_str(), *color, name.as_str(), amount.as_str(), *net)
            })
            .collect();
        // The colors follow the order in which they were added to the app.
        assert_eq!(
            rows,
            [
                ("1", Some(0), "Sofia", "+$18,500", 1_850_000),
                ("2", Some(1), "Mateo", "+$9,500", 950_000),
                ("3", Some(2), "Lucia", "+$9,000", 900_000),
                ("4", Some(4), "Camila", "+$2,000", 200_000),
                ("5", Some(5), "Tomas", "−$15,500", -1_550_000),
                ("6", Some(3), "Diego", "−$23,500", -2_350_000),
            ]
        );
        assert_eq!(shown.more, None);

        let Race {
            first,
            ticks,
            lines,
        } = shown.race;
        assert_eq!(first, 1);
        let ticks: Vec<_> = ticks
            .iter()
            .map(|(at, label)| (*at, label.as_str()))
            .collect();
        assert_eq!(
            ticks,
            [
                (-3_000_000, "−$30K"),
                (-2_000_000, "−$20K"),
                (-1_000_000, "−$10K"),
                (0, "$0"),
                (1_000_000, "+$10K"),
                (2_000_000, "+$20K"),
            ]
        );
        assert_eq!(lines.len(), 6);
        let tomas = lines.iter().find(|line| line.color == 5).unwrap();
        let totals = [-7_000, -5_000, -12_000, -12_000, -18_000, -10_000, -15_500];
        let mut amounts = vec![None];
        amounts.extend(totals.map(|dollars| Some(dollars * 100)));
        assert_eq!(tomas.amounts, amounts);
        assert_eq!(
            tomas.played,
            [false, true, true, true, false, true, true, true]
        );
    }

    #[test]
    fn seven_players_have_six_lines() {
        let names = ["Ana", "Beto", "Caro", "Dani", "Eva", "Fede", "Gabi"];
        let mut data = league(&names);
        let nets = [6_000, 5_000, 4_000, 3_000, 2_000, 1_000, -21_000];
        // The one behind takes 21,000 more than one buy-in, so in two games.
        play(&mut data, "2026-10-02", &nets.map(|net| Some(net / 2)));
        play(&mut data, "2026-10-09", &nets.map(|net| Some(net / 2)));
        let shown = ranking(&data);
        let colors: Vec<_> = shown.rows.iter().map(|row| row.color).collect();
        assert_eq!(
            colors,
            [Some(0), Some(1), Some(2), Some(3), Some(4), Some(5), None]
        );
        assert_eq!(shown.race.lines.len(), 6);
        // Drawn only for the lines, so not down to the last one's −$21K.
        assert_eq!(shown.race.ticks[0].0, 0);
    }

    #[test]
    fn the_awards() {
        let shown = awards(&winter_league());
        assert_eq!(shown.name, "Winter league");
        assert_eq!(shown.after, "Awards after 8 games");
        let award = |title: &str, who: &str, about: Option<&str>| Award {
            title: title.into(),
            who: who.into(),
            about: about.map(Into::into),
        };
        assert_eq!(
            shown.best,
            Some(award("Best night, 13 Nov", "Diego +$14,000", None))
        );
        assert_eq!(
            shown.cards,
            [
                award("Worst night", "Diego", Some("−$12,000, 11 Dec")),
                award("Most rebuys", "Diego", Some("7 rebuys")),
                award("Most nights won", "Sofia", Some("Ahead on 5 of 8")),
                award(
                    "Winning streak",
                    "Sofia, Lucia, Camila",
                    Some("2 nights in a row")
                ),
                award(
                    "Biggest comeback",
                    "Mateo",
                    Some("From −$5,000 after game 1 to +$9,500 after game 8"),
                ),
            ]
        );
    }

    #[test]
    fn awards_that_nobody_has_are_left_out() {
        let mut data = league(&LEAGUE);
        play(&mut data, "2026-10-02", &[Some(1_000), Some(-1_000)]);
        let shown = awards(&data);
        assert_eq!(shown.after, "Awards after 1 game");
        let titles: Vec<_> = shown.cards.iter().map(|card| card.title.as_str()).collect();
        assert_eq!(titles, ["Worst night", "Most nights won"]);
    }

    #[test]
    fn nothing_closed_yet() {
        let mut data = league(&LEAGUE);
        for shown in [Shown::Ranking(id(TOURNEY)), Shown::Awards(id(TOURNEY))] {
            assert_eq!(tv_screen(&data, shown, YEAR), Screen::Empty);
        }
        play(&mut data, "2026-10-02", &[Some(0), Some(0)]);
        // A game where nobody won has a ranking, but no awards.
        assert_eq!(ranking(&data).after, "After 1 game");
        assert_eq!(
            tv_screen(&data, Shown::Awards(id(TOURNEY)), YEAR),
            Screen::Empty
        );
    }
}
