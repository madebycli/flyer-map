//! Diagnostics in the browser (as v5, Plan 064 P1): one recorder from `fm-diag` for the whole page (ring buffers of events and steps,
//! counters, timings), probes that describe the parts on demand (sync, engine, map, store), plain-German findings, and a report that only
//! leaves the device when the person copies or downloads it. Text is redacted when it is recorded (`fm_diag::redact`): no positions,
//! names, ids, addresses or tokens.
//!
//! Cheap always (counters and timings cost microseconds); what costs something (the frame sampler) runs only while the panel or the
//! readout is shown. Diagnose mode (`?diag=1`, or switched on in the panel and kept on the device) records debug lines too and shows the
//! readout on the map.
pub mod findings;
pub mod probes;
pub mod sense;

use fm_diag::{Event, Level, MemoryRecorder, Value};
use std::{cell::RefCell, collections::BTreeMap, rc::Rc};
use wasm_bindgen::prelude::*;

#[wasm_bindgen(module = "/js/diag.js")]
extern "C" {
    #[wasm_bindgen(js_name = device)]
    fn js_device() -> JsValue;
    #[wasm_bindgen(js_name = storage)]
    fn js_storage() -> js_sys::Promise;
    #[wasm_bindgen(js_name = heap)]
    fn js_heap() -> js_sys::Array;
    #[wasm_bindgen(js_name = watchLongTasks)]
    pub(crate) fn js_watch_long_tasks(on_long: &Closure<dyn Fn(f64)>) -> bool;
    #[wasm_bindgen(js_name = frames)]
    pub(crate) fn js_frames(on: bool, on_frame: &Closure<dyn Fn(f64)>);
    #[wasm_bindgen(js_name = watchErrors)]
    pub(crate) fn js_watch_errors(on_error: &Closure<dyn Fn(String, String, String)>);
    #[wasm_bindgen(js_name = now)]
    fn js_now() -> f64;
    #[wasm_bindgen(js_name = watchPage)]
    pub(crate) fn js_watch_page(on_state: &Closure<dyn Fn(String, String)>);
    #[wasm_bindgen(js_name = pageNow)]
    fn js_page_now() -> js_sys::Array;
    #[wasm_bindgen(js_name = download)]
    fn js_download(name: &str, text: &str);
}

/// The diagnose mode is kept on the device under this key.
const MODE_KEY: &str = "fm-diag";
/// Warnings and errors of this page, kept for the next one (what a crash or a forced reload leaves behind).
const TAIL_KEY: &str = "fm-diag-tail";
const TAIL: usize = 40;

thread_local! {
    static REC: RefCell<Option<Rc<MemoryRecorder>>> = const { RefCell::new(None) };
    static PREVIOUS: RefCell<Vec<Event>> = const { RefCell::new(Vec::new()) };
    static STARTED: std::cell::Cell<f64> = const { std::cell::Cell::new(0.0) };
}

/// Whether the page is shown and the browser has a network, now (for the fields of a log line).
pub fn page_now() -> (bool, bool) {
    let a = js_page_now();
    (a.get(0).as_bool().unwrap_or(true), a.get(1).as_bool().unwrap_or(true))
}

