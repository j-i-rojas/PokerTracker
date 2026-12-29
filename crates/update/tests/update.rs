use poker_update::{AppInfo, Channel, Release, is_our_download, newest, releases_url, update};
use semver::Version;
use serde_json::{Value, json};

const DOWNLOADS: &str = "https://github.com/j-i-rojas/PokerTracker/releases/download";

fn app(version: &str) -> AppInfo {
    AppInfo {
        version: version.into(),
    }
}

fn v(version: &str) -> Version {
    Version::parse(version).unwrap()
}

/// The APK that Deploy gives a release of this tag.
fn apk_name(tag: &str) -> &'static str {
    if tag.contains("-pre.") {
        "poker-tracker-pre.apk"
    } else {
        "poker-tracker.apk"
    }
}

/// An asset as GitHub's API describes it, trimmed.
fn asset(tag: &str, name: &str) -> Value {
    json!({
        "url": "https://api.github.com/repos/j-i-rojas/PokerTracker/releases/assets/780739338",
        "id": 780739338,
        "name": name,
        "label": "",
        "uploader": { "login": "github-actions[bot]", "id": 41898282, "type": "Bot" },
        "content_type": "application/vnd.android.package-archive",
        "state": "uploaded",
        "size": 1750703,
        "digest": "sha256:5a145656d5067144001bfce6648767fd3254599aa736f1ffdb7fb907760b8ca1",
        "download_count": 3,
        "created_at": "2026-12-29T10:00:00Z",
        "browser_download_url": format!("{DOWNLOADS}/{tag}/{name}"),
    })
}

/// A release as GitHub's API describes it, trimmed.
fn release(tag: &str) -> Value {
    json!({
        "url": "https://api.github.com/repos/j-i-rojas/PokerTracker/releases/480048301",
        "html_url": format!("https://github.com/j-i-rojas/PokerTracker/releases/tag/{tag}"),
        "id": 480048301,
        "author": { "login": "github-actions[bot]", "id": 41898282 },
        "tag_name": tag,
        "target_commitish": "main",
        "name": tag,
        "draft": false,
        "immutable": false,
        "prerelease": tag.contains('-'),
        "created_at": "2026-12-29T10:00:00Z",
        "published_at": "2026-12-29T10:05:00Z",
        "assets": [
            asset(tag, &format!("{}.sha256", apk_name(tag))),
            asset(tag, apk_name(tag)),
        ],
        "body": null,
    })
}

fn latest(tag: &str) -> String {
    release(tag).to_string()
}

fn list(tags: &[&str]) -> String {
    Value::from_iter(tags.iter().map(|tag| release(tag))).to_string()
}

fn changed(tag: &str, change: impl FnOnce(&mut Value)) -> Value {
    let mut release = release(tag);
    change(&mut release);
    release
}

fn latest_without_apk(tag: &str) -> String {
    changed(tag, |r| r["assets"] = json!([])).to_string()
}

fn draft(tag: &str) -> String {
    changed(tag, |r| r["draft"] = true.into()).to_string()
}

#[test]
fn the_app_tells_its_channel_from_its_version() {
    assert_eq!(app("0.2.0").channel(), Channel::Stable);
    assert_eq!(app("0.2.0-pre.14").channel(), Channel::Pre);
    for version in ["", "banana", "0.2.0-beta.1", "0.2.0-pre", "0.2.0-pre.x"] {
        assert_eq!(app(version).channel(), Channel::Stable, "{version}");
    }
}

#[test]
fn each_channel_reads_its_own_address() {
    let repo = "https://api.github.com/repos/j-i-rojas/PokerTracker";
    assert_eq!(
        releases_url(Channel::Stable),
        format!("{repo}/releases/latest")
    );
    assert_eq!(
        releases_url(Channel::Pre),
        format!("{repo}/releases?per_page=30")
    );
}

#[test]
fn only_a_higher_version_is_an_update() {
    assert_eq!(
        update(&app("0.2.0"), &latest("v0.3.0")),
        Some(Release {
            version: v("0.3.0"),
            apk: format!("{DOWNLOADS}/v0.3.0/poker-tracker.apk"),
        })
    );
    assert_eq!(update(&app("0.10.0"), &latest("v0.9.0")), None);
    assert_eq!(update(&app("0.2.0"), &latest("v0.2.0")), None);
    assert_eq!(update(&app("banana"), &latest("v9.0.0")), None);
}

#[test]
fn pre_takes_the_highest_pre_release_of_the_list() {
    // v0.4.0 is stable.
    let list = list(&["v0.3.0-pre.9", "v0.3.0-pre.10", "v0.4.0"]);
    let found = newest(Channel::Pre, &list).unwrap();
    assert_eq!(found.version, v("0.3.0-pre.10"));
    assert_eq!(
        found.apk,
        format!("{DOWNLOADS}/v0.3.0-pre.10/poker-tracker-pre.apk")
    );
    assert_eq!(update(&app("0.3.0-pre.9"), &list), Some(found));
    assert_eq!(update(&app("0.3.0-pre.10"), &list), None);
}

