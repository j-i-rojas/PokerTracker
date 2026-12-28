mod text;

use leptos::{prelude::*, task::spawn_local};
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(catch, js_namespace = ["window", "__TAURI__", "core"])]
    async fn invoke(command: &str) -> Result<JsValue, JsValue>;
}

fn main() {
    leptos::mount::mount_to_body(App);
}

// The buttons are temporary: they prove files can be saved, opened and shared.
#[component]
fn App() -> impl IntoView {
    let (message, set_message) = signal(String::new());
    let run = move |command: &'static str| {
        spawn_local(async move {
            set_message.set(match invoke(command).await {
                // Opened text is shown as it is, `true` means saved, and
                // anything else (cancelled, shared) shows nothing.
                Ok(value) if value.as_bool() == Some(true) => text::SAVED.into(),
                Ok(value) => shorten(value.as_string().unwrap_or_default()),
                Err(error) => describe(error),
            });
        });
    };
    view! {
        <h1>{text::APP_NAME}</h1>
        <button style="min-height:48px" on:click=move |_| run("save_test")>{text::SAVE_TEST}</button>
        <button style="min-height:48px" on:click=move |_| run("open_test")>{text::OPEN_TEST}</button>
        <button style="min-height:48px" on:click=move |_| run("share_test")>{text::SHARE_TEST}</button>
        <p style="overflow-wrap:anywhere">{message}</p>
    }
}

// A file can be 20 MB, far too much to lay out on the page.
fn shorten(opened: String) -> String {
    if opened.len() > 1000 {
        format!("{}: {}", text::LONG_TEXT, opened.len())
    } else {
        opened
    }
}

fn describe(error: JsValue) -> String {
    let detail = error.as_string().unwrap_or_else(|| format!("{error:?}"));
    match detail.as_str() {
        "too_large" => text::FILE_TOO_LARGE.into(),
        "not_text" => text::FILE_NOT_TEXT.into(),
        "nothing_saved" => text::NOTHING_SAVED.into(),
        "not_saved" => text::FILE_NOT_SAVED.into(),
        _ => format!("{}: {detail}", text::FILE_FAILED),
    }
}