/// The fields every line about the connection carries: shown, online.
pub fn page_fields() -> [(&'static str, fm_diag::Value); 2] {
    let (shown, online) = page_now();
    [("shown", shown.into()), ("online", online.into())]
}

/// Milliseconds since the page started, to the fraction (for timings).
pub fn now() -> f64 {
    js_now()
}

/// Milliseconds since the epoch.
pub fn wall() -> u64 {
    js_sys::Date::now() as u64
}

/// Is diagnose mode on (`?diag=1` or kept on the device)?
pub fn mode() -> bool {
    let asked = web_sys::window().and_then(|w| w.location().search().ok()).is_some_and(|s| s.contains("diag=1"));
    asked || crate::platform::kept(MODE_KEY).as_deref() == Some("on")
}

pub fn set_mode(on: bool) {
    crate::platform::keep(MODE_KEY, if on { "on" } else { "off" });
    with(|r| r.set_min_level(if on { Level::Debug } else { Level::Info }));
}

/// The recorder, if installed.
pub fn with<T>(f: impl FnOnce(&MemoryRecorder) -> T) -> Option<T> {
    REC.with(|r| r.borrow().as_ref().map(|r| f(r)))
}

/// Install the recorder for the page: first thing at start.
pub fn install() {
    STARTED.with(|s| s.set(now()));
    let rec = Rc::new(MemoryRecorder::new(wall));
    let verbose = mode();
    rec.set_min_level(if verbose { Level::Debug } else { Level::Info });
    // the previous page's warnings and errors, once; then this page keeps its own
    let previous: Vec<Event> = crate::platform::kept(TAIL_KEY).and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
    PREVIOUS.with(|p| *p.borrow_mut() = previous);
    crate::platform::keep(TAIL_KEY, "[]");
    rec.set_sink(move |e: &Event| {
        if e.level >= Level::Warn {
            keep_tail(e);
        }
        if verbose {
            web_sys::console::log_1(&format!("[{}] {} {}", e.level.as_str(), e.area, e.message).into());
        }
    });
    fm_diag::install(rec.clone());
    REC.with(|r| *r.borrow_mut() = Some(rec));
    sense::watch();
    fm_diag::diag!(Level::Info, "boot", "Seite gestartet", diagnose = verbose);
}

fn keep_tail(e: &Event) {
    let mut tail: Vec<Event> = crate::platform::kept(TAIL_KEY).and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
    tail.push(e.clone());
    let cut = tail.len().saturating_sub(TAIL);
    tail.drain(..cut);
    if let Ok(text) = serde_json::to_string(&tail) {
        crate::platform::keep(TAIL_KEY, &text);
    }
}

/// The warnings and errors the previous page ended with.
pub fn previous() -> Vec<Event> {
    PREVIOUS.with(|p| p.borrow().clone())
}

/// A fault that stops the app: recorded (and kept for the next page) before the page is lost.
pub fn fault(text: &str) {
    fm_diag::emit(Level::Error, "error", Some("app.fault"), &fm_diag::redact::foreign_message(text), &[]);
}

/// Seconds since the page started.
pub fn uptime_s() -> f64 {
    (now() - STARTED.with(std::cell::Cell::get)) / 1000.0
}

/// The device, as the report and the panel show it (no full user agent, nothing that names a person).
pub fn device() -> BTreeMap<String, Value> {
    let d = js_device();
    let get = |k: &str| js_sys::Reflect::get(&d, &k.into()).ok();
    let mut out = BTreeMap::new();
    for k in ["browser", "os", "gpu", "viewport", "connection"] {
        if let Some(s) = get(k).and_then(|v| v.as_string()) {
            out.insert(k.to_string(), Value::from(s));
        }
    }
    for k in ["dpr", "cores", "memory_gb"] {
        if let Some(n) = get(k).and_then(|v| v.as_f64()) {
            out.insert(k.to_string(), Value::Float(n));
        }
    }
    for k in ["online", "standalone"] {
        if let Some(b) = get(k).and_then(|v| v.as_bool()) {
            out.insert(k.to_string(), Value::Bool(b));
        }
    }
    let (used, limit) = heap();
    if limit > 0.0 {
        out.insert("heap_mb".into(), Value::Float((used / 1e6).round()));
    }
    out
}

/// The JavaScript heap: used and limit (bytes; 0 where the browser does not tell).
pub fn heap() -> (f64, f64) {
    let a = js_heap();
    (a.get(0).as_f64().unwrap_or(0.0), a.get(1).as_f64().unwrap_or(0.0))
}

/// How much the browser keeps for this site: used and quota (bytes).
pub async fn storage() -> (f64, f64) {
    let a = wasm_bindgen_futures::JsFuture::from(js_storage()).await.ok().map(|v| js_sys::Array::from(&v));
    a.map_or((0.0, 0.0), |a| (a.get(0).as_f64().unwrap_or(0.0), a.get(1).as_f64().unwrap_or(0.0)))
}

/// The report as JSON (the same shape v5 had in spirit: what happened, how long it took, what the parts say, what is wrong).
pub fn report(build: &str, findings: Vec<fm_diag::Finding>) -> String {
    let mut env = device();
    env.insert("uptime_s".into(), Value::Float(uptime_s().round()));
    env.insert("diagnose".into(), Value::Bool(mode()));
    let report = with(|r| r.report(build, env, findings));
    let mut json = serde_json::to_value(report).unwrap_or(serde_json::Value::Null);
    if let Some(o) = json.as_object_mut() {
        o.insert("previous_session".into(), serde_json::to_value(previous()).unwrap_or_default());
    }
    serde_json::to_string_pretty(&json).unwrap_or_default()
}

pub fn download(name: &str, text: &str) {
    js_download(name, text);
}

pub(crate) use js_frames as frames;
pub(crate) use js_watch_errors as watch_errors;
pub(crate) use js_watch_long_tasks as watch_long_tasks;

/// Which build this is, as the settings and the report say it: "Version 12 · a1c91ae · 29.11.2026 19:40 · Protokoll 7". The version is
/// the number of the deploy run (GitHub Actions); a build on a developer's machine says "Entwicklungsstand".
pub fn version() -> String {
    let run = option_env!("FM_DEPLOY").filter(|v| !v.is_empty()).map_or_else(|| "Entwicklungsstand".to_string(), |n| format!("Version {n}"));
    let commit = option_env!("FM_COMMIT").filter(|v| !v.is_empty()).unwrap_or("unbekannt");
    let when = option_env!("FM_COMMITTED").filter(|v| !v.is_empty()).map(|w| format!(" · {w}")).unwrap_or_default();
    format!("{run} · {commit}{when} · Protokoll {}", fm_protocol::VERSION)
}
