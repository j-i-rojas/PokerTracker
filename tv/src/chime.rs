//! The sound of a new blind level, the same as the app's.

use wasm_bindgen::JsValue;
use web_sys::{AudioContext, OscillatorType};

/// Hertz, and when each note starts and ends in seconds.
const NOTES: [(f32, f64, f64); 2] = [(880.0, 0.0, 0.18), (1320.0, 0.24, 0.7)];
/// Of 1.
const LOUDNESS: f32 = 0.6;
/// How long a note takes to swell and to fade, in seconds. Without it they click.
const FADE: f64 = 0.01;

thread_local! {
    /// A page may have only a few, so it is kept.
    static CONTEXT: Option<AudioContext> = AudioContext::new().ok();
}

pub fn play() {
    CONTEXT.with(|context| {
        if let Some(context) = context
            && let Err(error) = notes(context)
        {
            leptos::logging::error!("no sound: {error:?}");
        }
    });
}

fn notes(context: &AudioContext) -> Result<(), JsValue> {
    // Some browsers stop it while there is nothing to hear.
    let _ = context.resume()?;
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
