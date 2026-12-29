//! `accepts <stable|pre> <tag> <APK name>`: fails unless that app would take a release
//! with these. scripts/ci/test.sh runs it with what Deploy publishes.

use poker_update::{Channel, is_our_download, newest};
use serde_json::json;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [channel, tag, apk] = &args[..] else {
        panic!("Usage: accepts <stable|pre> <tag> <APK name>");
    };
    let channel = match channel.as_str() {
        "stable" => Channel::Stable,
        "pre" => Channel::Pre,
        other => panic!("there is no app {other}"),
    };
    let url = format!("https://github.com/j-i-rojas/PokerTracker/releases/download/{tag}/{apk}");
    let release = json!({
        "tag_name": tag,
        "draft": false,
        "prerelease": channel == Channel::Pre,
        "assets": [{ "name": apk, "browser_download_url": url }],
    });
    // As GitHub answers: stable asks for one release, PRE for the list.
    let body = match channel {
        Channel::Stable => release,
        Channel::Pre => json!([release]),
    };
    let found = newest(channel, &body.to_string()).map(|release| release.apk);
    assert_eq!(found.as_ref(), Some(&url), "the app doesn't offer it");
    assert!(is_our_download(&url), "the app doesn't open its address");
}
