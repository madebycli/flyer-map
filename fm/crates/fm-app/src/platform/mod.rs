//! What the browser offers besides the page: a short vibration, a sound, the width of the screen.
use fm_domain::Status;
use leptos::prelude::*;
use std::cell::Cell;

thread_local! {
    static VIBRATE: Cell<bool> = Cell::new(kept(VIBRATE_KEY).as_deref() != Some("off"));
    static SOUND: Cell<bool> = Cell::new(kept(SOUND_KEY).as_deref() == Some("on"));
}

const VIBRATE_KEY: &str = "fm-vibrate";
const SOUND_KEY: &str = "fm-sound";

#[wasm_bindgen::prelude::wasm_bindgen(module = "/js/sound.js")]
extern "C" {
    fn play(kind: &str);
    #[wasm_bindgen(js_name = canVibrate)]
    fn can_vibrate() -> bool;
}

/// Does this device vibrate at all? (Safari on iPhones does not.)
pub fn vibrates() -> bool {
    can_vibrate()
}

pub fn vibrate_on() -> bool {
    VIBRATE.with(Cell::get)
}

/// Vibration on or off, kept on this device.
pub fn set_vibrate(on: bool) {
    VIBRATE.with(|v| v.set(on));
    keep(VIBRATE_KEY, if on { "on" } else { "off" });
}

pub fn sound_on() -> bool {
    SOUND.with(Cell::get)
}

/// The tone on or off (off unless asked for: the street is no place for surprises), kept on this device.
pub fn set_sound(on: bool) {
    SOUND.with(|v| v.set(on));
    keep(SOUND_KEY, if on { "on" } else { "off" });
}

/// What was set, felt and (if wanted) heard: one buzz for done, two for later, a long one for not deliverable; tones the same way.
pub fn feedback(status: Status) {
    if SOUND.with(Cell::get) {
        play(match status {
            Status::Completed => "done",
            Status::Later => "later",
            Status::NotDeliverable => "nope",
            Status::Open => "open",
        });
    }
    if !VIBRATE.with(Cell::get) {
        return;
    }
    let pattern: &[u32] = match status {
        Status::Completed => &[12],
        Status::Later => &[10, 60, 10],
        Status::NotDeliverable => &[40],
        Status::Open => &[6],
    };
    let array = js_sys::Array::new();
    for ms in pattern {
        array.push(&(*ms).into());
    }
    let _ = window().navigator().vibrate_with_pattern(&array);
}

/// The faintest buzz: a finger slid onto another choice (a detent, felt rather than heard).
pub fn tick() {
    if VIBRATE.with(Cell::get) {
        let _ = window().navigator().vibrate_with_duration(4);
    }
}

/// Does the device ask for a dark scheme? Follows the device as it changes.
pub fn dark_signal() -> Signal<bool> {
    let list = window().match_media("(prefers-color-scheme: dark)").ok().flatten();
    let now = RwSignal::new(list.as_ref().is_some_and(|l| l.matches()));
    if let Some(list) = list {
        let l2 = list.clone();
        let cb = wasm_bindgen::closure::Closure::<dyn FnMut()>::new(move || now.set(l2.matches()));
        let _ = list.add_event_listener_with_callback("change", wasm_bindgen::JsCast::unchecked_ref(cb.as_ref()));
        cb.forget();
    }
    now.into()
}

/// The width of the window in CSS pixels, following it as it changes.
pub fn width_signal() -> Signal<f64> {
    let width = move || window().inner_width().ok().and_then(|w| w.as_f64()).unwrap_or(400.0);
    let now = RwSignal::new(width());
    let cb = wasm_bindgen::closure::Closure::<dyn FnMut()>::new(move || now.set(width()));
    let _ = window().add_event_listener_with_callback("resize", wasm_bindgen::JsCast::unchecked_ref(cb.as_ref()));
    cb.forget();
    now.into()
}

/// A small setting kept on this device (`None` when there is none, or no storage).
pub fn kept(key: &str) -> Option<String> {
    window().local_storage().ok().flatten()?.get_item(key).ok().flatten()
}

pub fn keep(key: &str, value: &str) {
    if let Ok(Some(store)) = window().local_storage() {
        let _ = store.set_item(key, value);
    }
}
