//! Text whose size depends on how long it is.

use leptos::prelude::*;
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::{JsFuture, spawn_local};
use web_sys::HtmlElement;

/// How much smaller each try is.
const STEP: f64 = 0.95;
/// A long word is broken rather than made smaller than this share of its size.
const SMALLEST_WHOLE: f64 = 0.45;
/// Text that prefers one line gets smaller for it, down to this share of its size.
const SMALLEST_LINE: f64 = 0.7;
/// Nothing gets smaller than this share of the screen's width.
const SMALLEST: f64 = 0.0121;

/// Makes the text of every element with the class `fit` as large as its styles
/// say, or smaller until it fits: in its own width, and in the height of what has the
/// class `fit-in` around it, if anything. With `prefers-one-line` it has several only
/// when it would get too small. Call it after the page has changed.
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
    // These only fail for something that is no size or no such style.
    let set = |name, value: &str| {
        let _ = style.set_property(name, value);
    };
    let reset = || {
        for name in ["font-size", "white-space", "overflow-wrap"] {
            let _ = style.remove_property(name);
        }
    };
    reset();
    let screen = f64::from(document().body().map_or(0, |body| body.client_width()));
    let Some(largest) = font_size(element) else {
        return;
    };
    let shrink = |smallest: f64| {
        let mut size = largest;
        while !fits(element) {
            size *= STEP;
            if size < smallest {
                return false;
            }
            set("font-size", &format!("{size}px"));
        }
        true
    };
    if element.class_list().contains("prefers-one-line") {
        set("white-space", "nowrap");
        if shrink(largest * SMALLEST_LINE) {
            return;
        }
        reset();
    }
    let smallest = screen * SMALLEST;
    if !shrink(smallest.max(largest * SMALLEST_WHOLE)) {
        reset();
        set("overflow-wrap", "anywhere");
        shrink(smallest);
    }
}

fn fits(element: &HtmlElement) -> bool {
    let around = element.closest(".fit-in").ok().flatten();
    let fits_around = around.is_none_or(|place| {
        place.scroll_height() <= place.client_height()
            && place.scroll_width() <= place.client_width()
    });
    element.scroll_width() <= element.client_width() && fits_around
}

fn font_size(element: &HtmlElement) -> Option<f64> {
    let style = window().get_computed_style(element).ok()??;
    let size = style.get_property_value("font-size").ok()?;
    size.strip_suffix("px")?.parse().ok()
}
