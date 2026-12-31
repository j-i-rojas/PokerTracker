use std::{fs, path::Path};

use poker_core::Cents;
use poker_tv::{MAX_BYTES, Message, Race, RaceLine, Ranking, Read, Screen, VERSION, encode, read};
use serde_json::Value;

fn message(text: &str) -> Message {
    match read(text) {
        Read::Message(message) => message,
        other => panic!("{other:?}: {text}"),
    }
}

fn released() -> Vec<(String, String)> {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/v1");
    let files = fs::read_dir(folder).unwrap().map(|file| {
        let path = file.unwrap().path();
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        (name, fs::read_to_string(path).unwrap())
    });
    files.collect()
}

#[test]
fn released_messages_can_be_read() {
    let released = released();
    assert_eq!(released.len(), 5);
    for (name, text) in released {
        let before: Value = serde_json::from_str(&text).unwrap();
        let after: Value = serde_json::from_str(&encode(message(&text))).unwrap();
        assert_eq!(after, before, "{name}");
    }
}

#[test]
fn newer_messages_are_told_apart() {
    assert_eq!(read(r#"{"v":2,"anything":[]}"#), Read::TooNew);
    for text in ["{}", "no", "", r#"{"v":1}"#, r#"{"v":0}"#] {
        assert_eq!(read(text), Read::Unreadable, "{text}");
    }
}

#[test]
fn unknown_fields_are_ignored() {
    for (name, text) in released() {
        let mut later: Value = serde_json::from_str(&text).unwrap();
        later["later"] = 1.into();
        later["screen"]["later"] = 1.into();
        assert_eq!(message(&later.to_string()), message(&text), "{name}");
    }
}

fn race(nights: usize) -> Message {
    let line = |color| RaceLine {
        color,
        // Each night can be told from the others.
        amounts: (0..nights).map(|n| Some(Cents::MAX - n as Cents)).collect(),
        played: (0..nights).map(|n| n % 2 == 0).collect(),
    };
    Message {
        v: VERSION,
        cast: "1234".into(),
        now_ms: 0,
        screen: Screen::Ranking(Ranking {
            name: "Winter league".into(),
            after: format!("After {nights} games"),
            race: Race {
                first: 1,
                ticks: vec![(0, "$0".into())],
                lines: (0..6).map(line).collect(),
            },
            rows: Vec::new(),
            more: None,
        }),
    }
}

#[test]
fn a_long_race_is_cut_from_its_start() {
    let text = encode(race(5_000));
    assert!(text.len() <= MAX_BYTES, "{}", text.len());
    // It keeps all that fits: another night takes about 170 bytes.
    assert!(text.len() > MAX_BYTES - 400, "{}", text.len());
    let Screen::Ranking(ranking) = message(&text).screen else {
        panic!("not a ranking");
    };
    let Race { first, lines, .. } = ranking.race;
    assert_eq!(lines.len(), 6);
    for line in lines {
        assert_eq!(line.amounts.len(), line.played.len());
        assert_eq!(first - 1 + line.amounts.len(), 5_000);
        assert_eq!(line.amounts[0], Some(Cents::MAX - (first as Cents - 1)));
        assert_eq!(line.amounts.last(), Some(&Some(Cents::MAX - 4_999)));
    }
}

#[test]
fn a_race_that_fits_is_whole() {
    assert_eq!(message(&encode(race(200))), race(200));
}