#[test]
fn a_channel_never_offers_the_other_ones_builds() {
    assert_eq!(newest(Channel::Stable, &latest("v0.3.0-pre.1")), None);
    // Marked wrongly either way.
    let unmarked = changed("v0.3.0-pre.1", |r| r["prerelease"] = false.into());
    assert_eq!(newest(Channel::Stable, &unmarked.to_string()), None);
    assert_eq!(newest(Channel::Pre, &json!([unmarked]).to_string()), None);
    let marked = changed("v0.3.0", |r| r["prerelease"] = true.into());
    assert_eq!(newest(Channel::Stable, &marked.to_string()), None);
    assert_eq!(newest(Channel::Pre, &json!([marked]).to_string()), None);
    // The other app's APK.
    for (channel, tag, name) in [
        (Channel::Stable, "v0.3.0", "poker-tracker-pre.apk"),
        (Channel::Pre, "v0.3.0-pre.1", "poker-tracker.apk"),
    ] {
        let wrong = changed(tag, |r| r["assets"] = json!([asset(tag, name)]));
        let body = match channel {
            Channel::Stable => wrong.to_string(),
            Channel::Pre => json!([wrong]).to_string(),
        };
        assert_eq!(newest(channel, &body), None, "{name}");
    }
}

#[test]
fn pre_skips_releases_it_cannot_use() {
    let body = json!([
        changed("v0.5.0-pre.1", |r| r["draft"] = true.into()),
        changed("v0.4.0-pre.1", |r| r["assets"] = json!([])),
        release("nightly"),
        // Not a release at all, or one described in another way.
        null,
        "v0.9.0-pre.1",
        { "tag_name": "v0.9.0-pre.1" },
        changed("v0.9.0-pre.1", |r| r["assets"] = Value::Null),
        release("v0.3.0-pre.2"),
    ])
    .to_string();
    assert_eq!(
        newest(Channel::Pre, &body).unwrap().version,
        v("0.3.0-pre.2")
    );
}

#[test]
fn anything_unexpected_is_no_update() {
    for body in [
        "",
        "<html>Log in to the Wi-Fi</html>",
        "{}",
        "[]",
        "null",
        r#"{"message":"Not Found"}"#,
        &latest("banana"),
        &latest("0.3.0"),
        &latest("v0.3.0+5"),
        &latest_without_apk("v9.0.0"),
        &draft("v9.0.0"),
    ] {
        for current in ["0.2.0", "0.2.0-pre.1"] {
            assert_eq!(update(&app(current), body), None, "{body}");
        }
    }
}

#[test]
fn an_apk_must_be_at_the_address_of_its_own_release() {
    let ours = format!("{DOWNLOADS}/v0.3.0/poker-tracker.apk");
    for url in [
        "https://evil.example/poker-tracker.apk".to_string(),
        ours.replace("v0.3.0", "v0.1.0"),
        ours.replace(".apk", "-pre.apk"),
        format!("{ours}?x"),
    ] {
        let body = changed("v0.3.0", |r| {
            r["assets"][1]["browser_download_url"] = url.clone().into();
        });
        assert_eq!(update(&app("0.2.0"), &body.to_string()), None, "{url}");
    }
}

#[test]
fn only_our_downloads_are_opened() {
    let ours = format!("{DOWNLOADS}/v0.3.0/poker-tracker.apk");
    assert!(is_our_download(&ours));
    assert!(is_our_download(&format!(
        "{DOWNLOADS}/v0.3.0-pre.10/poker-tracker-pre.apk"
    )));

    let path = "j-i-rojas/PokerTracker/releases/download/v0.3.0/poker-tracker.apk";
    let mut urls: Vec<String> = [
        "",
        "javascript:alert(1)",
        "https://github.com/j-i-rojas/PokerTracker/releases/download/../../../../x/y/a.apk",
        "https://github.com/j-i-rojas/PokerTracker/releases/download/v0.3.0/../../../../../x/y/releases/download/v1/poker-tracker.apk",
    ]
    .map(String::from)
    .to_vec();
    for start in [
        "http://github.com/",
        "HTTPS://github.com/",
        "https://GitHub.com/",
        "https://github.com./",
        "https://github.com.evil.example/",
        "https://github.com@evil.example/",
        "https://evil.example@github.com/",
        "https://github.com:443/",
        "https://github.com:8443/",
        "https://github.com//",
        "https://github.com\\",
        "https:\\\\github.com\\",
        "https:github.com/",
        "//github.com/",
        "intent://github.com/",
    ] {
        urls.push(format!("{start}{path}"));
    }
    for (from, to) in [
        ("j-i-rojas", "someone"),
        ("j-i-rojas", "J-I-ROJAS"),
        ("j-i-rojas", "j%2Di%2Drojas"),
        ("releases", "%72eleases"),
        ("v0.3.0", "%2e%2e"),
        ("v0.3.0", ".."),
        ("v0.3.0", "v1"),
        ("v0.3.0", "V0.3.0"),
        ("v0.3.0", "v0.3.0%2F.."),
        ("v0.3.0", "v0.3.0/x"),
        ("v0.3.0", "v0.3.0+x"),
        ("v0.3.0", "v0.3.0-pre.x"),
        ("v0.3.0", "v0.3.0-pre.1"),
        ("v0.3.0/", "v0.3.0\\"),
        ("poker-tracker.apk", "poker-tracker-pre.apk"),
        ("poker-tracker.apk", "Poker-Tracker.apk"),
        ("poker-tracker.apk", "poker-tracker.APK"),
        ("poker-tracker.apk", "poker-tracker%2Eapk"),
        ("poker-tracker.apk", "evil.apk"),
    ] {
        urls.push(ours.replace(from, to));
    }
    for end in [
        "?", "?a=b", "#", "#a", "/", "\\", " ", "\n", "\0", "%00", ".exe",
    ] {
        urls.push(format!("{ours}{end}"));
    }
    for start in [" ", "\t", "\n"] {
        urls.push(format!("{start}{ours}"));
    }
    urls.push(ours.replace("github.com", "git\nhub.com"));
    for url in urls {
        assert!(!is_our_download(&url), "{url:?}");
    }
}
