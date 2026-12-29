//! Asks GitHub which releases there are. That is all the app uses the internet
//! for, and nothing waits for it: without a good answer there is just no news.

use std::time::Duration;

use leptos::prelude::*;
use poker_update::{AppInfo, Channel, Release, newest, releases_url, update};
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;
use web_sys::{AbortController, AbortSignal, ReferrerPolicy, RequestInit, Response};

/// For the whole answer.
const LIMIT: Duration = Duration::from_secs(10);

/// Get it with `expect_context::<Updates>()`.
#[derive(Clone, Copy)]
pub struct Updates {
    /// Which app this is, once it is known.
    pub app: RwSignal<Option<AppInfo>>,
    /// A newer version of it, until the user says Later.
    pub newer: RwSignal<Option<Release>>,
}

impl Updates {
    pub fn new() -> Self {
        Self {
            app: RwSignal::new(None),
            newer: RwSignal::new(None),
        }
    }

    pub async fn check(self, app: AppInfo) {
        if let Some(answer) = ask(app.channel()).await {
            self.newer.set(update(&app, &answer));
        }
    }
}

/// The newest release of either app, if GitHub says so in time.
pub async fn find(channel: Channel) -> Option<Release> {
    newest(channel, &ask(channel).await?)
}

async fn ask(channel: Channel) -> Option<String> {
    // `AbortSignal.timeout` needs a newer WebView than the app does.
    let request = AbortController::new().ok()?;
    let signal = request.signal();
    let limit = set_timeout_with_handle(move || request.abort(), LIMIT).ok()?;
    let answer = get(releases_url(channel), &signal).await;
    limit.clear();
    answer.ok()
}

async fn get(url: &str, signal: &AbortSignal) -> Result<String, JsValue> {
    let options = RequestInit::new();
    options.set_signal(Some(signal));
    options.set_referrer_policy(ReferrerPolicy::NoReferrer);
    let response = JsFuture::from(window().fetch_with_str_and_init(url, &options)).await?;
    let response: Response = response.dyn_into()?;
    if !response.ok() {
        return Err(response.status().into());
    }
    let body = JsFuture::from(response.text()?).await?;
    Ok(body.as_string().unwrap_or_default())
}
