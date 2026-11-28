//! What the browser offers besides the page: a short vibration, a sound, the width of the screen.
use fm_domain::Status;
use leptos::prelude::*;
use std::cell::Cell;

thread_local! {
    static VIBRATE: Cell<bool> = const { Cell::new(true) };
}

pub fn set_vibrate(on: bool) {
    VIBRATE.with(|v| v.set(on));
}

/// A short buzz that says what was set: one for done, two for later, a long one for not deliverable.
pub fn feedback(status: Status) {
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

/// Is the screen at least `px` wide? Follows the screen as it changes.
pub fn wide_signal(px: u32) -> Signal<bool> {
    let query = format!("(min-width: {px}px)");
    let list = window().match_media(&query).ok().flatten();
    let now = RwSignal::new(list.as_ref().is_some_and(|l| l.matches()));
    if let Some(list) = list {
        let l2 = list.clone();
        let cb = wasm_bindgen::closure::Closure::<dyn FnMut()>::new(move || now.set(l2.matches()));
        let _ = list.add_event_listener_with_callback("change", wasm_bindgen::JsCast::unchecked_ref(cb.as_ref()));
        cb.forget();
    }
    now.into()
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
