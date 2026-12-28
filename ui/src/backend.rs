//! Calls to the Rust side of the app.

use poker_core::{Action, AppData, CommandError};
use serde::{Serialize, de::DeserializeOwned};
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(catch, js_namespace = ["window", "__TAURI__", "core"])]
    async fn invoke(command: &str, args: JsValue) -> Result<JsValue, JsValue>;
}

pub async fn load() -> Result<AppData, CommandError> {
    call("load", &()).await
}

pub async fn apply(action: Action) -> Result<AppData, CommandError> {
    #[derive(Serialize)]
    struct Args {
        action: Action,
    }
    call("apply", &Args { action }).await
}

async fn call<T: DeserializeOwned>(
    command: &str,
    args: &impl Serialize,
) -> Result<T, CommandError> {
    // Makes the values JSON would, such as null for `None`.
    let args = args
        .serialize(&serde_wasm_bindgen::Serializer::json_compatible())
        .map_err(unexpected)?;
    match invoke(command, args).await {
        Ok(value) => serde_wasm_bindgen::from_value(value).map_err(unexpected),
        Err(error) => Err(serde_wasm_bindgen::from_value(error).unwrap_or_else(unexpected)),
    }
}

/// The two sides of the app misunderstood each other.
fn unexpected(error: serde_wasm_bindgen::Error) -> CommandError {
    leptos::logging::error!("{error}");
    CommandError::Storage("unexpected".into())
}
