//! The sound of a new blind level, made by the page itself with Web Audio.

use std::cell::RefCell;

use leptos::task::spawn_local;
use wasm_bindgen::JsValue;
use wasm_bindgen_futures::JsFuture;
use web_sys::{AudioContext, AudioContextState, OscillatorType, js_sys::Date};

/// Two notes, the second one higher and longer: hertz, and when each starts and
/// ends in seconds.
const NOTES: [(f32, f64, f64); 2] = [(880.0, 0.0, 0.18), (1320.0, 0.24, 0.7)];
/// Of 1. The waves are square, which carry further than round ones.
const LOUDNESS: f32 = 0.6;
/// How long a note takes to swell and to fade, in seconds. Without it they click.
const FADE: f64 = 0.01;
/// A tone that is this late, in milliseconds, is not played at all.
const TOO_LATE: f64 = 1_000.0;

thread_local! {
    static CONTEXT: RefCell<Option<AudioContext>> = const { RefCell::new(None) };
}

/// Gets ready to play. A WebView may allow no sound until the user has touched
/// the page, so call this on a tap too.
pub fn unlock() {
    let context = CONTEXT.with_borrow_mut(|context| {
        if context.is_none() {
            // There is none in a WebView without Web Audio.
            *context = AudioContext::new().ok();
        }
        context.clone()
    });
    if let Some(context) = context {
        spawn_local(async move {
            // Fails if `rest` comes first.
            let _ = resume(&context).await;
        });
    }
}

/// Lets the phone's sound hardware rest until the next `unlock`. A tone that is
/// playing ends here.
pub fn rest() {
    if let Some(context) = CONTEXT.take() {
        // Only fails for one that is closed, and those aren't kept.
        let _ = context.close();
    }
}

/// Plays the tone, between `unlock` and `rest`. If sound is still not allowed,
/// there is none, also not later.
pub fn level_up() {
    let Some(context) = CONTEXT.with_borrow(Clone::clone) else {
        return;
    };
    let asked_at = Date::now();
    spawn_local(async move {
        if context.state() != AudioContextState::Running {
            // If sound is not allowed, this waits for a tap.
            let resumed = resume(&context).await;
            if resumed.is_err() || Date::now() - asked_at > TOO_LATE {
                return;
            }
        }
        if let Err(error) = play(&context) {
            leptos::logging::error!("no sound: {error:?}");
        }
    });
}

async fn resume(context: &AudioContext) -> Result<(), JsValue> {
    JsFuture::from(context.resume()?).await?;
    Ok(())
}

fn play(context: &AudioContext) -> Result<(), JsValue> {
    let wave = context.create_oscillator()?;
    wave.set_type(OscillatorType::Square);
    let volume = context.create_gain()?;
    wave.connect_with_audio_node(&volume)?;
    volume.connect_with_audio_node(&context.destination())?;

    let start = context.current_time();
    let gain = volume.gain();
    gain.set_value_at_time(0.0, start)?;
    let mut end = start;
    for (pitch, from, to) in NOTES {
        end = start + to;
        wave.frequency().set_value_at_time(pitch, start + from)?;
        gain.set_value_at_time(0.0, start + from)?;
        gain.linear_ramp_to_value_at_time(LOUDNESS, start + from + FADE)?;
        gain.set_value_at_time(LOUDNESS, end - FADE)?;
        gain.linear_ramp_to_value_at_time(0.0, end)?;
    }
    wave.start()?;
    wave.stop_with_when(end)
}
