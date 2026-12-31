//! The words of a cash tourney's awards, for the phone and the TV.

use poker_core::{AppData, Awards, Cents, Comeback, Id, Night, OneNight, awards, format_signed};

use crate::{state::name_of, text};

#[derive(Debug, PartialEq)]
pub struct BestNight {
    pub names: String,
    pub net: String,
    /// Only if it is the same for all who had one as good.
    pub day: Option<String>,
}

#[derive(Debug, PartialEq)]
pub struct AwardCard {
    pub title: &'static str,
    pub names: String,
    pub about: String,
}

/// None for the awards that nobody has earned.
#[derive(Debug, Default, PartialEq)]
pub struct AwardTexts {
    pub best: Option<BestNight>,
    pub worst: Option<AwardCard>,
    pub rebuys: Option<AwardCard>,
    pub streak: Option<AwardCard>,
    pub won: Option<AwardCard>,
    pub comeback: Option<AwardCard>,
}

pub fn award_texts(data: &AppData, nights: &[Night], this_year: i32) -> AwardTexts {
    let signed = |cents: Cents| format_signed(cents, &data.settings.currency);
    let day = |night: usize| {
        let night = nights.get(night)?;
        Some(text::day(night.date, this_year))
    };
    let Awards {
        best,
        worst,
        rebuys,
        streak,
        won,
        comeback,
    } = awards(nights);
    let one_night = |all: &[OneNight]| {
        let first = all.first()?;
        let same = all.iter().all(|one| one.night == first.night);
        Some(BestNight {
            names: holders(data, all.iter().map(|one| one.player)),
            net: signed(first.net),
            day: day(first.night).filter(|_| same),
        })
    };
    let card = |title, names, about| AwardCard {
        title,
        names,
        about,
    };
    AwardTexts {
        best: one_night(&best),
        worst: one_night(&worst).map(|BestNight { names, net, day }| {
            let about = day.map_or(net.clone(), |day| format!("{net}, {day}"));
            card(text::WORST_NIGHT, names, about)
        }),
        rebuys: rebuys.first().map(|first| {
            let names = holders(data, rebuys.iter().map(|one| one.player));
            card(text::MOST_REBUYS, names, text::rebuys(first.count))
        }),
        streak: streak.first().map(|first| {
            let names = holders(data, streak.iter().map(|one| one.player));
            card(text::WINNING_STREAK, names, text::in_a_row(first.nights))
        }),
        won: won.first().map(|first| {
            let names = holders(data, won.iter().map(|one| one.player));
            let about = match &won[..] {
                [one] => text::ahead_on(one.won, one.played),
                _ => text::nights_each(first.won),
            };
            card(text::MOST_NIGHTS_WON, names, about)
        }),
        comeback: comeback.first().map(|first| {
            let names = holders(data, comeback.iter().map(|one| one.player));
            let about = match &comeback[..] {
                [
                    Comeback {
                        from,
                        from_night,
                        to,
                        to_night,
                        ..
                    },
                ] => text::climbed(&signed(*from), from_night + 1, &signed(*to), to_night + 1),
                _ => text::each(&signed(first.to.saturating_sub(first.from))),
            };
            card(text::BIGGEST_COMEBACK, names, about)
        }),
    }
}

/// The names of who holds an award, each once, or how many if they are many.
fn holders(data: &AppData, players: impl Iterator<Item = Id>) -> String {
    let mut players: Vec<Id> = players.collect();
    // Those of one player are together.
    players.dedup();
    if players.len() > 3 {
        return text::many_players(players.len());
    }
    let names: Vec<String> = players.iter().map(|&id| name_of(data, id)).collect();
    names.join(", ")
}

#[cfg(test)]
mod tests {
    use poker_core::{NightResult, Player};

    use super::*;

    fn id(n: usize) -> Id {
        Id::from_u128(n as u128 + 1)
    }

    fn data() -> AppData {
        let names = ["Ana", "Beto", "Caro", "Dani", "Eva"];
        let players = names.iter().enumerate().map(|(n, name)| Player {
            id: id(n),
            name: name.to_string(),
            hidden: false,
        });
        AppData {
            players: players.collect(),
            ..AppData::default()
        }
    }

    /// What each player won, in dollars, and how many times they bought in again.
    fn night(day: &str, results: &[(usize, Cents, usize)]) -> Night {
        let results = results.iter().map(|&(n, net, rebuys)| NightResult {
            player: id(n),
            net: net * 100,
            rebuys,
        });
        Night {
            game: Id::nil(),
            date: day.parse().unwrap(),
            name: None,
            results: results.collect(),
        }
    }

    fn card(title: &'static str, names: &str, about: &str) -> Option<AwardCard> {
        Some(AwardCard {
            title,
            names: names.into(),
            about: about.into(),
        })
    }

    #[test]
    fn awards_say_what_they_did() {
        let nights = [
            night("2026-11-06", &[(0, -50, 0), (1, 50, 2)]),
            night("2026-11-13", &[(0, 80, 1), (1, -80, 1)]),
            night("2026-11-20", &[(0, 20, 0), (1, -20, 0)]),
        ];
        assert_eq!(
            award_texts(&data(), &nights, 2026),
            AwardTexts {
                best: Some(BestNight {
                    names: "Ana".into(),
                    net: "+$80".into(),
                    day: Some("13 Nov".into()),
                }),
                worst: card("Worst night", "Beto", "−$80, 13 Nov"),
                rebuys: card("Most rebuys", "Beto", "3 rebuys"),
                streak: card("Winning streak", "Ana", "2 nights in a row"),
                won: card("Most nights won", "Ana", "Ahead on 2 of 3"),
                comeback: card(
                    "Biggest comeback",
                    "Ana",
                    "From −$50 after game 1 to +$50 after game 3"
                ),
            }
        );
    }

    #[test]
    fn up_to_three_who_share_an_award_are_named() {
        let three = [(0, 10, 1), (1, 10, 1), (2, 10, 1), (3, -30, 0)];
        let texts = award_texts(&data(), &[night("2025-11-13", &three)], 2026);
        let best = texts.best.unwrap();
        assert_eq!(best.names, "Ana, Beto, Caro");
        assert_eq!(best.day.unwrap(), "13 Nov 2025");
        assert_eq!(
            texts.won,
            card("Most nights won", "Ana, Beto, Caro", "1 night each")
        );

        let four = [(0, 10, 1), (1, 10, 1), (2, 10, 1), (3, 10, 1), (4, -40, 0)];
        let texts = award_texts(&data(), &[night("2026-11-13", &four)], 2026);
        assert_eq!(texts.best.unwrap().names, "4 players");
        assert_eq!(texts.rebuys, card("Most rebuys", "4 players", "1 rebuy"));
    }

    #[test]
    fn a_best_night_on_two_days_has_no_day() {
        let nights = [
            night("2026-11-06", &[(0, 50, 0), (1, -50, 0)]),
            night("2026-11-13", &[(0, -50, 0), (1, 50, 0)]),
        ];
        let texts = award_texts(&data(), &nights, 2026);
        let best = texts.best.unwrap();
        assert_eq!((best.names.as_str(), best.day), ("Ana, Beto", None));
        assert_eq!(texts.worst, card("Worst night", "Ana, Beto", "−$50"));
    }

    #[test]
    fn nobody_earned_any() {
        let nights = [night("2026-11-06", &[(0, 0, 0), (1, 0, 0)])];
        assert_eq!(award_texts(&data(), &nights, 2026), AwardTexts::default());
    }
}
