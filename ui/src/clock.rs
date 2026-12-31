//! The phone's date and time.

use chrono::{Datelike, NaiveDate};
use wasm_bindgen::JsValue;
use web_sys::js_sys::Date;

use crate::text;

/// Today where the phone is.
pub fn today() -> NaiveDate {
    let now = Date::new_0();
    // JavaScript counts months from 0.
    NaiveDate::from_ymd_opt(
        now.get_full_year() as i32,
        now.get_month() + 1,
        now.get_date(),
    )
    .unwrap_or_default()
}

pub fn this_year() -> i32 {
    today().year()
}

/// Milliseconds since 1970.
pub fn now_ms() -> i64 {
    Date::now() as i64
}

/// Such as `25 Dec`, with the year if it is not this one.
pub fn day(date: NaiveDate) -> String {
    text::day(date, this_year())
}

/// Such as `21:05`, for a moment in milliseconds since 1970.
pub fn time_of_day(at_ms: i64) -> String {
    let at = Date::new(&JsValue::from_f64(at_ms as f64));
    format!("{:02}:{:02}", at.get_hours(), at.get_minutes())
}
