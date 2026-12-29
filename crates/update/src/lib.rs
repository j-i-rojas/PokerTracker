//! What GitHub's releases mean for this app. The page fetches them and passes the
//! text on. It comes from outside, so anything but the shape Deploy publishes is
//! ignored.

use semver::Version;
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Where the releases' files are. Nothing else is ever downloaded.
const DOWNLOADS: &str = "https://github.com/j-i-rojas/PokerTracker/releases/download/";

/// Which of the two apps: stable, or the separate PRE one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Channel {
    Stable,
    Pre,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppInfo {
    pub version: String,
}

impl AppInfo {
    pub fn channel(&self) -> Channel {
        Version::parse(&self.version)
            .ok()
            .and_then(|version| channel_of(&version))
            .unwrap_or(Channel::Stable)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Release {
    pub version: Version,
    pub apk: String,
}

/// The fields used of GitHub's description of a release.
#[derive(Deserialize)]
struct Published {
    tag_name: String,
    draft: bool,
    prerelease: bool,
    assets: Vec<Asset>,
}

#[derive(Deserialize)]
struct Asset {
    name: String,
    browser_download_url: String,
}

/// The address of GitHub's API to read for this channel.
pub fn releases_url(channel: Channel) -> &'static str {
    // `latest` is never a pre-release, so PRE has to look through the list.
    match channel {
        Channel::Stable => "https://api.github.com/repos/j-i-rojas/PokerTracker/releases/latest",
        Channel::Pre => "https://api.github.com/repos/j-i-rojas/PokerTracker/releases?per_page=30",
    }
}

/// The newest release of the channel in GitHub's answer from [`releases_url`].
pub fn newest(channel: Channel, body: &str) -> Option<Release> {
    let published: Vec<Published> = match channel {
        Channel::Stable => vec![serde_json::from_str(body).ok()?],
        Channel::Pre => {
            // One that is described in another way doesn't hide the others.
            let list: Vec<Value> = serde_json::from_str(body).ok()?;
            let known = list.into_iter().map(serde_json::from_value);
            known.filter_map(Result::ok).collect()
        }
    };
    published
        .into_iter()
        .filter_map(|release| usable(channel, release))
        .max_by(|a, b| a.version.cmp(&b.version))
}

/// The release to tell the user about, if there is a newer one.
pub fn update(current: &AppInfo, body: &str) -> Option<Release> {
    let version = Version::parse(&current.version).ok()?;
    newest(current.channel(), body).filter(|release| release.version > version)
}

/// Whether `url` is exactly the address of an APK of our releases. It is compared
/// whole, so no other way of writing an address gets through.
pub fn is_our_download(url: &str) -> bool {
    url.strip_prefix(DOWNLOADS)
        .and_then(|rest| rest.split_once('/'))
        .and_then(|(tag, _)| tagged(tag))
        .is_some_and(|(channel, version)| url == address(channel, &version))
}

fn usable(channel: Channel, release: Published) -> Option<Release> {
    let (tagged_as, version) = tagged(&release.tag_name)?;
    if release.draft || tagged_as != channel || release.prerelease != (channel == Channel::Pre) {
        return None;
    }
    let apk = address(channel, &version);
    release
        .assets
        .iter()
        .any(|asset| asset.name == apk_name(channel) && asset.browser_download_url == apk)
        .then_some(Release { version, apk })
}

/// The channel and version of a tag such as `v0.3.0` or `v0.3.0-pre.2`.
fn tagged(tag: &str) -> Option<(Channel, Version)> {
    let version = Version::parse(tag.strip_prefix('v')?).ok()?;
    Some((channel_of(&version)?, version))
}

/// `None` for the versions that neither app is given.
fn channel_of(version: &Version) -> Option<Channel> {
    if !version.build.is_empty() {
        None
    } else if version.pre.is_empty() {
        Some(Channel::Stable)
    } else {
        let number = version.pre.strip_prefix("pre.")?;
        number.parse::<u64>().ok().map(|_| Channel::Pre)
    }
}

fn apk_name(channel: Channel) -> &'static str {
    match channel {
        Channel::Stable => "poker-tracker.apk",
        Channel::Pre => "poker-tracker-pre.apk",
    }
}

fn address(channel: Channel, version: &Version) -> String {
    format!("{DOWNLOADS}v{version}/{}", apk_name(channel))
}
