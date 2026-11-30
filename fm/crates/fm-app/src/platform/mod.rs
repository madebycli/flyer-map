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

#[wasm_bindgen::prelude::wasm_bindgen(module = "/js/share.js")]
extern "C" {
    #[wasm_bindgen(js_name = shareLink)]
    fn share_link(url: &str, title: &str) -> js_sys::Promise;
    #[wasm_bindgen(js_name = codeFromLink)]
    fn code_from_link() -> String;
    #[wasm_bindgen(js_name = copyText)]
    fn copy_text(text: &str) -> js_sys::Promise;
    #[wasm_bindgen(js_name = pickFile)]
    fn pick_file(accept: &str, max_bytes: u32) -> js_sys::Promise;
}

/// A file the person picked, read as text: `None` when nothing was picked, `Some(Err)` when it is far larger than `max_bytes`. Call it
/// from a tap: a browser opens its picker only then.
pub fn open_file(accept: &str, max_bytes: u32, done: impl FnOnce(Option<Result<String, ()>>) + 'static) {
    let promise = pick_file(accept, max_bytes);
    wasm_bindgen_futures::spawn_local(async move {
        let text = wasm_bindgen_futures::JsFuture::from(promise).await.ok().and_then(|v| v.as_string());
        done(text.map(|t| if t == "\0" { Err(()) } else { Ok(t) }));
    });
}

/// Copy text to the clipboard; `done` hears whether it worked.
pub fn copy(text: String, done: impl FnOnce(bool) + 'static) {
    wasm_bindgen_futures::spawn_local(async move {
        let ok = wasm_bindgen_futures::JsFuture::from(copy_text(&text)).await.ok().and_then(|v| v.as_bool()).unwrap_or(false);
        done(ok);
    });
}

/// Hand a link on (the share sheet of the phone, else the clipboard); `done` hears "shared", "copied" or "" (cancelled, not possible).
pub fn share(url: String, title: String, done: impl FnOnce(String) + 'static) {
    wasm_bindgen_futures::spawn_local(async move {
        let answer = wasm_bindgen_futures::JsFuture::from(share_link(&url, &title)).await.ok().and_then(|v| v.as_string()).unwrap_or_default();
        done(answer);
    });
}

/// The invitation code a link brought along (`…#code=…`), once.
pub fn linked_code() -> Option<String> {
    Some(code_from_link()).filter(|c| !c.is_empty())
}

/// The address of the app with an invitation code: opening it fills in the code (after `#`, so it never reaches a server's log).
pub fn join_link(code: &str) -> String {
    let base = web_sys::window().and_then(|w| w.location().href().ok()).unwrap_or_default();
    let base = base.split(['#', '?']).next().unwrap_or_default().to_string();
    format!("{base}#code={code}")
}

#[wasm_bindgen::prelude::wasm_bindgen(module = "/js/wake.js")]
extern "C" {
    #[wasm_bindgen(js_name = supported)]
    fn wake_supported() -> bool;
    #[wasm_bindgen(js_name = keepOn)]
    fn keep_on(on: bool) -> js_sys::Promise;
}

const AWAKE_KEY: &str = "fm-awake";

/// Can this browser keep the screen on?
pub fn can_keep_awake() -> bool {
    wake_supported()
}

/// Keep the screen on while marking (on unless switched off; v5 did the same).
pub fn awake_wanted() -> bool {
    kept(AWAKE_KEY).as_deref() != Some("off")
}

pub fn set_awake_wanted(on: bool) {
    keep(AWAKE_KEY, if on { "on" } else { "off" });
}

/// Ask for the screen to stay on (or let it go).
pub fn keep_awake(on: bool) {
    if wake_supported() {
        let p = keep_on(on);
        wasm_bindgen_futures::spawn_local(async move {
            let held = wasm_bindgen_futures::JsFuture::from(p).await.ok().and_then(|v| v.as_bool()).unwrap_or(false);
            fm_diag::gauge("device.awake", f64::from(u8::from(held)));
        });
    }
}

const BASEMAP_KEY: &str = "fm-basemap";

/// The street map under the Gebiete (a real Aktion's base map): on unless switched off.
pub fn basemap_wanted() -> bool {
    kept(BASEMAP_KEY).as_deref() != Some("off")
}

pub fn set_basemap_wanted(on: bool) {
    keep(BASEMAP_KEY, if on { "on" } else { "off" });
}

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
