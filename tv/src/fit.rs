//! Text whose size depends on how long it is.

use leptos::prelude::*;
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::{JsFuture, spawn_local};
use web_sys::HtmlElement;

/// How much smaller each try is.
const STEP: f64 = 0.95;
/// A long word is broken rather than made smaller than this share of the screen's
/// width.
const SMALLEST_WHOLE: f64 = 0.05;
/// Nothing gets smaller than this.
const SMALLEST: f64 = 0.012;

/// Makes the text of every element with the class `fit` as large as its styles
/// say, or smaller until it fits. Call it after the page has changed.
pub fn fit_all() {
    // Once what has changed is in the page, and has its font.
    request_animation_frame(|| {
        now();
        if let Ok(ready) = document().fonts().ready() {
            spawn_local(async move {
                if JsFuture::from(ready).await.is_ok() {
                    now();
                }
            });
        }
    });
}

fn now() {
    let Ok(all) = document().query_selector_all(".fit") else {
        return;
    };
    for at in 0..all.length() {
        if let Some(Ok(element)) = all.get(at).map(|node| node.dyn_into::<HtmlElement>()) {
            fit(&element);
        }
    }
}

fn fit(element: &HtmlElement) {
    let style = element.style();
    // These only fail for something that is no size.
    let _ = style.remove_property("font-size");
    let _ = style.set_property("overflow-wrap", "normal");
    let screen = f64::from(document().body().map_or(0, |body| body.client_width()));
    let Some(mut size) = font_size(element) else {
        return;
    };
    while size > screen * SMALLEST && !fits(element) {
        size *= STEP;
        if size < screen * SMALLEST_WHOLE {
            let _ = style.set_property("overflow-wrap", "anywhere");
        }
        let _ = style.set_property("font-size", &format!("{size}px"));
    }
}

fn fits(element: &HtmlElement) -> bool {
    let place = element.parent_element();
    let height = place.map_or(0, |place| place.client_height());
    element.scroll_width() <= element.client_width()
        && (height == 0 || element.scroll_height() <= height)
}

fn font_size(element: &HtmlElement) -> Option<f64> {
    let style = window().get_computed_style(element).ok()??;
    let size = style.get_property_value("font-size").ok()?;
    size.strip_suffix("px")?.parse().ok()
}
