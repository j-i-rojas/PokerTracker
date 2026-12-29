//! Keeps the phone's screen from turning off.

use wasm_bindgen::prelude::*;

#[wasm_bindgen]
extern "C" {
    /// In `MainActivity.kt`.
    #[wasm_bindgen(catch, js_namespace = AndroidScreen, js_name = keepOn)]
    fn set_kept_on(on: bool) -> Result<(), JsValue>;
}

/// Android then ignores its own time limit, but only while the app is in front.
/// Whoever turns this on must turn it off.
pub fn keep_on(on: bool) {
    // Fails outside Android, where there is nothing to do.
    let _ = set_kept_on(on);
}
